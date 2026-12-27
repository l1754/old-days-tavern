//! Exact archived Shaman shapes. No legacy validator relaxation.
use super::*;
pub(super) fn operation(e: &EffectOp) -> bool {
    matches!(
        e,
        EffectOp::DamageEnemyCharacterAndFreeze { .. }
            | EffectOp::AncestralSpirit
            | EffectOp::GrantWindfury { .. }
            | EffectOp::HealFullAndTaunt
            | EffectOp::BuffFriendlyCharacterThisTurn { .. }
            | EffectOp::BuffFriendlyMinionsThisTurn { .. }
            | EffectOp::DrawWithCostReduction { .. }
            | EffectOp::BuffFriendlyTotemsHealth { .. }
            | EffectOp::SilenceThenDamage { .. }
            | EffectOp::DamageRandomRangeEnemyMinions { .. }
    )
}
pub(super) fn validate(
    c: &CardDef,
    level: u16,
    cards: &BTreeMap<CardId, CardDef>,
) -> Result<bool, String> {
    let known = matches!(
        c.id.0.as_str(),
        "CS2_037"
            | "CS2_038"
            | "CS2_039"
            | "CS2_041"
            | "CS2_042"
            | "CS2_045"
            | "CS2_046"
            | "CS2_053"
            | "EX1_238"
            | "EX1_241"
            | "EX1_243"
            | "EX1_244"
            | "EX1_245"
            | "EX1_246"
            | "EX1_247"
            | "EX1_248"
            | "EX1_250"
            | "EX1_251"
            | "EX1_258"
            | "EX1_259"
            | "EX1_565"
            | "EX1_567"
            | "EX1_575"
            | "EX1_587"
            | "NEW1_010"
            | "hexfrog"
            | "EX1_tk11"
            | "CS2_050"
            | "CS2_051"
            | "CS2_052"
            | "NEW1_009"
    );
    let basic = matches!(
        c.id.0.as_str(),
        "CS2_050" | "CS2_051" | "CS2_052" | "NEW1_009"
    );
    if !known || (basic && level < 109) {
        if c.overload > 0
            || c.overload_play_stats > 0
            || c.race == Some(Race::Totem)
            || c.effects
                .iter()
                .chain(&c.deathrattle)
                .chain(&c.end_of_turn)
                .any(operation)
        {
            return Err("Shaman shape requires its exact archived v109 card".into());
        }
        return Ok(false);
    }
    if level < 109 {
        return Err("Shaman cards require v109 rules".into());
    }
    let mut e = empty_archived_definition(c);
    match c.id.0.as_str() {
        "CS2_037" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.cost = 1;
            e.collectible = true;
            e.rarity = Some(Rarity::Free);
            e.effects = vec![EffectOp::DamageEnemyCharacterAndFreeze { amount: 1 }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Character,
                requirement: TargetRequirement::Required,
            });
        }
        "CS2_038" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.cost = 2;
            e.collectible = true;
            e.rarity = Some(Rarity::Rare);
            e.effects = vec![EffectOp::AncestralSpirit];
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });
        }
        "CS2_039" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.cost = 2;
            e.collectible = true;
            e.rarity = Some(Rarity::Free);
            e.effects = vec![EffectOp::GrantWindfury {
                friendly_only: false,
            }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });
        }
        "CS2_041" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.collectible = true;
            e.rarity = Some(Rarity::Free);
            e.effects = vec![EffectOp::HealFullAndTaunt];
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });
        }
        "CS2_042" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Minion;
            e.cost = 6;
            e.attack = 6;
            e.health = 5;
            e.collectible = true;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::Damage {
                amount: 3,
                target: EffectTarget::Chosen,
            }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Character,
                requirement: TargetRequirement::IfAvailable,
            });
        }
        "CS2_045" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.cost = 1;
            e.collectible = true;
            e.rarity = Some(Rarity::Free);
            e.effects = vec![EffectOp::BuffFriendlyCharacterThisTurn { attack: 3 }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Character,
                requirement: TargetRequirement::Required,
            });
        }
        "CS2_046" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.cost = 5;
            e.collectible = true;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::BuffFriendlyMinionsThisTurn { attack: 3 }];
        }
        "CS2_053" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.cost = 3;
            e.collectible = true;
            e.rarity = Some(Rarity::Epic);
            e.effects = vec![EffectOp::DrawWithCostReduction { amount: 3 }];
        }
        "EX1_238" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.cost = 1;
            e.overload = 1;
            e.collectible = true;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::Damage {
                amount: 3,
                target: EffectTarget::Chosen,
            }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Character,
                requirement: TargetRequirement::Required,
            });
        }
        "EX1_241" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.cost = 3;
            e.overload = 2;
            e.collectible = true;
            e.rarity = Some(Rarity::Rare);
            e.effects = vec![EffectOp::Damage {
                amount: 5,
                target: EffectTarget::Chosen,
            }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Character,
                requirement: TargetRequirement::Required,
            });
        }
        "EX1_243" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Minion;
            e.cost = 1;
            e.attack = 3;
            e.health = 1;
            e.overload = 2;
            e.collectible = true;
            e.rarity = Some(Rarity::Common);
            e.keywords = vec![Keyword::Windfury];
        }
        "EX1_244" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.collectible = true;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::BuffFriendlyTotemsHealth { health: 2 }];
        }
        "EX1_245" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.cost = 1;
            e.collectible = true;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::SilenceThenDamage { amount: 1 }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });
        }
        "EX1_246" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.cost = 3;
            e.collectible = true;
            e.rarity = Some(Rarity::Free);
            e.effects = vec![EffectOp::Transform {
                into: "hexfrog".into(),
            }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });
        }
        "EX1_247" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Weapon;
            e.cost = 2;
            e.attack = 2;
            e.durability = 3;
            e.overload = 1;
            e.collectible = true;
            e.rarity = Some(Rarity::Common);
        }
        "EX1_248" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.cost = 3;
            e.overload = 2;
            e.collectible = true;
            e.rarity = Some(Rarity::Rare);
            e.effects = vec![EffectOp::SummonToken {
                card: "EX1_tk11".into(),
                count: 2,
            }];
        }
        "EX1_250" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Minion;
            e.cost = 5;
            e.attack = 7;
            e.health = 8;
            e.overload = 3;
            e.collectible = true;
            e.rarity = Some(Rarity::Epic);
            e.keywords = vec![Keyword::Taunt];
        }
        "EX1_251" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.cost = 1;
            e.overload = 2;
            e.collectible = true;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::DamageRandomEnemyMinions {
                amount: 2,
                count: 2,
            }];
        }
        "EX1_258" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Minion;
            e.cost = 3;
            e.attack = 2;
            e.health = 4;
            e.collectible = true;
            e.rarity = Some(Rarity::Common);
            e.overload_play_stats = 1;
        }
        "EX1_259" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.cost = 3;
            e.overload = 2;
            e.collectible = true;
            e.rarity = Some(Rarity::Rare);
            e.effects = vec![EffectOp::DamageRandomRangeEnemyMinions { min: 2, max: 3 }];
        }
        "EX1_565" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Minion;
            e.cost = 2;
            e.health = 3;
            e.collectible = true;
            e.race = Some(Race::Totem);
            e.rarity = Some(Rarity::Common);
            e.adjacent_attack_aura = 2;
        }
        "EX1_567" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Weapon;
            e.cost = 5;
            e.attack = 2;
            e.durability = 8;
            e.overload = 2;
            e.collectible = true;
            e.rarity = Some(Rarity::Epic);
            e.keywords = vec![Keyword::Windfury];
        }
        "EX1_575" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Minion;
            e.cost = 3;
            e.health = 3;
            e.collectible = true;
            e.race = Some(Race::Totem);
            e.rarity = Some(Rarity::Rare);
            e.end_of_turn = vec![EffectOp::Draw { count: 1 }];
        }
        "EX1_587" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Minion;
            e.cost = 4;
            e.attack = 3;
            e.health = 3;
            e.collectible = true;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::GrantWindfury {
                friendly_only: true,
            }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::IfAvailable,
            });
        }
        "NEW1_010" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Minion;
            e.cost = 8;
            e.attack = 3;
            e.health = 5;
            e.collectible = true;
            e.rarity = Some(Rarity::Legendary);
            e.keywords = vec![
                Keyword::Windfury,
                Keyword::Charge,
                Keyword::DivineShield,
                Keyword::Taunt,
            ];
        }
        "hexfrog" => {
            e.class = Class::Neutral;
            e.kind = CardKind::Minion;
            e.health = 1;
            e.race = Some(Race::Beast);
            e.rarity = Some(Rarity::Common);
            e.keywords = vec![Keyword::Taunt];
        }
        "EX1_tk11" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Minion;
            e.cost = 2;
            e.attack = 2;
            e.health = 3;
            e.rarity = Some(Rarity::Rare);
            e.keywords = vec![Keyword::Taunt];
        }
        "CS2_050" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Minion;
            e.cost = 1;
            e.attack = 1;
            e.health = 1;
            e.race = Some(Race::Totem);
            e.rarity = Some(Rarity::Free);
        }
        "CS2_051" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Minion;
            e.cost = 1;
            e.health = 2;
            e.race = Some(Race::Totem);
            e.rarity = Some(Rarity::Free);
            e.keywords = vec![Keyword::Taunt];
        }
        "CS2_052" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Minion;
            e.cost = 1;
            e.health = 2;
            e.race = Some(Race::Totem);
            e.rarity = Some(Rarity::Free);
            e.spell_damage = 1;
        }
        "NEW1_009" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Minion;
            e.cost = 1;
            e.health = 2;
            e.race = Some(Race::Totem);
            e.rarity = Some(Rarity::Free);
            e.end_of_turn = vec![EffectOp::HealFriendlyMinionsAtOwnTurnEnd { amount: 1 }];
        }
        _ => unreachable!(),
    }
    if &e != c {
        return Err(format!("Shaman shape drift: {:?}", c.id));
    }
    for token in match c.id.0.as_str() {
        "EX1_246" => &["hexfrog"][..],
        "EX1_248" => &["EX1_tk11"][..],
        _ => &[][..],
    } {
        if !cards.contains_key(&CardId::from(*token)) {
            return Err("missing Shaman token".into());
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shaman_operations_are_closed_and_distinct_from_legacy_damage() {
        assert!(operation(&EffectOp::AncestralSpirit));
        assert!(operation(&EffectOp::GrantWindfury {
            friendly_only: false
        }));
        assert!(!operation(&EffectOp::Damage {
            amount: 3,
            target: EffectTarget::Chosen
        }));
        assert!(!operation(&EffectOp::SummonRandomTotem));
    }
}
