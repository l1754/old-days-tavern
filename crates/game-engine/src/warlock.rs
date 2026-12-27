//! Classic 4944 Warlock authority. Only the registered ability117 profile enters here.
use super::*;
pub(super) fn operation(e: &EffectOp) -> bool {
    matches!(
        e,
        EffectOp::DamageAndHealActingHero { .. }
            | EffectOp::SacrificialPact { .. }
            | EffectOp::CorruptEnemyMinion
            | EffectOp::PowerOverwhelming { .. }
            | EffectOp::DamageAndDrawIfKilled { .. }
            | EffectOp::Demonfire { .. }
            | EffectOp::DiscardRandomHand { .. }
            | EffectOp::DamageAndDiscard { .. }
            | EffectOp::DestroyMinionAndHealActingHero { .. }
            | EffectOp::DamageAllCharacters { .. }
            | EffectOp::DestroyAllMinions
            | EffectOp::DestroyManaCrystal { .. }
            | EffectOp::ConsumeAdjacentMinions
            | EffectOp::DrawDemonsOrCreateImps { .. }
            | EffectOp::DamageAndSummonDemonIfKilled { .. }
            | EffectOp::ReplaceHero { .. }
            | EffectOp::Shadowflame
    )
}
impl Game {
    pub(super) fn warlock_rules(&self) -> bool {
        rules_profile(&self.content.identity().ruleset_id).is_some_and(|(n, _)| n >= 117)
    }
    pub(super) fn hero_max_health(&self, p: PlayerId) -> u8 {
        if self.warlock_rules() {
            if let Some(id) = &self.p(p).hero_card_id {
                return self.def(id).health;
            }
        }
        30
    }
    pub(super) fn hero_race(&self, p: PlayerId) -> Option<Race> {
        if self.warlock_rules() {
            self.p(p)
                .hero_card_id
                .as_ref()
                .and_then(|id| self.def(id).race)
        } else {
            None
        }
    }
    pub(super) fn warlock_targets(
        &self,
        def: &CardDef,
        actor: PlayerId,
        targets: &mut Vec<Target>,
    ) {
        targets.retain(|t| {
            let owner = match t {
                Target::Hero(p) => Some(*p),
                Target::Minion(h) => self
                    .resolve(actor, *h)
                    .and_then(|id| self.locate(id))
                    .map(|(p, _)| p),
            };
            if def
                .effects
                .iter()
                .any(|e| matches!(e, EffectOp::CorruptEnemyMinion))
                && owner != Some(actor.other())
            {
                return false;
            }
            if def.effects.iter().any(|e| {
                matches!(
                    e,
                    EffectOp::PowerOverwhelming { .. } | EffectOp::Shadowflame
                )
            }) && owner != Some(actor)
            {
                return false;
            }
            if def
                .targeting
                .is_some_and(|t| t.kind == TargetKind::DemonCharacter)
            {
                return match t {
                    Target::Hero(p) => self.hero_race(*p) == Some(Race::Demon),
                    Target::Minion(h) => self
                        .resolve(actor, *h)
                        .and_then(|id| self.locate(id))
                        .is_some_and(|(p, i)| {
                            self.def(&self.p(p).board[i].card.card).race == Some(Race::Demon)
                        }),
                };
            }
            true
        });
    }
    fn warlock_terminal(&mut self, events: &mut Vec<Event>) -> bool {
        if PlayerId::ALL.iter().any(|p| self.p(*p).health <= 0) {
            self.checkpoint(events);
        }
        self.state.outcome.is_some()
    }
    fn warlock_discard(&mut self, p: PlayerId, count: u8, events: &mut Vec<Event>) {
        for _ in 0..count {
            let n = self.p(p).hand.len();
            if n == 0 {
                break;
            }
            let index = self.state.rng.below(n);
            let c = self.pm(p).hand.remove(index);
            events.push(Event::Discarded(
                p,
                c.card.clone(),
                self.p(p).hand.len() as u32,
            ));
            self.pm(p).graveyard.push(c);
        }
    }
    fn warlock_primary(
        &mut self,
        t: InternalTarget,
        amount: u32,
        origin: Option<&LogSource>,
        events: &mut Vec<Event>,
    ) -> bool {
        let hit = self.damage_raw(t, amount, origin, events);
        let killed = hit
            && match t {
                InternalTarget::Hero(p) => self.p(p).health <= 0,
                InternalTarget::Minion(id) => self.locate(id).is_some_and(|(p, i)| {
                    self.p(p).board[i].damage >= self.minion_max_health(&self.p(p).board[i])
                }),
            };
        self.minion_damage_triggers(&[(t, hit)], events);
        killed
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn warlock_effect(
        &mut self,
        actor: PlayerId,
        source: Option<EntityId>,
        spell: bool,
        e: EffectOp,
        target: Option<InternalTarget>,
        origin: Option<&LogSource>,
        events: &mut Vec<Event>,
    ) {
        debug_assert!(self.warlock_rules());
        let spell_bonus = if spell {
            u32::from(self.spell_damage(actor))
        } else {
            0
        };
        match e {
            EffectOp::DamageAndHealActingHero { damage, healing } => {
                if let Some(t) = target {
                    self.priest_plan_terminal(
                        actor,
                        spell,
                        origin,
                        vec![(t, u32::from(damage) + spell_bonus)],
                        vec![(InternalTarget::Hero(actor), u32::from(healing))],
                        true,
                        events,
                    );
                }
            }
            EffectOp::SacrificialPact { healing } => {
                if let Some(t) = target {
                    match t {
                        InternalTarget::Hero(p) => {
                            self.pm(p).health = 0;
                            if let Some(id) = self.p(p).hero_card_id.clone() {
                                events.push(Event::HeroDestroyed(p, id));
                            }
                            self.checkpoint(events);
                        }
                        InternalTarget::Minion(id) => {
                            self.priest_plan_terminal(
                                actor,
                                spell,
                                origin,
                                vec![],
                                vec![(InternalTarget::Hero(actor), u32::from(healing))],
                                true,
                                events,
                            );
                            self.checkpoint_with_destroyed(events, &[id]);
                        }
                    }
                }
            }
            EffectOp::DestroyMinionAndHealActingHero { healing } => {
                if let Some(InternalTarget::Minion(id)) = target {
                    self.priest_plan_terminal(
                        actor,
                        spell,
                        origin,
                        vec![],
                        vec![(InternalTarget::Hero(actor), u32::from(healing))],
                        true,
                        events,
                    );
                    self.checkpoint_with_destroyed(events, &[id]);
                }
            }
            EffectOp::CorruptEnemyMinion => {
                if let Some(InternalTarget::Minion(id)) = target {
                    if let Some((p, i)) = self.locate(id) {
                        let markers = &mut self.pm(p).board[i].corruption_casters;
                        if !markers.contains(&actor) {
                            markers.push(actor);
                            markers.sort_by_key(|p| p.index());
                        }
                    }
                }
            }
            EffectOp::PowerOverwhelming { attack, health } => {
                if let Some(InternalTarget::Minion(id)) = target {
                    if let Some((p, i)) = self.locate(id) {
                        let m = &mut self.pm(p).board[i];
                        m.attack_bonus = m.attack_bonus.saturating_add(u32::from(attack));
                        priest_add_health_raw(m, u32::from(health));
                        m.expires_this_turn = true;
                    }
                }
            }
            EffectOp::Demonfire {
                damage,
                attack,
                health,
            } => {
                if let Some(InternalTarget::Minion(id)) = target {
                    if let Some((p, i)) = self.locate(id) {
                        if p == actor
                            && self.def(&self.p(p).board[i].card.card).race == Some(Race::Demon)
                        {
                            let m = &mut self.pm(p).board[i];
                            m.attack_bonus = m.attack_bonus.saturating_add(u32::from(attack));
                            priest_add_health_raw(m, u32::from(health));
                        } else {
                            self.damage(
                                InternalTarget::Minion(id),
                                u32::from(damage) + spell_bonus,
                                origin,
                                events,
                            );
                        }
                    }
                }
            }
            EffectOp::DamageAndDrawIfKilled { amount } => {
                if let Some(t) = target {
                    let killed =
                        self.warlock_primary(t, u32::from(amount) + spell_bonus, origin, events);
                    self.checkpoint(events);
                    if killed && self.state.outcome.is_none() {
                        self.draw(actor, events);
                    }
                }
            }
            EffectOp::DamageAndDiscard { damage, discard } => {
                if let Some(t) = target {
                    self.warlock_primary(t, u32::from(damage) + spell_bonus, origin, events);
                    if !self.warlock_terminal(events) {
                        self.warlock_discard(actor, discard, events);
                    }
                }
            }
            EffectOp::DiscardRandomHand { count } => self.warlock_discard(actor, count, events),
            EffectOp::DestroyManaCrystal { amount } => {
                let p = self.pm(actor);
                p.max_mana = p.max_mana.saturating_sub(amount);
                p.mana = p.mana.min(p.max_mana);
            }
            EffectOp::DamageAllCharacters {
                amount,
                except_source,
            } => {
                let mut hits = Vec::new();
                for p in [actor, actor.other()] {
                    hits.push((InternalTarget::Hero(p), u32::from(amount) + spell_bonus));
                    hits.extend(
                        self.p(p)
                            .board
                            .iter()
                            .filter(|m| !except_source || Some(m.card.id) != source)
                            .map(|m| {
                                (
                                    InternalTarget::Minion(m.card.id),
                                    u32::from(amount) + spell_bonus,
                                )
                            }),
                    );
                }
                self.priest_plan_terminal(actor, spell, origin, hits, vec![], true, events);
            }
            EffectOp::DestroyAllMinions => {
                let ids: Vec<_> = PlayerId::ALL
                    .iter()
                    .flat_map(|p| self.p(*p).board.iter().map(|m| m.card.id))
                    .collect();
                self.checkpoint_with_destroyed(events, &ids);
            }
            EffectOp::ConsumeAdjacentMinions => {
                if let Some(id) = source {
                    if let Some((p, i)) = self.locate(id) {
                        let neighbors: Vec<_> = [i.checked_sub(1), i.checked_add(1)]
                            .into_iter()
                            .flatten()
                            .filter_map(|n| self.p(p).board.get(n))
                            .filter(|m| m.damage < self.minion_max_health(m))
                            .map(|m| {
                                (
                                    m.card.id,
                                    self.minion_attack(m),
                                    self.minion_max_health(m).saturating_sub(m.damage),
                                )
                            })
                            .collect();
                        let (attack, health) =
                            neighbors.iter().fold((0u32, 0u32), |(a, h), (_, x, y)| {
                                (a.saturating_add(*x), h.saturating_add(*y))
                            });
                        let m = &mut self.pm(p).board[i];
                        m.attack_bonus = m.attack_bonus.saturating_add(attack);
                        priest_add_health_raw(m, health);
                        self.checkpoint_with_destroyed(
                            events,
                            &neighbors.iter().map(|(id, _, _)| *id).collect::<Vec<_>>(),
                        );
                    }
                }
            }
            EffectOp::Shadowflame => {
                if let Some(InternalTarget::Minion(id)) = target {
                    if let Some((p, i)) = self.locate(id) {
                        let amount = self
                            .minion_attack(&self.p(p).board[i])
                            .saturating_add(spell_bonus);
                        let hits = self
                            .p(actor.other())
                            .board
                            .iter()
                            .map(|m| (InternalTarget::Minion(m.card.id), amount))
                            .collect();
                        self.priest_plan_terminal(actor, spell, origin, hits, vec![], true, events);
                        self.checkpoint_with_destroyed(events, &[id]);
                    }
                }
            }
            EffectOp::DrawDemonsOrCreateImps { count, fallback } => {
                for _ in 0..count {
                    let indices: Vec<_> = self
                        .p(actor)
                        .deck
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| {
                            let d = self.def(&c.card);
                            d.kind == CardKind::Minion && d.race == Some(Race::Demon)
                        })
                        .map(|(i, _)| i)
                        .collect();
                    if indices.is_empty() {
                        self.create_hand_card(actor, fallback.clone(), events);
                    } else {
                        let index = indices[self.state.rng.below(indices.len())];
                        let c = self.pm(actor).deck.remove(index);
                        if self.p(actor).hand.len() >= 10 {
                            events.push(self.burned_event(actor, c.card.clone()));
                            self.pm(actor).graveyard.push(c);
                        } else {
                            events.push(self.drawn_event(actor, c.card.clone()));
                            self.pm(actor).hand.push(c);
                        }
                    }
                }
            }
            EffectOp::DamageAndSummonDemonIfKilled { amount, demons } => {
                if let Some(t) = target {
                    let killed =
                        self.warlock_primary(t, u32::from(amount) + spell_bonus, origin, events);
                    self.checkpoint(events);
                    if killed && self.state.outcome.is_none() && self.p(actor).board.len() < 7 {
                        let card = demons[self.state.rng.below(demons.len())].clone();
                        self.summon_token(actor, &card, self.p(actor).board.len(), events);
                    }
                }
            }
            EffectOp::ReplaceHero {
                hero,
                hero_power,
                weapon,
            } => {
                if let Some(id) = source {
                    if let Some((p, i)) = self.locate(id) {
                        self.pm(p).board.remove(i);
                        let hp = self.def(&hero).health;
                        let player = self.pm(actor);
                        player.hero_card_id = Some(hero.clone());
                        player.hero_power_override = Some(hero_power.clone());
                        player.shadowform_rank = 0;
                        player.health = i32::from(hp);
                        player.armor = 0;
                        player.frozen = false;
                        player.hero_attack_bonus = 0;
                        player.hero_attacks = 0;
                        player.power_used = false;
                        player.immune = false;
                        let card = CardInstance {
                            cost_reduction: 0,
                            cost_increase: 0,
                            id: EntityId(self.state.next_entity),
                            card: weapon,
                        };
                        self.state.next_entity += 1;
                        self.equip_weapon(actor, card, events);
                        events.push(Event::HeroReplaced(actor, hero, hero_power));
                    }
                }
            }
            _ => unreachable!("non-Warlock operation routed to Warlock authority"),
        }
    }
}
