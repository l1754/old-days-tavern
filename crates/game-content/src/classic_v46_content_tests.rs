use super::*;
use game_model::{CardKind, Race, Rarity};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const RELEASE: &str = "classic-4944-classes-v46";
const CARDS: &str = include_str!("../../../content/cards/classic-4944-classes-v46.json");
const MANIFEST: &str = include_str!("../../../content/releases/classic-4944-classes-v46.json");
const OLD_CARDS: &str = include_str!("../../../content/cards/classic-4944-classes-v45.json");
const ENGLISH: &str = include_str!("../../../content/sources/4944.enUS.cards.json");
const CHINESE: &str = include_str!("../../../content/sources/4944.zhCN.cards.json");
const IDS: [&str; 25] = [
    "CS2_057", "CS2_059", "CS2_061", "CS2_062", "CS2_063", "CS2_064", "CS2_065", "EX1_301",
    "EX1_302", "EX1_303", "EX1_304", "EX1_306", "EX1_308", "EX1_309", "EX1_310", "EX1_312",
    "EX1_313", "EX1_315", "EX1_316", "EX1_317", "EX1_319", "EX1_320", "EX1_323", "EX1_596",
    "NEW1_003",
];
const DERIVATIVES: [&str; 5] = ["EX1_317t", "EX1_tk34", "EX1_tk33", "EX1_323w", "EX1_323h"];

fn archive(text: &str) -> BTreeMap<String, Value> {
    serde_json::from_str::<Vec<Value>>(text)
        .unwrap()
        .into_iter()
        .map(|card| (card["id"].as_str().unwrap().to_owned(), card))
        .collect()
}

fn title(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    let mut chars = lower.chars();
    format!(
        "{}{}",
        chars.next().unwrap().to_ascii_uppercase(),
        chars.as_str()
    )
}

fn reject(id: &str, field: &str, value: Value) {
    let mut cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    cards.iter_mut().find(|c| c["id"] == id).unwrap()[field] = value;
    assert!(
        load_json(MANIFEST, &serde_json::to_string(&cards).unwrap()).is_err(),
        "{id}.{field}"
    );
}

#[test]
fn v46_exact_405_332_source_collection_and_frozen_bytes() {
    let catalog = classic_classes_v46().unwrap();
    assert_eq!(catalog.identity().release_id, RELEASE);
    assert_eq!(catalog.identity().ruleset_id, "classic-slice-rules-v108");
    let cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    assert_eq!(cards.len(), 405);
    let ids: BTreeSet<_> = cards.iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 405);
    assert_eq!(
        cards.iter().filter(|c| c["collectible"] == true).count(),
        332
    );
    let expected: BTreeSet<_> = IDS.into_iter().map(str::to_owned).collect();
    for text in [ENGLISH, CHINESE] {
        let source = archive(text);
        assert_eq!(source.len(), 713);
        let selected: BTreeSet<_> = source
            .iter()
            .filter(|(_, c)| {
                c["playerClass"] == "WARLOCK"
                    && c["collectible"] == true
                    && matches!(c["set"].as_str(), Some("CORE" | "EXPERT1"))
                    && matches!(c["type"].as_str(), Some("MINION" | "SPELL" | "WEAPON"))
            })
            .map(|(id, _)| id.clone())
            .collect();
        assert_eq!(selected, expected);
    }
    for (bytes, expected) in [
        (
            ENGLISH.as_bytes(),
            "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
        ),
        (
            CHINESE.as_bytes(),
            "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
        ),
        (
            OLD_CARDS.as_bytes(),
            "0c70654a5013eac64dbd87cac1e5b78f7fa3f61dc97ca9abe91cc1f4b2a1766a",
        ),
        (
            include_bytes!("../../../content/releases/classic-4944-classes-v45.json").as_slice(),
            "814c354d7249939b046ffac728b3f260ab0494880b111051ea59e5bbd3a1af17",
        ),
    ] {
        assert_eq!(format!("{:x}", Sha256::digest(bytes)), expected);
    }
}

