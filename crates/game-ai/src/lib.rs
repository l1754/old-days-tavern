//! Fair agents receive only player observations and public card definitions.
use game_model::*;
use std::sync::atomic::{AtomicBool, Ordering};
mod search;
pub mod strategy;
mod tempo;
pub use search::{SearchAgent, SearchConfig, SearchFallbackReason, SearchReport};
mod paladin;
mod priest;
mod rogue;
mod shaman;
mod warlock;

// A defensive body still retaliates; this is heuristic value, not game damage.
fn attack_value_factor(def: &CardDef, silenced: bool) -> f64 {
    if !silenced && def.keywords.contains(&Keyword::CantAttack) {
        0.35
    } else {
        1.
    }
}

fn warsong_summon_value(view: &PlayerObservation, catalog: &ContentCatalog, def: &CardDef) -> f64 {
    if def.kind != CardKind::Minion
        || def.keywords.contains(&Keyword::CantAttack)
        || def.keywords.contains(&Keyword::Charge)
    {
        return 0.;
    }
    let own = &view.players[view.viewer.index()];
    if def.keywords.contains(&Keyword::ChargeWhileWeapon) && own.weapon.is_some() {
        return 0.;
    }
    let threshold = own
        .board
        .iter()
        .filter(|m| !m.silenced)
        .filter_map(|m| catalog.card(&m.card_id))
        .map(|c| c.friendly_summon_charge_max_attack)
        .max()
        .unwrap_or(0);
    let mut attack = u32::from(def.attack);
    for effect in &def.effects {
        match effect {
            EffectOp::GainAttackFromWeapon => {
                attack += own.weapon.as_ref().map_or(0, |w| u32::from(w.attack))
            }
            EffectOp::BuffSelfForOtherFriendlyMinions => attack += own.board.len() as u32,
            _ => {}
        }
    }
    if threshold > 0 && attack <= u32::from(threshold) {
        f64::from(attack) * 0.6
    } else {
        0.
    }
}

// Only public boards and public definitions inform tribal estimates; the engine settles buffs.
fn tribal_value(view: &PlayerObservation, catalog: &ContentCatalog, def: &CardDef) -> f64 {
    if def.kind != CardKind::Minion {
        return 0.;
    }
    let mut score = 0.;
    for player in [view.viewer, view.viewer.other()] {
        if player != view.viewer && def.race_other_friendly_only {
            continue;
        }
        let sign = if player == view.viewer { 1. } else { -1. };
        for minion in &view.players[player.index()].board {
            let Some(other) = catalog.card(&minion.card_id) else {
                continue;
            };
            if other.race != def.race || def.race.is_none() {
                continue;
            }
            score += sign
                * (f64::from(def.race_other_attack_aura) * 1.3
                    + f64::from(def.race_other_health_aura) * 0.8);
            if def
                .effects
                .iter()
                .any(|op| matches!(op, EffectOp::BuffOtherMurlocsHealth { .. }))
                && other.race == Some(Race::Murloc)
            {
                score += sign * 1.2;
            }
        }
    }
    if def.murloc_other_attack_aura > 0 {
        let others = view
            .players
            .iter()
            .flat_map(|p| &p.board)
            .filter(|m| {
                catalog
                    .card(&m.card_id)
                    .is_some_and(|c| c.race == Some(Race::Murloc))
            })
            .count();
        score += others as f64 * f64::from(def.murloc_other_attack_aura) * 1.4;
    }
    if def.murloc_summon_attack > 0 {
        score += f64::from(def.murloc_summon_attack) * 0.8;
    }
    if def.race == Some(Race::Murloc) {
        for player in [view.viewer, view.viewer.other()] {
            let sign = if player == view.viewer { 1. } else { -1. };
            for minion in &view.players[player.index()].board {
                if !minion.silenced {
                    score += sign
                        * catalog
                            .card(&minion.card_id)
                            .map_or(0., |other| f64::from(other.murloc_summon_attack) * 1.3);
                }
            }
        }
    }
    score
}
pub struct SearchBudget<'a> {
    pub max_candidates: usize,
    pub cancelled: &'a AtomicBool,
}
pub trait Agent {
    fn choose(
        &mut self,
        view: &PlayerObservation,
        catalog: &ContentCatalog,
        budget: &SearchBudget<'_>,
    ) -> Option<u32>;
}
#[derive(Default)]
pub struct HeuristicAgent;
fn weapon_units(catalog: &ContentCatalog, id: &CardId, attack: u8, durability: u8) -> f64 {
    let base = f64::from(attack) * f64::from(durability)
        + catalog.card(id).map_or(0., |c| {
            f64::from(durability)
                * (f64::from(c.hero_attack_heal) * 0.45 + f64::from(c.friendly_summon_stats) * 1.2)
        });
    if catalog
        .card(id)
        .is_some_and(|c| c.minion_attack_reduces_attack)
    {
        base + f64::from(attack) * f64::from(attack.saturating_sub(1)) * 0.25
    } else {
        base
    }
}
fn card_play_stat_value(view: &PlayerObservation, catalog: &ContentCatalog) -> f64 {
    view.players[view.viewer.index()]
        .board
        .iter()
        .filter(|m| !m.silenced)
        .map(|m| {
            catalog
                .card(&m.card_id)
                .map_or(0., |d| f64::from(d.card_play_stats) * 2.5)
        })
        .sum()
}
fn corsair_weapon_value(view: &PlayerObservation, catalog: &ContentCatalog) -> f64 {
    view.players[view.viewer.other().index()]
        .weapon
        .as_ref()
        .map_or(0., |w| {
            let before = weapon_units(catalog, &w.card_id, w.attack, w.durability);
            let after = if w.durability <= 1 {
                0.
            } else {
                weapon_units(catalog, &w.card_id, w.attack, w.durability - 1)
            };
            (before - after) * 0.8
        })
}
fn weapon_removal_bonus(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    effect: &EffectOp,
) -> f64 {
    if !matches!(
        effect,
        EffectOp::DestroyOpposingWeapon | EffectOp::DestroyOpposingWeaponAndDraw
    ) {
        return 0.;
    }
    view.players[view.viewer.other().index()]
        .weapon
        .as_ref()
        .map_or(0., |w| {
            (weapon_units(catalog, &w.card_id, w.attack, w.durability)
                - f64::from(w.attack) * f64::from(w.durability))
                * 0.8
        })
}
fn shielded(view: &PlayerObservation, target: Target) -> bool {
    match target {
        Target::Hero(_) => false,
        Target::Minion(h) => view
            .players
            .iter()
            .flat_map(|p| &p.board)
            .any(|m| m.handle == h && m.divine_shield),
    }
}

