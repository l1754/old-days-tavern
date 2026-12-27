//! Priest v107 semantic package; older rules keep their exact paths.
use super::*;
pub(super) const PRIEST_MAX_HEALTH: u32 = i32::MAX as u32;
pub(super) fn priest_add_health_raw(m: &mut Minion, amount: u32) {
    m.health_bonus = m.health_bonus.saturating_add(amount);
    if let Some(max) = m.set_max_health.as_mut() {
        *max = max.saturating_add(amount);
    }
}
fn priest_assign_components(base: u64, bonus: &mut u32, reduction: &mut u32, target: u64) {
    let current = base as i64 + i64::from(*bonus) - i64::from(*reduction);
    let delta = target as i64 - current;
    if delta >= 0 {
        let next = u64::from(*bonus) + delta as u64;
        if next <= u64::from(u32::MAX) {
            *bonus = next as u32;
        } else {
            *bonus = u32::MAX;
            *reduction = (base + u64::from(u32::MAX))
                .saturating_sub(target)
                .min(u64::from(u32::MAX)) as u32;
        }
    } else {
        let next = u64::from(*reduction) + (-delta) as u64;
        if next <= u64::from(u32::MAX) {
            *reduction = next as u32;
        } else {
            *reduction = u32::MAX;
            *bonus = (target + u64::from(u32::MAX))
                .saturating_sub(base)
                .min(u64::from(u32::MAX)) as u32;
        }
    }
}
pub(super) fn priest_operation(e: &EffectOp) -> bool {
    matches!(
        e,
        EffectOp::SetAttackToCurrentHealth
            | EffectOp::DoubleCurrentHealth
            | EffectOp::HealAllMinions { .. }
            | EffectOp::HolyNova { .. }
            | EffectOp::HolyFire { .. }
            | EffectOp::DestroyMinionWithAttackAtMost { .. }
            | EffectOp::ControlChosenEnemyMinion { .. }
            | EffectOp::CopyRandomEnemyHandCard
            | EffectOp::CopyEnemyDeckCards { .. }
            | EffectOp::SummonCopyEnemyDeckMinion { .. }
            | EffectOp::UpgradeShadowform
            | EffectOp::SilenceEnemyMinions
    )
}
#[derive(Clone, Copy)]
enum HealingKind {
    Spell,
    HeroPower,
    Triggered,
    Weapon,
}
struct HealingContext<'a> {
    controller: PlayerId,
    source: Option<&'a LogSource>,
    kind: HealingKind,
}
impl Game {
    pub(super) fn priest_rules(&self) -> bool {
        rules_profile(&self.content.identity().ruleset_id).is_some_and(|(n, _)| n >= 116)
    }
    fn priest_context<'a>(&self, source: Option<&'a LogSource>) -> Option<HealingContext<'a>> {
        let (controller, kind) = match source? {
            LogSource::Card { owner, card } => (
                *owner,
                if self.def(card).kind == CardKind::Spell {
                    HealingKind::Spell
                } else {
                    HealingKind::Triggered
                },
            ),
            LogSource::HeroPower { owner } => (*owner, HealingKind::HeroPower),
            LogSource::Weapon { owner, .. } => (*owner, HealingKind::Weapon),
            LogSource::Minion { owner, .. }
            | LogSource::Hero { owner }
            | LogSource::Fatigue { owner } => (*owner, HealingKind::Triggered),
        };
        Some(HealingContext {
            controller,
            source,
            kind,
        })
    }
    fn priest_multiplier(&self, owner: PlayerId) -> u32 {
        if !self.priest_rules() {
            return 1;
        }
        let n = self
            .p(owner)
            .board
            .iter()
            .filter(|m| {
                !m.silenced
                    && m.damage < self.minion_max_health(m)
                    && self.def(&m.card.card).spell_and_power_double
            })
            .count();
        1u32.checked_shl(n as u32).unwrap_or(u32::MAX)
    }
    pub(super) fn priest_damage_multiplier(&self, source: Option<&LogSource>) -> u32 {
        if !self.priest_rules() {
            return 1;
        }
        self.priest_context(source)
            .filter(|c| matches!(c.kind, HealingKind::Spell | HealingKind::HeroPower))
            .map_or(1, |c| self.priest_multiplier(c.controller))
    }
    fn priest_converts(&self, owner: PlayerId) -> bool {
        self.p(owner).board.iter().any(|m| {
            !m.silenced
                && m.damage < self.minion_max_health(m)
                && self.def(&m.card.card).healing_to_damage
        })
    }
    fn priest_heal_raw(
        &mut self,
        target: InternalTarget,
        amount: u32,
        source: Option<&LogSource>,
        events: &mut Vec<Event>,
    ) -> bool {
        let (before, after, actual) = match target {
            InternalTarget::Hero(p) => {
                let before = self.p(p).health;
                let after = (i64::from(before) + i64::from(amount))
                    .min(i64::from(self.hero_max_health(p))) as i32;
                self.pm(p).health = after;
                (
                    before,
                    after,
                    (i64::from(after) - i64::from(before)).max(0) as u32,
                )
            }
            InternalTarget::Minion(id) => {
                let Some((p, i)) = self.locate(id) else {
                    return false;
                };
                let max = self.minion_max_health(&self.p(p).board[i]);
                let before = remaining_health(max, self.p(p).board[i].damage);
                let actual = amount.min(self.p(p).board[i].damage);
                self.pm(p).board[i].damage -= actual;
                let after = remaining_health(max, self.p(p).board[i].damage);
                (before, after, actual)
            }
        };
        if actual == 0 {
            return false;
        }
        events.push(Event::Heal {
            source: source.cloned(),
            target,
            target_card: self.card_of_target(target),
            target_owner: match target {
                InternalTarget::Hero(p) => Some(p),
                InternalTarget::Minion(id) => self.locate(id).map(|(p, _)| p),
            },
            amount: actual,
            life_before: before,
            life_after: after,
        });
        true
    }
    pub(super) fn priest_plan(
        &mut self,
        actor: PlayerId,
        spell: bool,
        source: Option<&LogSource>,
        hits: Vec<(InternalTarget, u32)>,
        heals: Vec<(InternalTarget, u32)>,
        events: &mut Vec<Event>,
    ) {
        self.priest_plan_terminal(actor, spell, source, hits, heals, false, events);
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn priest_plan_terminal(
        &mut self,
        actor: PlayerId,
        spell: bool,
        source: Option<&LogSource>,
        hits: Vec<(InternalTarget, u32)>,
        heals: Vec<(InternalTarget, u32)>,
        hard_terminal: bool,
        events: &mut Vec<Event>,
    ) {
        let multiplier = if spell || matches!(source, Some(LogSource::HeroPower { .. })) {
            self.priest_multiplier(actor)
        } else {
            1
        };
        let convert = self.priest_converts(actor);
        let mut damaged = Vec::new();
        let mut healed = Vec::new();
        for (target, amount) in hits {
            if self.damage_raw_unscaled(target, amount.saturating_mul(multiplier), source, events) {
                damaged.push(target);
            }
        }
        if hard_terminal && PlayerId::ALL.iter().any(|p| self.p(*p).health <= 0) {
            let hits: Vec<_> = damaged.into_iter().map(|t| (t, true)).collect();
            self.minion_damage_triggers(&hits, events);
            self.checkpoint(events);
            return;
        }
        for (target, amount) in heals {
            let amount = amount.saturating_mul(multiplier);
            if convert {
                if self.damage_raw_unscaled(target, amount, source, events) {
                    damaged.push(target);
                }
            } else if self.priest_heal_raw(target, amount, source, events) {
                healed.push(target);
            }
        }
        let damaged: Vec<_> = damaged.into_iter().map(|t| (t, true)).collect();
        self.minion_damage_triggers(&damaged, events);
        for target in healed {
            if self.workshop() {
                self.workshop_heal(events);
            }
            let minion = matches!(target, InternalTarget::Minion(_));
            let mut triggers: Vec<_> = PlayerId::ALL
                .iter()
                .flat_map(|p| {
                    self.p(*p)
                        .board
                        .iter()
                        .filter(|m| !m.silenced && m.damage < self.minion_max_health(m))
                        .filter_map(|m| {
                            let d = self.def(&m.card.card);
                            ((minion && d.healed_minion_draw > 0) || d.healed_character_attack > 0)
                                .then_some((m.play_order, m.card.id))
                        })
                })
                .collect();
            triggers.sort_by_key(|(order, id)| (*order, id.0));
            for (_, id) in triggers {
                let Some((p, i)) = self.locate(id) else {
                    continue;
                };
                let m = &self.p(p).board[i];
                if m.silenced || m.damage >= self.minion_max_health(m) {
                    continue;
                }
                let d = self.def(&m.card.card);
                let draw = if minion { d.healed_minion_draw } else { 0 };
                let attack = d.healed_character_attack;
                self.pm(p).board[i].attack_bonus = self.p(p).board[i]
                    .attack_bonus
                    .saturating_add(u32::from(attack));
                if attack > 0 {
                    events.push(Event::AttackGained(
                        InternalTarget::Minion(id),
                        attack,
                        self.card_of_target(InternalTarget::Minion(id)),
                    ));
                }
                for _ in 0..draw {
                    self.draw(p, events);
                }
            }
        }
    }
    pub(super) fn priest_heal(
        &mut self,
        target: InternalTarget,
        amount: u32,
        source: Option<&LogSource>,
        events: &mut Vec<Event>,
    ) {
        if let Some(c) = self.priest_context(source) {
            let spell = matches!(c.kind, HealingKind::Spell | HealingKind::HeroPower);
            self.priest_plan(
                c.controller,
                spell,
                c.source,
                vec![],
                vec![(target, amount)],
                events,
            );
        } else {
            self.priest_heal_raw(target, amount, source, events);
        }
    }
    pub(super) fn priest_transfer(
        &mut self,
        id: EntityId,
        to: PlayerId,
        clear: bool,
        destroy_full: bool,
        events: &mut Vec<Event>,
    ) -> bool {
        let Some((from, i)) = self.locate(id) else {
            return false;
        };
        if from == to {
            if clear {
                self.pm(from).board[i].temporary_control.clear();
            }
            return true;
        }
        if self.p(to).board.len() >= 7 {
            if destroy_full {
                let max = self.minion_max_health(&self.p(from).board[i]);
                self.pm(from).board[i].temporary_control.clear();
                self.pm(from).board[i].damage = self.p(from).board[i].damage.max(max);
            }
            return false;
        }
        let mut m = self.pm(from).board.remove(i);
        m.original_owner.get_or_insert(from);
        if clear {
            m.temporary_control.clear();
        }
        m.control_changed_this_turn = true;
        let card = m.card.card.clone();
        self.pm(to).board.push(m);
        events.push(Event::ControlChanged(to, from, card));
        self.recompute_auras();
        true
    }
    pub(super) fn priest_return(&mut self, id: EntityId, all: bool, events: &mut Vec<Event>) {
        loop {
            let Some((p, i)) = self.locate(id) else {
                return;
            };
            let next = self.p(p).board[i]
                .temporary_control
                .iter()
                .enumerate()
                .filter(|(_, r)| all || r.expires_turn <= self.state.turn)
                .max_by_key(|(_, r)| r.sequence)
                .map(|(i, _)| i);
            let Some(index) = next else {
                break;
            };
            let r = self.pm(p).board[i].temporary_control.remove(index);
            self.priest_transfer(id, r.return_to, false, true, events);
            if !all {
                break;
            }
        }
    }
    pub(super) fn priest_expire_control(&mut self, events: &mut Vec<Event>) {
        let mut layers: Vec<_> = PlayerId::ALL
            .iter()
            .flat_map(|p| {
                self.p(*p).board.iter().flat_map(|m| {
                    m.temporary_control
                        .iter()
                        .filter(|r| r.expires_turn <= self.state.turn)
                        .map(|r| (r.sequence, m.card.id))
                })
            })
            .collect();
        layers.sort_by_key(|(seq, _)| std::cmp::Reverse(*seq));
        for (_, id) in layers {
            self.priest_return(id, false, events);
        }
    }
    pub(super) fn priest_silence(&mut self, id: EntityId, events: &mut Vec<Event>) {
        self.state.shrink.remove(&id);
        if let Some((p, i)) = self.locate(id) {
            let m = &mut self.pm(p).board[i];
            m.silenced = true;
            m.copy_at_end = false;
            m.nightmare_casters.clear();
            m.wisdom_casters.clear();
            m.granted_divine_shield = false;
            m.forest_deathrattles = 0;
            m.granted_windfury = false;
            m.ancestral_spirits = 0;
            m.expires_this_turn = false;
            m.damage = m.damage.saturating_sub(m.health_bonus);
            m.health_bonus = 0;
            m.attack_bonus = 0;
            m.attack_reduction = 0;
            m.health_reduction = 0;
            m.temporary_attack_bonus = 0;
            m.aura_attack_bonus = 0;
            m.aura_health_bonus = 0;
            m.spell_damage_bonus = 0;
            m.minimum_health_one = false;
            m.immune_this_turn = false;
            m.set_max_health = None;
            m.granted_charge = false;
            m.granted_taunt = false;
            m.divine_shield = false;
            m.frozen = false;
            m.stealth = false;
            m.concealed_until = None;
            events.push(Event::Silenced(
                InternalTarget::Minion(id),
                self.card_of_target(InternalTarget::Minion(id)),
            ));
        }
        self.priest_return(id, true, events);
    }
    pub(super) fn priest_targets(&self, def: &CardDef, actor: PlayerId, targets: &mut Vec<Target>) {
        for op in &def.effects {
            match op {
            EffectOp::ControlChosenEnemyMinion{max_attack,..}=>{if (def.kind==CardKind::Minion&&self.p(actor).board.len()>5)||(def.kind==CardKind::Spell&&self.p(actor).board.len()>=7){targets.clear();continue;}targets.retain(|t|matches!(t,Target::Minion(h) if self.resolve(actor,*h).and_then(|id|self.locate(id)).is_some_and(|(p,i)|p!=actor&&max_attack.is_none_or(|a|self.minion_attack(&self.p(p).board[i])<=u32::from(a)))));},
            EffectOp::DestroyMinionWithAttackAtMost{attack}=>targets.retain(|t|matches!(t,Target::Minion(h) if self.resolve(actor,*h).and_then(|id|self.locate(id)).is_some_and(|(p,i)|self.minion_attack(&self.p(p).board[i])<=u32::from(*attack)))),_=>{}
        }
        }
    }

    // Preserve representable raw enchantment history while assigning an effective
    // base stat; unlike a visible delta, this also accounts for capped debt.
    pub(super) fn priest_swap_stats(&mut self, id: EntityId, old_attack: u32, old_health: u32) {
        let Some((p, i)) = self.locate(id) else {
            return;
        };
        let m = &self.p(p).board[i];
        let def = self.def(&m.card.card);
        let attack_base = u64::from(def.attack)
            + u64::from(m.temporary_attack_bonus)
            + u64::from(m.aura_attack_bonus)
            + if !m.silenced && m.damage > 0 {
                u64::from(def.damaged_attack)
            } else {
                0
            };
        let health_base = u64::from(def.health);
        let desired_health = old_attack
            .min(PRIEST_MAX_HEALTH)
            .saturating_sub(m.aura_health_bonus);
        let m = &mut self.pm(p).board[i];
        priest_assign_components(
            attack_base,
            &mut m.attack_bonus,
            &mut m.attack_reduction,
            u64::from(old_health),
        );
        if let Some(max) = m.set_max_health.as_mut() {
            *max = desired_health;
        } else {
            priest_assign_components(
                health_base,
                &mut m.health_bonus,
                &mut m.health_reduction,
                u64::from(desired_health),
            );
        }
        m.damage = 0;
    }
    pub(super) fn priest_effect(
        &mut self,
        actor: PlayerId,
        e: EffectOp,
        chosen: Option<InternalTarget>,
        spell: bool,
        source: Option<&LogSource>,
        events: &mut Vec<Event>,
    ) {
        if !self.priest_rules() {
            return;
        }
        let bonus = if spell {
            u32::from(self.spell_damage(actor))
        } else {
            0
        };
        match e {
            EffectOp::SetAttackToCurrentHealth => {
                if let Some(InternalTarget::Minion(id)) = chosen {
                    if let Some((p, i)) = self.locate(id) {
                        let m = &self.p(p).board[i];
                        let value = self.minion_max_health(m).saturating_sub(m.damage);
                        let current = self.minion_attack(m).saturating_sub(m.aura_attack_bonus);
                        let m = &mut self.pm(p).board[i];
                        if value >= current {
                            m.attack_bonus = m.attack_bonus.saturating_add(value - current);
                        } else {
                            m.attack_reduction = m.attack_reduction.saturating_add(current - value);
                        }
                    }
                }
            }
            EffectOp::DoubleCurrentHealth => {
                if let Some(InternalTarget::Minion(id)) = chosen {
                    if let Some((p, i)) = self.locate(id) {
                        let m = &self.p(p).board[i];
                        let max = self.minion_max_health(m);
                        let h = max
                            .saturating_sub(m.damage)
                            .min(PRIEST_MAX_HEALTH.saturating_sub(max));
                        let m = &mut self.pm(p).board[i];
                        m.health_bonus = m.health_bonus.saturating_add(h);
                        if let Some(max) = m.set_max_health.as_mut() {
                            *max = max.saturating_add(h);
                        }
                    }
                }
            }
            EffectOp::HealAllMinions { amount } => {
                let targets = [actor, actor.other()]
                    .into_iter()
                    .flat_map(|p| {
                        self.p(p)
                            .board
                            .iter()
                            .map(|m| (InternalTarget::Minion(m.card.id), u32::from(amount)))
                    })
                    .collect();
                self.priest_plan(actor, spell, source, vec![], targets, events);
            }
            EffectOp::HolyNova { damage, healing } => {
                let hits = std::iter::once(InternalTarget::Hero(actor.other()))
                    .chain(
                        self.p(actor.other())
                            .board
                            .iter()
                            .map(|m| InternalTarget::Minion(m.card.id)),
                    )
                    .map(|t| (t, u32::from(damage) + bonus))
                    .collect();
                let heals = std::iter::once(InternalTarget::Hero(actor))
                    .chain(
                        self.p(actor)
                            .board
                            .iter()
                            .map(|m| InternalTarget::Minion(m.card.id)),
                    )
                    .map(|t| (t, u32::from(healing)))
                    .collect();
                self.priest_plan(actor, spell, source, hits, heals, events);
            }
            EffectOp::HolyFire { damage, healing } => {
                if let Some(t) = chosen {
                    self.priest_plan(
                        actor,
                        spell,
                        source,
                        vec![(t, u32::from(damage) + bonus)],
                        vec![(InternalTarget::Hero(actor), u32::from(healing))],
                        events,
                    );
                }
            }
            EffectOp::DestroyMinionWithAttackAtMost { .. } => {
                if let Some(InternalTarget::Minion(id)) = chosen {
                    self.checkpoint_with_destroyed(events, &[id]);
                }
            }
            EffectOp::ControlChosenEnemyMinion { temporary, .. } => {
                if let Some(InternalTarget::Minion(id)) = chosen {
                    if let Some((from, _)) = self.locate(id) {
                        let sequence = PlayerId::ALL
                            .iter()
                            .flat_map(|p| {
                                self.p(*p).board.iter().flat_map(|m| &m.temporary_control)
                            })
                            .map(|r| r.sequence)
                            .max()
                            .unwrap_or(0)
                            .saturating_add(1);
                        if self.priest_transfer(id, actor, !temporary, false, events) && temporary {
                            let turn = self.state.turn;
                            if let Some((p, i)) = self.locate(id) {
                                self.pm(p).board[i]
                                    .temporary_control
                                    .push(TemporaryControlView {
                                        return_to: from,
                                        expires_turn: turn,
                                        sequence,
                                    });
                            }
                        }
                    }
                }
            }
            EffectOp::CopyRandomEnemyHandCard => {
                let len = self.p(actor.other()).hand.len();
                if len > 0 {
                    let i = self.state.rng.below(len);
                    let card = self.p(actor.other()).hand[i].card.clone();
                    self.create_hand_card(actor, card, events);
                }
            }
            EffectOp::CopyEnemyDeckCards { count } => {
                let mut pool: Vec<_> = self
                    .p(actor.other())
                    .deck
                    .iter()
                    .map(|c| c.card.clone())
                    .collect();
                for _ in 0..usize::from(count).min(pool.len()) {
                    let i = self.state.rng.below(pool.len());
                    let card = pool.remove(i);
                    self.create_hand_card(actor, card, events);
                }
            }
            EffectOp::SummonCopyEnemyDeckMinion { fallback } => {
                if self.p(actor).board.len() < 7 {
                    let pool: Vec<_> = self
                        .p(actor.other())
                        .deck
                        .iter()
                        .filter(|c| self.def(&c.card).kind == CardKind::Minion)
                        .map(|c| c.card.clone())
                        .collect();
                    let card = if pool.is_empty() {
                        fallback
                    } else {
                        pool[self.state.rng.below(pool.len())].clone()
                    };
                    self.summon_token(actor, &card, self.p(actor).board.len(), events);
                }
            }
            EffectOp::UpgradeShadowform => {
                if self.p(actor).shadowform_rank < 2 {
                    self.pm(actor).shadowform_rank += 1;
                    self.pm(actor).power_used = false;
                }
                if self.warlock_rules() {
                    self.pm(actor).hero_power_override = Some(
                        if self.p(actor).shadowform_rank == 1 {
                            "EX1_625t"
                        } else {
                            "EX1_625t2"
                        }
                        .into(),
                    );
                }
            }
            EffectOp::SilenceEnemyMinions => {
                let ids: Vec<_> = self
                    .p(actor.other())
                    .board
                    .iter()
                    .map(|m| m.card.id)
                    .collect();
                for id in ids {
                    self.priest_silence(id, events);
                }
                self.recompute_auras();
            }
            _ => {}
        }
    }
}