#[test]
fn v46_all_30_new_metadata_and_bilingual_mechanisms_are_exact() {
    let en = archive(ENGLISH);
    let zh = archive(CHINESE);
    let cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    for card in &cards[375..] {
        let id = card["id"].as_str().unwrap();
        let raw = &en[id];
        for field in [
            "id",
            "cost",
            "attack",
            "health",
            "durability",
            "rarity",
            "type",
            "set",
            "playerClass",
            "collectible",
            "race",
            "mechanics",
            "playRequirements",
            "entourage",
        ] {
            assert_eq!(raw.get(field), zh[id].get(field), "{id}.{field}");
        }
        assert_eq!(card["name"], zh[id]["name"], "{id}");
        assert_eq!(card["class"], "Warlock", "{id}");
        assert_eq!(card["revision"], "4944-r1", "{id}");
        for field in ["cost", "attack", "health", "durability"] {
            assert_eq!(
                card[field],
                raw.get(field).cloned().unwrap_or(json!(0)),
                "{id}.{field}"
            );
        }
        for field in ["race", "rarity"] {
            let expected = raw.get(field).map(|v| json!(title(v.as_str().unwrap())));
            assert_eq!(card.get(field), expected.as_ref(), "{id}.{field}");
        }
        assert_eq!(card["collectible"], IDS.contains(&id), "{id}");
        let kind = match raw["type"].as_str().unwrap() {
            "MINION" => "Minion",
            "SPELL" => "Spell",
            "WEAPON" => "Weapon",
            "HERO_POWER" => "HeroPower",
            "HERO" => "Hero",
            other => panic!("unexpected type {other}"),
        };
        assert_eq!(card["kind"], kind, "{id}");
    }
}

#[test]
fn v46_preserves_373_definitions_and_only_two_demon_metadata_corrections() {
    let old: Vec<Value> = serde_json::from_str(OLD_CARDS).unwrap();
    let new: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    assert_eq!(old.len(), 375);
    let mut corrected = 0;
    for (before, after) in old.iter().zip(&new) {
        let mut expected = before.clone();
        if matches!(before["id"].as_str(), Some("EX1_598" | "EX1_614")) {
            assert!(before.get("race").is_none());
            expected["race"] = json!("Demon");
            corrected += 1;
        }
        assert_eq!(&expected, after, "{}", before["id"]);
    }
    assert_eq!(corrected, 2);
}

#[test]
fn v46_explicit_registry_preserves_v45_and_nine_legal_decks() {
    assert_eq!(
        classic_classes_v46().unwrap().identity().release_id,
        RELEASE
    );
    assert_eq!(
        classic_classes_v45().unwrap().identity().release_id,
        "classic-4944-classes-v45"
    );
    let catalogs = available_catalogs().unwrap();
    for release in ["classic-4944-classes-v45", RELEASE] {
        assert_eq!(
            catalogs
                .iter()
                .filter(|c| c.identity().release_id == release)
                .count(),
            1
        );
        assert_eq!(playable_classes(release), Class::ALL.to_vec());
    }
    let catalog = classic_classes_v46().unwrap();
    for class in Class::ALL {
        let deck = fixed_deck_for(RELEASE, class).unwrap();
        assert_eq!(deck.len(), 30);
        let mut counts = BTreeMap::new();
        for id in &deck {
            let card = catalog.card(id).unwrap();
            assert!(card.collectible);
            assert!(matches!(
                card.kind,
                CardKind::Minion | CardKind::Spell | CardKind::Weapon
            ));
            assert!(card.class == class || card.class == Class::Neutral);
            let count = counts.entry(id.clone()).or_insert(0);
            *count += 1;
            assert!(
                *count
                    <= if card.rarity == Some(Rarity::Legendary) {
                        1
                    } else {
                        2
                    }
            );
        }
        if class == Class::Warlock {
            for id in IDS {
                assert!(deck.contains(&CardId::from(id)), "{id}");
            }
        } else {
            assert_eq!(
                deck,
                fixed_deck_for("classic-4944-classes-v45", class).unwrap()
            );
        }
        for id in DERIVATIVES {
            assert!(!deck.contains(&CardId::from(id)), "{id}");
        }
    }
}

