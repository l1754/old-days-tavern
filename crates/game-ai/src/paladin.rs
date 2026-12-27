//! Estimates from public observation only. All settlement remains in game-engine.
use super::*;

fn minion(view: &PlayerObservation, target: Option<Target>) -> Option<(PlayerId, &MinionView)> {
    let Target::Minion(h) = target? else {
        return None;
    };
    PlayerId::ALL.into_iter().find_map(|p| {
        view.players[p.index()]
            .board
            .iter()
            .find(|m| m.handle == h)
            .map(|m| (p, m))
    })
}
fn sign(view: &PlayerObservation, owner: PlayerId) -> f64 {
    if owner == view.viewer {
        1.
    } else {
        -1.
    }
}
fn attack_gain(view: &PlayerObservation, owner: PlayerId, m: &MinionView, gain: u32) -> f64 {
    let enemy = &view.players[owner.other().index()];
    if owner == view.viewer
        && gain > 0
        && m.can_attack
        && !enemy.board.iter().any(|m| m.taunt && !m.stealth)
        && i64::from(m.attack.saturating_add(gain))
            >= i64::from(enemy.health) + i64::from(enemy.armor)
    {
        return 1e6;
    }
    sign(view, owner) * f64::from(gain) * 1.5
}
pub(super) fn buff_value(
    view: &PlayerObservation,
    target: Option<Target>,
    attack: u8,
    health: u8,
) -> f64 {
    minion(view, target).map_or(0., |(p, m)| {
        attack_gain(view, p, m, u32::from(attack)) + sign(view, p) * f64::from(health)
    })
}
pub(super) fn double_attack_value(view: &PlayerObservation, target: Option<Target>) -> f64 {
    minion(view, target).map_or(0., |(p, m)| attack_gain(view, p, m, m.attack))
}
pub(super) fn set_attack_value(
    view: &PlayerObservation,
    target: Option<Target>,
    attack: u8,
) -> f64 {
    minion(view, target).map_or(0., |(p, m)| {
        let base = sign(view, p) * (f64::from(attack) - f64::from(m.attack)) * 1.5;
        let own = &view.players[view.viewer.index()];
        base + if p != view.viewer
            && i64::from(m.attack) >= i64::from(own.health) + i64::from(own.armor)
            && i64::from(attack) < i64::from(own.health) + i64::from(own.armor)
        {
            40.
        } else {
            0.
        }
    })
}
pub(super) fn shield_value(view: &PlayerObservation, target: Option<Target>) -> f64 {
    minion(view, target).map_or(0., |(p, m)| {
        if m.divine_shield {
            0.
        } else {
            sign(view, p) * (2. + f64::from(m.attack).min(10.) * 0.3)
        }
    })
}
pub(super) fn wisdom_value(view: &PlayerObservation, target: Option<Target>) -> f64 {
    minion(view, target).map_or(0., |(p, m)| {
        let own = &view.players[view.viewer.index()];
        // The caster draws even when enchanting an enemy; prefer immediate safe draws.
        draw_score(own, 1, own.hand_count.saturating_sub(1))
            * if p == view.viewer && m.can_attack {
                1.
            } else {
                0.5
            }
    })
}
pub(super) fn attack_trigger_value(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    attacker: Target,
) -> f64 {
    match attacker {
        Target::Hero(p) => view.players[p.index()]
            .weapon
            .as_ref()
            .and_then(|w| catalog.card(&w.card_id))
            .map_or(0., |c| {
                f64::from(c.hero_attack_heal).min(f64::from(
                    (i32::from(view.players[p.index()].hero_max_health.unwrap_or(30))
                        - view.players[p.index()].health)
                        .max(0),
                )) * 0.9
            }),
        Target::Minion(_) => minion(view, Some(attacker)).map_or(0., |(_, m)| {
            PlayerId::ALL
                .into_iter()
                .map(|p| {
                    let count = m
                        .wisdom_casters
                        .iter()
                        .filter(|caster| **caster == p)
                        .count();
                    sign(view, p)
                        * draw_score(
                            &view.players[p.index()],
                            count.min(255) as u8,
                            view.players[p.index()].hand_count,
                        )
                })
                .sum()
        }),
    }
}
pub(super) fn aoe_value(view: &PlayerObservation, amount: u32) -> f64 {
    let enemy = &view.players[view.viewer.other().index()];
    direct_damage_score(view, amount, Some(Target::Hero(view.viewer.other())))
        + enemy
            .board
            .iter()
            .map(|m| direct_damage_score(view, amount, Some(Target::Minion(m.handle))))
            .sum::<f64>()
}
pub(super) fn equality_value(view: &PlayerObservation) -> f64 {
    PlayerId::ALL
        .into_iter()
        .flat_map(|p| {
            view.players[p.index()]
                .board
                .iter()
                .map(move |m| -sign(view, p) * f64::from(m.health.saturating_sub(1).max(0)) * 0.45)
        })
        .sum()
}
pub(super) fn card_value(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    def: &CardDef,
    effect: &EffectOp,
    target: Option<Target>,
) -> Option<f64> {
    let own = &view.players[view.viewer.index()];
    Some(match effect {
        EffectOp::DamageAllEnemies { amount } => {
            aoe_value(view, u32::from(*amount) + u32::from(own.spell_damage))
        }
        EffectOp::DrawToOpponentHandSize => {
            let paid = own.hand_count.saturating_sub(1);
            let count = view.players[view.viewer.other().index()]
                .hand_count
                .saturating_sub(paid);
            draw_score(own, count.min(255) as u8, paid)
        }
        EffectOp::DrawAndDamageByCost => {
            let draw = draw_score(own, 1, own.hand_count.saturating_sub(1));
            if own.deck_count == 0 {
                return Some(draw);
            }
            // No hidden top-card inference: use the public class-legal catalog mean,
            // never a claimed guaranteed lethal from an unknown draw.
            let choices = game_engine::deck_rules(catalog, own.class).ok()?;
            let costs: Vec<_> = choices
                .choices
                .iter()
                .filter_map(|c| catalog.card(&c.card_id))
                .map(|c| u32::from(c.cost))
                .collect();
            let mean = costs
                .iter()
                .sum::<u32>()
                .checked_div(costs.len() as u32)
                .unwrap_or(0);
            let damage =
                direct_damage_score(view, mean + u32::from(own.spell_damage), target).min(12.);
            draw + damage
        }
        EffectOp::SetAllMinionHealthOne => {
            let combo = view
                .hand
                .iter()
                .filter(|c| c.card_id != def.id && c.cost.saturating_add(def.cost) <= own.mana)
                .filter_map(|c| catalog.card(&c.card_id))
                .any(|c| {
                    c.effects.iter().any(|e| {
                        matches!(
                            e,
                            EffectOp::DamageAllEnemies { .. }
                                | EffectOp::DamageMinions { .. }
                                | EffectOp::DamageRandomMissiles { .. }
                        )
                    })
                });
            equality_value(view)
                + if combo {
                    view.players[view.viewer.other().index()]
                        .board
                        .iter()
                        .filter(|m| !m.divine_shield && m.health > 1)
                        .map(|m| f64::from(m.attack) * 0.8 + 2.)
                        .sum::<f64>()
                } else {
                    0.
                }
        }
        _ => return None,
    })
}

