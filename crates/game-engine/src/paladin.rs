//! Paladin semantic package, gated as one unit by v106 (engine level 115).
use super::*;
pub(super) enum PaladinDraw {
    Drawn(CardId),
    Burned(CardId),
    Fatigue,
}
impl Game {
    pub(super) fn paladin_rules(&self) -> bool {
        rules_profile(&self.content.identity().ruleset_id).is_some_and(|(n, _)| n >= 115)
    }
    pub(super) fn paladin_draw(&mut self, owner: PlayerId, events: &mut Vec<Event>) -> PaladinDraw {
        let result = match self.p(owner).deck.last() {
            Some(c) if self.p(owner).hand.len() >= 10 => PaladinDraw::Burned(c.card.clone()),
            Some(c) => PaladinDraw::Drawn(c.card.clone()),
            None => PaladinDraw::Fatigue,
        };
        self.draw(owner, events);
        result
    }
    pub(super) fn paladin_set_health_one(&mut self, id: EntityId) {
        if let Some((p, i)) = self.locate(id) {
            let m = &mut self.pm(p).board[i];
            m.set_max_health = Some(1);
            m.damage = 0;
        }
    }
    pub(super) fn paladin_effect(
        &mut self,
        actor: PlayerId,
        effect: EffectOp,
        chosen: Option<InternalTarget>,
        is_spell: bool,
        origin: Option<&LogSource>,
        events: &mut Vec<Event>,
    ) {
        if !self.paladin_rules() {
            return;
        }
        let spell_bonus = if is_spell {
            u32::from(self.spell_damage(actor))
        } else {
            0
        };
        match effect {
            EffectOp::BuffMinionStats { attack, health } => {
                if let Some(InternalTarget::Minion(id)) = chosen {
                    if let Some((p, i)) = self.locate(id) {
                        let m = &mut self.pm(p).board[i];
                        m.attack_bonus = m.attack_bonus.saturating_add(u32::from(attack));
                        m.health_bonus = m.health_bonus.saturating_add(u32::from(health));
                        if let Some(max) = m.set_max_health.as_mut() {
                            *max = max.saturating_add(u32::from(health));
                        }
                        if attack > 0 {
                            events.push(Event::AttackGained(
                                InternalTarget::Minion(id),
                                attack,
                                self.card_of_target(InternalTarget::Minion(id)),
                            ));
                        }
                    }
                }
            }
            EffectOp::GiveDivineShield { .. } => {
                if let Some(InternalTarget::Minion(id)) = chosen {
                    if let Some((p, i)) = self.locate(id) {
                        let m = &mut self.pm(p).board[i];
                        m.divine_shield = true;
                        m.granted_divine_shield = true;
                    }
                }
            }
            EffectOp::SetMinionAttack { attack, .. } => {
                if let Some(InternalTarget::Minion(id)) = chosen {
                    if let Some((p, i)) = self.locate(id) {
                        // Preserve every preceding enchantment (including stat swaps),
                        // then apply a set-value delta. Dynamic auras remain outside it.
                        let mut snapshot = self.p(p).board[i].clone();
                        snapshot.aura_attack_bonus = 0;
                        // A set effect replaces prior reduction debt, including debt
                        // hidden by the zero floor after a temporary buff expires.
                        snapshot.attack_reduction = 0;
                        let base = self.minion_attack(&snapshot);
                        let m = &mut self.pm(p).board[i];
                        m.attack_reduction = base.saturating_sub(u32::from(attack));
                        if base < u32::from(attack) {
                            m.attack_bonus =
                                m.attack_bonus.saturating_add(u32::from(attack) - base);
                        }
                    }
                }
            }
            EffectOp::DoubleMinionAttack => {
                if let Some(InternalTarget::Minion(id)) = chosen {
                    if let Some((p, i)) = self.locate(id) {
                        let attack = self.minion_attack(&self.p(p).board[i]);
                        self.pm(p).board[i].attack_bonus =
                            self.p(p).board[i].attack_bonus.saturating_add(attack);
                    }
                }
            }
            EffectOp::BlessingOfWisdom => {
                if let Some(InternalTarget::Minion(id)) = chosen {
                    if let Some((p, i)) = self.locate(id) {
                        self.pm(p).board[i].wisdom_casters.push(actor);
                    }
                }
            }
            EffectOp::SetAllMinionHealthOne => {
                let ids: Vec<_> = self
                    .state
                    .players
                    .iter()
                    .flat_map(|p| p.board.iter().map(|m| m.card.id))
                    .collect();
                for id in ids {
                    self.paladin_set_health_one(id);
                }
            }
            EffectOp::DamageAllEnemies { amount } => {
                let mut targets: Vec<_> = self
                    .p(actor.other())
                    .board
                    .iter()
                    .map(|m| InternalTarget::Minion(m.card.id))
                    .collect();
                targets.push(InternalTarget::Hero(actor.other()));
                self.damage_batch(&targets, u32::from(amount) + spell_bonus, origin, events);
            }
            EffectOp::DrawToOpponentHandSize => {
                let count = self
                    .p(actor.other())
                    .hand
                    .len()
                    .saturating_sub(self.p(actor).hand.len());
                for _ in 0..count {
                    self.draw(actor, events);
                }
            }
            EffectOp::DrawAndDamageByCost => {
                let drawn = self.paladin_draw(actor, events);
                self.checkpoint(events);
                if self.state.outcome.is_none() {
                    if let (Some(target), PaladinDraw::Drawn(card) | PaladinDraw::Burned(card)) =
                        (chosen, drawn)
                    {
                        let damage = u32::from(self.def(&card).cost) + spell_bonus;
                        self.damage(target, damage, origin, events);
                    }
                }
            }
            _ => unreachable!("only Paladin effects enter this dispatcher"),
        }
    }
    pub(super) fn paladin_attack_triggers(
        &mut self,
        actor: PlayerId,
        attacker: InternalTarget,
        events: &mut Vec<Event>,
    ) {
        if !self.paladin_rules() {
            return;
        }
        match attacker {
            InternalTarget::Hero(p) => {
                let trigger = self
                    .p(p)
                    .weapon
                    .as_ref()
                    .map(|w| (self.def(&w.card.card).hero_attack_heal, w.card.card.clone()));
                if let Some((amount, card)) = trigger {
                    if amount > 0 {
                        self.heal(
                            InternalTarget::Hero(p),
                            amount,
                            Some(&LogSource::Card { owner: p, card }),
                            events,
                        );
                    }
                }
            }
            InternalTarget::Minion(id) => {
                let casters = self
                    .locate(id)
                    .map(|(p, i)| self.p(p).board[i].wisdom_casters.clone())
                    .unwrap_or_default();
                for p in casters {
                    self.draw(p, events);
                    self.checkpoint(events);
                    if self.state.outcome.is_some() {
                        break;
                    }
                }
            }
        }
        let _ = actor;
    }
    pub(super) fn paladin_summon_weapon(
        &mut self,
        owner: PlayerId,
        id: EntityId,
        events: &mut Vec<Event>,
    ) {
        if !self.paladin_rules() {
            return;
        }
        let stats = self
            .p(owner)
            .weapon
            .as_ref()
            .map_or(0, |w| self.def(&w.card.card).friendly_summon_stats);
        if stats == 0 {
            return;
        }
        if let Some((p, i)) = self.locate(id) {
            let m = &mut self.pm(p).board[i];
            m.attack_bonus += u32::from(stats);
            m.health_bonus += u32::from(stats);
            if let Some(max) = m.set_max_health.as_mut() {
                *max += u32::from(stats);
            }
            events.push(Event::AttackGained(
                InternalTarget::Minion(id),
                stats,
                self.card_of_target(InternalTarget::Minion(id)),
            ));
            if let Some(w) = self.pm(owner).weapon.as_mut() {
                w.durability = w.durability.saturating_sub(1);
            }
            if self
                .p(owner)
                .weapon
                .as_ref()
                .is_some_and(|w| w.durability == 0)
            {
                self.destroy_weapon(owner, events);
            }
        }
    }
    pub(super) fn paladin_reflect_damage(
        &mut self,
        owner: PlayerId,
        amount: u32,
        events: &mut Vec<Event>,
    ) {
        if !self.paladin_rules() || amount == 0 || owner == self.state.active {
            return;
        }
        if let Some(i) = self.secret_index(owner, |s| matches!(s, SecretEffect::ReflectHeroDamage))
        {
            let secret = self.reveal_secret(owner, i, events);
            let origin = LogSource::Card {
                owner,
                card: secret.card.card.clone(),
            };
            self.pm(owner).graveyard.push(secret.card);
            self.damage(
                InternalTarget::Hero(owner.other()),
                amount,
                Some(&origin),
                events,
            );
        }
    }
    pub(super) fn paladin_redemption(
        &mut self,
        owner: PlayerId,
        card: &CardId,
        position: usize,
        events: &mut Vec<Event>,
    ) {
        if !self.paladin_rules() || owner == self.state.active || self.p(owner).board.len() >= 7 {
            return;
        }
        if let Some(i) = self.secret_index(owner, |s| {
            matches!(s, SecretEffect::ReviveFriendlyMinionWithOneHealth)
        }) {
            let secret = self.reveal_secret(owner, i, events);
            self.pm(owner).graveyard.push(secret.card);
            let id = EntityId(self.state.next_entity);
            self.state.next_entity += 1;
            self.summon_instance_with_health(
                owner,
                CardInstance {
                    cost_reduction: 0,
                    cost_increase: 0,
                    id,
                    card: card.clone(),
                },
                position,
                Some(1),
                events,
            );
        }
    }
}
