//! Bound only the new trigger shapes to their archived definitions.
use super::*;

// Check the entire frozen wire definition, including inherited revisions, choice
// branches and trigger placement. Never accept a caller-supplied digest as proof.
pub(super) fn check_workshop(
    manifest: &ReleaseManifest,
    cards: &BTreeMap<CardId, CardDef>,
) -> Result<(), String> {
    type Archive = (ReleaseManifest, BTreeMap<CardId, CardDef>);
    static ARCHIVE: std::sync::OnceLock<Archive> = std::sync::OnceLock::new();
    static PREVIOUS: std::sync::OnceLock<Archive> = std::sync::OnceLock::new();
    let current = manifest.ruleset_id == "gvg-7234-rules-v3";
    let (cache, meta, data) = if current {
        (
            &ARCHIVE,
            include_str!("../../../content/releases/gvg-7234-classes-v1.json"),
            include_str!("../../../content/cards/gvg-7234-classes-v1.json"),
        )
    } else {
        (
            &PREVIOUS,
            include_str!("../../../content/history/0.60.18/releases/gvg-7234-classes-v1.json"),
            include_str!("../../../content/history/0.60.18/cards/gvg-7234-classes-v1.json"),
        )
    };
    let (release, expected) = cache.get_or_init(|| {
        let list: Vec<CardDef> = serde_json::from_str(data).expect("archived 7234 definitions");
        (
            serde_json::from_str(meta).expect("archived 7234 manifest"),
            list.into_iter().map(|c| (c.id.clone(), c)).collect(),
        )
    });
    // v1 saves bind the same frozen pool with the old summon order.
    let historic = manifest.ruleset_id == "gvg-7234-rules-v1"
        && manifest
            == &ReleaseManifest {
                ruleset_id: "gvg-7234-rules-v1".into(),
                ..release.clone()
            };
    if (manifest != release && !historic)
        || cards != expected
        || cards.len() != 636 + usize::from(current)
        || cards.values().filter(|c| c.collectible).count() != 535
    {
        return Err("invalid cumulative 7234 definitions".into());
    }
    Ok(())
}

pub(super) fn check_pool(
    manifest: &ReleaseManifest,
    cards: &BTreeMap<CardId, CardDef>,
) -> Result<(), String> {
    let ids = &manifest.battlecry_ids;
    if cards.len() != 494 + usize::from(manifest.ruleset_id == "naxx-6284-rules-v3")
        || cards.values().filter(|c| c.collectible).count() != 413
        || cards.keys().filter(|k| k.0.starts_with("FP1_")).count() != 35
        || ids.len() != 80
        || !ids.windows(2).all(|pair| pair[0] < pair[1])
        || ids.iter().any(|id| !cards.contains_key(id))
    {
        return Err("invalid cumulative 6284 inventory".into());
    }
    Ok(())
}