fn poisonous(view: &PlayerObservation, target: Target) -> bool {
    match target {
        Target::Hero(_) => false,
        Target::Minion(handle) => view
            .players
            .iter()
            .flat_map(|p| &p.board)
            .any(|m| m.handle == handle && m.poisonous),
    }
}
fn damage_after_floor(view: &PlayerObservation, target: Target, damage: u32) -> u32 {
    if let Target::Minion(handle) = target {
        if let Some(m) = view
            .players
            .iter()
            .flat_map(|p| &p.board)
            .find(|m| m.handle == handle)
        {
            if m.minimum_health_one && !m.divine_shield {
                return damage.min(m.health.saturating_sub(1).max(0) as u32);
            }
        }
    }
    damage
}
fn freeze_gain(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    source: Target,
    target: Target,
    damage: u32,
) -> f64 {
    let damage = damage_after_floor(view, target, damage);
    let freezes = match source {
        Target::Hero(_) => false,
        Target::Minion(handle) => view.players.iter().flat_map(|p| &p.board).any(|m| {
            m.handle == handle
                && !m.silenced
                && catalog
                    .card(&m.card_id)
                    .is_some_and(|c| c.keywords.contains(&Keyword::FreezeOnDamage))
        }),
    };
    if !freezes || damage == 0 || shielded(view, target) {
        return 0.;
    }
    match target {
        Target::Hero(owner) => {
            if view.players[owner.index()].frozen {
                0.
            } else {
                0.8
            }
        }
        Target::Minion(handle) => view
            .players
            .iter()
            .flat_map(|p| &p.board)
            .find(|m| m.handle == handle)
            .filter(|m| !m.frozen && i64::from(m.health) > i64::from(damage))
            .map_or(0., |m| f64::from(m.attack) * 0.6),
    }
}
fn character(view: &PlayerObservation, t: Target) -> (PlayerId, i32, u32, f64) {
    match t {
        Target::Hero(p) => {
            let v = &view.players[p.index()];
            (
                p,
                v.health + v.armor as i32,
                v.weapon.as_ref().map_or(0, |w| u32::from(w.attack)) + v.hero_attack_bonus,
                f64::from(v.hero_max_health.unwrap_or(30)),
            )
        }
        Target::Minion(h) => {
            for p in PlayerId::ALL {
                if let Some(m) = view.players[p.index()].board.iter().find(|m| m.handle == h) {
                    return (
                        p,
                        m.health,
                        m.attack,
                        f64::from(m.attack) * 1.5
                            + f64::from(m.spell_damage) * 2.
                            + if m.stealth { 1.5 } else { 0. }
                            + if m.elusive { 1.2 } else { 0. }
                            + if m.poisonous { 2.5 } else { 0. }
                            + if m.windfury {
                                f64::from(m.attack) * 0.9
                            } else {
                                0.
                            }
                            + f64::from(m.health)
                            + if m.taunt { 1.5 } else { 0. }
                            + if m.divine_shield { 2. } else { 0. },
                    );
                }
            }
            (view.viewer, 0, 0, 0.)
        }
    }
}
fn draw_score(player: &PlayerView, count: u8, hand_count: usize) -> f64 {
    let from_deck = usize::from(count).min(player.deck_count);
    let kept = from_deck.min(10usize.saturating_sub(hand_count));
    let burned = from_deck - kept;
    let empty_draws = u64::from(count) - from_deck as u64;
    let fatigue_damage = empty_draws * (2 * u64::from(player.fatigue) + empty_draws + 1) / 2;
    let survivable = u64::from(player.armor) + u64::try_from(player.health).unwrap_or(0);
    if empty_draws > 0 && fatigue_damage >= survivable {
        -1e8
    } else {
        kept as f64 * 2.5 - burned as f64 - fatigue_damage as f64 * 1.4
    }
}
/// Rough value of an end-of-turn trigger for its owner. The revival trigger is
/// worth the bodies the public death list already holds for this turn, plus a
/// small baseline because the trigger repeats every turn it survives.
fn end_of_turn_value(
    view: &PlayerObservation,
    me: PlayerId,
    ops: &[EffectOp],
    catalog: &ContentCatalog,
) -> f64 {
    ops.iter()
        .map(|effect| match effect {
            EffectOp::CreateRandomDreamCard { .. } => {
                let own = &view.players[me.index()];
                if own.hand_count >= 10 {
                    0.
                } else {
                    2.5
                }
            }
            EffectOp::HealRandomDamagedCharacter { amount } => {
                if priest::enabled(catalog) {
                    return priest::end_heal_value(view, catalog, me, *amount, false);
                }
                let mut values = Vec::new();
                for owner in PlayerId::ALL {
                    let player = &view.players[owner.index()];
                    let sign = if owner == me { 1. } else { -1. };
                    let hero_missing =
                        (i32::from(player.hero_max_health.unwrap_or(30)) - player.health).max(0);
                    if hero_missing > 0 {
                        values.push(sign * f64::from(hero_missing.min(i32::from(*amount))) * 0.65);
                    }
                    for minion in &player.board {
                        let missing =
                            (i64::from(minion.max_health) - i64::from(minion.health)).max(0);
                        if missing > 0 {
                            values.push(sign * missing.min(i64::from(*amount)) as f64 * 0.8);
                        }
                    }
                }
                values.iter().sum::<f64>() / values.len().max(1) as f64
            }
            EffectOp::BuffRandomMinion { attack, health } => {
                // The new invention itself is eligible after summoning.
                let friendly = view.players[me.index()].board.len() + 1;
                let opposing = view.players[me.other().index()].board.len();
                f64::from(*attack).mul_add(1.4, f64::from(*health) * 0.8)
                    * (friendly as f64 - opposing as f64)
                    / (friendly + opposing) as f64
            }
            EffectOp::HealFriendlyMinionsAtOwnTurnEnd { amount } => {
                if priest::enabled(catalog) {
                    return priest::end_heal_value(view, catalog, me, *amount, true);
                }
                let injured: f64 = view.players[me.index()]
                    .board
                    .iter()
                    .map(|m| {
                        (i64::from(m.max_health) - i64::from(m.health))
                            .max(0)
                            .min(i64::from(*amount)) as f64
                    })
                    .sum();
                0.8 + injured * 0.8
            }
            EffectOp::SummonMinionsDiedThisTurn => {
                let bodies: f64 = view
                    .death_log
                    .iter()
                    .filter(|record| record.owner == me && record.turn == view.turn)
                    .map(|record| {
                        catalog.card(&record.card).map_or(0., |def| {
                            f64::from(def.attack) * attack_value_factor(def, false) * 1.2
                                + f64::from(def.health)
                        })
                    })
                    .sum();
                2. + bodies * 0.6
            }
            _ => 0.,
        })
        .sum()
}
/// Conservative expected value of a future own-turn trigger. This is only
/// decision guidance; the engine alone resolves the actual RNG and deaths.
fn start_of_turn_value(
    view: &PlayerObservation,
    me: PlayerId,
    ops: &[StartTurnEffect],
    catalog: &ContentCatalog,
) -> f64 {
    ops.iter()
        .map(|effect| match effect {
            StartTurnEffect::GrowSelf => 1.8,
            StartTurnEffect::RestoreSelf => 1.2,
            StartTurnEffect::HealRandomDamagedFriendlyCharacter { amount } => {
                priest::start_value(view, catalog, me, *amount)
            }
            StartTurnEffect::DamageRandomEnemyCharacter { amount } => f64::from(*amount) * 1.4,
            StartTurnEffect::DestroySelfAndDraw { count } => {
                // Future draw is discounted: the engine destroys the source first.
                0.6 * draw_score(
                    &view.players[me.index()],
                    *count,
                    view.players[me.index()].hand_count,
                )
            }
            StartTurnEffect::TransformRandomOtherMinion { .. } => {
                let value = |owner: PlayerId| {
                    view.players[owner.index()]
                        .board
                        .iter()
                        .map(|m| {
                            (f64::from(m.attack) * 1.3 + f64::from(m.max_health) * 0.75 - 2.05)
                                .max(-1.)
                        })
                        .collect::<Vec<_>>()
                };
                let own = value(me);
                let enemy = value(me.other());
                let total = own.len() + enemy.len();
                if total == 0 {
                    0.
                } else {
                    (enemy.iter().sum::<f64>() - own.iter().sum::<f64>()) / total as f64 * 0.55
                }
            }
            StartTurnEffect::SwapWithRandomHandMinion => {
                // Conservative: a random hand body replaces a 0-attack body.
                let hand = view.players[me.index()].hand_count as f64;
                (1.5 + hand.min(4.) * 0.20).min(3.)
            }
            StartTurnEffect::DrawWithHalfChance => {
                0.5 * draw_score(
                    &view.players[me.index()],
                    1,
                    view.players[me.index()].hand_count,
                )
            }
            StartTurnEffect::DestroyAllMinions => {
                let board_value = |owner: PlayerId| {
                    view.players[owner.index()]
                        .board
                        .iter()
                        .map(|m| f64::from(m.attack) * 1.2 + f64::from(m.max_health) * 0.6)
                        .sum::<f64>()
                };
                // It also destroys itself. Still keep a small threat baseline
                // when the opponent currently has no board.
                (board_value(me.other()) - board_value(me) - 2.5).max(0.5)
            }
        })
        .sum()
}
/// Value only publicly attached effects; silencing removes intrinsic rattles,
/// not a new forest grant applied after silence. Never infer secret history.
fn visible_rattle_value(
    view: &PlayerObservation,
    owner: PlayerId,
    m: &MinionView,
    catalog: &ContentCatalog,
) -> f64 {
    let intrinsic = if m.silenced {
        0.
    } else {
        catalog.card(&m.card_id).map_or(0., |c| {
            deathrattle_value(view, owner, &c.deathrattle, catalog)
        })
    };
    intrinsic
        + f64::from(m.forest_deathrattles)
            * catalog.card(&CardId::from("EX1_158t")).map_or(0., |token| {
                f64::from(token.attack) * 1.5 + f64::from(token.health)
            })
}
/// Rough value of a deathrattle for the card's owner; not a full expectation.
fn deathrattle_value(
    view: &PlayerObservation,
    me: PlayerId,
    ops: &[EffectOp],
    catalog: &ContentCatalog,
) -> f64 {
    ops.iter()
        .map(|effect| match effect {
            EffectOp::CreateRandomBeast => {
                if view.players[me.index()].hand_count < 10 {
                    2.5
                } else {
                    0.
                }
            }
            EffectOp::PutSecretFromDeck => 1.8,
            EffectOp::SummonHandDemon => 2.,
            EffectOp::ReturnRandomFriend => -1.5,
            EffectOp::Damage {
                amount,
                target: EffectTarget::OpposingHero,
            } => f64::from(*amount) * 1.3,
            EffectOp::Damage {
                amount,
                target: EffectTarget::ActingHero,
            } => -f64::from(*amount) * 0.5,
            EffectOp::Draw { count } => {
                draw_score(
                    &view.players[me.index()],
                    *count,
                    view.players[me.index()].hand_count,
                ) * 0.6
            }
            // The opponent draws: negative value, scaled like our own draw.
            EffectOp::OpponentDraws { count } => {
                -draw_score(
                    &view.players[me.other().index()],
                    *count,
                    view.players[me.other().index()].hand_count,
                ) * 0.6
            }
            // Healing the enemy hero is a drawback; healing ours is a small plus.
            EffectOp::Heal { amount, target } => match target {
                EffectTarget::OpposingHero => -f64::from(*amount) * 0.5,
                EffectTarget::ActingHero => f64::from(*amount) * 0.4,
                EffectTarget::Chosen => 0.,
            },
            // The opponent gains a body from their deck: valued as their average
            // deck body, i.e. a small negative for us.
            EffectOp::OpponentSummonsFromDeck => -3.,
            EffectOp::SummonToken { card, count } => {
                let body = catalog.card(card).map_or(0., |def| {
                    f64::from(def.attack) * attack_value_factor(def, false) * 1.5
                        + f64::from(def.health)
                        + if def.keywords.contains(&Keyword::Taunt) {
                            1.5
                        } else {
                            0.
                        }
                });
                body * f64::from(*count)
            }
            // The conditional body is only worth something once its partner is
            // already in the public death list.
            EffectOp::SummonTokenIfDied {
                card,
                count,
                requires,
            } => {
                if !view.died_this_game.contains(requires) {
                    0.
                } else {
                    let body = catalog.card(card).map_or(0., |def| {
                        f64::from(def.attack) * attack_value_factor(def, false) * 1.5
                            + f64::from(def.health)
                    });
                    body * f64::from(*count)
                }
            }
            // A random body is worth the average candidate of that cost.
            EffectOp::SummonRandomMinion { cost, rarity } => {
                let bodies: Vec<f64> = catalog
                    .cards()
                    .values()
                    .filter(|c| {
                        c.collectible
                            && c.kind == CardKind::Minion
                            && cost.is_none_or(|cost| c.cost == cost)
                            && rarity.is_none_or(|rarity| c.rarity == Some(rarity))
                    })
                    .map(|def| {
                        f64::from(def.attack) * attack_value_factor(def, false) * 1.5
                            + f64::from(def.health)
                            + if def.keywords.contains(&Keyword::Taunt) {
                                1.5
                            } else {
                                0.
                            }
                    })
                    .collect();
                if bodies.is_empty() {
                    0.
                } else {
                    bodies.iter().sum::<f64>() / bodies.len() as f64
                }
            }
            // Taking control of a random enemy minion is worth the average body
            // on the other side of the board; nothing to take is worth nothing.
            EffectOp::TakeControl => {
                let bodies: Vec<f64> = view.players[me.other().index()]
                    .board
                    .iter()
                    .map(|m| {
                        f64::from(m.attack) * 1.5
                            + f64::from(m.health)
                            + if m.taunt { 1.5 } else { 0. }
                    })
                    .collect();
                if bodies.is_empty() {
                    0.
                } else {
                    bodies.iter().sum::<f64>() / bodies.len() as f64
                }
            }
            _ => 0.,
        })
        .sum()
}
fn conditional_damage(view: &PlayerObservation, effect: &EffectOp) -> Option<u32> {
    let player = &view.players[view.viewer.index()];
    match effect {
        EffectOp::DamageEqualToArmor => Some(player.armor),
        EffectOp::DamageEqualToHeroAttack => Some(
            player.weapon.as_ref().map_or(0, |w| u32::from(w.attack)) + player.hero_attack_bonus,
        ),
        EffectOp::DamageByHeroHealth {
            threshold,
            amount,
            low_health_amount,
        } => Some(u32::from(if player.health <= i32::from(*threshold) {
            *low_health_amount
        } else {
            *amount
        })),
        _ => None,
    }
}
fn direct_damage_score(view: &PlayerObservation, amount: u32, target: Option<Target>) -> f64 {
    let Some(t) = target else {
        return -1000.;
    };
    let amount = damage_after_floor(view, t, amount);
    if amount == 0 {
        return 0.;
    }
    let (owner, hp, _, value) = character(view, t);
    let score = if matches!(t, Target::Hero(_)) {
        if i64::from(amount) >= i64::from(hp) {
            1_000_000.
        } else {
            f64::from(amount) * 1.3
        }
    } else if shielded(view, t) {
        1.5
    } else if i64::from(amount) >= i64::from(hp) {
        value + 3.
    } else {
        f64::from(amount) * 0.9
    };
    if owner == view.viewer {
        -score
    } else {
        score
    }
}
fn survival_draw_score(view: &PlayerObservation, amount: u32, target: Option<Target>) -> f64 {
    let damage = direct_damage_score(view, amount, target);
    let survives = match target {
        Some(Target::Minion(handle)) => view
            .players
            .iter()
            .flat_map(|p| &p.board)
            .find(|m| m.handle == handle)
            .is_some_and(|m| {
                m.divine_shield || m.minimum_health_one || i64::from(m.health) > i64::from(amount)
            }),
        _ => false,
    };
    let player = &view.players[view.viewer.index()];
    damage
        + if survives {
            draw_score(player, 1, player.hand_count.saturating_sub(1))
        } else {
            0.
        }
}
fn attack_and_damage_score(
    view: &PlayerObservation,
    attack: u8,
    damage: u32,
    target: Option<Target>,
) -> f64 {
    let damage_score = direct_damage_score(view, damage, target);
    let Some(Target::Minion(handle)) = target else {
        return damage_score;
    };
    for owner in PlayerId::ALL {
        if let Some(minion) = view.players[owner.index()]
            .board
            .iter()
            .find(|m| m.handle == handle)
        {
            if minion.divine_shield || i64::from(minion.health) > i64::from(damage) {
                return damage_score
                    + f64::from(attack) * 1.5 * if owner == view.viewer { 1. } else { -1. };
            }
        }
    }
    damage_score
}
fn target_frozen(view: &PlayerObservation, target: Target) -> bool {
    match target {
        Target::Hero(owner) => view.players[owner.index()].frozen,
        Target::Minion(handle) => view
            .players
            .iter()
            .flat_map(|p| &p.board)
            .any(|m| m.handle == handle && m.frozen),
    }
}
fn adjacent_targets(view: &PlayerObservation, target: Option<Target>) -> Vec<Target> {
    let Some(Target::Minion(handle)) = target else {
        return vec![];
    };
    for p in &view.players {
        if let Some(i) = p.board.iter().position(|m| m.handle == handle) {
            return p.board[i.saturating_sub(1)..(i + 2).min(p.board.len())]
                .iter()
                .map(|m| Target::Minion(m.handle))
                .collect();
        }
    }
    vec![]
}
fn cone_score(view: &PlayerObservation, amount: u32, target: Option<Target>) -> f64 {
    adjacent_targets(view, target)
        .into_iter()
        .map(|t| {
            let (_, hp, _, _) = character(view, t);
            direct_damage_score(view, amount, Some(t))
                + if shielded(view, t) || i64::from(hp) > i64::from(amount) {
                    effect_score(
                        view,
                        &EffectOp::Freeze {
                            target: EffectTarget::Chosen,
                        },
                        Some(t),
                    )
                } else {
                    0.
                }
        })
        .sum()
}
fn random_missiles_score(view: &PlayerObservation, count: u32) -> f64 {
    let enemy = &view.players[view.viewer.other().index()];
    if enemy.board.is_empty() {
        return direct_damage_score(view, count, Some(Target::Hero(view.viewer.other())));
    }
    let targets = std::iter::once(Target::Hero(view.viewer.other()))
        .chain(enemy.board.iter().map(|m| Target::Minion(m.handle)));
    targets
        .map(|target| direct_damage_score(view, 1, Some(target)))
        .sum::<f64>()
        * f64::from(count)
        / (enemy.board.len() + 1) as f64
}
fn locate_minion(
    view: &PlayerObservation,
    handle: EntityHandle,
) -> Option<(PlayerId, &MinionView)> {
    PlayerId::ALL.into_iter().find_map(|owner| {
        view.players[owner.index()]
            .board
            .iter()
            .find(|m| m.handle == handle)
            .map(|m| (owner, m))
    })
}
fn effect_score(view: &PlayerObservation, e: &EffectOp, target: Option<Target>) -> f64 {
    let me = view.viewer;
    match e {
        EffectOp::Workshop { ability } => {
            use game_model::Workshop::*;
            let friendly = match target {
                Some(Target::Hero(p)) => p == me,
                Some(Target::Minion(h)) => locate_minion(view, h).is_some_and(|(p, _)| p == me),
                None => false,
            };
            let enemies = view.players[me.other().index()].board.len() as f64;
            match ability {
                Blessing | Repair | RepairHealth | Naaru | Cloak => {
                    if friendly {
                        3.0
                    } else {
                        -4.0
                    }
                }
                Shrink | Recycle | Crush | Hemet | Crackle | Implosion => {
                    if friendly {
                        -6.0
                    } else if target.is_some() {
                        4.0
                    } else {
                        0.0
                    }
                }
                Lightbomb | BouncingBlade | Purifier => {
                    1.5 * (enemies - view.players[me.index()].board.len() as f64)
                }
                Echo | Enhance | Quartermaster | Leaper => {
                    view.players[me.index()].board.len() as f64
                }
                Portal | CallPet | Neptulon | SparePart | Sabotage => 2.0,
                _ => 0.0,
            }
        }
        EffectOp::CopySelfAtTurnEnd => {
            if view.players[me.index()].board.len() < 6 {
                2.5
            } else {
                0.
            }
        }
        EffectOp::TaxNextTurnSpells => 2.,
        EffectOp::GrowOnDeathrattleSummon => 1.5,
        EffectOp::DoubleDeathrattles => 1.,
        EffectOp::BattlecryTax => 0.5,
        EffectOp::SilenceOtherFriends => -(view.players[me.index()].board.len() as f64),
        EffectOp::ReplaceBoards { .. } => {
            let difference = |p: PlayerId| {
                view.players[p.index()]
                    .board
                    .iter()
                    .map(|m| f64::from(m.attack) + f64::from(m.health) - 4.)
                    .sum::<f64>()
            };
            difference(me.other()) - difference(me)
        }
        EffectOp::Reincarnate => -1.,
        EffectOp::PutSecretFromDeck
        | EffectOp::CreateRandomBeast
        | EffectOp::SummonHandDemon
        | EffectOp::ReturnRandomFriend => -1e9,
        // New ops require the checked catalog and source card, never a blank fallback.
        EffectOp::DamageUndamaged { .. }
        | EffectOp::ComboAttack { .. }
        | EffectOp::ComboDamage { .. }
        | EffectOp::ComboDraw { .. }
        | EffectOp::ComboSummon { .. }
        | EffectOp::ComboReturnMinion
        | EffectOp::ComboReturnNextTurn
        | EffectOp::StatsPerPriorCard { .. }
        | EffectOp::GrantStealth
        | EffectOp::ConcealFriendly
        | EffectOp::ReturnEnemyMinion
        | EffectOp::ReturnFriendlyDiscount { .. }
        | EffectOp::ReturnAllMinions
        | EffectOp::NextSpellDiscount { .. }
        | EffectOp::StrikeAdjacent
        | EffectOp::DestroyEnemyMinion
        | EffectOp::WeaponBurst => -1e9,
        EffectOp::DamageEnemyCharacterAndFreeze { .. }
        | EffectOp::AncestralSpirit
        | EffectOp::GrantWindfury { .. }
        | EffectOp::HealFullAndTaunt
        | EffectOp::BuffFriendlyCharacterThisTurn { .. }
        | EffectOp::BuffFriendlyMinionsThisTurn { .. }
        | EffectOp::DrawWithCostReduction { .. }
        | EffectOp::BuffFriendlyTotemsHealth { .. }
        | EffectOp::SilenceThenDamage { .. }
        | EffectOp::DamageRandomRangeEnemyMinions { .. } => -1e9,
        // v108-only ops need the checked catalog and source card in warlock::card_value.
        // Reject this unprofiled fallback, never silently value them as blank effects.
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
        | EffectOp::Shadowflame => -1e9,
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
        | EffectOp::SilenceEnemyMinions => priest::effect_value(view, None, e, target),
        EffectOp::BuffMinionStats { attack, health } => {
            paladin::buff_value(view, target, *attack, *health)
        }
        EffectOp::GiveDivineShield { .. } => paladin::shield_value(view, target),
        EffectOp::SetMinionAttack { attack, .. } => {
            paladin::set_attack_value(view, target, *attack)
        }
        EffectOp::DoubleMinionAttack => paladin::double_attack_value(view, target),
        EffectOp::DamageAllEnemies { amount } => paladin::aoe_value(view, u32::from(*amount)),
        EffectOp::DrawToOpponentHandSize => {
            let own = &view.players[me.index()];
            let count = view.players[me.other().index()]
                .hand_count
                .saturating_sub(own.hand_count);
            draw_score(own, count.min(255) as u8, own.hand_count)
        }
        EffectOp::DrawAndDamageByCost => 0., // Public catalog expectation is added by card_effect_score.
        EffectOp::BlessingOfWisdom => paladin::wisdom_value(view, target),
        EffectOp::SetAllMinionHealthOne => paladin::equality_value(view),
        EffectOp::Flare => {
            let own = &view.players[me.index()];
            let enemy = &view.players[me.other().index()];
            let stealth = enemy.board.iter().filter(|m| m.stealth).count() as f64
                - own.board.iter().filter(|m| m.stealth).count() as f64;
            2.5 + enemy.secrets.len() as f64 * 3.0 + stealth
        }
        EffectOp::Tracking => {
            let deck = view.players[me.index()].deck_count;
            if deck == 0 {
                0.
            } else if view.players[me.index()].hand_count >= 10 {
                -1.
            } else {
                2.5
            }
        }
        EffectOp::GrantFriendlyDeathrattle { .. } => view.players[me.index()]
            .board
            .iter()
            .map(|m| if m.forest_deathrattles >= 30 { 0. } else { 2.2 })
            .sum(),
        // These bodies can attack immediately, but do not retain board value next turn.
        EffectOp::SummonExpiringToken { .. } => 0.,
        EffectOp::ChooseOneSelfBuff {
            attack,
            health,
            taunt,
        } => f64::from(*attack) * 1.5 + f64::from(*health) + if *taunt { 2.0 } else { 0.0 },
        EffectOp::SwipeEnemyCharacters { primary, others } => {
            let enemy = &view.players[me.other().index()];
            std::iter::once(Target::Hero(me.other()))
                .chain(enemy.board.iter().map(|m| Target::Minion(m.handle)))
                .map(|t| {
                    direct_damage_score(
                        view,
                        u32::from(if Some(t) == target { *primary } else { *others }),
                        Some(t),
                    )
                })
                .sum()
        }
        EffectOp::DamageAllCharactersExceptCard { amount, except } => {
            let damage = u32::from(*amount);
            let board = view
                .players
                .iter()
                .flat_map(|p| &p.board)
                .filter(|m| m.card_id != *except)
                .map(|m| Target::Minion(m.handle));
            board
                .chain(PlayerId::ALL.map(Target::Hero))
                .map(|target| direct_damage_score(view, damage, Some(target)))
                .sum()
        }
        EffectOp::ReturnChosenMinionToOwnerHand => {
            let Some(Target::Minion(handle)) = target else {
                return 0.;
            };
            PlayerId::ALL
                .into_iter()
                .find_map(|owner| {
                    view.players[owner.index()]
                        .board
                        .iter()
                        .find(|m| m.handle == handle)
                        .map(|m| {
                            let body = character(view, Target::Minion(handle)).3;
                            let recipient = m.original_owner.unwrap_or(owner);
                            if owner == me {
                                if recipient != me
                                    || view.players[recipient.index()].hand_count >= 10
                                {
                                    -body
                                } else {
                                    1. + if m.health < m.max_health as i32 {
                                        1.5
                                    } else {
                                        0.
                                    } - body * 0.4
                                }
                            } else if recipient == me {
                                body + 1.
                            } else if view.players[recipient.index()].hand_count >= 10 {
                                body
                            } else {
                                body * 0.6
                            }
                        })
                })
                .unwrap_or(0.)
        }
        EffectOp::NightmareChosenMinion { attack, health } => {
            let Some(Target::Minion(handle)) = target else {
                return 0.;
            };
            PlayerId::ALL
                .into_iter()
                .find_map(|owner| {
                    view.players[owner.index()]
                        .board
                        .iter()
                        .find(|m| m.handle == handle)
                        .map(|m| {
                            let bonus = f64::from(*attack) * if m.can_attack { 1.5 } else { 0.7 }
                                + f64::from(*health) * 0.6;
                            let loss = character(view, Target::Minion(handle)).3 * 0.55;
                            (bonus - loss) * if owner == me { 1. } else { -1. }
                        })
                })
                .unwrap_or(0.)
        }
        EffectOp::GiveBothPlayersRandomPowerChord { .. } => {
            let own = &view.players[me.index()];
            let other = &view.players[me.other().index()];
            f64::from(u8::from(own.hand_count < 10)) * 2.5
                - f64::from(u8::from(other.hand_count < 10)) * 2.5
        }
        EffectOp::SummonRandomMurlocs { min, max, .. } => {
            let slots = 7_usize.saturating_sub(view.players[me.index()].board.len());
            f64::from((*min as usize + *max as usize).min(2 * slots) as u32) * 1.1 / 2.
        }
        EffectOp::DamageChosenAndDraw { amount, count } => {
            direct_damage_score(view, u32::from(*amount), target)
                + draw_score(
                    &view.players[me.index()],
                    *count,
                    view.players[me.index()].hand_count.saturating_sub(1),
                )
        }
        EffectOp::SummonRandomHordeChampion { .. } => {
            if view.players[me.index()].board.len() < 7 {
                4.
            } else {
                0.
            }
        }
        EffectOp::CopyChosenMinion => target.map_or(0., |t| {
            let Target::Minion(handle) = t else {
                return 0.;
            };
            view.players
                .iter()
                .flat_map(|p| &p.board)
                .find(|m| m.handle == handle)
                .map_or(0., |m| {
                    ((f64::from(m.attack) - 3.) * 1.35 + (f64::from(m.max_health) - 3.) * 0.8)
                        .clamp(-6., 16.)
                })
        }),
        EffectOp::SummonRandomInvention { .. } => {
            if view.players[me.index()].board.len() >= 7 {
                0.
            } else {
                2.
            }
        }
        // Trigger values are accounted for by the end-of-turn estimator.
        EffectOp::CreateRandomDreamCard { .. } => 0.,
        EffectOp::HealRandomDamagedCharacter { .. } | EffectOp::BuffRandomMinion { .. } => 0.,
        EffectOp::SwapMinionAttackHealth => target.map_or(0., |t| {
            let Target::Minion(handle) = t else {
                return 0.;
            };
            view.players
                .iter()
                .enumerate()
                .find_map(|(index, player)| {
                    player.board.iter().find(|m| m.handle == handle).map(|m| {
                        let delta = f64::from(m.health) - f64::from(m.attack);
                        let value = delta * 0.45;
                        if index == me.index() {
                            value
                        } else {
                            -value
                        }
                    })
                })
                .unwrap_or(0.)
        }),
        EffectOp::DrawRandomPirateFromDeck => {
            let own = &view.players[me.index()];
            if own.deck_count == 0 || own.hand_count >= 10 {
                0.
            } else {
                // Deck composition is hidden; do not inspect the actual deck.
                draw_score(own, 1, own.hand_count) * 0.65
            }
        }
        EffectOp::DestroyMurlocAndGainStats { attack, health } => {
            let gain = f64::from(*attack) * 1.5 + f64::from(*health);
            match target {
                Some(Target::Minion(handle)) => PlayerId::ALL
                    .into_iter()
                    .find_map(|owner| {
                        view.players[owner.index()]
                            .board
                            .iter()
                            .find(|m| m.handle == handle)
                            .map(|_| {
                                gain + character(view, Target::Minion(handle)).3
                                    * if owner == me { -1. } else { 1. }
                            })
                    })
                    .unwrap_or(0.),
                _ => 0.,
            }
        }
        EffectOp::OpponentSpellsCostZeroNextTurn => {
            let enemy = &view.players[me.other().index()];
            if enemy.spells_free_next_turn || enemy.spells_free_this_turn {
                0.
            } else {
                -(enemy.hand_count.min(5) as f64) * 1.25
            }
        }
        // The transform is random over both boards; score it with the public
        // board-average below, rather than assuming a chosen enemy target.
        EffectOp::TransformRandomOtherMinion { .. } => 0.,
        EffectOp::GrantOpponentManaCrystal => {
            let opponent = &view.players[me.other().index()];
            if opponent.max_mana < 10 {
                -2.0
            } else {
                0.
            }
        }
        EffectOp::BuffChosenMinionAndTaunt { attack, health } => {
            let Some(Target::Minion(handle)) = target else {
                return 0.;
            };
            let Some((owner, minion)) = locate_minion(view, handle) else {
                return 0.;
            };
            let stats = f64::from(*attack) + f64::from(*health);
            let taunt = if minion.taunt { 0. } else { 1.5 };
            if owner == me {
                stats * 1.2 + taunt
            } else {
                -(stats * 1.2) - taunt
            }
        }
        EffectOp::BuffCharactersThisTurn { attack } => {
            let me_view = &view.players[me.index()];
            let attackers = me_view.board.len() as f64 + 1.;
            f64::from(*attack) * attackers * 0.8
        }
        EffectOp::GainTwoManaCrystals => {
            f64::from(
                10u8.saturating_sub(view.players[me.index()].max_mana)
                    .min(2),
            ) * 3.5
        }
        EffectOp::GainManaCrystal => {
            if view.players[me.index()].max_mana < 10 {
                3.5
            } else {
                0.
            }
        }
        EffectOp::DestroyChosenMinionOpponentDraws { count } => {
            let Some(Target::Minion(handle)) = target else {
                return 0.;
            };
            let Some((owner, minion)) = locate_minion(view, handle) else {
                return 0.;
            };
            let body = f64::from(minion.attack) + f64::from(minion.health);
            let draw = f64::from(*count) * 1.5;
            if owner == me {
                -body - draw
            } else {
                body - draw
            }
        }
        EffectOp::ReturnOtherFriendlyMinionToHand => {
            let Some(Target::Minion(handle)) = target else {
                return 0.;
            };
            let own = &view.players[me.index()];
            own.board
                .iter()
                .find(|m| m.handle == handle)
                .map_or(0., |m| {
                    if own.hand_count >= 10 {
                        -character(view, Target::Minion(handle)).3
                    } else {
                        // Saving a damaged body can offset some lost tempo.
                        1.5 + if i64::from(m.health) < i64::from(m.max_health) {
                            1.5
                        } else {
                            0.
                        } - character(view, Target::Minion(handle)).3 * 0.35
                    }
                })
        }
        EffectOp::DamageSelf { amount } => -f64::from(*amount) * 1.4,
        EffectOp::ConsumeAllDivineShields { per_shield } => {
            let own = view.players[me.index()]
                .board
                .iter()
                .filter(|m| m.divine_shield)
                .count() as f64;
            let enemy = view.players[me.other().index()]
                .board
                .iter()
                .filter(|m| m.divine_shield)
                .count() as f64;
            (own + enemy) * f64::from(*per_shield) * 1.8 + (enemy - own) * 2.
        }

        EffectOp::ControlRandomEnemyMinionIfAtLeast { count } => {
            let enemy = view.players[me.other().index()].board.len();
            if enemy >= usize::from(*count) {
                6.
            } else {
                0.
            }
        }
        EffectOp::GrantAdjacentSpellDamage { amount } => f64::from(*amount) * 1.5,
        EffectOp::DiscardHandAndDestroyOtherMinions => {
            let enemy = view.players[me.other().index()].board.len() as f64;
            let own = view.players[me.index()].board.len() as f64;
            (enemy - own) * 2.5
        }
        EffectOp::GiveOpponentCards { count, .. } => 1.5 - f64::from(*count),
        EffectOp::BuffAnyMinion { attack, health } => {
            let Some(Target::Minion(handle)) = target else {
                return 0.;
            };
            let Some((owner, _)) = locate_minion(view, handle) else {
                return 0.;
            };
            f64::from(*attack + *health) * 1.2 * if owner == me { 1. } else { -1. }
        }
        EffectOp::BuffFriendlyMinions { attack, health }
        | EffectOp::BuffOtherFriendlyMinions { attack, health } => {
            view.players[me.index()].board.len() as f64 * f64::from(*attack + *health) * 1.2
        }
        EffectOp::DamageRandomOtherCharacters { count } => {
            let own = view.players[me.index()].board.len() as f64;
            let enemy = view.players[me.other().index()].board.len() as f64;
            f64::from(*count) * ((enemy - own) * 0.6 + 1.)
        }

        EffectOp::DamageIfFriendlyBeast { normal, with_beast } => {
            // Catalog-free fallback; action ranking below uses the complete public catalog.
            let has_beast = false;
            direct_damage_score(
                view,
                u32::from(if has_beast { *with_beast } else { *normal }),
                target,
            )
        }
        EffectOp::DamageChosenAndAdjacent { primary, adjacent } => {
            direct_damage_score(view, u32::from(*primary), target)
                + cone_score(view, u32::from(*adjacent), target) * 0.5
        }
        EffectOp::SetMinionHealthOne => {
            let Some(Target::Minion(handle)) = target else {
                return 0.;
            };
            let Some((owner, m)) = locate_minion(view, handle) else {
                return 0.;
            };
            let lost = m.health.max(1).saturating_sub(1) as f64;
            (lost * 1.6 + if m.health <= 1 { 0. } else { 0.5 }) * if owner == me { -1. } else { 1. }
        }
        EffectOp::GiveBeastAttackAndImmuneThisTurn { attack } => {
            let Some(Target::Minion(handle)) = target else {
                return 0.;
            };
            let Some((owner, m)) = locate_minion(view, handle) else {
                return 0.;
            };
            let score = f64::from(*attack) * 1.3 + if m.immune_this_turn { 0. } else { 2.5 };
            score * if owner == me { 1. } else { -1. }
        }
        EffectOp::BuffFriendlyBeastAndTaunt { attack, health } => {
            if target.is_none() {
                0.
            } else {
                f64::from(*attack + *health) * 1.5 + 2.
            }
        }
        EffectOp::DamageAndFreezeAdjacent { amount } => {
            cone_score(view, u32::from(*amount), target)
        }
        EffectOp::DamageRandomMissiles { count } => random_missiles_score(view, u32::from(*count)),
        EffectOp::FreezeOrDamageIfFrozen { amount } => {
            if target.is_some_and(|t| target_frozen(view, t)) {
                direct_damage_score(view, u32::from(*amount), target)
            } else {
                effect_score(
                    view,
                    &EffectOp::Freeze {
                        target: EffectTarget::Chosen,
                    },
                    target,
                )
            }
        }
        EffectOp::DamageEqualToArmor
        | EffectOp::DamageEqualToHeroAttack
        | EffectOp::DamageByHeroHealth { .. } => {
            direct_damage_score(view, conditional_damage(view, e).unwrap(), target)
        }
        EffectOp::DamageAndDrawIfSurvives { amount } => {
            survival_draw_score(view, u32::from(*amount), target)
        }
        EffectOp::GainAttackAndDamage { attack, damage } => {
            attack_and_damage_score(view, *attack, u32::from(*damage), target)
        }
        // Needs catalog stats; scored at the PlayCard call site below.
        EffectOp::EquipWeapon { .. } | EffectOp::ReduceOpposingWeaponDurability => 0.,
        EffectOp::NextSecretCostsZero => 2.4,
        EffectOp::SummonRandomTotem => 2.2,
        EffectOp::SummonRandomCompanion { .. } => {
            if view.players[me.index()].board.len() < 7 {
                10.
            } else {
                0.
            }
        }
        EffectOp::SummonHoundsForEnemyMinions { .. } => {
            let slots = 7_usize.saturating_sub(view.players[me.index()].board.len());
            let count = slots.min(view.players[me.other().index()].board.len());
            let beast_bonus = view.players[me.index()]
                .board
                .iter()
                .filter(|m| m.card_id.0 == "DS1_175" && !m.silenced)
                .count();
            let leokk_bonus = view.players[me.index()]
                .board
                .iter()
                .filter(|m| m.card_id.0 == "NEW1_033" && !m.silenced)
                .count();
            count as f64 * (3.4 + beast_bonus as f64 * 1.5 + leokk_bonus as f64 * 1.5)
        }
        EffectOp::BuffSelfIfSecret { .. } => 0.,
        EffectOp::BuffSelf { .. } => 0.,
        EffectOp::BuffRandomFriendlyMinion { .. } => 0.,
        EffectOp::DamageAllOtherCharacters { .. } => 0.,
        // End-of-turn-only trigger; the body is scored through its stats.
        EffectOp::DamageRandomEnemyCharacter { .. } => 0.,
        EffectOp::BuffSelfHealthPerHand { .. } => 1.2,
        EffectOp::BuffWeapon { .. } => 1.8,
        EffectOp::BuffAttackThisTurn { .. } => 1.4,
        // Only reachable inside deathrattles; valued by deathrattle_value.
        EffectOp::SummonTokenForOpponent { .. } => -1.0,
        EffectOp::FillBoardWithToken { .. } => 2.0,
        EffectOp::SummonToken { .. }
        | EffectOp::SummonTokenIfDied { .. }
        | EffectOp::SummonRandomMinion { .. } => 0.,
        // Only reachable from an end-of-turn trigger; valued by end_of_turn_value.
        EffectOp::SummonMinionsDiedThisTurn | EffectOp::HealFriendlyMinionsAtOwnTurnEnd { .. } => {
            0.
        }
        // Transformation shrinks a body to a 1/1: good on the other side of the
        // board, bad on ours. The resulting stats are not part of the view, so
        // this is a heuristic on the target's current size.
        EffectOp::Transform { .. } => {
            let Some(Target::Minion(handle)) = target else {
                return 0.;
            };
            let body = |p: &PlayerView| {
                p.board.iter().find(|m| m.handle == handle).map(|m| {
                    f64::from(m.attack) * 1.6
                        + f64::from(m.health) * 1.1
                        + if m.taunt { 1.2 } else { 0. }
                })
            };
            match (
                body(&view.players[me.index()]),
                body(&view.players[me.other().index()]),
            ) {
                (Some(_), _) => -2.7,
                (None, Some(value)) => value * 0.8,
                (None, None) => 0.,
            }
        }
        EffectOp::DestroyOpposingWeapon => view.players[me.other().index()]
            .weapon
            .as_ref()
            .map_or(0., |w| f64::from(w.attack) * f64::from(w.durability) * 0.8),
        EffectOp::DestroyOpposingWeaponAndDraw => {
            let enemy = view.players[me.other().index()].weapon.as_ref();
            let weapon = enemy.map_or(0., |w| f64::from(w.attack) * f64::from(w.durability) * 0.8);
            let durability = enemy.map_or(0, |w| w.durability);
            weapon
                + draw_score(
                    &view.players[me.index()],
                    durability,
                    view.players[me.index()].hand_count,
                )
        }
        EffectOp::DestroyRandomEnemyMinionAny => {
            let board = &view.players[me.other().index()].board;
            if board.is_empty() {
                0.
            } else {
                board
                    .iter()
                    .map(|m| character(view, Target::Minion(m.handle)).3)
                    .sum::<f64>()
                    / board.len() as f64
            }
        }
        EffectOp::DestroyRandomEnemyMinion { max_attack } => {
            let eligible: Vec<_> = view.players[me.other().index()]
                .board
                .iter()
                .filter(|m| m.attack <= u32::from(*max_attack))
                .collect();
            if eligible.is_empty() {
                0.
            } else {
                eligible
                    .iter()
                    .map(|m| character(view, Target::Minion(m.handle)).3)
                    .sum::<f64>()
                    / eligible.len() as f64
            }
        }
        EffectOp::SetHeroHealth { health } => target.map_or(0., |t| {
            if let Target::Hero(player) = t {
                let delta = f64::from(*health) - f64::from(view.players[player.index()].health);
                delta * if player == view.viewer { 1. } else { -1. }
            } else {
                0.
            }
        }),
        EffectOp::BuffDamagedMinion { attack, health }
        | EffectOp::BuffFriendlyMinion { attack, health } => target.map_or(0., |t| {
            let (owner, _, _, _) = character(view, t);
            (if owner == view.viewer { 1. } else { -1. })
                * (f64::from(*attack) * 1.5 + f64::from(*health))
        }),
        EffectOp::GainAttackAndCharge { attack } => target.map_or(0., |t| {
            let (owner, _, _, _) = character(view, t);
            let immediate = if let Target::Minion(h) = t {
                view.players[owner.index()]
                    .board
                    .iter()
                    .find(|m| m.handle == h)
                    .is_some_and(|m| m.summoning_sick && !m.frozen && m.attacks_used == 0)
            } else {
                false
            };
            (if owner == view.viewer { 1. } else { -1. })
                * (f64::from(*attack) * 1.5 + if immediate { 2. } else { 0. })
        }),
        EffectOp::DestroyAllMinionsExceptRandomOne => {
            let count = view.players.iter().map(|p| p.board.len()).sum::<usize>();
            if count < 2 {
                0.
            } else {
                view.players
                    .iter()
                    .enumerate()
                    .flat_map(|(i, p)| p.board.iter().map(move |m| (i, m)))
                    .map(|(i, m)| {
                        let sign = if i == view.viewer.index() { -1. } else { 1. };
                        sign * character(view, Target::Minion(m.handle)).3
                    })
                    .sum::<f64>()
                    * (count - 1) as f64
                    / count as f64
            }
        }
        EffectOp::DestroyEnemyTauntMinion | EffectOp::DestroyMinionWithAttackAtLeast { .. } => {
            target.map_or(0., |t| {
                let (owner, _, _, value) = character(view, t);
                value * if owner == view.viewer { -1. } else { 1. }
            })
        }
        EffectOp::DestroyDamagedEnemyMinion => {
            target.map_or(0., |target| character(view, target).3)
        }
        EffectOp::Silence => {
            let Some(Target::Minion(h)) = target else {
                return 0.;
            };
            for owner in PlayerId::ALL {
                if let Some(m) = view.players[owner.index()]
                    .board
                    .iter()
                    .find(|m| m.handle == h)
                {
                    let removed = if m.taunt { 1.5 } else { 0. }
                        + f64::from(m.spell_damage) * 2.
                        + if m.stealth { 1.5 } else { 0. }
                        + if m.elusive { 1.2 } else { 0. }
                        + if m.poisonous { 2.5 } else { 0. }
                        + if m.divine_shield { 2.5 } else { 0. }
                        + if m.windfury {
                            f64::from(m.attack) * 0.9
                        } else {
                            0.
                        };
                    let thaw = if m.frozen {
                        f64::from(m.attack) * 0.8
                    } else {
                        0.
                    };
                    return (removed - thaw) * if owner == me { -1. } else { 1. };
                }
            }
            0.
        }
        EffectOp::FreezeMinions { scope } => PlayerId::ALL
            .into_iter()
            .filter(|p| *scope == MinionScope::All || *p != me)
            .flat_map(|p| &view.players[p.index()].board)
            .map(|m| {
                effect_score(
                    view,
                    &EffectOp::Freeze {
                        target: EffectTarget::Chosen,
                    },
                    Some(Target::Minion(m.handle)),
                )
            })
            .sum(),
        EffectOp::Freeze { target: selector } => {
            let Some(target) = (if *selector == EffectTarget::ActingHero {
                Some(Target::Hero(me))
            } else if *selector == EffectTarget::OpposingHero {
                Some(Target::Hero(me.other()))
            } else {
                target
            }) else {
                return -1000.;
            };
            let (owner, _, attack, _) = character(view, target);
            let frozen = match target {
                Target::Hero(p) => view.players[p.index()].frozen,
                Target::Minion(h) => view
                    .players
                    .iter()
                    .flat_map(|p| &p.board)
                    .find(|m| m.handle == h)
                    .is_some_and(|m| m.frozen),
            };
            if frozen {
                0.
            } else {
                (f64::from(attack) * 0.8) * if owner == me { -1. } else { 1. }
            }
        }
        EffectOp::DamageRandomEnemyMinions { amount, count } => {
            let board = &view.players[me.other().index()].board;
            if board.len() < usize::from(*count) {
                return -1e9;
            }
            board
                .iter()
                .map(|m| {
                    effect_score(
                        view,
                        &EffectOp::Damage {
                            amount: *amount,
                            target: EffectTarget::Chosen,
                        },
                        Some(Target::Minion(m.handle)),
                    )
                })
                .sum::<f64>()
                * f64::from(*count)
                / board.len() as f64
        }
        EffectOp::DamageMinions { amount, scope } => PlayerId::ALL
            .into_iter()
            .filter(|p| *scope == MinionScope::All || *p != me)
            .flat_map(|p| &view.players[p.index()].board)
            .map(|m| {
                effect_score(
                    view,
                    &EffectOp::Damage {
                        amount: *amount,
                        target: EffectTarget::Chosen,
                    },
                    Some(Target::Minion(m.handle)),
                )
            })
            .sum(),
        EffectOp::Damage {
            amount,
            target: selector,
        } => {
            let Some(t) = (if *selector == EffectTarget::ActingHero {
                Some(Target::Hero(me))
            } else if *selector == EffectTarget::OpposingHero {
                Some(Target::Hero(me.other()))
            } else {
                target
            }) else {
                return -1000.;
            };
            let (owner, hp, _, value) = character(view, t);
            let n = i32::from(*amount);
            let score = if matches!(t, Target::Hero(_)) {
                if n >= hp {
                    1_000_000.
                } else {
                    f64::from(*amount) * 1.3
                }
            } else if shielded(view, t) {
                1.5
            } else if n >= hp {
                value + 3.
            } else {
                f64::from(*amount) * 0.9
            };
            if owner == me {
                -score
            } else {
                score
            }
        }
        EffectOp::Heal {
            amount,
            target: selector,
        } => {
            let Some(t) = (if *selector == EffectTarget::ActingHero {
                Some(Target::Hero(me))
            } else if *selector == EffectTarget::OpposingHero {
                Some(Target::Hero(me.other()))
            } else {
                target
            }) else {
                return -1000.;
            };
            let (owner, mut hp, _, _) = character(view, t);
            if let Target::Hero(player) = t {
                hp = view.players[player.index()].health;
            }
            let max = match t {
                Target::Hero(p) => i32::from(view.players[p.index()].hero_max_health.unwrap_or(30)),
                Target::Minion(h) => view.players[owner.index()]
                    .board
                    .iter()
                    .find(|m| m.handle == h)
                    .map_or(hp, |m| i32::try_from(m.max_health).unwrap_or(i32::MAX)),
            };
            let restored = (max - hp).max(0).min(i32::from(*amount));
            f64::from(restored) * if owner == me { 1.4 } else { -1.4 }
        }
        EffectOp::GainAttackFromWeapon => view.players[me.index()]
            .weapon
            .as_ref()
            .map_or(0., |w| f64::from(w.attack) * 1.5),
        EffectOp::BuffSelfForOtherFriendlyMinions => {
            view.players[me.index()].board.len() as f64 * 2.5
        }
        // This battlecry is valued with its actual insertion position below.
        EffectOp::GrantAdjacentTaunt { .. } => 0.,
        EffectOp::DrawForBothPlayers { .. } => 0.,
        EffectOp::HealFriendlyCharacters { amount } => {
            let player = &view.players[me.index()];
            let restored = (i32::from(player.hero_max_health.unwrap_or(30)) - player.health)
                .max(0)
                .min(i32::from(*amount))
                + player
                    .board
                    .iter()
                    .map(|m| {
                        (i64::from(m.max_health) - i64::from(m.health))
                            .max(0)
                            .min(i64::from(*amount)) as i32
                    })
                    .sum::<i32>();
            f64::from(restored) * 1.4
        }
        EffectOp::DrawForDamagedFriendlyCharacters => {
            let player = &view.players[me.index()];
            let count = u8::from(player.health < i32::from(player.hero_max_health.unwrap_or(30)))
                + player
                    .board
                    .iter()
                    .filter(|m| m.health < i32::try_from(m.max_health).unwrap_or(i32::MAX))
                    .count() as u8;
            draw_score(player, count, player.hand_count)
        }
        EffectOp::Draw { count } => draw_score(
            &view.players[me.index()],
            *count,
            view.players[me.index()].hand_count,
        ),
        EffectOp::Armor { amount } => f64::from(*amount) * 0.65,
        EffectOp::CommandingShout => view.players[view.viewer.index()]
            .board
            .iter()
            .filter(|m| !m.minimum_health_one)
            .map(|m| f64::from(m.attack).min(8.) * 0.25)
            .sum::<f64>(),
        EffectOp::UpgradeWeapon { .. } | EffectOp::BuffOtherMurlocsHealth { .. } => 0.,
        EffectOp::GainHeroAttackThisTurn { amount } => {
            let own = &view.players[me.index()];
            let enemy = &view.players[me.other().index()];
            if own.hero_attacks_used > 0 || own.frozen {
                0.
            } else if !enemy.board.iter().any(|m| m.taunt && !m.stealth)
                && i64::from(
                    own.weapon.as_ref().map_or(0, |w| u32::from(w.attack))
                        + own.hero_attack_bonus
                        + u32::from(*amount),
                ) >= i64::from(enemy.health) + i64::from(enemy.armor)
            {
                1e6
            } else {
                f64::from(*amount) * 1.4
            }
        }
        // Only reachable inside deathrattles; valued by deathrattle_value.
        EffectOp::OpponentDraws { .. }
        | EffectOp::OpponentSummonsFromDeck
        | EffectOp::TakeControl => 0.,
        EffectOp::TemporaryMana { .. } => {
            if view
                .hand
                .iter()
                .any(|c| c.cost == view.players[me.index()].mana + 1)
            {
                2.
            } else {
                -4.
            }
        }
    }
}
fn upgrade_score(view: &PlayerObservation, catalog: &ContentCatalog, card: &CardId) -> f64 {
    view.players[view.viewer.index()]
        .weapon
        .as_ref()
        .map_or_else(
            || {
                catalog
                    .card(card)
                    .map_or(0., |w| weapon_units(catalog, card, w.attack, w.durability))
            },
            |w| {
                let after = if w.attack_deficit > 0 {
                    0
                } else {
                    w.attack + 1
                };
                weapon_units(catalog, &w.card_id, after, w.durability + 1)
                    - weapon_units(catalog, &w.card_id, w.attack, w.durability)
            },
        )
}
fn card_effect_score(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    def: &CardDef,
    effect: &EffectOp,
    target: Option<Target>,
) -> f64 {
    if let Some(value) = rogue::card_value(view, catalog, def, effect, target) {
        return value;
    }
    if let Some(value) = shaman::card_value(view, catalog, def, effect, target) {
        return value;
    }
    if let Some(value) = warlock::card_value(view, catalog, def, effect, target) {
        return value;
    }
    if let Some(value) = priest::card_value(view, catalog, def, effect, target) {
        return value;
    }
    if let Some(value) = paladin::card_value(view, catalog, def, effect, target) {
        return value;
    }
    if let EffectOp::DamageAndFreezeAdjacent { amount } = effect {
        return cone_score(
            view,
            u32::from(*amount) + u32::from(view.players[view.viewer.index()].spell_damage),
            target,
        );
    }
    if let EffectOp::DamageRandomMissiles { count } = effect {
        return random_missiles_score(
            view,
            u32::from(*count) + u32::from(view.players[view.viewer.index()].spell_damage),
        );
    }
    if let EffectOp::FreezeOrDamageIfFrozen { amount } = effect {
        return if target.is_some_and(|t| target_frozen(view, t)) {
            direct_damage_score(
                view,
                u32::from(*amount) + u32::from(view.players[view.viewer.index()].spell_damage),
                target,
            )
        } else {
            effect_score(
                view,
                &EffectOp::Freeze {
                    target: EffectTarget::Chosen,
                },
                target,
            )
        };
    }
    if let EffectOp::GainAttackAndDamage { attack, damage } = effect {
        let bonus = if def.kind == CardKind::Spell {
            u32::from(view.players[view.viewer.index()].spell_damage)
        } else {
            0
        };
        return attack_and_damage_score(view, *attack, u32::from(*damage) + bonus, target);
    }
    if let EffectOp::DamageChosenAndDraw { amount, count } = effect {
        let own = &view.players[view.viewer.index()];
        return direct_damage_score(
            view,
            u32::from(*amount) + u32::from(own.spell_damage),
            target,
        ) + draw_score(own, *count, own.hand_count.saturating_sub(1));
    }
    if let EffectOp::DamageAndDrawIfSurvives { amount } = effect {
        let bonus = if def.kind == CardKind::Spell {
            u32::from(view.players[view.viewer.index()].spell_damage)
        } else {
            0
        };
        return survival_draw_score(view, u32::from(*amount) + bonus, target);
    }
    if let Some(amount) = conditional_damage(view, effect) {
        let bonus = if def.kind == CardKind::Spell {
            u32::from(view.players[view.viewer.index()].spell_damage)
        } else {
            0
        };
        return direct_damage_score(view, amount.saturating_add(bonus), target);
    }
    if let EffectOp::DestroyOpposingWeaponAndDraw = effect {
        let enemy = view.players[view.viewer.other().index()].weapon.as_ref();
        let weapon = enemy.map_or(0., |w| f64::from(w.attack) * f64::from(w.durability) * 0.8);
        let durability = enemy.map_or(0, |w| w.durability);
        let player = &view.players[view.viewer.index()];
        return weapon + draw_score(player, durability, player.hand_count.saturating_sub(1));
    }
    if let EffectOp::DrawForBothPlayers { count } = effect {
        let own = &view.players[view.viewer.index()];
        let other = &view.players[view.viewer.other().index()];
        return draw_score(own, *count, own.hand_count.saturating_sub(1))
            - draw_score(other, *count, other.hand_count);
    }
    if let EffectOp::Draw { count } = effect {
        let player = &view.players[view.viewer.index()];
        return draw_score(player, *count, player.hand_count.saturating_sub(1));
    }
    if let EffectOp::CommandingShout = effect {
        let player = &view.players[view.viewer.index()];
        return effect_score(view, effect, target)
            + draw_score(player, 1, player.hand_count.saturating_sub(1));
    }
    let mut estimated = effect.clone();
    if def.kind == CardKind::Spell {
        match &mut estimated {
            EffectOp::Damage { amount, .. }
            | EffectOp::DamageMinions { amount, .. }
            | EffectOp::DamageRandomEnemyMinions { amount, .. } => {
                *amount = amount.saturating_add(view.players[view.viewer.index()].spell_damage)
            }
            _ => {}
        }
    }
    effect_score(view, &estimated, target)
}
// Conditional attack is public, temporary value, separate from permanent enchantments.
fn enrage_change(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    target: Target,
    damage: u32,
    healing: u8,
) -> f64 {
    let damage = damage_after_floor(view, target, damage);
    let Target::Minion(handle) = target else {
        return 0.;
    };
    for owner in PlayerId::ALL {
        if let Some(m) = view.players[owner.index()]
            .board
            .iter()
            .find(|m| m.handle == handle)
        {
            if m.silenced {
                return 0.;
            }
            let def = catalog.card(&m.card_id);
            let bonus = def.map_or(0, |c| c.damaged_attack);
            let delta = if healing > 0
                && m.health < i32::try_from(m.max_health).unwrap_or(i32::MAX)
                && m.health + i32::from(healing) >= i32::try_from(m.max_health).unwrap_or(i32::MAX)
            {
                -f64::from(bonus)
            } else if damage > 0
                && !m.divine_shield
                && m.health == i32::try_from(m.max_health).unwrap_or(i32::MAX)
                && i64::from(m.health) > i64::from(damage)
            {
                f64::from(bonus)
            } else {
                0.
            };
            let fury = if delta != 0. && def.is_some_and(|c| c.damaged_windfury) {
                let attack = if delta > 0. {
                    m.attack + u32::from(bonus)
                } else {
                    m.attack
                };
                delta.signum()
                    * f64::from(attack)
                    * (0.9
                        + if !m.frozen && !m.summoning_sick && m.attacks_used == 1 {
                            0.8
                        } else {
                            0.
                        })
            } else {
                0.
            };
            let self_draw = if damage > 0 && !m.divine_shield {
                let player = &view.players[owner.index()];
                draw_score(
                    player,
                    def.map_or(0, |c| c.self_damage_draw),
                    player.hand_count,
                )
            } else {
                0.
            };
            let self_attack =
                if damage > 0 && !m.divine_shield && i64::from(m.health) > i64::from(damage) {
                    def.map_or(0., |c| f64::from(c.self_damage_attack) * 1.5)
                } else {
                    0.
                };
            return (delta * 1.5 + fury + self_draw + self_attack)
                * if owner == view.viewer { 1. } else { -1. };
        }
    }
    0.
}
fn enrage_effect_value(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    source: &CardDef,
    effect: &EffectOp,
    target: Option<Target>,
) -> f64 {
    if priest::card_value(view, catalog, source, effect, target).is_some() {
        return 0.; // Catalog-aware estimate already handles conversion/multipliers.
    }
    if let EffectOp::DamageAndFreezeAdjacent { amount } = effect {
        let damage = u32::from(*amount) + u32::from(view.players[view.viewer.index()].spell_damage);
        return adjacent_targets(view, target)
            .into_iter()
            .map(|t| enrage_change(view, catalog, t, damage, 0))
            .sum();
    }
    if let EffectOp::HealFriendlyCharacters { amount } = effect {
        return view.players[view.viewer.index()]
            .board
            .iter()
            .map(|m| enrage_change(view, catalog, Target::Minion(m.handle), 0, *amount))
            .sum();
    }
    let Some(target) = target else {
        return 0.;
    };
    if let EffectOp::Heal {
        amount,
        target: EffectTarget::Chosen,
    } = effect
    {
        return enrage_change(view, catalog, target, 0, *amount);
    }
    let damage = match effect {
        EffectOp::Damage {
            amount,
            target: EffectTarget::Chosen,
        }
        | EffectOp::DamageAndDrawIfSurvives { amount } => Some(u32::from(*amount)),
        EffectOp::GainAttackAndDamage { damage, .. } => Some(u32::from(*damage)),
        EffectOp::FreezeOrDamageIfFrozen { amount } if target_frozen(view, target) => {
            Some(u32::from(*amount))
        }
        _ => conditional_damage(view, effect),
    };
    damage.map_or(0., |amount| {
        enrage_change(
            view,
            catalog,
            target,
            amount.saturating_add(if source.kind == CardKind::Spell {
                u32::from(view.players[view.viewer.index()].spell_damage)
            } else {
                0
            }),
            0,
        )
    })
}
fn silence_stat_value(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    effect: &EffectOp,
    target: Option<Target>,
) -> f64 {
    if !matches!(effect, EffectOp::Silence)
        || !catalog.cards().values().any(|c| {
            c.effects
                .iter()
                .any(|e| matches!(e, EffectOp::BuffDamagedMinion { .. }))
        })
    {
        return 0.;
    }
    let Some(Target::Minion(handle)) = target else {
        return 0.;
    };
    for owner in PlayerId::ALL {
        if let Some(m) = view.players[owner.index()]
            .board
            .iter()
            .find(|m| m.handle == handle)
        {
            return catalog.card(&m.card_id).map_or(0., |c| {
                let attack = m.attack.saturating_sub(u32::from(c.attack));
                let health = m.health.saturating_sub(i32::from(c.health)).max(0);
                (f64::from(attack) * 1.5 + f64::from(health))
                    * if owner == view.viewer { -1. } else { 1. }
            });
        }
    }
    0.
}
fn spell_cast_value(view: &PlayerObservation, catalog: &ContentCatalog, card: &CardDef) -> f64 {
    if card.kind != CardKind::Spell {
        return 0.;
    }
    let player = &view.players[view.viewer.index()];
    let sources = player
        .board
        .iter()
        .filter(|m| !m.silenced)
        .filter_map(|m| catalog.card(&m.card_id));
    let (attack, draw, created) =
        sources.fold((0., 0u8, 0usize), |(attack, draw, created), def| {
            (
                attack + f64::from(def.spell_cast_attack) * 1.5,
                draw + def.spell_cast_draw,
                created + usize::from(def.spell_cast_add_card.is_some()),
            )
        });
    let opponent = &view.players[view.viewer.other().index()];
    let cho_copy_cost = view
        .players
        .iter()
        .flat_map(|p| &p.board)
        .filter(|m| !m.silenced)
        .filter_map(|m| catalog.card(&m.card_id))
        .map(|def| f64::from(def.spell_cast_copy_to_opponent))
        .sum::<f64>()
        * if opponent.hand_count < 10 { 2.5 } else { 0. };
    attack - cho_copy_cost
        + draw_score(player, draw, player.hand_count.saturating_sub(1))
        + created.min(10usize.saturating_sub(player.hand_count.saturating_sub(1))) as f64 * 3.
}
fn score(view: &PlayerObservation, catalog: &ContentCatalog, a: &Action) -> f64 {
    let me = view.viewer;
    match a {
        Action::Concede => -1e12,
        // Never a chosen move: the session clock submits it on expiry.
        Action::TurnTimeout => -1e12,
        Action::EndTurn => 0.,
        Action::ChooseTracking { card } => view
            .tracking_candidates
            .iter()
            .find(|candidate| candidate.handle == *card)
            .and_then(|candidate| catalog.card(&candidate.card_id))
            .map_or(-1e9, |def| {
                if view.players[me.index()].hand_count >= 10 {
                    0.
                } else {
                    f64::from(def.cost) * 0.15
                        + f64::from(def.attack) * 0.6
                        + f64::from(def.health) * 0.4
                        + def
                            .effects
                            .iter()
                            .map(|effect| effect_score(view, effect, None))
                            .sum::<f64>()
                }
            }),
        Action::Mulligan { cards } => cards
            .iter()
            .map(|h| {
                view.hand
                    .iter()
                    .find(|c| c.handle == *h)
                    .map_or(-100., |c| if c.cost >= 4 { 3. } else { -3. })
            })
            .sum(),
        Action::PlayCard {
            card,
            target,
            position,
            choice,
        } => {
            let Some(def) = view
                .hand
                .iter()
                .find(|c| c.handle == *card)
                .and_then(|c| catalog.card(&c.card_id))
            else {
                return -1e9;
            };
            if matches!(def.kind, CardKind::Hero | CardKind::HeroPower) {
                return -1e9;
            }
            let body = match def.kind {
                CardKind::Minion => {
                    f64::from(def.attack) * attack_value_factor(def, false) * 1.5
                        + f64::from(def.health)
                        + if def.keywords.contains(&Keyword::DivineShield) {
                            2.
                        } else {
                            0.
                        }
                        + if def.keywords.contains(&Keyword::Taunt) {
                            1.5
                        } else {
                            0.
                        }
                }
                CardKind::Weapon => {
                    weapon_units(catalog, &def.id, def.attack, def.durability)
                        - view.players[me.index()].weapon.as_ref().map_or(0., |w| {
                            weapon_units(catalog, &w.card_id, w.attack, w.durability)
                        })
                }
                _ => 0.,
            };
            let windfury = if def.keywords.contains(&Keyword::Windfury) {
                f64::from(def.attack) * 0.9
            } else {
                0.
            };
            body + windfury
                + if priest::enabled(catalog) {
                    priest::body_value(def)
                } else {
                    0.
                }
                + if def.id.0 == "EX1_165" {
                    match choice.as_ref().map(|id| id.0.as_str()) {
                        Some("EX1_165a") => 4.0, // Immediate four-attack cat.
                        Some("EX1_165b") => 4.0, // +2 health and taunt bear.
                        _ => 0.0,
                    }
                } else {
                    0.0
                }
                + if def.keywords.contains(&Keyword::Elusive) {
                    1.2
                } else {
                    0.
                }
                + if def.keywords.contains(&Keyword::Poisonous) {
                    2.5
                } else {
                    0.
                }
                + if def.keywords.contains(&Keyword::FreezeOnDamage) {
                    1.5
                } else {
                    0.
                }
                + f64::from(def.spell_damage) * 2.
                + if def.friendly_summon_charge_max_attack > 0 {
                    2.
                } else {
                    0.
                }
                + warsong_summon_value(view, catalog, def)
                + tribal_value(view, catalog, def)
                + warlock::action_value(view, catalog, def, *position)
                + shaman::action_value(view, catalog, def)
                + choice
                    .as_ref()
                    .and_then(|id| def.choices.iter().find(|branch| &branch.id == id))
                    .map_or(def.effects.as_slice(), |branch| branch.effects.as_slice())
                    .iter()
                    .map(|e| match e {
                        EffectOp::SummonToken { card, count }
                        | EffectOp::SummonExpiringToken { card, count } => {
                            let slots = 7usize.saturating_sub(
                                view.players[view.viewer.index()].board.len()
                                    + usize::from(def.kind == CardKind::Minion),
                            );
                            catalog.card(card).map_or(0., |body| {
                                (f64::from(body.attack)
                                    + f64::from(body.health) * 0.6
                                    + if body.keywords.contains(&Keyword::Taunt) {
                                        1.2
                                    } else {
                                        0.
                                    })
                                    * usize::from(*count).min(slots) as f64
                                    * if matches!(e, EffectOp::SummonExpiringToken { .. }) {
                                        0.7
                                    } else {
                                        1.
                                    }
                            })
                        }
                        EffectOp::TransformRandomOtherMinion { .. } => {
                            let candidates = view.players.iter().flat_map(|p| &p.board);
                            let (total, count) =
                                candidates.fold((0., 0usize), |(total, count), m| {
                                    let before =
                                        f64::from(m.attack) * 1.5 + f64::from(m.health.max(0));
                                    // Equally likely 5/5 or 1/1; suppress extremes by averaging.
                                    let after = (5. * 1.5 + 5. + 1. * 1.5 + 1.) / 2.;
                                    let owner = if view.players[me.index()]
                                        .board
                                        .iter()
                                        .any(|own| own.handle == m.handle)
                                    {
                                        me
                                    } else {
                                        me.other()
                                    };
                                    (
                                        total
                                            + (after - before) * if owner == me { 1. } else { -1. },
                                        count + 1,
                                    )
                                });
                            if count == 0 {
                                0.
                            } else {
                                total / count as f64
                            }
                        }
                        EffectOp::DestroyEnemyTauntMinion
                        | EffectOp::DestroyMinionWithAttackAtLeast { .. } => {
                            let rattle = target
                                .and_then(|t| {
                                    if let Target::Minion(h) = t {
                                        PlayerId::ALL.into_iter().find_map(|owner| {
                                            view.players[owner.index()]
                                                .board
                                                .iter()
                                                .find(|m| m.handle == h)
                                                .map(|m| {
                                                    let sign =
                                                        if owner == view.viewer { 1. } else { -1. };
                                                    sign * visible_rattle_value(
                                                        view, owner, m, catalog,
                                                    )
                                                })
                                        })
                                    } else {
                                        None
                                    }
                                })
                                .unwrap_or(0.);
                            effect_score(view, e, *target) + rattle
                        }
                        EffectOp::DestroyAllMinionsExceptRandomOne => {
                            let count = view.players.iter().map(|p| p.board.len()).sum::<usize>();
                            let rattles = view
                                .players
                                .iter()
                                .enumerate()
                                .flat_map(|(i, p)| p.board.iter().map(move |m| (i, m)))
                                .map(|(i, m)| {
                                    let owner = PlayerId::ALL[i];
                                    let sign = if owner == view.viewer { 1. } else { -1. };
                                    sign * visible_rattle_value(view, owner, m, catalog)
                                })
                                .sum::<f64>();
                            effect_score(view, e, *target)
                                + if count < 2 {
                                    0.
                                } else {
                                    rattles * (count - 1) as f64 / count as f64
                                }
                        }
                        EffectOp::GrantAdjacentTaunt { stats } => position.map_or(0., |p| {
                            let p = usize::from(p);
                            let board = &view.players[me.index()].board;
                            [p.checked_sub(1), Some(p)]
                                .into_iter()
                                .flatten()
                                .filter_map(|i| board.get(i))
                                .map(|m| f64::from(*stats) * 2.5 + if m.taunt { 0. } else { 1.5 })
                                .sum()
                        }),
                        EffectOp::ReduceOpposingWeaponDurability => {
                            corsair_weapon_value(view, catalog)
                        }
                        EffectOp::EquipWeapon { card } => {
                            let new = catalog.card(card).map_or(0., |weapon| {
                                weapon_units(catalog, &weapon.id, weapon.attack, weapon.durability)
                                    * 0.8
                            });
                            let old = view.players[view.viewer.index()].weapon.as_ref().map_or(
                                0.,
                                |weapon| {
                                    weapon_units(
                                        catalog,
                                        &weapon.card_id,
                                        weapon.attack,
                                        weapon.durability,
                                    ) * 0.8
                                },
                            );
                            new - old
                        }
                        EffectOp::UpgradeWeapon { card } => upgrade_score(view, catalog, card),
                        EffectOp::DamageIfFriendlyBeast { normal, with_beast } => {
                            let beast = view.players[me.index()].board.iter().any(|m| {
                                m.health > 0
                                    && catalog
                                        .card(&m.card_id)
                                        .is_some_and(|c| c.race == Some(Race::Beast))
                            });
                            direct_damage_score(
                                view,
                                u32::from(if beast { *with_beast } else { *normal })
                                    + u32::from(view.players[me.index()].spell_damage),
                                *target,
                            )
                        }
                        _ => {
                            card_effect_score(view, catalog, def, e, *target)
                                + weapon_removal_bonus(view, catalog, e)
                                + silence_stat_value(view, catalog, e, *target)
                                + enrage_effect_value(view, catalog, def, e, *target)
                        }
                    })
                    .sum::<f64>()
                + spell_cast_value(view, catalog, def)
                + if def.kind == CardKind::Minion {
                    deathrattle_value(view, view.viewer, &def.deathrattle, catalog)
                        + end_of_turn_value(view, view.viewer, &def.end_of_turn, catalog)
                        + start_of_turn_value(view, view.viewer, &def.start_of_turn, catalog)
                        + f64::from(def.spell_cast_attack) * 0.8
                        + f64::from(def.spell_cast_draw) * 2.
                        + f64::from(def.spell_cast_copy_to_opponent)
                            * (if view.players[me.other().index()].hand_count < 10 {
                                0.8
                            } else {
                                2.2
                            })
                        + if def.spell_cast_add_card.is_some() {
                            3.
                        } else {
                            0.
                        }
                        + f64::from(def.card_play_stats) * 2.
                        + f64::from(def.healed_character_attack) * 0.7
                        + f64::from(def.secret_play_stats) * 0.8
                        + if def.card_play_summon.is_some() {
                            2.2
                        } else {
                            0.
                        }
                        + f64::from(def.damaged_weapon_attack) * 0.6
                        + f64::from(def.minion_death_attack) * 0.7
                        + f64::from(def.friendly_minion_death_draw) * 2.0
                        + f64::from(def.friendly_beast_death_stats) * 2.2
                        + f64::from(def.friendly_beast_summon_draw) * 2.4
                        + if def.friendly_beast_charge_aura {
                            1.2 + view.players[me.index()]
                                .board
                                .iter()
                                .filter(|m| {
                                    catalog
                                        .card(&m.card_id)
                                        .is_some_and(|c| c.race == Some(Race::Beast))
                                })
                                .count() as f64
                                * 0.8
                        } else {
                            0.
                        }
                        + def
                            .effects
                            .iter()
                            .map(|e| match e {
                                game_model::EffectOp::GrantAdjacentSpellDamage { .. } => 1.2,
                                game_model::EffectOp::ControlRandomEnemyMinionIfAtLeast {
                                    ..
                                } => 2.0,
                                _ => 0.,
                            })
                            .sum::<f64>()
                        + f64::from(def.spell_cost_discount) * 1.2
                        + f64::from(def.first_minion_cost_discount)
                            * if view.hand.iter().any(|c| {
                                c.handle != *card
                                    && catalog
                                        .card(&c.card_id)
                                        .is_some_and(|other| other.kind == CardKind::Minion)
                            }) {
                                1.8
                            } else {
                                0.8
                            }
                        - f64::from(def.friendly_minion_cost_increase)
                        - f64::from(def.global_minion_cost_increase) * 0.5
                        + f64::from(def.friendly_minion_damage_armor) * 0.9
                        + f64::from(def.minion_damage_attack) * 1.5
                        + f64::from(def.self_damage_draw) * 1.5
                        + f64::from(def.self_damage_attack) * 0.5
                        + f64::from(def.damaged_attack) * 0.5
                        + if def.damaged_windfury { 1. } else { 0. }
                } else {
                    0.
                }
                + card_play_stat_value(view, catalog)
                + match def.secret.as_ref() {
                    Some(SecretEffect::SummonSnakesOnMinionAttacked) => {
                        (7 - view.players[me.index()].board.len()).min(3) as f64 * 0.8
                    }
                    Some(SecretEffect::SummonDefenderAndRedirect { .. }) => {
                        if view.players[me.index()].board.len() < 7 {
                            3.
                        } else {
                            0.
                        }
                    }
                    Some(SecretEffect::CopyDeadMinion) => 2.5,
                    Some(SecretEffect::BuffSurvivor) => 2.,
                    Some(SecretEffect::ReflectHeroDamage) => 1.5,
                    Some(SecretEffect::ReviveFriendlyMinionWithOneHealth) => view.players
                        [me.index()]
                    .board
                    .iter()
                    .map(|m| f64::from(m.attack) * 0.4 + if m.divine_shield { 1.5 } else { 0. })
                    .fold(0., f64::max),
                    Some(SecretEffect::SetPlayedMinionHealthOne) => 2.5,
                    Some(SecretEffect::ReturnAttackingMinion) => 2.5,
                    Some(SecretEffect::RedirectHeroAttack {}) => 2.5,
                    Some(SecretEffect::DamagePlayedMinion { amount }) => {
                        f64::from(*amount) * 0.65 + 0.7
                    }
                    Some(SecretEffect::DamageAllEnemiesOnHeroAttacked { amount }) => {
                        f64::from(*amount)
                            * (0.9 + view.players[me.other().index()].board.len() as f64 * 0.25)
                            + if view.players[me.index()].health < 15 {
                                1.0
                            } else {
                                0.0
                            }
                    }
                    _ => 0.0,
                }
                - 0.1
        }
        Action::UseHeroPower { target } => {
            // Replacement preserves the starting class: value the observed power, not Life Tap.
            let id = view.players[me.index()]
                .hero_power_card_id
                .clone()
                .or_else(|| {
                    if priest::enabled(catalog) {
                        None
                    } else {
                        game_engine::power_card_id(view.players[me.index()].class).map(CardId::from)
                    }
                });
            id.as_ref()
                .and_then(|id| catalog.card(id))
                .map_or(-1e9, |c| {
                    c.effects
                        .iter()
                        .map(|e| {
                            warlock::card_value(view, catalog, c, e, *target)
                                .or_else(|| priest::card_value(view, catalog, c, e, *target))
                                .unwrap_or_else(|| effect_score(view, e, *target))
                                + enrage_effect_value(view, catalog, c, e, *target)
                        })
                        .sum::<f64>()
                        - 0.3
                })
        }
        Action::Attack { attacker, defender } => {
            let (_, mut ahp, atk, avalue) = character(view, *attacker);
            let trigger_value = paladin::attack_trigger_value(view, catalog, *attacker);
            if let Target::Hero(p) = attacker {
                let heal = view.players[p.index()]
                    .weapon
                    .as_ref()
                    .and_then(|w| catalog.card(&w.card_id))
                    .map_or(0, |c| c.hero_attack_heal);
                ahp += i32::from(heal).min(
                    (i32::from(view.players[p.index()].hero_max_health.unwrap_or(30))
                        - view.players[p.index()].health)
                        .max(0),
                );
            }
            let (_, dhp, retaliate, dvalue) = character(view, *defender);
            let atk = damage_after_floor(view, *defender, atk);
            let retaliate = damage_after_floor(view, *attacker, retaliate);
            if matches!(defender, Target::Hero(_)) {
                return if i64::from(atk) >= i64::from(dhp) {
                    1e6
                } else {
                    f64::from(atk) * 1.4
                        + trigger_value
                        + freeze_gain(view, catalog, *attacker, *defender, atk)
                };
            }
            let gain = if shielded(view, *defender) {
                1.5
            } else if i64::from(atk) >= i64::from(dhp) || (atk > 0 && poisonous(view, *attacker)) {
                dvalue + 2.
            } else {
                f64::from(atk) * 0.65
            };
            let loss = if matches!(attacker, Target::Hero(_)) {
                if i64::from(retaliate) >= i64::from(ahp) {
                    1e8
                } else {
                    f64::from(retaliate) * 0.35
                }
            } else if shielded(view, *attacker) {
                if retaliate > 0 {
                    1.5
                } else {
                    0.
                }
            } else if i64::from(retaliate) >= i64::from(ahp)
                || (retaliate > 0 && poisonous(view, *defender))
            {
                avalue
            } else {
                f64::from(retaliate) * 0.5
            };
            gain - loss + trigger_value + freeze_gain(view, catalog, *attacker, *defender, atk)
                - freeze_gain(view, catalog, *defender, *attacker, retaliate)
                + if poisonous(view, *attacker) {
                    0.
                } else {
                    enrage_change(view, catalog, *defender, atk, 0)
                }
                + if poisonous(view, *defender) {
                    0.
                } else {
                    enrage_change(view, catalog, *attacker, retaliate, 0)
                }
        }
    }
}
impl Agent for HeuristicAgent {
    fn choose(
        &mut self,
        view: &PlayerObservation,
        catalog: &ContentCatalog,
        budget: &SearchBudget<'_>,
    ) -> Option<u32> {
        let mut best = None;
        for a in view.legal_actions.iter().take(budget.max_candidates) {
            if budget.cancelled.load(Ordering::Relaxed) {
                break;
            }
            let s = score(view, catalog, &a.action);
            if best.is_none_or(|(_, previous)| s > previous) {
                best = Some((a.action_id, s));
            }
        }
        best.map(|(id, _)| id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_engine::{Game, GameConfig};
    use std::sync::Arc;
    #[test]
    fn v43_misdirection_has_positive_finite_public_action_value() {
        let catalog = Arc::new(game_content::classic_classes_v43().unwrap());
        let classes = [Class::Hunter; 2];
        let game = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 43,
                classes,
                decks: classes
                    .map(|c| game_content::fixed_deck_for("classic-4944-classes-v43", c).unwrap()),
            },
        )
        .unwrap();
        let mut view = game.observe(PlayerId::One);
        let handle = EntityHandle(987654);
        view.hand.push(CardView {
            cost_reduction: 0,
            cost_increase: 0,
            handle,
            card_id: "EX1_533".into(),
            name: "误导".into(),
            cost: 2,
        });
        let value = score(
            &view,
            &catalog,
            &Action::PlayCard {
                card: handle,
                target: None,
                position: None,
                choice: None,
            },
        );
        assert!(value.is_finite() && value > 0.0);
    }
    #[test]
    fn v29_scores_actual_form_branches_without_playable_form_cards() {
        let catalog = Arc::new(game_content::classic_classes_v29().unwrap());
        let decks = [Class::Druid, Class::Warrior].map(|class| {
            game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap()
        });
        let mut game = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 29,
                classes: [Class::Druid, Class::Warrior],
                decks,
            },
        )
        .unwrap();
        for player in PlayerId::ALL {
            game.apply(
                player,
                ActionRequest {
                    expected_revision: game.revision(),
                    action: Action::Mulligan { cards: vec![] },
                },
            )
            .unwrap();
        }
        let mut view = game.observe(PlayerId::One);
        let handle = EntityHandle(987654);
        for (mother, cost, branches) in [
            ("EX1_165", 5, ["EX1_165a", "EX1_165b"]),
            ("EX1_178", 7, ["EX1_178a", "EX1_178b"]),
        ] {
            view.hand.push(CardView {
                cost_reduction: 0,
                cost_increase: 0,
                handle,
                card_id: mother.into(),
                name: mother.into(),
                cost,
            });
            for branch in branches {
                let action = Action::PlayCard {
                    card: handle,
                    target: None,
                    position: Some(0),
                    choice: Some(branch.into()),
                };
                let value = score(&view, &catalog, &action);
                assert!(
                    value.is_finite() && value > 0.0,
                    "{mother}/{branch}: {value}"
                );
            }
            view.hand.pop();
        }
        assert!(catalog
            .card(&"EX1_165t1".into())
            .is_some_and(|c| !c.collectible));
    }
    #[test]
    fn v28_scores_selected_archive_branches_not_parent_text() {
        let catalog = Arc::new(game_content::classic_classes_v28().unwrap());
        let decks = [Class::Druid, Class::Warrior].map(|class| {
            game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap()
        });
        let mut g = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 28,
                classes: [Class::Druid, Class::Warrior],
                decks,
            },
        )
        .unwrap();
        for p in PlayerId::ALL {
            let revision = g.revision();
            g.apply(
                p,
                ActionRequest {
                    expected_revision: revision,
                    action: Action::Mulligan { cards: vec![] },
                },
            )
            .unwrap();
        }
        let mut view = g.observe(PlayerId::One);
        let handle = EntityHandle(987654);
        view.hand.push(CardView {
            cost_reduction: 0,
            cost_increase: 0,
            handle,
            card_id: "EX1_160".into(),
            name: "Power of the Wild".into(),
            cost: 2,
        });
        let action = |id: &str| Action::PlayCard {
            card: handle,
            target: None,
            position: None,
            choice: Some(id.into()),
        };
        let panther = score(&view, &catalog, &action("EX1_160a"));
        let empty_buff = score(&view, &catalog, &action("EX1_160b"));
        assert!(
            panther > empty_buff,
            "empty board favors a 3/2 panther: {panther} > {empty_buff}"
        );
        // Build a public board through a legal action, not hidden state mutation.
        for _ in 0..2 {
            let card = g
                .observe(PlayerId::One)
                .hand
                .iter()
                .find(|card| {
                    catalog.card(&card.card_id).is_some_and(|def| {
                        def.kind == CardKind::Minion
                            && def.cost <= g.observe(PlayerId::One).players[0].mana
                    })
                })
                .cloned();
            if let Some(card) = card {
                let play = g.legal_actions(PlayerId::One).into_iter().find(
                    |a| matches!(&a.action, Action::PlayCard {card:c, ..} if *c==card.handle),
                );
                if let Some(play) = play {
                    let revision = g.revision();
                    g.apply(
                        PlayerId::One,
                        ActionRequest {
                            expected_revision: revision,
                            action: play.action,
                        },
                    )
                    .unwrap();
                }
            }
        }
        view = g.observe(PlayerId::One);
        let expected = view.players[0].board.len() as f64 * 2.4;
        assert_eq!(
            effect_score(
                &view,
                &EffectOp::BuffFriendlyMinions {
                    attack: 1,
                    health: 1
                },
                None
            ),
            expected
        );
        let mark = catalog.card(&"EX1_155".into()).unwrap();
        let lore = catalog.card(&"NEW1_008".into()).unwrap();
        assert_eq!(
            mark.choices[0].effects,
            [EffectOp::BuffAnyMinion {
                attack: 4,
                health: 0
            }]
        );
        assert_eq!(
            lore.choices[1].effects,
            [EffectOp::Heal {
                amount: 5,
                target: EffectTarget::Chosen
            }]
        );
        view.players[0].health = 20;
        assert!(
            effect_score(
                &view,
                &lore.choices[1].effects[0],
                Some(Target::Hero(PlayerId::One))
            ) > effect_score(
                &view,
                &lore.choices[1].effects[0],
                Some(Target::Hero(PlayerId::Two))
            )
        );
    }
    #[test]
    fn coldlight_heuristic_accounts_for_enemy_full_hand_fatigue_and_own_play_slot() {
        let e: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.54-giants.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(e["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_coldlight().unwrap());
        let mut g = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            g.apply(step.actor, step.request).unwrap();
        }
        let mut v = g.observe(PlayerId::One);
        let c = catalog.card(&"EX1_050".into()).unwrap();
        let op = &c.effects[0];
        v.players[0].hand_count = 10;
        v.players[1].hand_count = 10;
        let full = card_effect_score(&v, &catalog, c, op, None);
        v.players[1].hand_count = 0;
        assert!(full > card_effect_score(&v, &catalog, c, op, None));
        v.players[1].deck_count = 0;
        v.players[1].health = 1;
        v.players[1].armor = 0;
        let enemy_fatal = card_effect_score(&v, &catalog, c, op, None);
        v.players[0].deck_count = 0;
        v.players[0].health = 1;
        v.players[0].armor = 0;
        assert!(enemy_fatal > card_effect_score(&v, &catalog, c, op, None));
    }
    #[test]
    fn adjacent_taunt_position_heuristic_counts_actual_neighbors_and_only_new_taunt_value() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.54-giants.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_adjacent_taunt().unwrap());
        let mut g = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            g.apply(step.actor, step.request).unwrap();
        }
        let mut view = g.observe(PlayerId::One);
        assert_eq!(view.players[0].board.len(), 2);
        let handle = view.hand[0].handle;
        // Synthetic public action alternatives isolate the heuristic, not game legality.
        for id in ["EX1_058", "EX1_093"] {
            view.hand[0].card_id = id.into();
            let edge = score(
                &view,
                &catalog,
                &Action::PlayCard {
                    card: handle,
                    target: None,
                    position: Some(0),
                    choice: None,
                },
            );
            let middle = score(
                &view,
                &catalog,
                &Action::PlayCard {
                    card: handle,
                    target: None,
                    position: Some(1),
                    choice: None,
                },
            );
            assert!(middle > edge);
        }
        for m in &mut view.players[0].board {
            m.taunt = true;
            m.granted_taunt = true;
        }
        view.hand[0].card_id = "EX1_058".into();
        assert_eq!(
            score(
                &view,
                &catalog,
                &Action::PlayCard {
                    card: handle,
                    target: None,
                    position: Some(0),
                    choice: None,
                }
            ),
            score(
                &view,
                &catalog,
                &Action::PlayCard {
                    card: handle,
                    target: None,
                    position: Some(1),
                    choice: None,
                }
            )
        );
    }
    #[test]
    fn questing_heuristic_uses_only_existing_unsilenced_friendly_sources() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_questing().unwrap());
        let mut g = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            g.apply(step.actor, step.request).unwrap();
        }
        let mut v = g.observe(PlayerId::One);
        v.players[0].board.truncate(1);
        v.players[0].board[0].card_id = "EX1_044".into();
        v.players[0].board[0].silenced = false;
        assert_eq!(card_play_stat_value(&v, &catalog), 2.5);
        v.players[0].board[0].silenced = true;
        assert_eq!(card_play_stat_value(&v, &catalog), 0.);
        let enemy = v.players[0].board.remove(0);
        v.players[1].board = vec![enemy];
        assert_eq!(card_play_stat_value(&v, &catalog), 0.);
    }
    #[test]
    fn corsair_heuristic_values_one_durability_and_gorehowl_last_durability() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_corsair().unwrap());
        let mut g = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            g.apply(step.actor, step.request).unwrap();
        }
        let mut v = g.observe(PlayerId::One);
        v.players[1].weapon = None;
        assert_eq!(corsair_weapon_value(&v, &catalog), 0.);
        for durability in [1, 2] {
            v.players[1].weapon = Some(WeaponView {
                upgrades: 0,
                attack_deficit: 0,
                card_id: "CS2_106".into(),
                attack: 3,
                durability,
                play_order: 1,
            });
            assert!((corsair_weapon_value(&v, &catalog) - 2.4).abs() < 1e-8);
        }
        v.players[1].weapon = Some(WeaponView {
            upgrades: 0,
            attack_deficit: 0,
            card_id: "EX1_411".into(),
            attack: 7,
            durability: 1,
            play_order: 1,
        });
        assert_eq!(corsair_weapon_value(&v, &catalog), 14.);
    }
    #[test]
    fn raider_heuristic_uses_only_own_current_public_weapon_attack() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_bloodsail_raider().unwrap());
        let mut g = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            g.apply(step.actor, step.request).unwrap();
        }
        let mut v = g.observe(PlayerId::One);
        v.players[0].weapon = None;
        v.players[1].weapon = Some(WeaponView {
            upgrades: 0,
            attack_deficit: 0,
            card_id: "EX1_411".into(),
            attack: 7,
            durability: 1,
            play_order: 1,
        });
        assert_eq!(effect_score(&v, &EffectOp::GainAttackFromWeapon, None), 0.);
        for attack in [0, 1, 6, 7] {
            v.players[0].weapon = Some(WeaponView {
                upgrades: 0,
                attack_deficit: 0,
                card_id: "EX1_411".into(),
                attack,
                durability: 1,
                play_order: 2,
            });
            assert_eq!(
                effect_score(&v, &EffectOp::GainAttackFromWeapon, None),
                f64::from(attack) * 1.5
            );
        }
    }
    #[test]
    fn frostwolf_heuristic_counts_current_friendly_board_before_play() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_frostwolf().unwrap());
        let mut g = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            g.apply(step.actor, step.request).unwrap();
        }
        let mut view = g.observe(PlayerId::One);
        let body = view.players[0].board[0].clone();
        for count in [0, 1, 6] {
            view.players[0].board = vec![body.clone(); count];
            assert_eq!(
                effect_score(&view, &EffectOp::BuffSelfForOtherFriendlyMinions, None),
                count as f64 * 2.5
            );
        }
    }
    #[test]
    fn battlecry_summon_value_reserves_the_played_body_slot() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_battlecry_summon().unwrap());
        let mut game = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            game.apply(step.actor, step.request).unwrap();
        }
        let mut view = game.observe(PlayerId::One);
        let mut cards = catalog.cards().clone();
        cards.get_mut(&"CS2_196".into()).unwrap().effects.clear();
        let plain =
            ContentCatalog::checked_parts(catalog.manifest().clone(), cards, "synthetic".into())
                .unwrap();
        view.hand[0].card_id = "CS2_196".into();
        let action = Action::PlayCard {
            card: view.hand[0].handle,
            target: None,
            position: Some(0),
            choice: None,
        };
        let body = view.players[0].board[0].clone();
        for (existing, expected) in [(5, 1.6), (6, 0.)] {
            view.players[0].board = vec![body.clone(); existing];
            let gain = score(&view, &catalog, &action) - score(&view, &plain, &action);
            assert!((gain - expected).abs() < 1e-8, "{existing}: {gain}");
        }
    }
    #[test]
    fn blademaster_heuristic_accounts_for_self_damage_without_spell_power() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_blademaster().unwrap());
        let mut g = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            g.apply(step.actor, step.request).unwrap();
        }
        let mut v = g.observe(PlayerId::One);
        let c = catalog.card(&"CS2_181".into()).unwrap();
        let before = card_effect_score(&v, &catalog, c, &c.effects[0], None);
        assert!((before + 5.6).abs() < 1e-8);
        v.players[0].spell_damage = 9;
        assert_eq!(
            card_effect_score(&v, &catalog, c, &c.effects[0], None),
            before
        );
    }
    #[test]
    fn auctioneer_value_batches_hand_capacity_and_fatigue_after_spell_payment() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_auctioneer().unwrap());
        let mut game = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            game.apply(step.actor, step.request).unwrap();
        }
        let mut v = game.observe(PlayerId::One);
        v.players[0].board.truncate(1);
        let m = &mut v.players[0].board[0];
        m.card_id = "EX1_095".into();
        m.silenced = false;
        let other = m.clone();
        v.players[0].board.push(other);
        v.players[0].hand_count = 10;
        v.players[0].deck_count = 2;
        let spell = catalog.card(&"EX1_607".into()).unwrap();
        assert_eq!(spell_cast_value(&v, &catalog, spell), 1.5);
        v.players[0].deck_count = 0;
        v.players[0].fatigue = 0;
        v.players[0].health = 2;
        v.players[0].armor = 0;
        assert!(spell_cast_value(&v, &catalog, spell) < -1e7);
        v.players[0].board[0].silenced = true;
        assert_eq!(spell_cast_value(&v, &catalog, spell), -1.4);
        assert_eq!(
            spell_cast_value(&v, &catalog, catalog.card(&"EX1_095".into()).unwrap()),
            0.
        );
    }
    #[test]
    fn group_heal_value_uses_actual_missing_health_and_untargeted_enrage_loss() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_group_heal().unwrap());
        let mut game = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            game.apply(step.actor, step.request).unwrap();
        }
        let mut v = game.observe(PlayerId::One);
        v.players[0].board.truncate(1);
        v.players[0].health = 28;
        v.players[0].armor = 100;
        v.players[0].spell_damage = 5;
        let m = &mut v.players[0].board[0];
        m.card_id = "EX1_393".into();
        m.health = 2;
        m.max_health = 3;
        m.attack = 5;
        m.silenced = false;
        m.divine_shield = false;
        let effect = EffectOp::HealFriendlyCharacters { amount: 2 };
        let card = catalog.card(&"DS1_055".into()).unwrap();
        assert!((effect_score(&v, &effect, None) - 4.2).abs() < 1e-8);
        assert_eq!(enrage_effect_value(&v, &catalog, card, &effect, None), -4.5);
        v.players[0].board[0].card_id = "EX1_399".into();
        v.players[0].board[0].health = 6;
        v.players[0].board[0].max_health = 7;
        assert_eq!(enrage_effect_value(&v, &catalog, card, &effect, None), 0.);
        v.players[0].board[0].health = 7;
        v.players[0].health = 30;
        assert_eq!(effect_score(&v, &effect, None), 0.);
    }
    #[test]
    fn gurubashi_damage_value_requires_survival_and_correct_owner() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_gurubashi().unwrap());
        let mut game = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            game.apply(step.actor, step.request).unwrap();
        }
        let mut v = game.observe(PlayerId::One);
        let m = &mut v.players[0].board[0];
        m.card_id = "EX1_399".into();
        m.health = 7;
        m.max_health = 7;
        m.silenced = false;
        m.divine_shield = false;
        let target = Target::Minion(m.handle);
        assert_eq!(enrage_change(&v, &catalog, target, 1, 0), 4.5);
        assert_eq!(enrage_change(&v, &catalog, target, 7, 0), 0.);
        assert_eq!(enrage_change(&v, &catalog, target, 0, 30), 0.);
        v.viewer = PlayerId::Two;
        assert_eq!(enrage_change(&v, &catalog, target, 1, 0), -4.5);
        v.players[0].board[0].silenced = true;
        assert_eq!(enrage_change(&v, &catalog, target, 1, 0), 0.);
    }
    #[test]
    fn self_draw_value_counts_lethal_damage_but_not_shield_or_silence() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_acolyte().unwrap());
        let mut game = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            game.apply(step.actor, step.request).unwrap();
        }
        let mut view = game.observe(PlayerId::One);
        let body = &mut view.players[0].board[0];
        body.card_id = "EX1_007".into();
        body.health = 3;
        body.max_health = 3;
        body.silenced = false;
        body.divine_shield = false;
        let target = Target::Minion(body.handle);
        view.players[0].deck_count = 10;
        view.players[0].hand_count = 2;
        assert_eq!(enrage_change(&view, &catalog, target, 3, 0), 2.5);
        assert_eq!(enrage_change(&view, &catalog, target, 0, 1), 0.);
        view.players[0].board[0].divine_shield = true;
        assert_eq!(enrage_change(&view, &catalog, target, 1, 0), 0.);
        view.players[0].board[0].divine_shield = false;
        view.players[0].deck_count = 0;
        view.players[0].health = 1;
        view.players[0].armor = 0;
        assert!(enrage_change(&view, &catalog, target, 1, 0) < -1e7);
        view.viewer = PlayerId::Two;
        assert!(enrage_change(&view, &catalog, target, 1, 0) > 1e7);
        view.players[0].board[0].silenced = true;
        assert_eq!(enrage_change(&view, &catalog, target, 1, 0), 0.);
    }
    #[test]
    fn conditional_damage_values_public_health_spell_bonus_and_full_width_armor() {
        let catalog = Arc::new(game_content::tgt_conditional_damage().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let game = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 2,
                classes,
                decks: classes.map(|c| {
                    game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap()
                }),
            },
        )
        .unwrap();
        let mut view = game.observe(PlayerId::One);
        let strike = catalog.card(&"EX1_408".into()).unwrap();
        let slam = catalog.card(&"EX1_410".into()).unwrap();
        view.players[0].armor = 300;
        assert_eq!(conditional_damage(&view, &slam.effects[0]), Some(300));
        view.players[1].health = 6;
        view.players[0].health = 13;
        let target = Some(Target::Hero(PlayerId::Two));
        let ordinary = card_effect_score(&view, &catalog, strike, &strike.effects[0], target);
        view.players[0].health = 12;
        assert!(
            card_effect_score(&view, &catalog, strike, &strike.effects[0], target)
                > ordinary + 100_000.
        );
        view.players[0].health = 13;
        view.players[0].spell_damage = 2;
        assert!(
            card_effect_score(&view, &catalog, strike, &strike.effects[0], target)
                > ordinary + 100_000.
        );
        view.players[0].armor = 0;
        assert_eq!(conditional_damage(&view, &slam.effects[0]), Some(0));
    }

    #[test]
    fn slam_values_draw_only_when_original_public_target_survives_including_shield() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_slam().unwrap());
        let mut game = Game::new(catalog.clone(), replay.config).unwrap();
        // Reuse the old legal actions as test setup under the new content.
        // This is not an actual desktop recording of the new rules.
        for step in replay.steps {
            game.apply(step.actor, step.request).unwrap();
        }
        let mut view = game.observe(PlayerId::One);
        let def = catalog.card(&"EX1_391".into()).unwrap();
        let target = Some(Target::Minion(view.players[0].board[0].handle));
        let draw = draw_score(
            &view.players[0],
            1,
            view.players[0].hand_count.saturating_sub(1),
        );
        assert_eq!(
            card_effect_score(&view, &catalog, def, &def.effects[0], target),
            direct_damage_score(&view, 2, target) + draw
        );
        view.players[0].board[0].health = 2;
        assert_eq!(
            card_effect_score(&view, &catalog, def, &def.effects[0], target),
            direct_damage_score(&view, 2, target)
        );
        view.players[0].board[0].divine_shield = true;
        assert_eq!(
            card_effect_score(&view, &catalog, def, &def.effects[0], target),
            direct_damage_score(&view, 2, target) + draw
        );
        view.players[0].deck_count = 0;
        view.players[0].health = 1;
        view.players[0].armor = 0;
        view.players[0].fatigue = 0;
        assert!(card_effect_score(&view, &catalog, def, &def.effects[0], target) < -100_000.);
    }

    #[test]
    fn attack_damage_values_surviving_buff_and_only_spell_damage_bonus() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_rage_buff().unwrap());
        let mut game = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            game.apply(step.actor, step.request).unwrap();
        }
        let mut view = game.observe(PlayerId::One);
        let target = Some(Target::Minion(view.players[0].board[0].handle));
        let inner = catalog.card(&"EX1_607".into()).unwrap();
        let taskmaster = catalog.card(&"EX1_603".into()).unwrap();
        let spell = card_effect_score(&view, &catalog, inner, &inner.effects[0], target);
        let battlecry =
            card_effect_score(&view, &catalog, taskmaster, &taskmaster.effects[0], target);
        assert_eq!(spell, battlecry);
        assert!(spell > 0., "surviving friendly body gains useful attack");
        view.players[0].spell_damage = 2;
        assert_eq!(
            card_effect_score(&view, &catalog, taskmaster, &taskmaster.effects[0], target),
            battlecry
        );
        assert!(
            card_effect_score(&view, &catalog, inner, &inner.effects[0], target) < 0.,
            "spell damage makes this hit lethal, so its buff is not rewarded"
        );
    }
    #[test]
    fn enrage_heuristic_rewards_surviving_damage_and_accounts_for_full_healing() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_enrage().unwrap());
        let mut game = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            game.apply(step.actor, step.request).unwrap();
        }
        // Synthetic public target variants isolate heuristic boundaries, not authority or desktop evidence.
        let mut view = game.observe(PlayerId::One);
        let body = &mut view.players[0].board[0];
        body.card_id = "EX1_414".into();
        body.health = 9;
        body.max_health = 9;
        body.silenced = false;
        body.divine_shield = false;
        let target = Target::Minion(body.handle);
        assert_eq!(enrage_change(&view, &catalog, target, 1, 0), 9.);
        assert_eq!(enrage_change(&view, &catalog, target, 9, 0), 0.);
        view.players[0].board[0].divine_shield = true;
        assert_eq!(enrage_change(&view, &catalog, target, 1, 0), 0.);
        view.players[0].board[0].divine_shield = false;
        view.players[0].board[0].health = 6;
        assert_eq!(enrage_change(&view, &catalog, target, 0, 2), 0.);
        assert_eq!(enrage_change(&view, &catalog, target, 0, 3), -9.);
        view.viewer = PlayerId::Two;
        assert_eq!(enrage_change(&view, &catalog, target, 0, 3), 9.);
        view.players[0].board[0].silenced = true;
        assert_eq!(enrage_change(&view, &catalog, target, 0, 3), 0.);
    }

    #[test]
    fn ice_lance_values_frozen_damage_and_keeps_spell_power_off_freeze_branch() {
        let catalog = Arc::new(game_content::tgt_ice_lance().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let g = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 1,
                classes,
                decks: classes.map(|c| {
                    game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap()
                }),
            },
        )
        .unwrap();
        let mut view = g.observe(PlayerId::One);
        let source = catalog.card(&"CS2_031".into()).unwrap();
        let target = Some(Target::Hero(PlayerId::Two));
        let freeze = card_effect_score(&view, &catalog, source, &source.effects[0], target);
        view.players[0].spell_damage = 5;
        assert_eq!(
            card_effect_score(&view, &catalog, source, &source.effects[0], target),
            freeze
        );
        view.players[1].frozen = true;
        assert_eq!(
            card_effect_score(&view, &catalog, source, &source.effects[0], target),
            direct_damage_score(&view, 9, target)
        );
        view.players[1].health = 9;
        assert!(card_effect_score(&view, &catalog, source, &source.effects[0], target) > 100_000.);
    }

    #[test]
    fn missiles_value_public_spell_power_as_extra_single_hits_and_empty_board_lethal() {
        let catalog = Arc::new(game_content::tgt_arcane_missiles().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let g = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 1,
                classes,
                decks: classes.map(|c| {
                    game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap()
                }),
            },
        )
        .unwrap();
        let mut view = g.observe(PlayerId::One);
        let source = catalog.card(&"EX1_277".into()).unwrap();
        view.players[0].spell_damage = 1;
        assert_eq!(
            card_effect_score(&view, &catalog, source, &source.effects[0], None),
            direct_damage_score(&view, 4, Some(Target::Hero(PlayerId::Two)))
        );
        view.players[1].health = 4;
        assert!(card_effect_score(&view, &catalog, source, &source.effects[0], None) > 100_000.);
        view.players[1].armor = 1;
        assert!(card_effect_score(&view, &catalog, source, &source.effects[0], None) < 100_000.);
    }

    #[test]
    fn cone_scores_same_side_edges_and_survivor_freezing_from_public_board() {
        let e: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-dev-enrage.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(e["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_cone_of_cold().unwrap());
        let mut g = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            g.apply(step.actor, step.request).unwrap();
        }
        let mut view = g.observe(PlayerId::One);
        assert_eq!(view.players[0].board.len(), 3);
        let left = Some(Target::Minion(view.players[0].board[0].handle));
        let center = Some(Target::Minion(view.players[0].board[1].handle));
        assert_eq!(adjacent_targets(&view, left).len(), 2);
        assert_eq!(adjacent_targets(&view, center).len(), 3);
        assert!(adjacent_targets(&view, Some(Target::Hero(PlayerId::One))).is_empty());
        let source = catalog.card(&"EX1_275".into()).unwrap();
        let friendly = card_effect_score(&view, &catalog, source, &source.effects[0], center);
        assert!(friendly < 0.);
        view.viewer = PlayerId::Two;
        assert_eq!(
            card_effect_score(&view, &catalog, source, &source.effects[0], center),
            -friendly
        );
        view.players[1].spell_damage = 2;
        assert_eq!(
            card_effect_score(&view, &catalog, source, &source.effects[0], center),
            cone_score(&view, 3, center)
        );
    }

    #[test]
    fn health_buff_and_silence_value_use_dynamic_max_without_fake_healing() {
        let catalog = Arc::new(game_content::tgt_rampage().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let g = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 1,
                classes,
                decks: classes.map(|c| {
                    game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap()
                }),
            },
        )
        .unwrap();
        let mut view = g.observe(PlayerId::One);
        view.players[0].board.push(MinionView {
            cost_reduction: 0,
            granted_windfury: false,
            copy_at_end: false,
            ancestral_spirits: 0,
            temporary_control: Vec::new(),
            cost_increase: 0,
            original_owner: None,
            nightmare_casters: Vec::new(),
            corruption_casters: Vec::new(),
            granted_divine_shield: false,
            wisdom_casters: Vec::new(),
            marked_attack_bonus: None,
            marked_attack_reduction: None,
            forest_deathrattles: 0,
            expires_this_turn: false,
            minimum_health_one: false,
            granted_charge: false,
            granted_taunt: false,
            control_changed_this_turn: false,
            handle: EntityHandle(100),
            card_id: "EX1_393".into(),
            name: "Amani".into(),
            attack: 8,
            temporary_attack_bonus: 0,
            immune_this_turn: false,
            set_max_health: None,
            marked_health_bonus: None,
            marked_health_reduction: None,
            aura_attack_bonus: 0,
            aura_health_bonus: 0,
            health: 5,
            max_health: 6,
            taunt: false,
            windfury: false,
            stealth: false,
            concealed_until: None,
            elusive: false,
            spell_damage: 0,
            divine_shield: false,
            frozen: false,
            attacks_used: 0,
            summoning_sick: false,
            summoned_this_turn: false,
            silenced: false,
            can_attack: true,
            poisonous: false,
            play_order: 1,
        });
        let target = Some(Target::Minion(EntityHandle(100)));
        assert_eq!(
            effect_score(
                &view,
                &EffectOp::BuffDamagedMinion {
                    attack: 3,
                    health: 3
                },
                target
            ),
            7.5
        );
        assert_eq!(
            enrage_change(&view, &catalog, Target::Minion(EntityHandle(100)), 0, 1),
            -4.5
        );
        assert_eq!(
            silence_stat_value(&view, &catalog, &EffectOp::Silence, target),
            -11.
        );
        view.players[0].board[0].health = 2;
        assert_eq!(
            silence_stat_value(&view, &catalog, &EffectOp::Silence, target),
            -9.
        );
        view.viewer = PlayerId::Two;
        assert_eq!(
            effect_score(
                &view,
                &EffectOp::BuffDamagedMinion {
                    attack: 3,
                    health: 3
                },
                target
            ),
            -7.5
        );
        assert_eq!(
            silence_stat_value(&view, &catalog, &EffectOp::Silence, target),
            9.
        );
    }

    #[test]
    fn gorehowl_public_weapon_potential_decreases_with_attack_and_preserves_durability_draw_value()
    {
        let catalog = Arc::new(game_content::tgt_gorehowl().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let g = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 1,
                classes,
                decks: classes.map(|c| {
                    game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap()
                }),
            },
        )
        .unwrap();
        let mut view = g.observe(PlayerId::One);
        assert!(
            weapon_units(&catalog, &"EX1_411".into(), 7, 1)
                > weapon_units(&catalog, &"EX1_411".into(), 6, 1)
        );
        assert_eq!(weapon_units(&catalog, &"EX1_411".into(), 0, 1), 0.);
        assert_eq!(weapon_units(&catalog, &"CS2_106".into(), 3, 2), 6.);
        view.players[1].weapon = Some(WeaponView {
            upgrades: 0,
            attack_deficit: 0,
            card_id: "EX1_411".into(),
            attack: 6,
            durability: 1,
            play_order: 1,
        });
        assert!(weapon_removal_bonus(&view, &catalog, &EffectOp::DestroyOpposingWeapon) > 0.);
        let source = catalog.card(&"EX1_558".into()).unwrap();
        assert_eq!(
            card_effect_score(&view, &catalog, source, &source.effects[0], None),
            6. * 0.8
                + draw_score(
                    &view.players[0],
                    1,
                    view.players[0].hand_count.saturating_sub(1)
                )
        );
    }

    #[test]
    fn automatic_weapon_break_scores_only_the_enemy_remaining_weapon() {
        let catalog = Arc::new(game_content::tgt_weapon_break().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let game = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 1,
                classes,
                decks,
            },
        )
        .unwrap();
        let def = catalog.card(&"EX1_066".into()).unwrap();
        for viewer in PlayerId::ALL {
            let mut view = game.observe(viewer);
            assert_eq!(
                card_effect_score(&view, &catalog, def, &def.effects[0], None),
                0.
            );
            view.players[viewer.index()].weapon = Some(WeaponView {
                upgrades: 0,
                attack_deficit: 0,
                card_id: "CS2_106".into(),
                attack: 3,
                durability: 2,
                play_order: 0,
            });
            assert_eq!(
                card_effect_score(&view, &catalog, def, &def.effects[0], None),
                0.
            );
            view.players[viewer.other().index()].weapon = Some(WeaponView {
                upgrades: 0,
                attack_deficit: 0,
                card_id: "CS2_106".into(),
                attack: 3,
                durability: 1,
                play_order: 0,
            });
            let spent = card_effect_score(&view, &catalog, def, &def.effects[0], None);
            assert!(spent > 0.);
            view.players[viewer.other().index()]
                .weapon
                .as_mut()
                .unwrap()
                .durability = 2;
            assert_eq!(
                card_effect_score(&view, &catalog, def, &def.effects[0], None),
                spent * 2.
            );
        }
    }

    #[test]
    fn weapon_draw_scores_captured_durability_and_fatal_fatigue() {
        let catalog = Arc::new(game_content::tgt_weapon_draw().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let game = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 1,
                classes,
                decks,
            },
        )
        .unwrap();
        let def = catalog.card(&"EX1_558".into()).unwrap();
        for viewer in PlayerId::ALL {
            let mut view = game.observe(viewer);
            let score = |view: &PlayerObservation| {
                card_effect_score(view, &catalog, def, &def.effects[0], None)
            };
            assert_eq!(score(&view), 0.);
            view.players[viewer.other().index()].weapon = Some(WeaponView {
                upgrades: 0,
                attack_deficit: 0,
                card_id: "CS2_106".into(),
                attack: 3,
                durability: 1,
                play_order: 0,
            });
            let used = score(&view);
            assert!(used > 0.);
            view.players[viewer.other().index()]
                .weapon
                .as_mut()
                .unwrap()
                .durability = 2;
            assert!(score(&view) > used);
            view.players[viewer.index()].deck_count = 0;
            view.players[viewer.index()].fatigue = 10;
            view.players[viewer.index()].health = 3;
            view.players[viewer.index()].armor = 0;
            assert!(score(&view) <= -9e7);
            view.players[viewer.index()].health = 20;
            view.players[viewer.index()].fatigue = 0;
            assert!(score(&view) > 0.);
        }
    }

    #[test]
    fn start_turn_neutrals_have_nonzero_expected_value_without_faking_rules() {
        let catalog = Arc::new(game_content::classic_classes().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let game = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 69,
                classes,
                decks,
            },
        )
        .unwrap();
        let mut view = game.observe(PlayerId::One);
        for id in ["EX1_102", "EX1_557", "NEW1_021"] {
            let def = catalog.card(&id.into()).unwrap();
            assert!(start_of_turn_value(&view, PlayerId::One, &def.start_of_turn, &catalog) > 0.);
        }
        let nat = catalog.card(&"EX1_557".into()).unwrap();
        view.players[0].deck_count = 0;
        view.players[0].fatigue = 10;
        view.players[0].health = 1;
        assert!(start_of_turn_value(&view, PlayerId::One, &nat.start_of_turn, &catalog) < 0.);
    }

    #[test]
    fn deathrattles_add_value_to_minion_scores() {
        let catalog = Arc::new(game_content::tgt_deathrattle().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let game = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 1,
                classes,
                decks,
            },
        )
        .unwrap();
        let view = game.observe(PlayerId::One);
        let gnome = catalog.card(&"EX1_029".into()).unwrap();
        let hoarder = catalog.card(&"EX1_096".into()).unwrap();
        for viewer in PlayerId::ALL {
            let own = game.observe(viewer);
            assert!(deathrattle_value(&own, viewer, &gnome.deathrattle, &catalog) > 2.);
            assert!(deathrattle_value(&own, viewer, &hoarder.deathrattle, &catalog) > 0.);
        }
        assert!(
            deathrattle_value(&view, PlayerId::One, &gnome.deathrattle, &catalog)
                > deathrattle_value(&view, PlayerId::One, &[], &catalog)
        );
    }

    #[test]
    fn the_revival_trigger_is_worth_the_public_deaths_of_this_turn() {
        let catalog = Arc::new(game_content::tgt_resurrect().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let game = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 4,
                classes,
                decks,
            },
        )
        .unwrap();
        let kel = catalog.card(&"FP1_013".into()).unwrap();
        let mut view = game.observe(PlayerId::One);
        let baseline = end_of_turn_value(&view, PlayerId::One, &kel.end_of_turn, &catalog);
        assert!(baseline > 0., "the repeatable trigger keeps a baseline");
        view.death_log.push(game_model::DeathRecordView {
            card: "CS2_120".into(),
            owner: PlayerId::One,
            turn: view.turn,
        });
        let own = end_of_turn_value(&view, PlayerId::One, &kel.end_of_turn, &catalog);
        assert!(
            own > baseline,
            "our own death raises the value of reviving it"
        );
        // The opponent's trigger ignores our death and only values their own.
        assert_eq!(
            end_of_turn_value(&view, PlayerId::Two, &kel.end_of_turn, &catalog),
            baseline
        );
        view.death_log.push(game_model::DeathRecordView {
            card: "GVG_114".into(),
            owner: PlayerId::Two,
            turn: view.turn,
        });
        assert!(
            end_of_turn_value(&view, PlayerId::Two, &kel.end_of_turn, &catalog) > baseline,
            "their own death feeds their trigger"
        );
        assert_eq!(
            end_of_turn_value(&view, PlayerId::One, &kel.end_of_turn, &catalog),
            own,
            "a death of an earlier turn or of the other side changes nothing"
        );
    }

    #[test]
    fn the_conditional_pair_body_scores_only_once_its_partner_died() {
        let catalog = Arc::new(game_content::tgt_pair().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let game = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 3,
                classes,
                decks,
            },
        )
        .unwrap();
        let stalagg = catalog.card(&"FP1_014".into()).unwrap();
        assert_eq!(stalagg.deathrattle.len(), 1);
        let mut view = game.observe(PlayerId::One);
        assert!(view.died_this_game.is_empty());
        assert_eq!(
            deathrattle_value(&view, PlayerId::One, &stalagg.deathrattle, &catalog),
            0.,
            "an unmet condition is worth nothing"
        );
        view.died_this_game.push("FP1_015".into());
        assert!(
            deathrattle_value(&view, PlayerId::One, &stalagg.deathrattle, &catalog) > 20.,
            "an 11/11 body is worth its stats once Feugen is in the public death list"
        );
    }

    #[test]
    fn summon_deathrattles_are_worth_their_token_body() {
        for catalog in [
            game_content::tgt_summon().unwrap(),
            game_content::tgt_summon2().unwrap(),
        ] {
            let catalog = Arc::new(catalog);
            let classes = [Class::Mage, Class::Warrior];
            let decks = classes
                .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
            let game = Game::new(
                catalog.clone(),
                GameConfig {
                    seed: 1,
                    classes,
                    decks,
                },
            )
            .unwrap();
            let view = game.observe(PlayerId::One);
            let golem = catalog.card(&"EX1_556".into()).unwrap();
            let creeper = catalog.card(&"FP1_002".into()).unwrap();
            let belcher = catalog.card(&"FP1_012".into()).unwrap();
            assert!(deathrattle_value(&view, PlayerId::One, &golem.deathrattle, &catalog) > 3.);
            assert!(
                deathrattle_value(&view, PlayerId::One, &creeper.deathrattle, &catalog)
                    > deathrattle_value(&view, PlayerId::One, &golem.deathrattle, &catalog)
            );
            assert!(deathrattle_value(&view, PlayerId::One, &belcher.deathrattle, &catalog) > 0.);
            if let Some(cairne) = catalog.card(&"EX1_110".into()) {
                let cairne_value =
                    deathrattle_value(&view, PlayerId::One, &cairne.deathrattle, &catalog);
                assert!(cairne_value > 0., "Cairne's 4/5 token must be valued");
                let egg = catalog.card(&"FP1_007".into()).unwrap();
                assert!(
                    deathrattle_value(&view, PlayerId::One, &egg.deathrattle, &catalog) > 0.,
                    "a zero-attack egg still hatches a 4/4"
                );
            }
        }
    }

    #[test]
    fn poison_trade_scores_respect_shields_retaliation_and_normal_hero_damage() {
        let catalog = Arc::new(game_content::tgt_poisonous().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let game = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 1,
                classes,
                decks,
            },
        )
        .unwrap();
        let unit = |handle, id: &str, attack, health, poisonous, taunt| MinionView {
            cost_reduction: 0,
            granted_windfury: false,
            copy_at_end: false,
            ancestral_spirits: 0,
            temporary_control: Vec::new(),
            cost_increase: 0,
            original_owner: None,
            nightmare_casters: Vec::new(),
            corruption_casters: Vec::new(),
            granted_divine_shield: false,
            wisdom_casters: Vec::new(),
            marked_attack_bonus: None,
            marked_attack_reduction: None,
            forest_deathrattles: 0,
            expires_this_turn: false,
            minimum_health_one: false,
            granted_charge: false,
            granted_taunt: false,
            control_changed_this_turn: false,
            handle: EntityHandle(handle),
            card_id: id.into(),
            name: "test".into(),
            attack,
            temporary_attack_bonus: 0,
            immune_this_turn: false,
            set_max_health: None,
            marked_health_bonus: None,
            marked_health_reduction: None,
            aura_attack_bonus: 0,
            aura_health_bonus: 0,
            health,
            max_health: health as u32,
            poisonous,
            play_order: 0,
            taunt,
            spell_damage: 0,
            elusive: false,
            windfury: false,
            stealth: false,
            concealed_until: None,
            divine_shield: false,
            silenced: false,
            frozen: false,
            attacks_used: 0,
            summoned_this_turn: false,
            summoning_sick: false,
            can_attack: true,
        };
        let mut view = game.observe(PlayerId::One);
        view.players[0].board = vec![unit(100, "EX1_170", 2, 3, true, false)];
        view.players[1].board = vec![unit(200, "EX1_032", 4, 5, false, true)];
        let action = Action::Attack {
            attacker: Target::Minion(EntityHandle(100)),
            defender: Target::Minion(EntityHandle(200)),
        };
        let poison_trade = score(&view, &catalog, &action);
        assert!(poison_trade > 0.);
        view.players[0].board[0].poisonous = false;
        assert!(score(&view, &catalog, &action) < 0.);
        view.players[0].board[0].poisonous = true;
        view.players[1].board[0].divine_shield = true;
        assert!(score(&view, &catalog, &action) < poison_trade);
        view.players.swap(0, 1);
        view.players[0].board[0].divine_shield = false;
        let action = Action::Attack {
            attacker: Target::Minion(EntityHandle(200)),
            defender: Target::Minion(EntityHandle(100)),
        };
        let poisonous_retaliation = score(&view, &catalog, &action);
        view.players[1].board[0].poisonous = false;
        assert!(score(&view, &catalog, &action) > poisonous_retaliation);
        view.players[1].board[0].poisonous = true;
        view.players[0].board[0].divine_shield = true;
        assert!(score(&view, &catalog, &action) > poisonous_retaliation);
        view.viewer = PlayerId::Two;
        let action = Action::Attack {
            attacker: Target::Minion(EntityHandle(100)),
            defender: Target::Hero(PlayerId::One),
        };
        let poisoned_face = score(&view, &catalog, &action);
        view.players[1].board[0].poisonous = false;
        assert_eq!(score(&view, &catalog, &action), poisoned_face);
    }

    #[test]
    fn drawing_scores_real_fatigue_armor_and_space_freed_by_the_played_card() {
        let catalog = Arc::new(game_content::classic_slice().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes.map(|c| game_content::fixed_deck(c).unwrap());
        let game = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 1,
                classes,
                decks,
            },
        )
        .unwrap();
        let draw = EffectOp::Draw { count: 2 };
        let def = catalog.card(&"CS2_023".into()).unwrap();
        for viewer in PlayerId::ALL {
            let mut view = game.observe(viewer);
            let own = viewer.index();
            view.players[own].deck_count = 0;
            view.players[own].fatigue = 3;
            view.players[own].health = 9;
            view.players[own].armor = 0;
            assert!(effect_score(&view, &draw, None) <= -1e8); // 4 + 5 is lethal.
            view.players[own].armor = 1;
            assert_eq!(effect_score(&view, &draw, None), -9. * 1.4);
            view.players[own].deck_count = 1;
            assert_eq!(effect_score(&view, &draw, None), 2.5 - 4. * 1.4);
            view.players[own].deck_count = 30;
            view.players[own].hand_count = 10;
            assert_eq!(effect_score(&view, &draw, None), -2.);
            assert_eq!(card_effect_score(&view, &catalog, def, &draw, None), 1.5);
            view.players[own].hand_count = 9;
            assert_eq!(card_effect_score(&view, &catalog, def, &draw, None), 5.);
        }
    }

    #[test]
    fn automatic_opponent_damage_is_scored_without_a_user_target_and_battlecries_ignore_spell_bonus(
    ) {
        let catalog = Arc::new(game_content::classic_battlecry().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let g = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 1,
                classes,
                decks,
            },
        )
        .unwrap();
        let card = catalog.card(&"EX1_593".into()).unwrap();
        for viewer in PlayerId::ALL {
            let mut view = g.observe(viewer);
            view.players[viewer.other().index()].health = 20;
            let expected = effect_score(
                &view,
                &EffectOp::Damage {
                    amount: 3,
                    target: EffectTarget::Chosen,
                },
                Some(Target::Hero(viewer.other())),
            );
            assert!(expected > 0.);
            assert_eq!(
                card_effect_score(&view, &catalog, card, &card.effects[0], None),
                expected
            );
            view.players[viewer.index()].spell_damage = 4;
            assert_eq!(
                card_effect_score(&view, &catalog, card, &card.effects[0], None),
                expected
            );
            view.players[viewer.other().index()].health = 3;
            assert!(card_effect_score(&view, &catalog, card, &card.effects[0], None) > expected);
        }
    }
    #[test]
    fn batch_heuristic_counts_friendly_damage_and_enemy_only_scope() {
        let catalog = Arc::new(game_content::classic_batch().unwrap());
        let g = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 1,
                classes: [Class::Mage, Class::Warrior],
                decks: [
                    game_content::fixed_deck_for(&catalog.identity().release_id, Class::Mage)
                        .unwrap(),
                    game_content::fixed_deck_for(&catalog.identity().release_id, Class::Warrior)
                        .unwrap(),
                ],
            },
        )
        .unwrap();
        let mut view = g.observe(PlayerId::One);
        view.players[0].board = vec![MinionView {
            cost_reduction: 0,
            granted_windfury: false,
            copy_at_end: false,
            ancestral_spirits: 0,
            temporary_control: Vec::new(),
            cost_increase: 0,
            original_owner: None,
            nightmare_casters: Vec::new(),
            corruption_casters: Vec::new(),
            granted_divine_shield: false,
            wisdom_casters: Vec::new(),
            marked_attack_bonus: None,
            marked_attack_reduction: None,
            forest_deathrattles: 0,
            expires_this_turn: false,
            minimum_health_one: false,
            granted_charge: false,
            granted_taunt: false,
            control_changed_this_turn: false,
            poisonous: false,
            play_order: 0,
            spell_damage: 0,
            stealth: false,
            concealed_until: None,
            elusive: false,
            windfury: false,
            summoned_this_turn: false,
            silenced: false,
            frozen: false,
            attacks_used: 0,
            summoning_sick: false,
            divine_shield: false,
            handle: EntityHandle(1),
            card_id: "CS2_182".into(),
            name: "Yeti".into(),
            attack: 4,
            temporary_attack_bonus: 0,
            immune_this_turn: false,
            set_max_health: None,
            marked_health_bonus: None,
            marked_health_reduction: None,
            aura_attack_bonus: 0,
            aura_health_bonus: 0,
            health: 1,
            max_health: 5,
            taunt: false,
            can_attack: true,
        }];
        view.players[1].board = vec![MinionView {
            cost_reduction: 0,
            granted_windfury: false,
            copy_at_end: false,
            ancestral_spirits: 0,
            temporary_control: Vec::new(),
            cost_increase: 0,
            original_owner: None,
            nightmare_casters: Vec::new(),
            corruption_casters: Vec::new(),
            granted_divine_shield: false,
            wisdom_casters: Vec::new(),
            marked_attack_bonus: None,
            marked_attack_reduction: None,
            forest_deathrattles: 0,
            expires_this_turn: false,
            minimum_health_one: false,
            granted_charge: false,
            granted_taunt: false,
            control_changed_this_turn: false,
            poisonous: false,
            play_order: 0,
            spell_damage: 0,
            stealth: false,
            concealed_until: None,
            elusive: false,
            windfury: false,
            summoned_this_turn: false,
            silenced: false,
            frozen: false,
            attacks_used: 0,
            summoning_sick: false,
            divine_shield: false,
            handle: EntityHandle(2),
            card_id: "CS2_173".into(),
            name: "Bluegill".into(),
            attack: 2,
            temporary_attack_bonus: 0,
            immune_this_turn: false,
            set_max_health: None,
            marked_health_bonus: None,
            marked_health_reduction: None,
            aura_attack_bonus: 0,
            aura_health_bonus: 0,
            health: 1,
            max_health: 1,
            taunt: false,
            can_attack: true,
        }];
        let enemy = effect_score(
            &view,
            &EffectOp::DamageMinions {
                amount: 1,
                scope: MinionScope::Enemy,
            },
            None,
        );
        let all = effect_score(
            &view,
            &EffectOp::DamageMinions {
                amount: 1,
                scope: MinionScope::All,
            },
            None,
        );
        assert!(enemy > 0.);
        assert!(all < enemy);
        assert!(
            all < 0.,
            "killing a valuable friendly minion can outweigh the enemy kill"
        );
        let direct = EffectOp::Damage {
            amount: 6,
            target: EffectTarget::Chosen,
        };
        let target = Some(Target::Minion(EntityHandle(2)));
        let kill = effect_score(&view, &direct, target);
        view.players[1].board[0].divine_shield = true;
        assert!(
            effect_score(&view, &direct, target) < kill,
            "breaking shield is not a lethal hit"
        );
    }
    #[test]
    fn hundred_fair_agent_matches_terminate_and_cancel_is_respected() {
        let catalog = Arc::new(game_content::classic_slice().unwrap());
        let cancel = AtomicBool::new(false);
        for seed in 0..100 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes: [Class::Mage, Class::Warrior],
                    decks: [
                        game_content::fixed_deck(Class::Mage).unwrap(),
                        game_content::fixed_deck(Class::Warrior).unwrap(),
                    ],
                },
            )
            .unwrap();
            let mut agent = HeuristicAgent;
            for _ in 0..3000 {
                if g.outcome().is_some() {
                    break;
                }
                let p = if g.phase() == Phase::Mulligan {
                    PlayerId::ALL
                        .into_iter()
                        .find(|p| {
                            g.legal_actions(*p)
                                .iter()
                                .any(|a| matches!(a.action, Action::Mulligan { .. }))
                        })
                        .unwrap()
                } else {
                    g.active_player()
                };
                let view = g.observe(p);
                let id = agent
                    .choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 20_000,
                            cancelled: &cancel,
                        },
                    )
                    .unwrap();
                let action = view
                    .legal_actions
                    .iter()
                    .find(|a| a.action_id == id)
                    .unwrap()
                    .action
                    .clone();
                g.apply(
                    p,
                    ActionRequest {
                        expected_revision: view.revision,
                        action,
                    },
                )
                .unwrap();
            }
            assert!(g.outcome().is_some(), "seed {seed}");
        }
        cancel.store(true, Ordering::Relaxed);
        // Empty and cancelled views cannot fabricate a choice.
        let mut agent = HeuristicAgent;
        let g = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 0,
                classes: [Class::Mage, Class::Warrior],
                decks: [
                    game_content::fixed_deck(Class::Mage).unwrap(),
                    game_content::fixed_deck(Class::Warrior).unwrap(),
                ],
            },
        )
        .unwrap();
        assert_eq!(
            agent.choose(
                &g.observe(PlayerId::One),
                &catalog,
                &SearchBudget {
                    max_candidates: 100,
                    cancelled: &cancel
                }
            ),
            None
        );
    }
}
