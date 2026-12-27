use super::*;
pub(super) fn operation(e: &EffectOp) -> bool {
    matches!(
        e,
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
            | EffectOp::WeaponBurst
    )
}
pub(super) fn validate(
    c: &CardDef,
    level: u16,
    cards: &BTreeMap<CardId, CardDef>,
) -> Result<bool, String> {
    let mut e = empty_archived_definition(c);
    e.class = Class::Rogue;
    e.collectible = true;
    match c.id.0.as_str() {
        "CS2_072" => {
            e.kind = CardKind::Spell;
            e.cost = 0;
            e.rarity = Some(Rarity::Free);

            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });

            e.effects = vec![EffectOp::DamageUndamaged { amount: 2 }];
        }
        "CS2_073" => {
            e.kind = CardKind::Spell;
            e.cost = 1;
            e.rarity = Some(Rarity::Common);

            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });

            e.effects = vec![EffectOp::ComboAttack { base: 2, combo: 4 }];
        }
        "CS2_074" => {
            e.kind = CardKind::Spell;
            e.cost = 1;
            e.rarity = Some(Rarity::Free);

            e.effects = vec![EffectOp::BuffWeapon {
                attack: 2,
                durability: 0,
            }];
        }
        "CS2_075" => {
            e.kind = CardKind::Spell;
            e.cost = 1;
            e.rarity = Some(Rarity::Free);

            e.effects = vec![EffectOp::Damage {
                amount: 3,
                target: EffectTarget::OpposingHero,
            }];
        }
        "CS2_076" => {
            e.kind = CardKind::Spell;
            e.cost = 5;
            e.rarity = Some(Rarity::Free);

            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });

            e.effects = vec![EffectOp::DestroyEnemyMinion];
        }
        "CS2_077" => {
            e.kind = CardKind::Spell;
            e.cost = 7;
            e.rarity = Some(Rarity::Common);

            e.effects = vec![EffectOp::Draw { count: 4 }];
        }
        "CS2_080" => {
            e.kind = CardKind::Weapon;
            e.cost = 5;
            e.rarity = Some(Rarity::Common);
            e.attack = 3;
            e.durability = 4;
        }
        "CS2_233" => {
            e.kind = CardKind::Spell;
            e.cost = 2;
            e.rarity = Some(Rarity::Rare);

            e.effects = vec![EffectOp::WeaponBurst];
        }
        "EX1_124" => {
            e.kind = CardKind::Spell;
            e.cost = 2;
            e.rarity = Some(Rarity::Common);

            e.targeting = Some(Targeting {
                kind: TargetKind::Character,
                requirement: TargetRequirement::Required,
            });

            e.effects = vec![EffectOp::ComboDamage { base: 2, combo: 4 }];
        }
        "EX1_126" => {
            e.kind = CardKind::Spell;
            e.cost = 2;
            e.rarity = Some(Rarity::Common);

            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });

            e.effects = vec![EffectOp::StrikeAdjacent];
        }
        "EX1_128" => {
            e.kind = CardKind::Spell;
            e.cost = 1;
            e.rarity = Some(Rarity::Common);

            e.effects = vec![EffectOp::ConcealFriendly];
        }
        "EX1_129" => {
            e.kind = CardKind::Spell;
            e.cost = 3;
            e.rarity = Some(Rarity::Common);

            e.effects = vec![
                EffectOp::DamageMinions {
                    amount: 1,
                    scope: MinionScope::Enemy,
                },
                EffectOp::Draw { count: 1 },
            ];
        }
        "EX1_131" => {
            e.kind = CardKind::Minion;
            e.cost = 2;
            e.rarity = Some(Rarity::Common);
            e.attack = 2;
            e.health = 2;

            e.effects = vec![EffectOp::ComboSummon {
                card: "EX1_131t".into(),
            }];
        }
        "EX1_133" => {
            e.kind = CardKind::Weapon;
            e.cost = 3;
            e.rarity = Some(Rarity::Rare);
            e.attack = 2;
            e.durability = 2;
            e.targeting = Some(Targeting {
                kind: TargetKind::Character,
                requirement: TargetRequirement::IfAvailable,
            });

            e.effects = vec![EffectOp::ComboDamage { base: 1, combo: 2 }];
        }
        "EX1_134" => {
            e.kind = CardKind::Minion;
            e.cost = 3;
            e.rarity = Some(Rarity::Rare);
            e.attack = 3;
            e.health = 3;
            e.targeting = Some(Targeting {
                kind: TargetKind::Character,
                requirement: TargetRequirement::IfAvailable,
            });

            e.effects = vec![EffectOp::ComboDamage { base: 0, combo: 2 }];
        }
        "EX1_137" => {
            e.kind = CardKind::Spell;
            e.cost = 3;
            e.rarity = Some(Rarity::Rare);

            e.effects = vec![
                EffectOp::Damage {
                    amount: 2,
                    target: EffectTarget::OpposingHero,
                },
                EffectOp::ComboReturnNextTurn,
            ];
        }
        "EX1_144" => {
            e.kind = CardKind::Spell;
            e.cost = 0;
            e.rarity = Some(Rarity::Common);

            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });

            e.effects = vec![EffectOp::ReturnFriendlyDiscount { amount: 2 }];
        }
        "EX1_145" => {
            e.kind = CardKind::Spell;
            e.cost = 0;
            e.rarity = Some(Rarity::Epic);

            e.effects = vec![EffectOp::NextSpellDiscount { amount: 3 }];
        }
        "EX1_278" => {
            e.kind = CardKind::Spell;
            e.cost = 2;
            e.rarity = Some(Rarity::Common);

            e.targeting = Some(Targeting {
                kind: TargetKind::Character,
                requirement: TargetRequirement::Required,
            });

            e.effects = vec![EffectOp::DamageChosenAndDraw {
                amount: 1,
                count: 1,
            }];
        }
        "EX1_522" => {
            e.kind = CardKind::Minion;
            e.cost = 2;
            e.rarity = Some(Rarity::Epic);
            e.attack = 1;
            e.health = 1;

            e.keywords = vec![Keyword::Stealth, Keyword::Poisonous];
        }
        "EX1_581" => {
            e.kind = CardKind::Spell;
            e.cost = 2;
            e.rarity = Some(Rarity::Free);

            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });

            e.effects = vec![EffectOp::ReturnEnemyMinion];
        }
        "EX1_613" => {
            e.kind = CardKind::Minion;
            e.cost = 3;
            e.rarity = Some(Rarity::Legendary);
            e.attack = 2;
            e.health = 2;

            e.effects = vec![EffectOp::StatsPerPriorCard { amount: 2 }];
        }
        "NEW1_004" => {
            e.kind = CardKind::Spell;
            e.cost = 6;
            e.rarity = Some(Rarity::Common);

            e.effects = vec![EffectOp::ReturnAllMinions];
        }
        "NEW1_005" => {
            e.kind = CardKind::Minion;
            e.cost = 6;
            e.rarity = Some(Rarity::Epic);
            e.attack = 5;
            e.health = 3;
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::IfAvailable,
            });

            e.effects = vec![EffectOp::ComboReturnMinion];
        }
        "NEW1_006" => {
            e.kind = CardKind::Spell;
            e.cost = 1;
            e.rarity = Some(Rarity::Epic);

            e.effects = vec![EffectOp::ComboDraw { base: 1, combo: 2 }];
        }
        "NEW1_014" => {
            e.kind = CardKind::Minion;
            e.cost = 4;
            e.rarity = Some(Rarity::Rare);
            e.attack = 4;
            e.health = 4;
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::IfAvailable,
            });

            e.effects = vec![EffectOp::GrantStealth];
        }
        "EX1_131t" => {
            e.kind = CardKind::Minion;
            e.cost = 1;
            e.rarity = None;
            e.attack = 2;
            e.health = 1;
            e.collectible = false;
        }
        _ => {
            if c.effects
                .iter()
                .chain(&c.deathrattle)
                .chain(&c.end_of_turn)
                .chain(c.choices.iter().flat_map(|b| &b.effects))
                .any(operation)
            {
                return Err("unexpected combo or Rogue effect".into());
            }
            return Ok(false);
        }
    }
    if level < 110 || &e != c {
        return Err(format!("invalid v110 Rogue definition {:?}", c.id));
    }
    if c.id.0 == "EX1_131" && !cards.contains_key(&CardId::from("EX1_131t")) {
        return Err("missing Defias token".into());
    }
    Ok(true)
}