pub(super) fn validate(c: &CardDef) -> Result<(), String> {
    use EffectOp::*;
    let id = c.id.0.as_str();
    let mut e = empty_archived_definition(c);
    e.revision = "6284-r1".into();
    e.kind = CardKind::Minion;
    e.class = Class::Neutral;
    e.collectible = !id.ends_with('t');
    let stats = match id {
        "FP1_001" => {
            e.deathrattle = vec![Heal {
                amount: 5,
                target: EffectTarget::OpposingHero,
            }];
            (1, 2, 3, 1)
        }
        "FP1_002" => {
            e.race = Some(Race::Beast);
            e.deathrattle = vec![SummonToken {
                card: "FP1_002t".into(),
                count: 2,
            }];
            (2, 1, 2, 1)
        }
        "FP1_002t" => (1, 1, 1, 0),
        "FP1_003" => {
            e.effects = vec![CopySelfAtTurnEnd];
            (2, 1, 2, 4)
        }
        "FP1_004" => {
            e.deathrattle = vec![PutSecretFromDeck];
            (2, 2, 2, 1)
        }
        "FP1_005" => {
            e.keywords = vec![Keyword::Stealth];
            e.start_of_turn = vec![StartTurnEffect::GrowSelf];
            (3, 2, 2, 4)
        }
        "FP1_007" => {
            e.deathrattle = vec![SummonToken {
                card: "FP1_007t".into(),
                count: 1,
            }];
            (2, 0, 2, 3)
        }
        "FP1_007t" => (3, 4, 4, 3),
        "FP1_008" => {
            e.keywords = vec![Keyword::Elusive];
            (5, 4, 6, 1)
        }
        "FP1_009" => {
            e.keywords = vec![Keyword::Taunt];
            e.deathrattle = vec![OpponentSummonsFromDeck];
            (3, 2, 8, 3)
        }
        "FP1_010" => {
            e.race = Some(Race::Beast);
            e.keywords = vec![Keyword::Poisonous];
            (6, 2, 8, 5)
        }
        "FP1_011" => {
            e.class = Class::Hunter;
            e.race = Some(Race::Beast);
            e.deathrattle = vec![CreateRandomBeast];
            (1, 1, 1, 1)
        }
        "FP1_012" => {
            e.keywords = vec![Keyword::Taunt];
            e.deathrattle = vec![SummonToken {
                card: "FP1_012t".into(),
                count: 1,
            }];
            (5, 3, 5, 3)
        }
        "FP1_012t" => {
            e.keywords = vec![Keyword::Taunt];
            (1, 1, 2, 0)
        }
        "FP1_013" => {
            e.end_of_turn = vec![SummonMinionsDiedThisTurn];
            (8, 6, 8, 5)
        }
        "FP1_014" | "FP1_015" => {
            let first = id == "FP1_014";
            e.deathrattle = vec![SummonTokenIfDied {
                card: "FP1_014t".into(),
                count: 1,
                requires: if first { "FP1_015" } else { "FP1_014" }.into(),
            }];
            if first {
                (5, 7, 4, 5)
            } else {
                (5, 4, 7, 5)
            }
        }
        "FP1_014t" => (10, 11, 11, 5),
        "FP1_016" => {
            e.effects = vec![SilenceOtherFriends];
            (4, 3, 5, 3)
        }
        "FP1_017" => {
            e.effects = vec![BattlecryTax];
            (2, 1, 4, 1)
        }
        "FP1_018" => {
            e.class = Class::Mage;
            e.kind = CardKind::Spell;
            e.secret = Some(SecretEffect::CopyDeadMinion);
            (3, 0, 0, 1)
        }
        "FP1_019" => {
            e.class = Class::Druid;
            e.kind = CardKind::Spell;
            e.effects = vec![ReplaceBoards {
                card: "FP1_019t".into(),
            }];
            (4, 0, 0, 1)
        }
        "FP1_019t" => {
            e.class = Class::Druid;
            (1, 2, 2, 0)
        }
        "FP1_020" => {
            e.class = Class::Paladin;
            e.kind = CardKind::Spell;
            e.secret = Some(SecretEffect::BuffSurvivor);
            (1, 0, 0, 1)
        }
        "FP1_021" => {
            e.class = Class::Warrior;
            e.kind = CardKind::Weapon;
            e.durability = 2;
            e.deathrattle = vec![DamageMinions {
                amount: 1,
                scope: MinionScope::All,
            }];
            (4, 4, 0, 1)
        }
        "FP1_022" => {
            e.class = Class::Warlock;
            e.race = Some(Race::Demon);
            e.deathrattle = vec![SummonHandDemon];
            (4, 3, 4, 1)
        }
        "FP1_023" => {
            e.class = Class::Priest;
            e.deathrattle = vec![BuffRandomFriendlyMinion {
                attack: 0,
                health: 3,
            }];
            (3, 3, 4, 1)
        }
        "FP1_024" => {
            e.keywords = vec![Keyword::Taunt];
            e.deathrattle = vec![DamageMinions {
                amount: 1,
                scope: MinionScope::All,
            }];
            (2, 1, 3, 1)
        }
        "FP1_025" => {
            e.class = Class::Shaman;
            e.kind = CardKind::Spell;
            e.effects = vec![Reincarnate];
            e.targeting = Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required,
            });
            (2, 0, 0, 1)
        }
        "FP1_026" => {
            e.class = Class::Rogue;
            e.deathrattle = vec![ReturnRandomFriend];
            (4, 5, 5, 1)
        }
        "FP1_027" => {
            e.start_of_turn = vec![StartTurnEffect::RestoreSelf];
            (3, 1, 4, 1)
        }
        "FP1_028" => {
            e.effects = vec![GrowOnDeathrattleSummon];
            (1, 1, 2, 1)
        }
        "FP1_029" => {
            e.deathrattle = vec![OpponentDraws { count: 1 }];
            (3, 4, 4, 1)
        }
        "FP1_030" => {
            e.effects = vec![TaxNextTurnSpells];
            (5, 5, 5, 5)
        }
        "FP1_031" => {
            e.effects = vec![DoubleDeathrattles];
            (4, 1, 7, 5)
        }
        _ => return Err(format!("unknown expansion definition {id}")),
    };
    (e.cost, e.attack, e.health) = (stats.0, stats.1, stats.2);
    e.rarity = match stats.3 {
        1 => Some(Rarity::Common),
        3 => Some(Rarity::Rare),
        4 => Some(Rarity::Epic),
        5 => Some(Rarity::Legendary),
        _ => None,
    };
    if e != *c {
        return Err(format!("expansion definition drift {id}"));
    }
    Ok(())
}
