use super::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const RELEASE: &str = "classic-4944-classes-v44";
const MANIFEST: &str = include_str!("../../../content/releases/classic-4944-classes-v44.json");
const CARDS: &str = include_str!("../../../content/cards/classic-4944-classes-v44.json");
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
fn v44_exact_bilingual_paladin_source_ids_and_frozen_archive_bytes() {
    let expected: BTreeSet<String> = "CS2_087 CS2_088 CS2_089 CS2_091 CS2_092 CS2_093 CS2_094 CS2_097 EX1_130 EX1_132 EX1_136 EX1_349 EX1_354 EX1_355 EX1_360 EX1_362 EX1_363 EX1_365 EX1_366 EX1_371 EX1_379 EX1_382 EX1_383 EX1_384 EX1_619".split_whitespace().map(str::to_owned).collect();
    let content = classic_classes_v44().unwrap();
    let got: BTreeSet<_> = content
        .cards()
        .values()
        .filter(|c| c.collectible && c.class == Class::Paladin)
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
                r["playerClass"] == "PALADIN"
                    && r["collectible"] == true
                    && matches!(r["type"].as_str(), Some("MINION" | "SPELL" | "WEAPON"))
                    && matches!(r["set"].as_str(), Some("CORE" | "EXPERT1"))
            })
            .map(|r| r["id"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(selected, expected);
    }
    for id in ["EX1_130a", "EX1_383t"] {
        assert!(!content.card(&id.into()).unwrap().collectible);
    }
}

#[test]
fn v44_all_347_definitions_match_archived_metadata_including_tokens() {
    let en = archive(ENGLISH);
    let zh = archive(CHINESE);
    let cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    assert_eq!(cards.len(), 347);
    assert_eq!(
        cards.iter().filter(|c| c["collectible"] == true).count(),
        282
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
fn v44_preserves_v43_behavior_and_all_nine_dragon_fixes() {
    let old: Vec<Value> = serde_json::from_str(include_str!(
        "../../../content/cards/classic-4944-classes-v43.json"
    ))
    .unwrap();
    let new: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    let mut rarity_restorations = 0;
    for (before, after) in old.iter().zip(&new) {
        let mut expected = before.clone();
        if expected["rarity"] != after["rarity"] {
            rarity_restorations += 1;
            expected["rarity"] = after["rarity"].clone();
        }
        assert_eq!(&expected, after, "{}", before["id"]);
    }
    assert_eq!(old.len(), 320);
    assert_eq!(rarity_restorations, 83);
    let content = classic_classes_v44().unwrap();
    for id in [
        "EX1_043",
        "EX1_116t",
        "EX1_284",
        "EX1_561",
        "EX1_562",
        "EX1_563",
        "NEW1_023",
        "ds1_whelptoken",
        "NEW1_030",
    ] {
        assert_eq!(
            content.card(&id.into()).unwrap().race,
            Some(game_model::Race::Dragon)
        );
    }
}

#[test]
fn v44_explicit_registration_and_all_nine_fixed_decks_are_legal() {
    let content = classic_classes_v44().unwrap();
    assert_eq!(content.identity().release_id, RELEASE);
    assert_eq!(content.identity().ruleset_id, "classic-slice-rules-v106");
    let catalogs = available_catalogs_for_test();
    assert!(catalogs.contains(&"classic-4944-classes-v43".to_owned()));
    assert!(catalogs.contains(&RELEASE.to_owned()));
    assert_eq!(playable_classes(RELEASE), Class::ALL.to_vec());
    for class in Class::ALL {
        let deck = fixed_deck_for(RELEASE, class).unwrap();
        assert_eq!(deck.len(), 30);
        let mut counts = BTreeMap::new();
        for id in deck {
            let card = content.card(&id).unwrap();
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
        if class != Class::Paladin {
            assert_eq!(
                fixed_deck_for(RELEASE, class).unwrap(),
                fixed_deck_for("classic-4944-classes-v43", class).unwrap()
            );
        }
    }
}

fn available_catalogs_for_test() -> Vec<String> {
    available_catalogs()
        .unwrap()
        .into_iter()
        .map(|catalog| catalog.identity().release_id.clone())
        .collect()
}

#[test]
fn v44_loader_rejects_whiteboard_mutations_and_old_rules() {
    let cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    for (id, field, value) in [
        ("CS2_087", "effects", json!([])),
        ("EX1_130", "secret", Value::Null),
        ("EX1_383", "deathrattle", json!([])),
        ("EX1_383t", "collectible", json!(true)),
        ("CS2_097", "hero_attack_heal", json!(0)),
        ("EX1_366", "friendly_summon_stats", json!(0)),
        ("EX1_619", "cost", json!(3)),
    ] {
        let mut changed = cards.clone();
        changed.iter_mut().find(|c| c["id"] == id).unwrap()[field] = value;
        assert!(
            load_json(MANIFEST, &serde_json::to_string(&changed).unwrap()).is_err(),
            "{id}.{field}"
        );
    }
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["ruleset_id"] = json!("classic-slice-rules-v105");
    assert!(load_json(&serde_json::to_string(&manifest).unwrap(), CARDS).is_err());
}
