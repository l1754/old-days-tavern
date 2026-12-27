//! Action preferences from the viewer's public board and own hand only.
use super::*;
pub(super) fn card_value(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    def: &CardDef,
    e: &EffectOp,
    target: Option<Target>,
) -> Option<f64> {
    use EffectOp::*;
    let actor = view.viewer;
    let own = &view.players[actor.index()];
    let enemy = &view.players[actor.other().index()];
    let combo = own.cards_played_this_turn > 0;
    let spell = if def.kind == CardKind::Spell {
        u32::from(own.spell_damage)
    } else {
        0
    };
    let selected = target.map(|t| character(view, t));
    let value = selected.map_or(0., |(_, _, _, v)| v);
    Some(match e {
        ComboDamage { base, combo: bonus } => {
            if target.is_some() {
                direct_damage_score(
                    view,
                    u32::from(if combo { *bonus } else { *base }) + spell,
                    target,
                )
            } else {
                0.
            }
        }
        DamageUndamaged { amount } => direct_damage_score(view, u32::from(*amount) + spell, target),
        ComboAttack { base, combo: bonus } => {
            if selected?.0 == actor {
                f64::from(if combo { *bonus } else { *base }) * 1.5
            } else {
                -20.
            }
        }
        ComboDraw { base, combo: bonus } => effect_score(
            view,
            &Draw {
                count: if combo { *bonus } else { *base },
            },
            None,
        ),
        ComboSummon { .. } => {
            if combo && own.board.len() < 6 {
                3.
            } else {
                0.
            }
        }
        StatsPerPriorCard { amount } => {
            3.0 * f64::from(own.cards_played_this_turn) * f64::from(*amount)
        }
        ComboReturnNextTurn => {
            if combo {
                1.8
            } else {
                0.
            }
        }
        NextSpellDiscount { amount } => {
            view.hand
                .iter()
                .filter(|h| {
                    catalog
                        .card(&h.card_id)
                        .is_some_and(|c| c.kind == CardKind::Spell)
                        && h.card_id != def.id
                        && h.cost <= own.mana.saturating_add(*amount)
                })
                .map(|h| f64::from(h.cost.min(*amount)))
                .fold(0., f64::max)
                * 1.6
                - 1.0
        }
        ReturnFriendlyDiscount { .. } => 2.0 - value * 0.4,
        DestroyEnemyMinion => value + 1.,
        ReturnEnemyMinion | ComboReturnMinion => match selected {
            None => 0.,
            Some((owner, _, _, _)) if owner == actor => -value,
            _ => value * 0.7,
        },
        GrantStealth => value * 0.3,
        ConcealFriendly => own
            .board
            .iter()
            .filter(|m| !m.stealth)
            .map(|m| 1. + 0.4 * f64::from(m.attack))
            .sum(),
        ReturnAllMinions => {
            enemy
                .board
                .iter()
                .map(|m| character(view, Target::Minion(m.handle)).3)
                .sum::<f64>()
                - own
                    .board
                    .iter()
                    .map(|m| character(view, Target::Minion(m.handle)).3)
                    .sum::<f64>()
        }
        WeaponBurst => {
            let w = own.weapon.as_ref()?;
            let dmg = u32::from(w.attack) + spell;
            direct_damage_score(view, dmg, Some(Target::Hero(actor.other())))
                + enemy
                    .board
                    .iter()
                    .map(|m| direct_damage_score(view, dmg, Some(Target::Minion(m.handle))))
                    .sum::<f64>()
                - f64::from(w.attack) * f64::from(w.durability)
        }
        StrikeAdjacent => {
            let i = enemy
                .board
                .iter()
                .position(|m| Some(Target::Minion(m.handle)) == target)?;
            enemy
                .board
                .iter()
                .enumerate()
                .filter(|(j, _)| i.abs_diff(*j) == 1)
                .map(|(_, m)| {
                    direct_damage_score(view, enemy.board[i].attack, Some(Target::Minion(m.handle)))
                })
                .sum()
        }
        _ => return None,
    })
}