#[test]
fn v46_unique_hero_and_source_bound_bane_pool_are_not_minion_defaults() {
    let catalog = classic_classes_v46().unwrap();
    let hero = catalog.card(&"EX1_323h".into()).unwrap();
    assert_eq!(hero.kind, CardKind::Hero);
    assert_eq!(hero.race, Some(Race::Demon));
    assert_eq!(hero.health, 15);
    assert!(!hero.collectible);
    assert!(hero.effects.is_empty() && hero.keywords.is_empty());
    for id in ["EX1_tk33", "EX1_323w"] {
        assert_eq!(catalog.card(&id.into()).unwrap().rarity, None);
    }
    let en = archive(ENGLISH);
    let zh = archive(CHINESE);
    let pool = json!(["EX1_306", "CS2_065", "EX1_319", "EX1_301", "CS2_059", "CS2_064"]);
    assert_eq!(en["EX1_320"]["entourage"], pool);
    assert_eq!(zh["EX1_320"]["entourage"], pool);
    let cards = archive(CARDS);
    assert_eq!(cards["EX1_320"]["effects"][0]["demons"], pool);
}

#[test]
fn v46_loader_rejects_all_new_cost_mutations_and_closed_shape_counterexamples() {
    let cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    for card in &cards[375..] {
        reject(
            card["id"].as_str().unwrap(),
            "cost",
            json!(card["cost"].as_u64().unwrap() + 1),
        );
    }
    for (id, field, value) in [
        (
            "CS2_057",
            "targeting",
            json!({"kind":"Character","requirement":"Required"}),
        ),
        (
            "NEW1_003",
            "targeting",
            json!({"kind":"Minion","requirement":"Required"}),
        ),
        ("EX1_303", "effects", json!([{"op":"DestroyAllMinions"}])),
        (
            "EX1_306",
            "effects",
            json!([{"op":"DiscardRandomHand","count":2}]),
        ),
        (
            "CS2_059",
            "end_of_turn",
            json!([{"op":"BuffRandomFriendlyMinion","attack":1,"health":1}]),
        ),
        ("CS2_065", "keywords", json!([])),
        ("EX1_310", "keywords", json!([])),
        ("EX1_315", "friendly_minion_cost_discount", json!(1)),
        ("EX1_315", "race", json!("Demon")),
        ("EX1_323h", "collectible", json!(true)),
        ("EX1_323h", "health", json!(30)),
        ("EX1_323h", "kind", json!("Minion")),
        ("EX1_tk33", "rarity", json!("Common")),
        ("EX1_323w", "rarity", json!("Common")),
        ("EX1_319", "race", json!("Beast")),
        ("CS1_042", "kind", json!("Hero")),
        ("CS1_042", "effects", json!([{"op":"Shadowflame"}])),
    ] {
        reject(id, field, value);
    }
    for pool in [
        json!(["CS2_064", "CS2_059", "EX1_301", "EX1_319", "CS2_065", "EX1_306"]),
        json!(["EX1_306", "CS2_065", "EX1_319", "EX1_310", "CS2_059", "CS2_064"]),
    ] {
        reject(
            "EX1_320",
            "effects",
            json!([{"op":"DamageAndSummonDemonIfKilled","amount":2,"demons":pool}]),
        );
    }
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["ruleset_id"] = json!("classic-slice-rules-v107");
    assert!(load_json(&serde_json::to_string(&manifest).unwrap(), CARDS).is_err());
}

#[test]
fn v46_sense_fallback_missing_from_definition_and_manifest_is_rejected() {
    load_json(MANIFEST, CARDS).expect("unmodified v46 baseline must load");
    let mut cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let sense = cards.iter().find(|c| c["id"] == "EX1_317").unwrap().clone();
    assert!(sense["effects"].as_array().unwrap().iter().any(|effect| {
        effect["op"] == "DrawDemonsOrCreateImps" && effect["fallback"] == "EX1_317t"
    }));

    let fallback = cards.iter().position(|c| c["id"] == "EX1_317t").unwrap();
    cards.remove(fallback);
    let ids = manifest["card_ids"].as_array_mut().unwrap();
    let fallback = ids.iter().position(|id| id == "EX1_317t").unwrap();
    ids.remove(fallback);
    assert!(!cards.iter().any(|c| c["id"] == "EX1_317t"));
    assert!(!ids.iter().any(|id| id == "EX1_317t"));
    assert!(ids.iter().any(|id| id == "EX1_317"));
    assert_eq!(cards.iter().find(|c| c["id"] == "EX1_317"), Some(&sense));

    let error = load_json(
        &serde_json::to_string(&manifest).unwrap(),
        &serde_json::to_string(&cards).unwrap(),
    )
    .expect_err("both-side removal must reach the Sense fallback guard");
    assert_eq!(error, "missing Sense Demons fallback");
}
