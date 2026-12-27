//! Classic 4944 Shaman authority, ability118 only. Timing assumptions: SHAMAN-CONTRACT r2.
use super::*;
pub(super) fn operation(e: &EffectOp) -> bool {
    matches!(
        e,
        EffectOp::DamageEnemyCharacterAndFreeze { .. }
            | EffectOp::AncestralSpirit
            | EffectOp::GrantWindfury { .. }
            | EffectOp::HealFullAndTaunt
            | EffectOp::BuffFriendlyCharacterThisTurn { .. }
            | EffectOp::BuffFriendlyMinionsThisTurn { .. }
            | EffectOp::DrawWithCostReduction { .. }
            | EffectOp::BuffFriendlyTotemsHealth { .. }
            | EffectOp::SilenceThenDamage { .. }
            | EffectOp::DamageRandomRangeEnemyMinions { .. }
    )
}
impl Game {
    pub(super) fn shaman_rules(&self) -> bool {
        rules_profile(&self.content.identity().ruleset_id).is_some_and(|(n, _)| n >= 118)
    }
    pub(super) fn hero_attack_limit(&self, actor: PlayerId) -> u8 {
        if self.shaman_rules()
            && self
                .p(actor)
                .weapon
                .as_ref()
                .is_some_and(|w| self.def(&w.card.card).keywords.contains(&Keyword::Windfury))
        {
            2
        } else {
            1
        }
    }
    pub(super) fn shaman_targets(&self, def: &CardDef, actor: PlayerId, targets: &mut Vec<Target>) {
        for op in &def.effects {
            let friendly = match op {
                EffectOp::DamageEnemyCharacterAndFreeze { .. } => false,
                EffectOp::BuffFriendlyCharacterThisTurn { .. }
                | EffectOp::GrantWindfury {
                    friendly_only: true,
                } => true,
                _ => continue,
            };
            targets.retain(|t| {
                let owner = match t {
                    Target::Hero(p) => Some(*p),
                    Target::Minion(h) => self
                        .resolve(actor, *h)
                        .and_then(|id| self.locate(id))
                        .map(|(p, _)| p),
                };
                owner == Some(if friendly { actor } else { actor.other() })
            });
        }
    }
    pub(super) fn shaman_overload_play(&mut self, actor: PlayerId, events: &mut Vec<Event>) {
        let ids: Vec<_> = self
            .p(actor)
            .board
            .iter()
            .filter(|m| !m.silenced && m.damage < self.minion_max_health(m))
            .filter_map(|m| {
                let n = self.def(&m.card.card).overload_play_stats;
                (n > 0).then_some((m.card.id, n))
            })
            .collect();
        for (id, n) in ids {
            if let Some((p, i)) = self.locate(id) {
                let m = &mut self.pm(p).board[i];
                m.attack_bonus = m.attack_bonus.saturating_add(u32::from(n));
                priest_add_health_raw(m, u32::from(n));
                events.push(Event::AttackGained(
                    InternalTarget::Minion(id),
                    n,
                    self.card_of_target(InternalTarget::Minion(id)),
                ));
            }
        }
    }
    pub(super) fn shaman_effect(
        &mut self,
        actor: PlayerId,
        op: EffectOp,
        chosen: Option<InternalTarget>,
        spell: bool,
        origin: Option<&LogSource>,
        events: &mut Vec<Event>,
    ) {
        debug_assert!(self.shaman_rules());
        match op {
            EffectOp::DamageEnemyCharacterAndFreeze { amount } => {
                if let Some(t) = chosen {
                    self.damage(
                        t,
                        u32::from(amount).saturating_add(if spell {
                            u32::from(self.spell_damage(actor))
                        } else {
                            0
                        }),
                        origin,
                        events,
                    );
                    self.freeze(t, events);
                }
            }
            EffectOp::AncestralSpirit => {
                if let Some(InternalTarget::Minion(id)) = chosen {
                    if let Some((p, i)) = self.locate(id) {
                        self.pm(p).board[i].ancestral_spirits =
                            self.p(p).board[i].ancestral_spirits.saturating_add(1);
                    }
                }
            }
            EffectOp::GrantWindfury { .. } => {
                if let Some(InternalTarget::Minion(id)) = chosen {
                    if let Some((p, i)) = self.locate(id) {
                        self.pm(p).board[i].granted_windfury = true;
                    }
                }
            }
            EffectOp::HealFullAndTaunt => {
                if let Some(InternalTarget::Minion(id)) = chosen {
                    if let Some((p, i)) = self.locate(id) {
                        let max = self.minion_max_health(&self.p(p).board[i]);
                        self.priest_heal(InternalTarget::Minion(id), max, origin, events);
                        if let Some((p, i)) = self.locate(id) {
                            self.pm(p).board[i].granted_taunt = true;
                        }
                    }
                }
            }
            EffectOp::BuffFriendlyCharacterThisTurn { attack } => {
                if let Some(t) = chosen {
                    match t {
                        InternalTarget::Hero(p) => {
                            self.pm(p).hero_attack_bonus = self
                                .p(p)
                                .hero_attack_bonus
                                .saturating_add(u32::from(attack));
                        }
                        InternalTarget::Minion(id) => {
                            if let Some((p, i)) = self.locate(id) {
                                let m = &mut self.pm(p).board[i];
                                m.temporary_attack_bonus =
                                    m.temporary_attack_bonus.saturating_add(u32::from(attack));
                            }
                        }
                    }
                    events.push(Event::AttackGained(t, attack, self.card_of_target(t)));
                }
            }
            EffectOp::BuffFriendlyMinionsThisTurn { attack } => {
                let ids: Vec<_> = self.p(actor).board.iter().map(|m| m.card.id).collect();
                for id in ids {
                    if let Some((p, i)) = self.locate(id) {
                        let m = &mut self.pm(p).board[i];
                        m.temporary_attack_bonus =
                            m.temporary_attack_bonus.saturating_add(u32::from(attack));
                        events.push(Event::AttackGained(
                            InternalTarget::Minion(id),
                            attack,
                            self.card_of_target(InternalTarget::Minion(id)),
                        ));
                    }
                }
            }
            EffectOp::BuffFriendlyTotemsHealth { health } => {
                let ids: Vec<_> = self
                    .p(actor)
                    .board
                    .iter()
                    .filter(|m| self.def(&m.card.card).race == Some(Race::Totem))
                    .map(|m| m.card.id)
                    .collect();
                for id in ids {
                    if let Some((p, i)) = self.locate(id) {
                        priest_add_health_raw(&mut self.pm(p).board[i], u32::from(health));
                    }
                }
            }
            EffectOp::DrawWithCostReduction { amount } => {
                let previous: Vec<_> = self.p(actor).hand.iter().map(|c| c.id).collect();
                self.draw(actor, events);
                for c in &mut self.pm(actor).hand {
                    if !previous.contains(&c.id) {
                        c.cost_reduction = c.cost_reduction.saturating_add(amount);
                    }
                }
            }
            EffectOp::SilenceThenDamage { amount } => {
                if let Some(InternalTarget::Minion(id)) = chosen {
                    self.priest_silence(id, events);
                    if let Some((p, i)) = self.locate(id) {
                        self.pm(p).board[i].corruption_casters.clear();
                    }
                    self.recompute_auras();
                    let amount = u32::from(amount).saturating_add(if spell {
                        u32::from(self.spell_damage(actor))
                    } else {
                        0
                    });
                    self.damage(InternalTarget::Minion(id), amount, origin, events);
                }
            }
            EffectOp::DamageRandomRangeEnemyMinions { min, max } => {
                let ids: Vec<_> = self
                    .p(actor.other())
                    .board
                    .iter()
                    .map(|m| m.card.id)
                    .collect();
                let bonus = if spell {
                    u32::from(self.spell_damage(actor))
                } else {
                    0
                };
                let hits = ids
                    .into_iter()
                    .map(|id| {
                        let n = u32::from(min)
                            + self.state.rng.below(usize::from(max - min) + 1) as u32;
                        (InternalTarget::Minion(id), n.saturating_add(bonus))
                    })
                    .collect();
                self.priest_plan(actor, spell, origin, hits, vec![], events);
            }
            _ => unreachable!("only registered Shaman operations enter here"),
        }
    }
}
