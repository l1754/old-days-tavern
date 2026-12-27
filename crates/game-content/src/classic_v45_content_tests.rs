use super::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const RELEASE: &str = "classic-4944-classes-v45";
const MANIFEST: &str = include_str!("../../../content/releases/classic-4944-classes-v45.json");
const CARDS: &str = include_str!("../../../content/cards/classic-4944-classes-v45.json");
const ENGLISH: &str = include_str!("../../../content/sources/4944.enUS.cards.json");
const CHINESE: &str = include_str!("../../../content/sources/4944.zhCN.cards.json");

fn archive(text: &str) -> BTreeMap<String, Value> {
    let rows: Vec<Value> = serde_json::from_str(text).unwrap();
    let count = rows.len();
    let result: BTreeMap<_, _> = rows
        .into_iter()
        .map(|row| (row["id"].as_str().unwrap().to_owned(), row))
        .collect();
    assert_eq!(count, result.len());
    result
}

#[test]
fn v45_exact_bilingual_priest_source_ids_and_frozen_archive_bytes() {
    let expected: BTreeSet<String> = "CS1_112 CS1_113 CS1_129 CS1_130 CS2_003 CS2_004 CS2_234 CS2_235 CS2_236 DS1_233 EX1_091 EX1_332 EX1_334 EX1_335 EX1_339 EX1_341 EX1_345 EX1_350 EX1_591 EX1_621 EX1_622 EX1_623 EX1_624 EX1_625 EX1_626".split_whitespace().map(str::to_owned).collect();
    let content = classic_classes_v45().unwrap();
    let got: BTreeSet<_> = content
        .cards()
        .values()
        .filter(|c| c.collectible && c.class == Class::Priest)
        .map(|c| c.id.0.clone())
        .collect();
    assert_eq!(got, expected);
    for (text, hash) in [
        (
            ENGLISH,
            "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
        ),
        (
            CHINESE,
            "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
        ),
    ] {
        assert_eq!(format!("{:x}", Sha256::digest(text.as_bytes())), hash);
        let rows = archive(text);
        let selected: BTreeSet<_> = rows
            .values()
            .filter(|r| {
                r["playerClass"] == "PRIEST"
                    && r["collectible"] == true
                    && matches!(r["type"].as_str(), Some("MINION" | "SPELL" | "WEAPON"))
                    && matches!(r["set"].as_str(), Some("CORE" | "EXPERT1"))
            })
            .map(|r| r["id"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(selected, expected);
    }
    for id in ["EX1_345t", "EX1_625t", "EX1_625t2"] {
        assert!(!content.card(&id.into()).unwrap().collectible);
    }
}

#[test]
fn v45_all_375_definitions_match_archived_metadata_including_tokens() {
    let en = archive(ENGLISH);
    let zh = archive(CHINESE);
    let cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    assert_eq!(cards.len(), 375);
    assert_eq!(
        cards.iter().filter(|c| c["collectible"] == true).count(),
        307
    );
    for card in cards {
        let id = card["id"].as_str().unwrap();
        let raw = &en[id];
        assert_eq!(card["name"], zh[id]["name"], "{id} name");
        let title = |s: &str| {
            let lower = s.to_ascii_lowercase();
            format!("{}{}", lower[..1].to_ascii_uppercase(), &lower[1..])
        };
        assert_eq!(
            card["class"],
            title(raw["playerClass"].as_str().unwrap_or("NEUTRAL")),
            "{id} class"
        );
        let kind = match raw["type"].as_str().unwrap() {
            "MINION" => "Minion",
            "SPELL" => "Spell",
            "WEAPON" => "Weapon",
            "HERO_POWER" => "HeroPower",
            other => panic!("{other}"),
        };
        assert_eq!(card["kind"], kind, "{id} kind");
        for key in ["cost", "attack", "health", "durability"] {
            assert_eq!(
                card[key],
                raw.get(key).cloned().unwrap_or(json!(0)),
                "{id} {key}"
            );
        }
        assert_eq!(
            card["collectible"],
            raw.get("collectible").cloned().unwrap_or(json!(false)),
            "{id} collectible"
        );
        if let Some(rarity) = raw["rarity"].as_str() {
            assert_eq!(card["rarity"], title(rarity), "{id} rarity");
        }
    }
}

#[test]
fn v45_preserves_all_347_v44_json_definitions_and_frozen_bytes() {
    let old_text = include_str!("../../../content/cards/classic-4944-classes-v44.json");
    let old_manifest = include_str!("../../../content/releases/classic-4944-classes-v44.json");
    for (text, hash) in [
        (
            old_text,
            "7d1770b546f45247aa961da679203abb9c8ef56ebd299357a90cbff5a08731cc",
        ),
        (
            old_manifest,
            "39aa8baf8e9c4aaf545f344e01fc54bab123bc9a99100c2908c3c44817ca8b53",
        ),
    ] {
        assert_eq!(format!("{:x}", Sha256::digest(text.as_bytes())), hash);
    }
    let old: Vec<Value> = serde_json::from_str(old_text).unwrap();
    let new: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    assert_eq!(old.len(), 347);
    assert_eq!(new.len() - old.len(), 28);
    assert_eq!(&new[..347], old.as_slice());
    let before: Value = serde_json::from_str(old_manifest).unwrap();
    let after: Value = serde_json::from_str(MANIFEST).unwrap();
    assert_eq!(
        before["card_ids"],
        json!(&after["card_ids"].as_array().unwrap()[..347])
    );
    for field in [
        "historical_patch",
        "date",
        "rng_version",
        "status",
        "sources",
    ] {
        assert_eq!(before[field], after[field], "{field}");
    }
}

#[test]
fn v45_all_28_bilingual_mechanics_targets_and_metadata_are_source_locked() {
    let en = archive(ENGLISH);
    let zh = archive(CHINESE);
    let cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    let additions = &cards[347..];
    assert_eq!(additions.len(), 28);
    for c in additions {
        let id = c["id"].as_str().unwrap();
        for field in [
            "id",
            "cost",
            "type",
            "rarity",
            "set",
            "attack",
            "health",
            "durability",
            "mechanics",
            "race",
            "collectible",
            "playerClass",
            "playRequirements",
        ] {
            assert_eq!(en[id][field], zh[id][field], "{id}.{field}");
        }
        assert_eq!(c["revision"], "4944-r1");
        assert!(en[id].get("race").is_none());
        assert!(c.get("race").is_none());
    }
    // Capacity is an engine target constraint, not a fabricated content keyword.
    assert_eq!(
        en["EX1_091"]["playRequirements"]["REQ_MINION_CAP_IF_TARGET_AVAILABLE"],
        2
    );
    for id in ["CS1_113", "EX1_334", "EX1_345"] {
        assert_eq!(en[id]["playRequirements"]["REQ_NUM_MINION_SLOTS"], 1);
    }
}

#[test]
fn v45_exact_priest_effect_shapes_and_ability_fields() {
    let content = classic_classes_v45().unwrap();
    let cards = archive(CARDS);
    for (id, expected) in [
        ("CS1_112", json!([{"op":"HolyNova","damage":2,"healing":2}])),
        (
            "CS1_113",
            json!([{"op":"ControlChosenEnemyMinion","max_attack":null,"temporary":false}]),
        ),
        ("CS1_129", json!([{"op":"SetAttackToCurrentHealth"}])),
        (
            "CS1_130",
            json!([{"op":"Damage","amount":2,"target":"Chosen"}]),
        ),
        ("CS2_003", json!([{"op":"CopyRandomEnemyHandCard"}])),
        (
            "CS2_004",
            json!([{"op":"BuffMinionStats","attack":0,"health":2},{"op":"Draw","count":1}]),
        ),
        (
            "CS2_234",
            json!([{"op":"DestroyMinionWithAttackAtMost","attack":3}]),
        ),
        ("CS2_236", json!([{"op":"DoubleCurrentHealth"}])),
        (
            "DS1_233",
            json!([{"op":"Damage","amount":5,"target":"OpposingHero"}]),
        ),
        (
            "EX1_091",
            json!([{"op":"ControlChosenEnemyMinion","max_attack":2,"temporary":false}]),
        ),
        ("EX1_332", json!([{"op":"Silence"}])),
        (
            "EX1_334",
            json!([{"op":"ControlChosenEnemyMinion","max_attack":3,"temporary":true}]),
        ),
        ("EX1_339", json!([{"op":"CopyEnemyDeckCards","count":2}])),
        (
            "EX1_345",
            json!([{"op":"SummonCopyEnemyDeckMinion","fallback":"EX1_345t"}]),
        ),
        ("EX1_621", json!([{"op":"HealAllMinions","amount":4}])),
        (
            "EX1_622",
            json!([{"op":"DestroyMinionWithAttackAtLeast","attack":5}]),
        ),
        (
            "EX1_623",
            json!([{"op":"BuffFriendlyMinion","attack":0,"health":3}]),
        ),
        ("EX1_624", json!([{"op":"HolyFire","damage":5,"healing":5}])),
        ("EX1_625", json!([{"op":"UpgradeShadowform"}])),
        (
            "EX1_626",
            json!([{"op":"SilenceEnemyMinions"},{"op":"Draw","count":1}]),
        ),
        (
            "EX1_625t",
            json!([{"op":"Damage","amount":2,"target":"Chosen"}]),
        ),
        (
            "EX1_625t2",
            json!([{"op":"Damage","amount":3,"target":"Chosen"}]),
        ),
    ] {
        assert_eq!(cards[id]["effects"], expected, "{id}");
        assert!(content.card(&id.into()).is_some());
    }
    for (id, field, expected) in [
        ("CS2_235", "healed_minion_draw", json!(1)),
        ("EX1_335", "attack_equals_health", json!(true)),
        ("EX1_350", "spell_and_power_double", json!(true)),
        ("EX1_591", "healing_to_damage", json!(true)),
        (
            "EX1_341",
            "start_of_turn",
            json!([{"op":"HealRandomDamagedFriendlyCharacter","amount":3}]),
        ),
    ] {
        assert_eq!(cards[id][field], expected, "{id}.{field}");
        assert_eq!(cards[id]["effects"], json!([]));
    }
    for id in [
        "CS1_113", "CS1_129", "CS2_004", "CS2_234", "CS2_236", "EX1_332", "EX1_334", "EX1_622",
    ] {
        assert_eq!(
            cards[id]["targeting"],
            json!({"kind":"Minion","requirement":"Required"}),
            "{id}"
        );
    }
    for id in ["EX1_091", "EX1_623"] {
        assert_eq!(
            cards[id]["targeting"],
            json!({"kind":"Minion","requirement":"IfAvailable"}),
            "{id}"
        );
    }
    for id in ["CS1_130", "EX1_624", "EX1_625t", "EX1_625t2"] {
        assert_eq!(
            cards[id]["targeting"],
            json!({"kind":"Character","requirement":"Required"}),
            "{id}"
        );
    }
}

#[test]
fn v45_explicit_registration_keeps_v44_and_all_nine_decks_legal() {
    let content = classic_classes_v45().unwrap();
    assert_eq!(content.identity().release_id, RELEASE);
    assert_eq!(content.identity().ruleset_id, "classic-slice-rules-v107");
    println!("v45 content identity: {:?}", content.identity());
    let catalogs = available_catalogs().unwrap();
    for release in ["classic-4944-classes-v44", RELEASE] {
        assert_eq!(
            catalogs
                .iter()
                .filter(|c| c.identity().release_id == release)
                .count(),
            1
        );
        assert_eq!(playable_classes(release), Class::ALL.to_vec());
    }
    for class in Class::ALL {
        for release in ["classic-4944-classes-v44", RELEASE] {
            let catalog = catalogs
                .iter()
                .find(|c| c.identity().release_id == release)
                .unwrap();
            let deck = fixed_deck_for(release, class).unwrap();
            assert_eq!(deck.len(), 30);
            let mut counts = BTreeMap::new();
            for id in deck {
                let card = catalog.card(&id).unwrap();
                assert!(card.collectible);
                assert!(card.class == class || card.class == Class::Neutral);
                let count = counts.entry(id).or_insert(0);
                *count += 1;
                assert!(
                    *count
                        <= if card.rarity == Some(game_model::Rarity::Legendary) {
                            1
                        } else {
                            2
                        }
                );
            }
        }
        if class != Class::Priest {
            assert_eq!(
                fixed_deck_for(RELEASE, class).unwrap(),
                fixed_deck_for("classic-4944-classes-v44", class).unwrap()
            );
        }
    }
    for id in ["EX1_345t", "EX1_625t", "EX1_625t2"] {
        assert!(!content.card(&id.into()).unwrap().collectible);
        for class in Class::ALL {
            assert!(!fixed_deck_for(RELEASE, class).unwrap().contains(&id.into()));
        }
    }
}

#[test]
fn v45_loader_rejects_priest_whiteboards_changed_metadata_and_old_rules() {
    let cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    // Every added entity is closed, including the 0/1 fallback and both powers.
    for c in &cards[347..] {
        let id = c["id"].as_str().unwrap();
        let mut changed = cards.clone();
        changed.iter_mut().find(|c| c["id"] == id).unwrap()["cost"] =
            json!(c["cost"].as_u64().unwrap() + 1);
        assert!(
            load_json(MANIFEST, &serde_json::to_string(&changed).unwrap()).is_err(),
            "{id}.cost"
        );
    }
    for (id, field, value) in [
        ("CS1_112", "effects", json!([])),
        (
            "CS1_113",
            "effects",
            json!([{"op":"ControlChosenEnemyMinion","max_attack":0,"temporary":false}]),
        ),
        ("CS1_129", "targeting", Value::Null),
        (
            "CS2_004",
            "effects",
            json!([{"op":"BuffMinionStats","attack":0,"health":2}]),
        ),
        ("CS2_235", "healed_minion_draw", json!(0)),
        ("EX1_335", "attack_equals_health", json!(false)),
        ("EX1_341", "start_of_turn", json!([])),
        (
            "EX1_345",
            "effects",
            json!([{"op":"SummonCopyEnemyDeckMinion","fallback":"CS2_101t"}]),
        ),
        ("EX1_350", "spell_and_power_double", json!(false)),
        ("EX1_591", "healing_to_damage", json!(false)),
        (
            "EX1_622",
            "effects",
            json!([{"op":"DestroyMinionWithAttackAtLeast","attack":7}]),
        ),
        (
            "EX1_623",
            "effects",
            json!([{"op":"BuffFriendlyMinion","attack":1,"health":1}]),
        ),
        (
            "EX1_624",
            "effects",
            json!([{"op":"Damage","amount":5,"target":"Chosen"},{"op":"Heal","amount":5,"target":"ActingHero"}]),
        ),
        ("EX1_625", "effects", json!([])),
        ("EX1_626", "effects", json!([{"op":"Draw","count":1}])),
        ("EX1_345t", "collectible", json!(true)),
        ("EX1_625t", "collectible", json!(true)),
        ("EX1_625t2", "collectible", json!(true)),
    ] {
        let mut changed = cards.clone();
        changed.iter_mut().find(|c| c["id"] == id).unwrap()[field] = value;
        assert!(
            load_json(MANIFEST, &serde_json::to_string(&changed).unwrap()).is_err(),
            "{id}.{field}"
        );
    }
    for rules in ["classic-slice-rules-v106", "classic-slice-rules-v105"] {
        let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
        manifest["ruleset_id"] = json!(rules);
        assert!(load_json(&serde_json::to_string(&manifest).unwrap(), CARDS).is_err());
    }
}
