//! Bounded public-observation estimates for ability118; the engine alone settles effects.
use super::*;

pub(super) fn enabled(catalog: &ContentCatalog) -> bool {
    catalog.identity().ruleset_id == "classic-slice-rules-v109"
}
fn sign(view: &PlayerObservation, owner: PlayerId) -> f64 {
    if owner == view.viewer {
        1.
    } else {
        -1.
    }
}
fn minion(view: &PlayerObservation, target: Option<Target>) -> Option<(PlayerId, &MinionView)> {
    let Some(Target::Minion(h)) = target else {
        return None;
    };
    locate_minion(view, h)
}
fn ready(catalog: &ContentCatalog, m: &MinionView) -> bool {
    let charge = m.granted_charge
        || (!m.silenced
            && catalog
                .card(&m.card_id)
                .is_some_and(|d| d.keywords.contains(&Keyword::Charge)));
    !m.frozen
        && (!m.summoning_sick || charge || m.can_attack)
        && catalog
            .card(&m.card_id)
            .is_some_and(|d| attack_value_factor(d, m.silenced) == 1.)
}
fn hero_swings(catalog: &ContentCatalog, p: &PlayerView) -> u8 {
    let allowance: u8 = if p
        .weapon
        .as_ref()
        .and_then(|w| catalog.card(&w.card_id))
        .is_some_and(|d| d.keywords.contains(&Keyword::Windfury))
    {
        2
    } else {
        1
    };
    if p.frozen {
        0
    } else {
        allowance
            .saturating_sub(p.hero_attacks_used)
            .min(p.weapon.as_ref().map_or(1, |w| w.durability))
    }
}
fn attack_bonus(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    target: Target,
    gain: u32,
) -> f64 {
    let (owner, swings) = match target {
        Target::Hero(p) => (p, hero_swings(catalog, &view.players[p.index()])),
        Target::Minion(h) => {
            let Some((p, m)) = locate_minion(view, h) else {
                return 0.;
            };
            let allowance: u8 = if m.windfury { 2 } else { 1 };
            (
                p,
                if ready(catalog, m) {
                    allowance.saturating_sub(m.attacks_used)
                } else {
                    0
                },
            )
        }
    };
    let enemy = &view.players[owner.other().index()];
    let current = character(view, target).2;
    let damage = current
        .saturating_add(gain)
        .saturating_mul(u32::from(swings));
    if swings > 0
        && !enemy.board.iter().any(|m| m.taunt && !m.stealth)
        && i64::from(damage) >= i64::from(enemy.health) + i64::from(enemy.armor)
    {
        return 1e6 * sign(view, owner);
    }
    f64::from(gain) * f64::from(swings) * 1.5 * sign(view, owner)
}
pub(super) fn action_value(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    def: &CardDef,
) -> f64 {
    if !enabled(catalog) {
        return 0.;
    }
    let own = &view.players[view.viewer.index()];
    let cap = own.max_mana.saturating_add(1).min(10);
    let marginal = own
        .overload_pending
        .saturating_add(def.overload)
        .min(cap)
        .saturating_sub(own.overload_pending.min(cap));
    let triggers: f64 = if def.overload > 0 {
        own.board
            .iter()
            .filter(|m| !m.silenced)
            .filter_map(|m| catalog.card(&m.card_id))
            .map(|d| f64::from(d.overload_play_stats) * 2.5)
            .sum()
    } else {
        0.
    };
    let future = if def.overload_play_stats > 0 {
        f64::from(def.overload_play_stats) * 1.5
    } else {
        0.
    };
    // Locked crystals have already reduced current mana; pending is a future cost.
    let weapon = if def.kind == CardKind::Weapon
        && def.keywords.contains(&Keyword::Windfury)
        && !own.frozen
        && own.hero_attacks_used < 2
    {
        f64::from(def.attack) * 1.2
    } else {
        0.
    };
    triggers + future + weapon - f64::from(marginal) * 1.4
}
pub(super) fn pending_value(catalog: &ContentCatalog, p: &PlayerView) -> f64 {
    if enabled(catalog) {
        -f64::from(p.overload_pending.min(p.max_mana.saturating_add(1).min(10))) * 1.1
    } else {
        0.
    }
}
pub(super) fn board_value(catalog: &ContentCatalog, m: &MinionView) -> f64 {
    if !enabled(catalog) {
        return 0.;
    }
    let base = catalog
        .card(&m.card_id)
        .map_or(0., |d| f64::from(d.attack) * 1.5 + f64::from(d.health));
    base * f64::from(m.ancestral_spirits.min(3)) * 0.55
        + if !m.silenced {
            catalog
                .card(&m.card_id)
                .map_or(0., |d| f64::from(d.overload_play_stats) * 1.5)
        } else {
            0.
        }
}
pub(super) fn card_value(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    def: &CardDef,
    effect: &EffectOp,
    target: Option<Target>,
) -> Option<f64> {
    if !enabled(catalog) {
        return None;
    }
    let me = view.viewer;
    let own = &view.players[me.index()];
    let enemy = &view.players[me.other().index()];
    let damage = |base: u8| priest::damage_amount(view, catalog, def.kind, u32::from(base));
    Some(match effect {
        EffectOp::DamageEnemyCharacterAndFreeze { amount } => {
            let n = damage(*amount);
            let hit = direct_damage_score(view, n, target);
            let surviving = target.is_some_and(|t| {
                let (_, hp, _, _) = character(view, t);
                i64::from(hp) > i64::from(n)
            });
            hit + if surviving {
                effect_score(
                    view,
                    &EffectOp::Freeze {
                        target: EffectTarget::Chosen,
                    },
                    target,
                )
            } else {
                0.
            }
        }
        EffectOp::AncestralSpirit => minion(view, target).map_or(-1e9, |(p, m)| {
            if m.ancestral_spirits == u8::MAX {
                return 0.;
            }
            let body = catalog
                .card(&m.card_id)
                .map_or(0., |d| f64::from(d.attack) * 1.5 + f64::from(d.health));
            body * 0.65 / (1. + f64::from(m.ancestral_spirits) * 0.35) * sign(view, p)
        }),
        EffectOp::GrantWindfury { .. } => minion(view, target).map_or(0., |(p, m)| {
            if m.windfury {
                return 0.;
            }
            let opponent = &view.players[p.other().index()];
            let swings = if ready(catalog, m) {
                2u8.saturating_sub(m.attacks_used)
            } else {
                0
            };
            let lethal = swings > 0
                && !opponent
                    .board
                    .iter()
                    .any(|body| body.taunt && !body.stealth)
                && i64::from(m.attack) * i64::from(swings)
                    >= i64::from(opponent.health) + i64::from(opponent.armor);
            // One additional attack, not a refresh of all spent attacks.
            (f64::from(m.attack) * 0.9
                + if lethal {
                    1e6
                } else if swings > 0 {
                    f64::from(m.attack) * 1.5
                } else {
                    0.
                })
                * sign(view, p)
        }),
        EffectOp::HealFullAndTaunt => minion(view, target).map_or(-1e9, |(p, m)| {
            priest::heal_value(
                view,
                catalog,
                me,
                def.kind,
                m.max_health,
                Target::Minion(m.handle),
            ) + if m.taunt { 0. } else { 1.5 * sign(view, p) }
        }),
        EffectOp::BuffFriendlyCharacterThisTurn { attack } => {
            target.map_or(0., |t| attack_bonus(view, catalog, t, u32::from(*attack)))
        }
        EffectOp::BuffFriendlyMinionsThisTurn { attack } => {
            let total: u64 = own
                .board
                .iter()
                .filter(|m| ready(catalog, m))
                .map(|m| {
                    let allowance: u8 = if m.windfury { 2 } else { 1 };
                    u64::from(m.attack.saturating_add(u32::from(*attack)))
                        * u64::from(allowance.saturating_sub(m.attacks_used))
                })
                .sum();
            if !enemy.board.iter().any(|m| m.taunt && !m.stealth)
                && total > 0
                && i128::from(total) >= i128::from(enemy.health) + i128::from(enemy.armor)
            {
                1e6
            } else {
                own.board
                    .iter()
                    .map(|m| {
                        attack_bonus(view, catalog, Target::Minion(m.handle), u32::from(*attack))
                    })
                    .sum()
            }
        }
        EffectOp::DrawWithCostReduction { amount } => {
            let draw = draw_score(own, 1, own.hand_count.saturating_sub(1));
            if own.deck_count == 0 {
                draw
            } else {
                // Public catalog expectation, never the actual next card or deck order.
                let choices: Vec<_> = catalog
                    .cards()
                    .values()
                    .filter(|d| {
                        d.collectible
                            && !matches!(d.kind, CardKind::Hero | CardKind::HeroPower)
                            && (d.class == own.class || d.class == Class::Neutral)
                    })
                    .collect();
                let discount = if choices.is_empty() {
                    0.
                } else {
                    choices
                        .iter()
                        .map(|d| f64::from(d.cost.min(*amount)))
                        .sum::<f64>()
                        / choices.len() as f64
                };
                draw + discount * 0.65
            }
        }
        EffectOp::BuffFriendlyTotemsHealth { health } => {
            own.board
                .iter()
                .filter(|m| {
                    catalog
                        .card(&m.card_id)
                        .is_some_and(|d| d.race == Some(Race::Totem))
                })
                .count() as f64
                * f64::from(*health)
                * 1.1
        }
        EffectOp::SilenceThenDamage { amount } => {
            let Some((_, m)) = minion(view, target) else {
                return Some(-1e9);
            };
            let mut estimate = view.clone();
            // This is only a ranking approximation. Search applies the real Action to engine.
            if let Some(base) = catalog.card(&m.card_id) {
                for player in &mut estimate.players {
                    if let Some(body) = player.board.iter_mut().find(|body| body.handle == m.handle)
                    {
                        body.divine_shield = false;
                        body.minimum_health_one = false;
                        body.health = body.health.min(i32::from(base.health));
                    }
                }
            }
            effect_score(view, &EffectOp::Silence, target)
                + silence_stat_value(view, catalog, &EffectOp::Silence, target)
                + direct_damage_score(&estimate, damage(*amount), target)
        }
        EffectOp::DamageRandomEnemyMinions { amount, count } => {
            if enemy.board.is_empty() {
                0.
            } else {
                enemy
                    .board
                    .iter()
                    .map(|m| {
                        direct_damage_score(view, damage(*amount), Some(Target::Minion(m.handle)))
                    })
                    .sum::<f64>()
                    * usize::from(*count).min(enemy.board.len()) as f64
                    / enemy.board.len() as f64
            }
        }
        EffectOp::DamageRandomRangeEnemyMinions { min, max } => enemy
            .board
            .iter()
            .map(|m| {
                // Independent uniform integer outcomes per target; averaging is not certainty.
                let sum: f64 = (*min..=*max)
                    .map(|n| direct_damage_score(view, damage(n), Some(Target::Minion(m.handle))))
                    .sum();
                sum / (f64::from(*max) - f64::from(*min) + 1.)
            })
            .sum(),
        _ => return None,
    })
}
