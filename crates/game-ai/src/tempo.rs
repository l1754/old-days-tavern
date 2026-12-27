//! Opportunity cost for the interactive search. Uses only the acting player's observation.
use super::*;

fn engine(d: &CardDef) -> bool {
    d.spell_cast_attack > 0
        || d.spell_cast_draw > 0
        || d.spell_cast_add_card.is_some()
        || d.spell_cast_damage_all_minions > 0
        || d.spell_cast_summon_card.is_some()
        || d.spell_cast_temporary_attack > 0
        || d.card_play_stats > 0
        || d.card_play_summon.is_some()
}
fn important(m: &MinionView, catalog: &ContentCatalog) -> bool {
    m.taunt
        || m.attack > 2
        || m.windfury
        || m.poisonous
        || m.spell_damage > 0
        || (!m.silenced
            && catalog.card(&m.card_id).is_none_or(|d| {
                engine(d)
                    || !d.end_of_turn.is_empty()
                    || !d.start_of_turn.is_empty()
                    || d.spell_cost_discount > 0
                    || d.friendly_minion_cost_discount > 0
                    || d.friendly_other_attack_aura > 0
                    || d.friendly_other_health_aura > 0
                    || d.adjacent_attack_aura > 0
                    || d.summon_damage_random_enemy > 0
                    || d.healed_minion_draw > 0
                    || d.friendly_minion_death_draw > 0
                    || d.minion_death_attack > 0
                    || d.healed_character_attack > 0
                    || d.friendly_summon_stats > 0
                    || d.race_other_attack_aura > 0
                    || d.murloc_other_attack_aura > 0
                    || d.friendly_minion_damage_armor > 0
                    || d.self_damage_draw > 0
                    || d.minion_damage_attack > 0
            }))
}

fn combo(d: &CardDef) -> bool {
    d.effects.iter().any(|e| {
        matches!(
            e,
            EffectOp::ComboDamage { .. }
                | EffectOp::ComboAttack { .. }
                | EffectOp::ComboDraw { .. }
                | EffectOp::ComboSummon { .. }
                | EffectOp::ComboReturnMinion
                | EffectOp::StatsPerPriorCard { .. }
        )
    })
}
fn single_removal(def: &CardDef) -> bool {
    def.effects.iter().any(|e| {
        matches!(
            e,
            EffectOp::Damage { .. }
                | EffectOp::ComboDamage { .. }
                | EffectOp::DamageEnemyCharacterAndFreeze { .. }
                | EffectOp::Transform { .. }
                | EffectOp::DestroyEnemyMinion
                | EffectOp::DestroyDamagedEnemyMinion
                | EffectOp::DestroyMinionWithAttackAtMost { .. }
                | EffectOp::ReturnEnemyMinion
        )
    })
}

