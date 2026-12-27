//! v108 public estimates, not a second rules engine. Never inspect hidden zones.
use super::*;

pub(super) fn enabled(catalog: &ContentCatalog) -> bool {
    matches!(
        catalog.identity().ruleset_id.as_str(),
        "classic-slice-rules-v108" | "classic-slice-rules-v109"
    )
}
fn sign(view: &PlayerObservation, owner: PlayerId) -> f64 {
    if owner == view.viewer {
        1.
    } else {
        -1.
    }
}
fn minion(view: &PlayerObservation, target: Option<Target>) -> Option<(PlayerId, &MinionView)> {
    let Target::Minion(handle) = target? else {
        return None;
    };
    locate_minion(view, handle)
}
fn hit(view: &PlayerObservation, amount: u32, target: Option<Target>) -> f64 {
    if let Some(Target::Hero(p)) = target {
        if view.players[p.index()].immune {
            return 0.;
        }
    }
    if minion(view, target).is_some_and(|(_, m)| m.immune_this_turn) {
        return 0.;
    }
    if let Some((owner, m)) = minion(view, target) {
        if m.divine_shield && amount > 0 {
            return -sign(view, owner) * (2. + f64::from(m.attack) * 0.35);
        }
    }
    direct_damage_score(view, amount, target)
}
fn kills(view: &PlayerObservation, amount: u32, target: Option<Target>) -> bool {
    match target {
        Some(Target::Hero(p)) => {
            let p = &view.players[p.index()];
            !p.immune && i64::from(amount) >= i64::from(p.health) + i64::from(p.armor)
        }
        _ => minion(view, target).is_some_and(|(_, m)| {
            !m.divine_shield
                && !m.immune_this_turn
                && !m.minimum_health_one
                && i64::from(amount) >= i64::from(m.health)
        }),
    }
}
fn removal(view: &PlayerObservation, catalog: &ContentCatalog, target: Option<Target>) -> f64 {
    match target {
        Some(Target::Hero(p)) => {
            if p == view.viewer {
                -1e9
            } else {
                1e6
            }
        }
        Some(t @ Target::Minion(_)) => {
            let Some((owner, m)) = minion(view, target) else {
                return -1e9;
            };
            // A direct destroy ignores shields. Public rattles still belong to the victim's owner.
            -sign(view, owner)
                * (character(view, t).3 - visible_rattle_value(view, owner, m, catalog))
        }
        None => -1e9,
    }
}
fn attack_gain(view: &PlayerObservation, m: &MinionView, gain: u32) -> f64 {
    let enemy = &view.players[view.viewer.other().index()];
    if m.can_attack
        && !enemy.board.iter().any(|m| m.taunt && !m.stealth)
        && !enemy.immune
        && i64::from(m.attack.saturating_add(gain))
            >= i64::from(enemy.health) + i64::from(enemy.armor)
    {
        1e6
    } else {
        f64::from(gain) * if m.can_attack { 1.8 } else { 1.2 }
    }
}
fn discard(view: &PlayerObservation, source: &CardDef, count: u8) -> f64 {
    let mut paid = false;
    let values: Vec<_> = view
        .hand
        .iter()
        .filter_map(|card| {
            // The spell/minion being played has left hand before its discard.
            if !paid && card.card_id == source.id {
                paid = true;
                return None;
            }
            Some(2.5 + f64::from(card.cost) * 0.35)
        })
        .collect();
    let n = usize::from(count).min(values.len());
    if n == 0 {
        0.
    } else {
        -values.iter().sum::<f64>() / values.len() as f64 * n as f64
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
    let damage = |n: u8| priest::damage_amount(view, catalog, def.kind, u32::from(n));
    let heal =
        |n: u8| priest::heal_value(view, catalog, me, def.kind, u32::from(n), Target::Hero(me));
    Some(match effect {
        EffectOp::SummonToken { card, count } if def.kind == CardKind::HeroPower => {
            // Inferno uses its actual token definition (6/6), with no draw or self-damage penalty.
            let slots = 7usize
                .saturating_sub(own.board.len())
                .min(usize::from(*count));
            catalog.card(card).map_or(0., |c| {
                let body = f64::from(c.attack) * 1.5
                    + f64::from(c.health)
                    + if c.keywords.contains(&Keyword::Taunt) {
                        1.5
                    } else {
                        0.
                    };
                body * slots as f64
            })
        }
        EffectOp::DamageAndHealActingHero { damage: n, healing } => {
            if target == Some(Target::Hero(me)) && kills(view, damage(*n), target) {
                return Some(-1e9);
            }
            if matches!(target, Some(Target::Hero(p)) if p != me) && kills(view, damage(*n), target)
            {
                return Some(1e6);
            }
            hit(view, damage(*n), target) + heal(*healing)
        }
        EffectOp::SacrificialPact { healing } => {
            if target == Some(Target::Hero(me)) {
                -1e9
            } else if matches!(target, Some(Target::Hero(_))) {
                1e6
            } else {
                removal(view, catalog, target) + heal(*healing)
            }
        }
        EffectOp::CorruptEnemyMinion => minion(view, target).map_or(-1e9, |(_, m)| {
            if m.corruption_casters.contains(&me) {
                -0.5
            } else {
                removal(view, catalog, target) * 0.65
            }
        }),
        EffectOp::PowerOverwhelming { attack, health } => {
            minion(view, target).map_or(-1e9, |(_, m)| {
                if !m.can_attack {
                    return -character(view, Target::Minion(m.handle)).3 * 0.6;
                }
                attack_gain(view, m, u32::from(*attack)) + f64::from(*health) * 0.25
                    - if m.expires_this_turn {
                        0.
                    } else {
                        character(view, Target::Minion(m.handle)).3 * 0.65
                    }
            })
        }
        EffectOp::DamageAndDrawIfKilled { amount } => {
            hit(view, damage(*amount), target)
                + if kills(view, damage(*amount), target) {
                    draw_score(own, 1, own.hand_count.saturating_sub(1))
                } else {
                    0.
                }
        }
        EffectOp::Demonfire {
            damage: n,
            attack,
            health,
        } => {
            if let Some((owner, m)) = minion(view, target) {
                if owner == me
                    && catalog
                        .card(&m.card_id)
                        .is_some_and(|c| c.race == Some(Race::Demon))
                {
                    attack_gain(view, m, u32::from(*attack)) + f64::from(*health) * 1.1
                } else {
                    hit(view, damage(*n), target)
                }
            } else {
                -1e9
            }
        }
        EffectOp::DiscardRandomHand { count } => discard(view, def, *count),
        EffectOp::DamageAndDiscard {
            damage: n,
            discard: count,
        } => {
            if target == Some(Target::Hero(me)) && kills(view, damage(*n), target) {
                return Some(-1e9);
            }
            hit(view, damage(*n), target) + discard(view, def, *count)
        }
        EffectOp::DestroyMinionAndHealActingHero { healing } => {
            removal(view, catalog, target) + heal(*healing)
        }
        EffectOp::DamageAllCharacters { amount, .. } => {
            let n = damage(*amount);
            let self_lethal = kills(view, n, Some(Target::Hero(me)));
            let enemy_lethal = kills(view, n, Some(Target::Hero(me.other())));
            if self_lethal {
                if enemy_lethal {
                    -0.2
                } else {
                    -1e9
                }
            } else {
                PlayerId::ALL
                    .into_iter()
                    .flat_map(|p| {
                        std::iter::once(Target::Hero(p)).chain(
                            view.players[p.index()]
                                .board
                                .iter()
                                .map(|m| Target::Minion(m.handle)),
                        )
                    })
                    .map(|t| hit(view, n, Some(t)))
                    .sum()
            }
        }
        EffectOp::DestroyAllMinions => view
            .players
            .iter()
            .flat_map(|p| &p.board)
            .map(|m| removal(view, catalog, Some(Target::Minion(m.handle))))
            .sum(),
        EffectOp::DestroyManaCrystal { amount } => -f64::from((*amount).min(own.max_mana)) * 3.5,
        // Position-dependent snapshot is evaluated once in action_value below.
        EffectOp::ConsumeAdjacentMinions => 0.,
        EffectOp::DrawDemonsOrCreateImps { count, .. } => {
            usize::from(*count).min(10usize.saturating_sub(own.hand_count.saturating_sub(1))) as f64
                * 2.5
        }
        EffectOp::DamageAndSummonDemonIfKilled { amount, demons } => {
            let n = damage(*amount);
            hit(view, n, target)
                + if kills(view, n, target) && own.board.len() < 7 {
                    demons
                        .iter()
                        .filter_map(|id| catalog.card(id))
                        .map(|c| {
                            f64::from(c.attack) * 1.5
                                + f64::from(c.health)
                                + if c.keywords.contains(&Keyword::Taunt) {
                                    1.5
                                } else {
                                    0.
                                }
                        })
                        .sum::<f64>()
                        / demons.len().max(1) as f64
                } else {
                    0.
                }
        }
        EffectOp::ReplaceHero { hero, weapon, .. } => {
            let health = catalog.card(hero).map_or(0, |c| c.health);
            let new_weapon = catalog
                .card(weapon)
                .map_or(0., |w| weapon_units(catalog, &w.id, w.attack, w.durability));
            let old_weapon = own.weapon.as_ref().map_or(0., |w| {
                weapon_units(catalog, &w.card_id, w.attack, w.durability)
            });
            // No printed 3/15 body survives the battlecry; armor is cleared, not healed.
            -f64::from(def.attack) * 1.5 - f64::from(def.health)
                + (f64::from(health) - f64::from(own.health)) * 1.4
                - f64::from(own.armor) * 0.65
                + (new_weapon - old_weapon) * 0.8
                + 5.
        }
        EffectOp::Shadowflame => minion(view, target).map_or(-1e9, |(_, m)| {
            let n = priest::damage_amount(view, catalog, def.kind, m.attack);
            removal(view, catalog, target)
                + view.players[me.other().index()]
                    .board
                    .iter()
                    .map(|enemy| hit(view, n, Some(Target::Minion(enemy.handle))))
                    .sum::<f64>()
        }),
        _ => return None,
    })
}

pub(super) fn action_value(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    def: &CardDef,
    position: Option<u8>,
) -> f64 {
    if !enabled(catalog) {
        return 0.;
    }
    let own = &view.players[view.viewer.index()];
    let consume = if def
        .effects
        .iter()
        .any(|e| matches!(e, EffectOp::ConsumeAdjacentMinions))
    {
        position.map_or(0., |position| {
            let p = usize::from(position);
            [p.checked_sub(1), Some(p)]
                .into_iter()
                .flatten()
                .filter_map(|i| own.board.get(i))
                .map(|m| {
                    // Both neighbors' visible CURRENT health and aura-inclusive attack are read before removal.
                    f64::from(m.attack) * 1.5 + f64::from(m.health.max(0))
                        - character(view, Target::Minion(m.handle)).3
                            * if m.expires_this_turn { 0.1 } else { 1. }
                        + visible_rattle_value(view, view.viewer, m, catalog)
                })
                .sum::<f64>()
        })
    } else {
        0.
    };
    let portal = if def.friendly_minion_cost_discount > 0 {
        view.hand
            .iter()
            .filter(|card| card.card_id != def.id)
            .filter(|card| {
                catalog
                    .card(&card.card_id)
                    .is_some_and(|c| c.kind == CardKind::Minion)
            })
            // Read engine-provided public costs; never reproduce Portal/giant payment ordering here.
            .map(|card| {
                f64::from(
                    card.cost
                        .saturating_sub(1)
                        .min(def.friendly_minion_cost_discount),
                ) * 0.8
            })
            .sum::<f64>()
            .min(7.)
    } else {
        0.
    };
    let charge = if def.keywords.contains(&Keyword::Charge) && def.attack > 0 {
        let enemy = &view.players[view.viewer.other().index()];
        if !enemy.immune
            && !enemy.board.iter().any(|m| m.taunt && !m.stealth)
            && i64::from(def.attack) >= i64::from(enemy.health) + i64::from(enemy.armor)
        {
            1e6
        } else {
            0.
        }
    } else {
        0.
    };
    consume + portal + charge
}

pub(super) fn board_value(catalog: &ContentCatalog, m: &MinionView) -> f64 {
    if !enabled(catalog) {
        return 0.;
    }
    let body = f64::from(m.attack) * 1.6 + f64::from(m.health) * 1.1;
    let doomed = m.expires_this_turn || !m.corruption_casters.is_empty();
    if doomed {
        -body * 0.65
    } else if !m.silenced {
        catalog
            .card(&m.card_id)
            .map_or(0., |c| f64::from(c.friendly_minion_cost_discount) * 1.2)
    } else {
        0.
    }
}
