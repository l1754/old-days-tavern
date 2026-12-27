//! Public-state value estimates only, never a settlement or authoritative-state input.
use super::*;

pub(super) fn enabled(catalog: &ContentCatalog) -> bool {
    matches!(
        catalog.identity().ruleset_id.as_str(),
        "classic-slice-rules-v107" | "classic-slice-rules-v108" | "classic-slice-rules-v109"
    )
}
fn sign(view: &PlayerObservation, owner: PlayerId) -> f64 {
    if owner == view.viewer {
        1.
    } else {
        -1.
    }
}
fn sources<'a>(
    view: &'a PlayerObservation,
    catalog: &'a ContentCatalog,
    owner: PlayerId,
) -> impl Iterator<Item = &'a CardDef> {
    view.players[owner.index()]
        .board
        .iter()
        .filter(|m| !m.silenced && m.health > 0)
        .filter_map(move |m| catalog.card(&m.card_id))
}
fn multiplier(view: &PlayerObservation, catalog: &ContentCatalog, owner: PlayerId) -> u32 {
    sources(view, catalog, owner)
        .filter(|c| c.spell_and_power_double)
        .fold(1u32, |n, _| n.saturating_mul(2))
}
fn converted(view: &PlayerObservation, catalog: &ContentCatalog, owner: PlayerId) -> bool {
    sources(view, catalog, owner).any(|c| c.healing_to_damage)
}
pub(super) fn damage_amount(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    kind: CardKind,
    base: u32,
) -> u32 {
    let base = base.saturating_add(if kind == CardKind::Spell {
        u32::from(view.players[view.viewer.index()].spell_damage)
    } else {
        0
    });
    if matches!(kind, CardKind::Spell | CardKind::HeroPower) {
        base.saturating_mul(multiplier(view, catalog, view.viewer))
    } else {
        base
    }
}
fn selection(
    view: &PlayerObservation,
    selector: EffectTarget,
    chosen: Option<Target>,
) -> Option<Target> {
    match selector {
        EffectTarget::ActingHero => Some(Target::Hero(view.viewer)),
        EffectTarget::OpposingHero => Some(Target::Hero(view.viewer.other())),
        _ => chosen,
    }
}
pub(super) fn heal_value(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    owner: PlayerId,
    kind: CardKind,
    base: u32,
    target: Target,
) -> f64 {
    let amount = if matches!(kind, CardKind::Spell | CardKind::HeroPower) {
        base.saturating_mul(multiplier(view, catalog, owner))
    } else {
        base
    };
    // Conversion estimates full amplitude even for a full-health target. No second damage multiplier.
    if converted(view, catalog, owner) {
        return direct_damage_score(view, amount, Some(target));
    }
    let (target_owner, health, _, _) = character(view, target);
    let (health, maximum) = match target {
        Target::Hero(p) => (
            i64::from(view.players[p.index()].health),
            i64::from(view.players[p.index()].hero_max_health.unwrap_or(30)),
        ),
        Target::Minion(h) => (
            i64::from(health),
            locate_minion(view, h).map_or(i64::from(health), |(_, m)| i64::from(m.max_health)),
        ),
    };
    let restored = (maximum - health).max(0).min(i64::from(amount));
    if restored == 0 {
        return 0.;
    }
    let mut value = restored as f64 * 1.4 * sign(view, target_owner);
    for p in PlayerId::ALL {
        let draw: u8 = sources(view, catalog, p)
            .map(|c| {
                if matches!(target, Target::Minion(_)) {
                    c.healed_minion_draw
                } else {
                    0
                }
            })
            .fold(0, u8::saturating_add);
        value += sign(view, p)
            * draw_score(
                &view.players[p.index()],
                draw,
                view.players[p.index()].hand_count,
            );
        value += sign(view, p)
            * sources(view, catalog, p)
                .map(|c| f64::from(c.healed_character_attack) * 1.5)
                .sum::<f64>();
    }
    value
}
fn target_minion(
    view: &PlayerObservation,
    target: Option<Target>,
) -> Option<(PlayerId, &MinionView)> {
    if let Some(Target::Minion(h)) = target {
        locate_minion(view, h)
    } else {
        None
    }
}
fn attack_change(view: &PlayerObservation, p: PlayerId, m: &MinionView, after: u32) -> f64 {
    let enemy = &view.players[p.other().index()];
    if p == view.viewer
        && (m.can_attack
            || (!m.summoning_sick && !m.frozen && m.attacks_used == 0 && m.attack == 0))
        && after > m.attack
        && !enemy.board.iter().any(|m| m.taunt && !m.stealth)
        && i64::from(after) >= i64::from(enemy.health) + i64::from(enemy.armor)
    {
        return 1e6;
    }
    sign(view, p) * (f64::from(after) - f64::from(m.attack)) * 1.5
}
fn control_value(view: &PlayerObservation, target: Option<Target>, temporary: bool) -> f64 {
    let Some((p, m)) = target_minion(view, target) else {
        return 0.;
    };
    if p == view.viewer {
        return -1e9;
    }
    let enemy = &view.players[p.index()];
    if temporary
        && !m.frozen
        && m.attacks_used == 0
        && m.attack > 0
        && !enemy
            .board
            .iter()
            .any(|other| other.handle != m.handle && other.taunt && !other.stealth)
        && i64::from(m.attack) >= i64::from(enemy.health) + i64::from(enemy.armor)
    {
        return 1e6;
    }
    character(view, Target::Minion(m.handle)).3 * if temporary { 0.35 } else { 2. }
}
fn silence_value(view: &PlayerObservation, catalog: &ContentCatalog, m: &MinionView) -> f64 {
    let target = Some(Target::Minion(m.handle));
    let value = effect_score(view, &EffectOp::Silence, target)
        + silence_stat_value(view, catalog, &EffectOp::Silence, target);
    // Silencing a borrowed body restores control. This is an estimate, not a state mutation.
    let delta = m
        .temporary_control
        .iter()
        .min_by_key(|layer| layer.sequence)
        .map_or(0., |layer| {
            let owner = locate_minion(view, m.handle).map_or(view.viewer, |(p, _)| p);
            (sign(view, layer.return_to) - sign(view, owner))
                * character(view, Target::Minion(m.handle)).3
        });
    value + delta
}
pub(super) fn effect_value(
    view: &PlayerObservation,
    catalog: Option<&ContentCatalog>,
    effect: &EffectOp,
    target: Option<Target>,
) -> f64 {
    match effect {
        EffectOp::SetAttackToCurrentHealth => target_minion(view, target).map_or(0., |(p, m)| {
            attack_change(view, p, m, u32::try_from(m.health).unwrap_or(0))
        }),
        EffectOp::DoubleCurrentHealth => target_minion(view, target).map_or(0., |(p, m)| {
            let gain = u32::try_from(m.health).unwrap_or(0);
            sign(view, p) * f64::from(gain)
                + if catalog
                    .and_then(|c| c.card(&m.card_id))
                    .is_some_and(|c| c.attack_equals_health)
                    && !m.silenced
                {
                    attack_change(view, p, m, m.attack.saturating_add(gain))
                } else {
                    0.
                }
        }),
        EffectOp::DestroyMinionWithAttackAtMost { attack } => {
            target_minion(view, target).map_or(0., |(p, m)| {
                if m.attack > u32::from(*attack) {
                    return -1e9;
                }
                -sign(view, p) * (character(view, Target::Minion(m.handle)).3 + 3.)
                    + catalog.map_or(0., |c| sign(view, p) * visible_rattle_value(view, p, m, c))
            })
        }
        EffectOp::ControlChosenEnemyMinion { temporary, .. } => {
            control_value(view, target, *temporary)
        }
        EffectOp::CopyRandomEnemyHandCard | EffectOp::CopyEnemyDeckCards { .. } => {
            let other = &view.players[view.viewer.other().index()];
            let available = if matches!(effect, EffectOp::CopyRandomEnemyHandCard) {
                other.hand_count.min(1)
            } else if let EffectOp::CopyEnemyDeckCards { count } = effect {
                other.deck_count.min(usize::from(*count))
            } else {
                0
            };
            let room = 10usize.saturating_sub(
                view.players[view.viewer.index()]
                    .hand_count
                    .saturating_sub(1),
            );
            available.min(room) as f64 * 2.5
        }
        EffectOp::SummonCopyEnemyDeckMinion { fallback } => catalog.map_or(1., |c| {
            let opponent = &view.players[view.viewer.other().index()];
            let pool: Vec<_> = c
                .cards()
                .values()
                .filter(|d| {
                    d.collectible
                        && d.kind == CardKind::Minion
                        && (d.class == Class::Neutral || d.class == opponent.class)
                })
                .collect();
            if opponent.deck_count == 0 || pool.is_empty() {
                c.card(fallback)
                    .map_or(0., |d| f64::from(d.attack) * 1.5 + f64::from(d.health))
            } else {
                pool.iter()
                    .map(|d| f64::from(d.attack) * 1.5 + f64::from(d.health))
                    .sum::<f64>()
                    / pool.len() as f64
            }
        }),
        EffectOp::UpgradeShadowform => match view.players[view.viewer.index()]
            .hero_power_card_id
            .as_ref()
            .map(|id| id.0.as_str())
        {
            Some("EX1_625t2") => -0.2,
            Some("EX1_625t") => 3.,
            _ => 5.,
        },
        EffectOp::SilenceEnemyMinions => catalog.map_or(0., |c| {
            view.players[view.viewer.other().index()]
                .board
                .iter()
                .map(|m| silence_value(view, c, m))
                .sum()
        }),
        // Catalog-dependent healing and compound effects are handled in card_value.
        EffectOp::HealAllMinions { .. } | EffectOp::HolyNova { .. } | EffectOp::HolyFire { .. } => {
            0.
        }
        _ => 0.,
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
    let damage = |base| damage_amount(view, catalog, def.kind, base);
    let heal = |amount, t| heal_value(view, catalog, me, def.kind, amount, t);
    Some(match effect {
        EffectOp::Heal {
            amount,
            target: selector,
        } => selection(view, *selector, target).map_or(-1e9, |t| heal(u32::from(*amount), t)),
        EffectOp::HealFriendlyCharacters { amount } => std::iter::once(Target::Hero(me))
            .chain(
                view.players[me.index()]
                    .board
                    .iter()
                    .map(|m| Target::Minion(m.handle)),
            )
            .map(|t| heal(u32::from(*amount), t))
            .sum(),
        EffectOp::HealAllMinions { amount } => view
            .players
            .iter()
            .flat_map(|p| &p.board)
            .map(|m| heal(u32::from(*amount), Target::Minion(m.handle)))
            .sum(),
        EffectOp::HolyNova {
            damage: hit,
            healing,
        } => {
            std::iter::once(Target::Hero(me.other()))
                .chain(
                    view.players[me.other().index()]
                        .board
                        .iter()
                        .map(|m| Target::Minion(m.handle)),
                )
                .map(|t| direct_damage_score(view, damage(u32::from(*hit)), Some(t)))
                .sum::<f64>()
                + std::iter::once(Target::Hero(me))
                    .chain(
                        view.players[me.index()]
                            .board
                            .iter()
                            .map(|m| Target::Minion(m.handle)),
                    )
                    .map(|t| heal(u32::from(*healing), t))
                    .sum::<f64>()
        }
        EffectOp::HolyFire {
            damage: hit,
            healing,
        } => {
            direct_damage_score(view, damage(u32::from(*hit)), target)
                + heal(u32::from(*healing), Target::Hero(me))
        }
        EffectOp::Damage {
            amount,
            target: selector,
        } => direct_damage_score(
            view,
            damage(u32::from(*amount)),
            selection(view, *selector, target),
        ),
        EffectOp::DamageMinions { amount, scope } => PlayerId::ALL
            .into_iter()
            .filter(|p| *scope == MinionScope::All || *p != me)
            .flat_map(|p| &view.players[p.index()].board)
            .map(|m| {
                direct_damage_score(
                    view,
                    damage(u32::from(*amount)),
                    Some(Target::Minion(m.handle)),
                )
            })
            .sum(),
        EffectOp::DamageAllEnemies { amount } => std::iter::once(Target::Hero(me.other()))
            .chain(
                view.players[me.other().index()]
                    .board
                    .iter()
                    .map(|m| Target::Minion(m.handle)),
            )
            .map(|t| direct_damage_score(view, damage(u32::from(*amount)), Some(t)))
            .sum(),
        EffectOp::SetAttackToCurrentHealth
        | EffectOp::DoubleCurrentHealth
        | EffectOp::DestroyMinionWithAttackAtMost { .. }
        | EffectOp::ControlChosenEnemyMinion { .. }
        | EffectOp::CopyRandomEnemyHandCard
        | EffectOp::CopyEnemyDeckCards { .. }
        | EffectOp::SummonCopyEnemyDeckMinion { .. }
        | EffectOp::UpgradeShadowform
        | EffectOp::SilenceEnemyMinions => effect_value(view, Some(catalog), effect, target),
        EffectOp::Silence => {
            target_minion(view, target).map_or(0., |(_, m)| silence_value(view, catalog, m))
        }
        _ => return None,
    })
}
pub(super) fn body_value(def: &CardDef) -> f64 {
    (if def.attack_equals_health {
        f64::from(def.health) * 1.5
    } else {
        0.
    }) + f64::from(def.healed_minion_draw) * 2.5
        + if def.spell_and_power_double { 5. } else { 0. }
        + if def.healing_to_damage { 0.8 } else { 0. }
}
pub(super) fn start_value(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    owner: PlayerId,
    amount: u8,
) -> f64 {
    let player = &view.players[owner.index()];
    let targets: Vec<_> = std::iter::once(Target::Hero(owner))
        .filter(|_| player.health < i32::from(player.hero_max_health.unwrap_or(30)))
        .chain(
            player
                .board
                .iter()
                .filter(|m| i64::from(m.health) < i64::from(m.max_health))
                .map(|m| Target::Minion(m.handle)),
        )
        .collect();
    targets
        .iter()
        .map(|t| {
            heal_value(
                view,
                catalog,
                owner,
                CardKind::Minion,
                u32::from(amount),
                *t,
            )
        })
        .sum::<f64>()
        / targets.len().max(1) as f64
}
/// Triggered healing is not Velen-amplified; Auchenai still changes its value.
pub(super) fn end_heal_value(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    owner: PlayerId,
    amount: u8,
    friendly_minions: bool,
) -> f64 {
    if friendly_minions {
        return view.players[owner.index()]
            .board
            .iter()
            .map(|m| {
                heal_value(
                    view,
                    catalog,
                    owner,
                    CardKind::Minion,
                    u32::from(amount),
                    Target::Minion(m.handle),
                )
            })
            .sum();
    }
    let targets: Vec<_> = PlayerId::ALL
        .into_iter()
        .flat_map(|p| {
            std::iter::once(Target::Hero(p))
                .filter(move |_| {
                    view.players[p.index()].health
                        < i32::from(view.players[p.index()].hero_max_health.unwrap_or(30))
                })
                .chain(
                    view.players[p.index()]
                        .board
                        .iter()
                        .filter(|m| i64::from(m.health) < i64::from(m.max_health))
                        .map(|m| Target::Minion(m.handle)),
                )
        })
        .collect();
    targets
        .iter()
        .map(|t| {
            heal_value(
                view,
                catalog,
                owner,
                CardKind::Minion,
                u32::from(amount),
                *t,
            )
        })
        .sum::<f64>()
        / targets.len().max(1) as f64
}