// The Coin is worth keeping when the extra point buys nothing. Count combinations
// of distinct cards, not just a single card costing exactly one more mana.
fn coin_cost(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    card: EntityHandle,
    emergency: bool,
) -> f64 {
    let own = &view.players[view.viewer.index()];
    let foe = &view.players[view.viewer.other().index()];
    let triggers = own.board.iter().any(|m| {
        let Some(d) = catalog.card(&m.card_id).filter(|_| !m.silenced) else {
            return false;
        };
        let can_attack = view.legal_actions.iter().any(|a| {
            matches!(a.action, Action::Attack { attacker: Target::Minion(h), .. } if h == m.handle)
        });
        let buffs_attack =
            d.spell_cast_temporary_attack > 0 || d.spell_cast_attack > 0 || d.card_play_stats > 0;
        (d.spell_cast_draw > 0 || d.spell_cast_add_card.is_some()) && own.hand_count < 10
            || (d.spell_cast_summon_card.is_some() || d.card_play_summon.is_some())
                && own.board.len() < 7
            || d.spell_cast_damage_all_minions > 0 && !foe.board.is_empty()
            || buffs_attack && can_attack
    });
    if triggers {
        return 0.;
    }
    let target = usize::from(own.mana) + 1;
    if target > 10 {
        return 30.;
    }
    let mut reachable = [false; 11];
    reachable[0] = true;
    let mut available = false;
    let mut discard_only = false;
    for c in view.hand.iter().filter(|c| c.handle != card) {
        let Some(d) = catalog.card(&c.card_id) else {
            continue;
        };
        if d.kind == CardKind::Minion && own.board.len() >= 7 {
            continue;
        }
        // Equipping a plain weapon after using the swing does not gain a
        // swing this turn. A battlecry or another on-play payoff can matter.
        if d.kind == CardKind::Weapon && own.hero_attacks_used > 0 && d.effects.is_empty() {
            continue;
        }
        // A sweep leaving one survivor cannot reduce a lone enemy board
        // without sacrificing our own board. Don't budget it as development.
        if foe.board.len() <= 1
            && d.effects
                .contains(&EffectOp::DestroyAllMinionsExceptRandomOne)
        {
            continue;
        }
        let cost = usize::from(c.cost);
        if cost > target {
            continue;
        }
        if d.kind == CardKind::Spell
            && single_removal(d)
            && !emergency
            && foe.health > 10
            && !foe
                .board
                .iter()
                .any(|m| important(m, catalog) || m.attack >= 2 || m.health > 2)
        {
            continue;
        }
        if own.cards_played_this_turn == 0 && combo(d) {
            return 0.;
        }
        if cost == 0 {
            continue;
        }
        available |= cost <= usize::from(own.mana);
        // If the only way to use the extra mana is a discard battlecry,
        // prefer spending an affordable card before risking its loss.
        if cost == target
            && view.hand.len() > 2
            && d.effects
                .iter()
                .any(|e| matches!(e, EffectOp::DiscardRandomHand { .. }))
        {
            discard_only = true;
            continue;
        }
        for n in (cost..=target).rev() {
            reachable[n] |= reachable[n - cost];
        }
    }
    if discard_only
        && !reachable[target]
        && (own.power_used || target < 2 || !reachable[target - 2])
    {
        return if available && !emergency { 6. } else { 0. };
    }
    if reachable[target] {
        if emergency {
            return 0.;
        }
        // The evaluation already charges one card for the Coin. Do not
        // charge twice when it is the only way to develop.
        // When a useful card is already affordable, play it before spending
        // the Coin unless the ramp line produces a clear advantage.
        return if available { 2.0 } else { 0.0 };
    }
    if !own.power_used
        && target >= 2
        && reachable[target - 2]
        && (target > 2
            || foe.board.iter().any(|m| important(m, catalog))
            || foe.health <= 2
            || emergency)
    {
        return 1.5;
    }
    // A draw, cost change or other play can change the answer. Reconsider afterwards.
    30.
}

