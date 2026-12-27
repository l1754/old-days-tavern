//! Additional effects and triggers for cumulative expansions.
use super::*;
impl Game {
    pub(super) fn grow_body(&mut self, id: EntityId, attack: u32, health: u32) {
        if let Some((p, i)) = self.locate(id) {
            let m = &mut self.pm(p).board[i];
            m.attack_bonus = m.attack_bonus.saturating_add(attack);
            priest::priest_add_health_raw(m, health);
        }
    }
    pub(super) fn random_living_friend(&mut self, p: PlayerId) -> Option<EntityId> {
        let pool: Vec<_> = self
            .p(p)
            .board
            .iter()
            .filter(|m| m.damage < self.minion_max_health(m))
            .map(|m| m.card.id)
            .collect();
        (!pool.is_empty()).then(|| pool[self.state.rng.below(pool.len())])
    }
    pub(super) fn trigger_deathrattle_summon(&mut self, p: PlayerId, id: EntityId) {
        if self.content.manifest().battlecry_ids.is_empty() {
            return;
        }
        let Some((_, i)) = self.locate(id) else {
            return;
        };
        let m = &self.p(p).board[i];
        if m.forest_deathrattles == 0
            && m.ancestral_spirits == 0
            && (m.silenced || self.def(&m.card.card).deathrattle.is_empty())
        {
            return;
        }
        let watchers: Vec<_> = self
            .p(p)
            .board
            .iter()
            .filter(|m| {
                m.card.id != id
                    && !m.silenced
                    && m.damage < self.minion_max_health(m)
                    && self
                        .def(&m.card.card)
                        .effects
                        .contains(&EffectOp::GrowOnDeathrattleSummon)
            })
            .map(|m| m.card.id)
            .collect();
        for watcher in watchers {
            self.grow_body(watcher, 1, 1);
        }
    }
    pub(super) fn has_double_rattles(&self, p: PlayerId) -> bool {
        !self.content.manifest().battlecry_ids.is_empty()
            && self.p(p).board.iter().any(|m| {
                !m.silenced
                    && m.damage < self.minion_max_health(m)
                    && self
                        .def(&m.card.card)
                        .effects
                        .contains(&EffectOp::DoubleDeathrattles)
            })
    }
    pub(super) fn resolve_end_copy(&mut self, p: PlayerId, id: EntityId, events: &mut Vec<Event>) {
        let Some((_, i)) = self.locate(id) else {
            return;
        };
        if !self.p(p).board[i].copy_at_end {
            return;
        }
        self.pm(p).board[i].copy_at_end = false;
        if self.p(p).board.len() >= 7 {
            return;
        }
        let mut copy = self.p(p).board[i].clone();
        let entity = EntityId(self.state.next_entity);
        self.state.next_entity += 1;
        self.state.next_play_order += 1;
        copy.card.id = entity;
        copy.card.cost_reduction = 0;
        copy.card.cost_increase = 0;
        copy.play_order = self.state.next_play_order;
        copy.summoned_turn = self.state.turn;
        copy.attacks = 0;
        copy.control_changed_this_turn = false;
        copy.original_owner = None;
        let card = copy.card.card.clone();
        self.pm(p).board.insert(i + 1, copy);
        let (attack, health) = self.summon_stats_with_auras(entity);
        events.push(Event::Summoned(p, card, attack, health));
        self.after_summon(p, entity, events);
    }
    pub(super) fn death_secrets(
        &mut self,
        p: PlayerId,
        card: &CardId,
        pos: usize,
        events: &mut Vec<Event>,
    ) {
        if self.state.active == p || self.p(p).secrets.is_empty() {
            return;
        }
        let mut order: Vec<_> = self.p(p).secrets.iter().map(|s| s.play_order).collect();
        order.sort_unstable();
        for key in order {
            let Some(i) = self.p(p).secrets.iter().position(|s| s.play_order == key) else {
                continue;
            };
            match self.def(&self.p(p).secrets[i].card.card).secret {
                Some(SecretEffect::ReviveFriendlyMinionWithOneHealth) => {
                    self.paladin_redemption(p, card, pos, events)
                }
                Some(SecretEffect::CopyDeadMinion) => {
                    let s = self.reveal_secret(p, i, events);
                    self.pm(p).graveyard.push(s.card);
                    for _ in 0..2 {
                        self.create_hand_card(p, card.clone(), events);
                    }
                }
                Some(SecretEffect::BuffSurvivor) => {
                    if let Some(id) = self.random_living_friend(p) {
                        let s = self.reveal_secret(p, i, events);
                        self.pm(p).graveyard.push(s.card);
                        self.grow_body(id, 3, 2);
                    }
                }
                _ => {}
            }
        }
    }
    pub(super) fn pull_secret(&mut self, p: PlayerId, events: &mut Vec<Event>) {
        let player = self.p(p);
        if player.secrets.len() >= 5 {
            return;
        }
        let pool: Vec<_> = player
            .deck
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                self.def(&c.card).secret.is_some()
                    && !player.secrets.iter().any(|s| s.card.card == c.card)
            })
            .map(|(i, _)| i)
            .collect();
        if pool.is_empty() {
            return;
        }
        let i = pool[self.state.rng.below(pool.len())];
        let card = self.pm(p).deck.remove(i);
        self.state.next_play_order += 1;
        let play_order = self.state.next_play_order;
        events.push(Event::Played(p, card.card.clone(), None, None));
        self.pm(p).secrets.push(Secret { card, play_order });
    }
    pub(super) fn create_beast(&mut self, p: PlayerId, events: &mut Vec<Event>) {
        let pool: Vec<_> = self
            .content
            .cards()
            .values()
            .filter(|c| c.collectible && c.kind == CardKind::Minion && c.race == Some(Race::Beast))
            .map(|c| c.id.clone())
            .collect();
        if !pool.is_empty() {
            let id = pool[self.state.rng.below(pool.len())].clone();
            self.create_hand_card(p, id, events);
        }
    }
    pub(super) fn pull_demon(&mut self, p: PlayerId, pos: usize, events: &mut Vec<Event>) {
        if self.p(p).board.len() >= 7 {
            return;
        }
        let pool: Vec<_> = self
            .p(p)
            .hand
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                let def = self.def(&c.card);
                def.kind == CardKind::Minion && def.race == Some(Race::Demon)
            })
            .map(|(i, _)| i)
            .collect();
        if pool.is_empty() {
            return;
        }
        let i = pool[self.state.rng.below(pool.len())];
        let card = self.pm(p).hand.remove(i);
        self.summon_instance(p, card, pos, events);
    }
}