#[cfg(test)]
mod properties {
    use super::*;
    fn view() -> (ContentCatalog, PlayerObservation) {
        let c = game_content::classic_classes_v44().unwrap();
        let classes = [Class::Paladin; 2];
        let g = game_engine::Game::new(
            std::sync::Arc::new(c.clone()),
            game_engine::GameConfig {
                seed: 44,
                classes,
                decks: classes
                    .map(|p| game_content::fixed_deck_for("classic-4944-classes-v44", p).unwrap()),
            },
        )
        .unwrap();
        (c, g.observe(PlayerId::One))
    }
    fn body(h: u32) -> MinionView {
        serde_json::from_value(serde_json::json!({"handle":h,"card_id":"CS2_120","name":"淡水鳄","attack":2,"health":3,"max_health":3,"taunt":false,"can_attack":true,"marked_attack_bonus":0,"marked_attack_reduction":0})).unwrap()
    }
    #[test]
    fn shield_value_is_owner_aware_and_duplicate_shields_have_no_value() {
        let (_, mut v) = view();
        v.players[0].board = vec![body(10)];
        v.players[1].board = vec![body(11)];
        assert!(shield_value(&v, Some(Target::Minion(EntityHandle(10)))) > 0.);
        assert!(shield_value(&v, Some(Target::Minion(EntityHandle(11)))) < 0.);
        v.players[0].board[0].divine_shield = true;
        assert_eq!(shield_value(&v, Some(Target::Minion(EntityHandle(10)))), 0.);
    }
    #[test]
    fn attack_set_and_double_values_follow_visible_owner_and_attack_not_hidden_cards() {
        let (_, mut v) = view();
        v.players[0].board = vec![body(10)];
        v.players[1].board = vec![body(11)];
        let own = Some(Target::Minion(EntityHandle(10)));
        let enemy = Some(Target::Minion(EntityHandle(11)));
        assert!(double_attack_value(&v, own) > 0. && double_attack_value(&v, enemy) < 0.);
        assert!(set_attack_value(&v, own, 1) < 0. && set_attack_value(&v, enemy, 1) > 0.);
        v.players[0].board[0].attack = 0;
        assert_eq!(double_attack_value(&v, own), 0.);
    }
    #[test]
    fn divine_favor_counts_the_paid_card_and_rejects_fatal_fatigue() {
        let (c, mut v) = view();
        let def = c.card(&"EX1_349".into()).unwrap();
        v.players[0].hand_count = 4;
        v.players[1].hand_count = 4;
        v.players[0].deck_count = 20;
        assert_eq!(
            card_value(&v, &c, def, &EffectOp::DrawToOpponentHandSize, None),
            Some(2.5)
        );
        v.players[0].deck_count = 0;
        v.players[0].health = 1;
        v.players[0].armor = 0;
        assert!(card_value(&v, &c, def, &EffectOp::DrawToOpponentHandSize, None).unwrap() < -1e7);
    }
    #[test]
    fn holy_wrath_never_claims_guaranteed_lethal_from_an_unknown_top_card() {
        let (c, mut v) = view();
        let def = c.card(&"EX1_365".into()).unwrap();
        v.players[1].health = 1;
        v.players[0].deck_count = 20;
        let value = card_value(
            &v,
            &c,
            def,
            &EffectOp::DrawAndDamageByCost,
            Some(Target::Hero(PlayerId::Two)),
        )
        .unwrap();
        assert!(value.is_finite() && value < 1e5);
        v.players[0].deck_count = 0;
        let empty = card_value(
            &v,
            &c,
            def,
            &EffectOp::DrawAndDamageByCost,
            Some(Target::Hero(PlayerId::Two)),
        )
        .unwrap();
        assert_eq!(
            empty,
            draw_score(&v.players[0], 1, v.players[0].hand_count.saturating_sub(1))
        );
    }
    #[test]
    fn wisdom_draws_for_public_casters_even_after_control_changes() {
        let (c, mut v) = view();
        let mut m = body(10);
        m.wisdom_casters = vec![PlayerId::One, PlayerId::One, PlayerId::Two];
        v.players[0].board = vec![m.clone()];
        v.players[1].deck_count = 20;
        v.players[0].deck_count = 20;
        let own = attack_trigger_value(&v, &c, Target::Minion(m.handle));
        v.players[0].board.clear();
        v.players[1].board = vec![m];
        assert_eq!(
            attack_trigger_value(&v, &c, Target::Minion(EntityHandle(10))),
            own
        );
        assert!(own > 0.);
    }
    #[test]
    fn paladin_weapon_potential_includes_visible_trigger_fields() {
        let (c, _) = view();
        assert!(weapon_units(&c, &"EX1_366".into(), 1, 5) > 5.);
        assert!(weapon_units(&c, &"CS2_097".into(), 4, 2) > 8.);
        assert_eq!(weapon_units(&c, &"CS2_091".into(), 1, 4), 4.);
    }
}