pub(super) fn cost(view: &PlayerObservation, catalog: &ContentCatalog, a: &Action) -> f64 {
    let own = &view.players[view.viewer.index()];
    let enemy = &view.players[view.viewer.other().index()];
    let under_pressure = own.health.saturating_add(own.armor.min(100) as i32) <= 8
        || enemy
            .board
            .iter()
            .filter(|m| !m.frozen && !m.expires_this_turn)
            .map(|m| u64::from(m.attack) * if m.windfury { 2 } else { 1 })
            .sum::<u64>()
            >= u64::from(own.health.max(0) as u32) + u64::from(own.armor);
    let mut premium = false;
    let target = match a {
        Action::PlayCard { card, target, .. } => {
            let Some(def) = view
                .hand
                .iter()
                .find(|c| c.handle == *card)
                .and_then(|c| catalog.card(&c.card_id))
            else {
                return 0.;
            };
            if def
                .effects
                .iter()
                .any(|e| matches!(e, EffectOp::TemporaryMana { .. }))
            {
                return coin_cost(view, catalog, *card, under_pressure);
            }
            // A temporary discount is worthless if the next affordable spell
            // is already free. Cheap activators still matter for a live engine.
            if let Some(amount) = def.effects.iter().find_map(|e| match e {
                EffectOp::NextSpellDiscount { amount } => Some(*amount),
                _ => None,
            }) {
                if own
                    .board
                    .iter()
                    .any(|m| !m.silenced && catalog.card(&m.card_id).is_some_and(engine))
                {
                    return 0.;
                }
                let saving = view
                    .hand
                    .iter()
                    .filter_map(|c| {
                        let spell = catalog.card(&c.card_id)?;
                        if c.handle == *card || c.cost > own.mana.saturating_add(amount) {
                            return None;
                        }
                        if own.cards_played_this_turn == 0
                            && c.cost <= own.mana
                            && spell.effects.iter().any(|e| {
                                matches!(
                                    e,
                                    EffectOp::ComboSummon { .. }
                                        | EffectOp::ComboDamage { .. }
                                        | EffectOp::ComboAttack { .. }
                                        | EffectOp::ComboDraw { .. }
                                )
                            })
                        {
                            return Some(amount);
                        }
                        if spell.effects.contains(&EffectOp::WeaponBurst)
                            && enemy.board.is_empty()
                            && enemy.health > 10
                        {
                            return None;
                        }
                        (spell.kind == CardKind::Spell).then_some(c.cost.min(amount))
                    })
                    .max()
                    .unwrap_or_default();
                return match saving {
                    0 => 12.,
                    1 if !under_pressure => 4.,
                    _ => 0.,
                };
            }
            if def.kind != CardKind::Spell || !single_removal(def) {
                return 0.;
            }
            premium = def.cost >= 4
                || def.effects.iter().any(|e| {
                    matches!(e, EffectOp::Transform { .. } | EffectOp::DestroyEnemyMinion)
                });
            *target
        }
        Action::Attack { defender, attacker } if character(view, *attacker).2 >= 4 => {
            Some(*defender)
        }
        _ => return 0.,
    };
    let Some(Target::Minion(h)) = target else {
        return 0.;
    };
    let Some(m) = enemy.board.iter().find(|m| m.handle == h) else {
        return 0.;
    };
    if under_pressure
        || important(m, catalog)
        || (m.health > 2 && (!premium || m.attack >= 2))
        || own.hand_count >= 10
    {
        return 0.;
    }
    if matches!(a, Action::Attack { .. }) {
        if m.attack <= 1 && enemy.health <= 15 {
            3.5
        } else {
            0.
        }
    } else if premium {
        8.0
    } else if m.attack <= 1 {
        6.0
    } else {
        3.0
    }
}

// Track the resource paid for at the root only. Using all the mana means the
// extra crystal mattered; an on-play trigger or a combo may already pay for it.
#[derive(Clone, Copy)]
pub(super) enum Investment {
    None,
    Mana,
    Discount,
}
impl Investment {
    pub(super) fn for_play(
        view: &PlayerObservation,
        catalog: &ContentCatalog,
        action: &Action,
    ) -> Self {
        let Action::PlayCard { card, .. } = action else {
            return Self::None;
        };
        let Some(def) = view
            .hand
            .iter()
            .find(|s| s.handle == *card)
            .and_then(|s| catalog.card(&s.card_id))
        else {
            return Self::None;
        };
        let me = &view.players[view.viewer.index()];
        if me
            .board
            .iter()
            .any(|m| !m.silenced && catalog.card(&m.card_id).is_some_and(engine))
        {
            return Self::None;
        }
        if def
            .effects
            .iter()
            .any(|e| matches!(e, EffectOp::TemporaryMana { .. }))
        {
            return Self::Mana;
        }
        if def
            .effects
            .iter()
            .any(|e| matches!(e, EffectOp::NextSpellDiscount { .. }))
        {
            Self::Discount
        } else {
            Self::None
        }
    }
    // Reconsider the Coin after a move that was already legal without it.
    // A combo card elsewhere in hand does not pay for the chosen line.
    pub(super) fn defer(
        self,
        before: &PlayerObservation,
        catalog: &ContentCatalog,
        follow: Option<&Action>,
    ) -> bool {
        if !matches!(self, Self::Mana) {
            return false;
        }
        let Some(next) = follow else { return true };
        if let Action::PlayCard { card, .. } = next {
            if before.players[before.viewer.index()].cards_played_this_turn == 0
                && before
                    .hand
                    .iter()
                    .find(|c| c.handle == *card)
                    .and_then(|c| catalog.card(&c.card_id))
                    .is_some_and(combo)
            {
                return false;
            }
        }
        before.legal_actions.iter().any(|a| &a.action == next)
    }
    pub(super) fn active(self) -> bool {
        !matches!(self, Self::None)
    }
    pub(super) fn pending(self, p: &PlayerView) -> bool {
        match self {
            Self::None => false,
            Self::Mana => p.mana > 0,
            Self::Discount => p.next_spell_discount > 0,
        }
    }
}
