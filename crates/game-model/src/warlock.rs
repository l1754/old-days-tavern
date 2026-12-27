//! Closed Classic 4944 Warlock shapes; new semantics never enter old profiles.
use super::*;
pub(super) const BANE_POOL: [&str; 6] = [
    "EX1_306", "CS2_065", "EX1_319", "EX1_301", "CS2_059", "CS2_064",
];
pub(super) fn operation(e: &EffectOp) -> bool {
    matches!(
        e,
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
            | EffectOp::Shadowflame
    )
}
pub(super) fn validate(
    c: &CardDef,
    level: u16,
    cards: &BTreeMap<CardId, CardDef>,
) -> Result<bool, String> {
    let known = matches!(
        c.id.0.as_str(),
        "CS2_057"
            | "CS2_059"
            | "CS2_061"
            | "CS2_062"
            | "CS2_063"
            | "CS2_064"
            | "CS2_065"
            | "EX1_301"
            | "EX1_302"
            | "EX1_303"
            | "EX1_304"
            | "EX1_306"
            | "EX1_308"
            | "EX1_309"
            | "EX1_310"
            | "EX1_312"
            | "EX1_313"
            | "EX1_315"
            | "EX1_316"
            | "EX1_317"
            | "EX1_319"
            | "EX1_320"
            | "EX1_323"
            | "EX1_596"
            | "NEW1_003"
            | "EX1_317t"
            | "EX1_tk34"
            | "EX1_tk33"
            | "EX1_323w"
            | "EX1_323h"
    );
    if !known {
        if c.kind == CardKind::Hero
            || c.friendly_minion_cost_discount > 0
            || c.targeting
                .is_some_and(|t| t.kind == TargetKind::DemonCharacter)
            || c.effects
                .iter()
                .chain(&c.deathrattle)
                .chain(&c.end_of_turn)
                .any(operation)
            || (c.race == Some(Race::Demon)
                && (level < 108 || !matches!(c.id.0.as_str(), "EX1_598" | "EX1_614")))
        {
            return Err("Warlock shape requires its archived v108 card".into());
        }
        return Ok(false);
    }
    if level < 108 {
        return Err("Warlock cards require v108 rules".into());
    }
    let mut e = c.clone();
    e.overload = 0;
    e.overload_play_stats = 0;
    e.revision = Default::default();

    e.race = Default::default();
    e.cost = Default::default();
    e.attack = Default::default();
    e.health = Default::default();
    e.durability = Default::default();
    e.collectible = Default::default();
    e.keywords = Default::default();
    e.effects = Default::default();
    e.hero_attack_heal = Default::default();
    e.friendly_summon_stats = Default::default();
    e.choices = Default::default();
    e.deathrattle = Default::default();
    e.end_of_turn = Default::default();
    e.start_of_turn = Default::default();
    e.targeting = Default::default();
    e.spell_damage = Default::default();
    e.spell_cast_attack = Default::default();
    e.spell_cast_draw = Default::default();
    e.spell_cast_copy_to_opponent = Default::default();
    e.spell_cast_add_card = Default::default();
    e.spell_cast_damage_all_minions = Default::default();
    e.spell_cast_summon_card = Default::default();
    e.spell_cast_temporary_attack = Default::default();
    e.secret = Default::default();
    e.card_play_stats = Default::default();
    e.card_play_summon = Default::default();
    e.healed_character_attack = Default::default();
    e.secret_play_stats = Default::default();
    e.friendly_summon_charge_max_attack = Default::default();
    e.spell_cost_discount = Default::default();
    e.friendly_minion_cost_increase = Default::default();
    e.global_minion_cost_increase = Default::default();
    e.friendly_minion_damage_armor = Default::default();
    e.minion_damage_attack = Default::default();
    e.minion_death_attack = Default::default();
    e.friendly_minion_death_draw = Default::default();
    e.friendly_beast_death_stats = Default::default();
    e.friendly_beast_summon_draw = Default::default();
    e.friendly_beast_charge_aura = Default::default();
    e.self_damage_draw = Default::default();
    e.self_damage_attack = Default::default();
    e.damaged_attack = Default::default();
    e.damaged_windfury = Default::default();
    e.damaged_weapon_attack = Default::default();
    e.minion_attack_reduces_attack = Default::default();
    e.cost_reduction = Default::default();
    e.friendly_other_attack_aura = Default::default();
    e.friendly_other_health_aura = Default::default();
    e.adjacent_attack_aura = Default::default();
    e.race_other_attack_aura = Default::default();
    e.race_other_health_aura = Default::default();
    e.race_other_friendly_only = Default::default();
    e.murloc_summon_attack = Default::default();
    e.murloc_other_attack_aura = Default::default();
    e.first_minion_cost_discount = Default::default();
    e.summon_damage_random_enemy = Default::default();
    e.rarity = Default::default();
    e.healing_to_damage = Default::default();
    e.spell_and_power_double = Default::default();
    e.healed_minion_draw = Default::default();
    e.attack_equals_health = Default::default();
    e.friendly_minion_cost_discount = Default::default();
    e.revision = "4944-r1".into();
    match c.id.0.as_str() {
        "CS2_057" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Spell;
            e.cost = 3;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Free);
            e.effects = vec![EffectOp::Damage {
                amount: 4,
                target: EffectTarget::Chosen,
            }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });
        }
        "CS2_059" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Minion;
            e.cost = 1;
            e.attack = 0;
            e.health = 1;
            e.durability = 0;
            e.collectible = true;
            e.race = Some(Race::Demon);
            e.rarity = Some(Rarity::Common);
            e.effects = vec![];
            e.keywords = vec![Keyword::Stealth];
            e.end_of_turn = vec![EffectOp::BuffRandomFriendlyMinion {
                attack: 0,
                health: 1,
            }];
        }
        "CS2_061" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Spell;
            e.cost = 3;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Free);
            e.effects = vec![EffectOp::DamageAndHealActingHero {
                damage: 2,
                healing: 2,
            }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Character,
                requirement: TargetRequirement::Required,
            });
        }
        "CS2_062" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Spell;
            e.cost = 4;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Free);
            e.effects = vec![EffectOp::DamageAllCharacters {
                amount: 3,
                except_source: false,
            }];
        }
        "CS2_063" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Spell;
            e.cost = 1;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::CorruptEnemyMinion];
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });
        }
        "CS2_064" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Minion;
            e.cost = 6;
            e.attack = 6;
            e.health = 6;
            e.durability = 0;
            e.collectible = true;
            e.race = Some(Race::Demon);
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::DamageAllCharacters {
                amount: 1,
                except_source: true,
            }];
        }
        "CS2_065" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Minion;
            e.cost = 1;
            e.attack = 1;
            e.health = 3;
            e.durability = 0;
            e.collectible = true;
            e.race = Some(Race::Demon);
            e.rarity = Some(Rarity::Free);
            e.effects = vec![];
            e.keywords = vec![Keyword::Taunt];
        }
        "EX1_301" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Minion;
            e.cost = 3;
            e.attack = 3;
            e.health = 5;
            e.durability = 0;
            e.collectible = true;
            e.race = Some(Race::Demon);
            e.rarity = Some(Rarity::Rare);
            e.effects = vec![EffectOp::DestroyManaCrystal { amount: 1 }];
            e.keywords = vec![Keyword::Taunt];
        }
        "EX1_302" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Spell;
            e.cost = 1;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::DamageAndDrawIfKilled { amount: 1 }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });
        }
        "EX1_303" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Spell;
            e.cost = 4;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Rare);
            e.effects = vec![EffectOp::Shadowflame];
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });
        }
        "EX1_304" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Minion;
            e.cost = 3;
            e.attack = 3;
            e.health = 3;
            e.durability = 0;
            e.collectible = true;
            e.race = Some(Race::Demon);
            e.rarity = Some(Rarity::Rare);
            e.effects = vec![EffectOp::ConsumeAdjacentMinions];
        }
        "EX1_306" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Minion;
            e.cost = 2;
            e.attack = 4;
            e.health = 3;
            e.durability = 0;
            e.collectible = true;
            e.race = Some(Race::Demon);
            e.rarity = Some(Rarity::Free);
            e.effects = vec![EffectOp::DiscardRandomHand { count: 1 }];
        }
        "EX1_308" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Spell;
            e.cost = 0;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::DamageAndDiscard {
                damage: 4,
                discard: 1,
            }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Character,
                requirement: TargetRequirement::Required,
            });
        }
        "EX1_309" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Spell;
            e.cost = 6;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Rare);
            e.effects = vec![EffectOp::DestroyMinionAndHealActingHero { healing: 3 }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });
        }
        "EX1_310" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Minion;
            e.cost = 5;
            e.attack = 5;
            e.health = 7;
            e.durability = 0;
            e.collectible = true;
            e.race = Some(Race::Demon);
            e.rarity = Some(Rarity::Rare);
            e.effects = vec![EffectOp::DiscardRandomHand { count: 2 }];
            e.keywords = vec![Keyword::Charge];
        }
        "EX1_312" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Spell;
            e.cost = 8;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Epic);
            e.effects = vec![EffectOp::DestroyAllMinions];
        }
        "EX1_313" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Minion;
            e.cost = 4;
            e.attack = 5;
            e.health = 6;
            e.durability = 0;
            e.collectible = true;
            e.race = Some(Race::Demon);
            e.rarity = Some(Rarity::Epic);
            e.effects = vec![EffectOp::Damage {
                amount: 5,
                target: EffectTarget::ActingHero,
            }];
        }
        "EX1_315" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Minion;
            e.cost = 4;
            e.attack = 0;
            e.health = 4;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![];
            e.friendly_minion_cost_discount = 2;
        }
        "EX1_316" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Spell;
            e.cost = 1;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::PowerOverwhelming {
                attack: 4,
                health: 4,
            }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });
        }
        "EX1_317" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Spell;
            e.cost = 3;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::DrawDemonsOrCreateImps {
                count: 2,
                fallback: "EX1_317t".into(),
            }];
        }
        "EX1_319" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Minion;
            e.cost = 1;
            e.attack = 3;
            e.health = 2;
            e.durability = 0;
            e.collectible = true;
            e.race = Some(Race::Demon);
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::Damage {
                amount: 3,
                target: EffectTarget::ActingHero,
            }];
        }
        "EX1_320" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Spell;
            e.cost = 5;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Epic);
            e.effects = vec![EffectOp::DamageAndSummonDemonIfKilled {
                amount: 2,
                demons: BANE_POOL.iter().map(|s| (*s).into()).collect(),
            }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Character,
                requirement: TargetRequirement::Required,
            });
        }
        "EX1_323" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Minion;
            e.cost = 9;
            e.attack = 3;
            e.health = 15;
            e.durability = 0;
            e.collectible = true;
            e.race = Some(Race::Demon);
            e.rarity = Some(Rarity::Legendary);
            e.effects = vec![EffectOp::ReplaceHero {
                hero: "EX1_323h".into(),
                hero_power: "EX1_tk33".into(),
                weapon: "EX1_323w".into(),
            }];
        }
        "EX1_596" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Spell;
            e.cost = 2;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::Demonfire {
                damage: 2,
                attack: 2,
                health: 2,
            }];
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });
        }
        "NEW1_003" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Spell;
            e.cost = 0;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = true;
            e.race = None;
            e.rarity = Some(Rarity::Common);
            e.effects = vec![EffectOp::SacrificialPact { healing: 5 }];
            e.targeting = Some(Targeting {
                kind: TargetKind::DemonCharacter,
                requirement: TargetRequirement::Required,
            });
        }
        "EX1_317t" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Minion;
            e.cost = 1;
            e.attack = 1;
            e.health = 1;
            e.durability = 0;
            e.collectible = false;
            e.race = Some(Race::Demon);
            e.rarity = Some(Rarity::Common);
            e.effects = vec![];
        }
        "EX1_tk34" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Minion;
            e.cost = 6;
            e.attack = 6;
            e.health = 6;
            e.durability = 0;
            e.collectible = false;
            e.race = Some(Race::Demon);
            e.rarity = Some(Rarity::Common);
            e.effects = vec![];
        }
        "EX1_tk33" => {
            e.class = Class::Warlock;
            e.kind = CardKind::HeroPower;
            e.cost = 2;
            e.attack = 0;
            e.health = 0;
            e.durability = 0;
            e.collectible = false;
            e.race = None;
            e.rarity = None;
            e.effects = vec![EffectOp::SummonToken {
                card: "EX1_tk34".into(),
                count: 1,
            }];
        }
        "EX1_323w" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Weapon;
            e.cost = 3;
            e.attack = 3;
            e.health = 0;
            e.durability = 8;
            e.collectible = false;
            e.race = None;
            e.rarity = None;
            e.effects = vec![];
        }
        "EX1_323h" => {
            e.class = Class::Warlock;
            e.kind = CardKind::Hero;
            e.cost = 0;
            e.attack = 0;
            e.health = 15;
            e.durability = 0;
            e.collectible = false;
            e.race = Some(Race::Demon);
            e.rarity = Some(Rarity::Legendary);
            e.effects = vec![];
        }
        _ => unreachable!(),
    }
    if &e != c {
        return Err(format!("v108 archived Warlock shape drift: {:?}", c.id));
    }
    if c.id.0 == "EX1_317"
        && !cards.get(&"EX1_317t".into()).is_some_and(|d| {
            d.kind == CardKind::Minion
                && d.class == Class::Warlock
                && !d.collectible
                && d.race == Some(Race::Demon)
        })
    {
        return Err("missing Sense Demons fallback".into());
    }
    if c.id.0 == "EX1_323" {
        for (id, kind) in [
            ("EX1_323h", CardKind::Hero),
            ("EX1_tk33", CardKind::HeroPower),
            ("EX1_323w", CardKind::Weapon),
        ] {
            if !cards.get(&id.into()).is_some_and(|d| d.kind == kind) {
                return Err("missing Jaraxxus derivative".into());
            }
        }
    }
    for id in if c.id.0 == "EX1_320" {
        BANE_POOL.as_slice()
    } else {
        &[]
    } {
        if !cards
            .get(&(*id).into())
            .is_some_and(|d| d.race == Some(Race::Demon) && d.kind == CardKind::Minion)
        {
            return Err("missing Bane demon".into());
        }
    }
    Ok(true)
}
