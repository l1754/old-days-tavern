use super::*;
use game_model::{CardKind, Race, Rarity};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const RELEASE: &str = "classic-4944-classes-v47";
const CARDS: &str = include_str!("../../../content/cards/classic-4944-classes-v47.json");
const MANIFEST: &str = include_str!("../../../content/releases/classic-4944-classes-v47.json");
const OLD_CARDS: &str = include_str!("../../../content/cards/classic-4944-classes-v46.json");
const ENGLISH: &str = include_str!("../../../content/sources/4944.enUS.cards.json");
const CHINESE: &str = include_str!("../../../content/sources/4944.zhCN.cards.json");
const IDS: [&str; 25] = [
    "CS2_037", "CS2_038", "CS2_039", "CS2_041", "CS2_042", "CS2_045", "CS2_046", "CS2_053",
    "EX1_238", "EX1_241", "EX1_243", "EX1_244", "EX1_245", "EX1_246", "EX1_247", "EX1_248",
    "EX1_250", "EX1_251", "EX1_258", "EX1_259", "EX1_565", "EX1_567", "EX1_575", "EX1_587",
    "NEW1_010",
];
const DERIVATIVES: [&str; 2] = ["hexfrog", "EX1_tk11"];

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
fn v47_registered_identity_matches_explicit_catalog_and_preserves_v46_entry() {
    let current = available_catalogs()
        .unwrap()
        .into_iter()
        .find(|c| c.identity().release_id == RELEASE)
        .unwrap();
    let explicit = classic_classes_v47().unwrap();
    assert_eq!(current.identity(), explicit.identity());
    let catalogs = available_catalogs().unwrap();
    for release in [RELEASE, "classic-4944-classes-v46"] {
        assert_eq!(
            catalogs
                .iter()
                .filter(|catalog| catalog.identity().release_id == release)
                .count(),
            1
        );
    }
    assert_eq!(current.identity().release_id, RELEASE);
    assert_eq!(current.identity().ruleset_id, "classic-slice-rules-v109");
    assert_eq!(
        current.identity().content_digest,
        "sha256:2a582c9fdb8d270b061fa649ae9e834ee78c6580d1a509741159e4686167fec6"
    );
    assert_eq!(
        classic_classes_v46().unwrap().identity().release_id,
        "classic-4944-classes-v46"
    );
}

#[test]
fn v47_exact_432_357_source_collection_and_frozen_bytes() {
    let catalog = classic_classes_v47().unwrap();
    assert_eq!(catalog.identity().release_id, RELEASE);
    assert_eq!(catalog.identity().ruleset_id, "classic-slice-rules-v109");
    let cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    assert_eq!(cards.len(), 432);
    let ids: BTreeSet<_> = cards.iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 432);
    assert_eq!(
        cards.iter().filter(|c| c["collectible"] == true).count(),
        357
    );
    let expected: BTreeSet<_> = IDS.into_iter().map(str::to_owned).collect();
    for text in [ENGLISH, CHINESE] {
        let source = archive(text);
        assert_eq!(source.len(), 713);
        let selected: BTreeSet<_> = source
            .iter()
            .filter(|(_, c)| {
                c["playerClass"] == "SHAMAN"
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
            "8265d04ac9cdacf1aaf2930c6db841fa95aee629400bd016cc027d72d08a5d2b",
        ),
        (
            include_bytes!("../../../content/releases/classic-4944-classes-v46.json").as_slice(),
            "ca06a4dbe109bd8d3347f51619b21d1986b401733152e17f047a330daf886fea",
        ),
    ] {
        assert_eq!(format!("{:x}", Sha256::digest(bytes)), expected);
    }
}

#[test]
fn v47_all_27_new_metadata_and_bilingual_mechanisms_are_exact() {
    let en = archive(ENGLISH);
    let zh = archive(CHINESE);
    let cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    let expected: BTreeSet<_> = IDS.into_iter().chain(DERIVATIVES).collect();
    let actual: BTreeSet<_> = cards[405..]
        .iter()
        .map(|card| card["id"].as_str().unwrap())
        .collect();
    assert_eq!(cards[405..].len(), 27);
    assert_eq!(actual, expected);
    for card in &cards[405..] {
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
            "overload",
            "spellDamage",
        ] {
            assert_eq!(raw.get(field), zh[id].get(field), "{id}.{field}");
        }
        assert_eq!(card["name"], zh[id]["name"], "{id}");
        assert_eq!(
            card["class"],
            title(
                raw.get("playerClass")
                    .and_then(Value::as_str)
                    .unwrap_or("NEUTRAL")
            ),
            "{id}"
        );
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
fn v47_only_four_basic_totems_gain_race_and_401_inherited_stay_exact() {
    let old: Vec<Value> = serde_json::from_str(OLD_CARDS).unwrap();
    let new: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    assert_eq!(old.len(), 405);
    let mut corrected = 0;
    for (before, after) in old.iter().zip(&new) {
        let mut expected = before.clone();
        if matches!(
            before["id"].as_str(),
            Some("CS2_050" | "CS2_051" | "CS2_052" | "NEW1_009")
        ) {
            assert!(before.get("race").is_none());
            expected["race"] = json!("Totem");
            corrected += 1;
        }
        assert_eq!(&expected, after, "{}", before["id"]);
    }
    assert_eq!(corrected, 4);
}

#[test]
fn v47_registry_preserves_v46_and_nine_legal_presets() {
    let catalogs = available_catalogs().unwrap();
    for release in ["classic-4944-classes-v46", RELEASE] {
        assert_eq!(
            catalogs
                .iter()
                .filter(|c| c.identity().release_id == release)
                .count(),
            1
        );
        assert_eq!(playable_classes(release), Class::ALL.to_vec());
    }
    let catalog = classic_classes_v47().unwrap();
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
        if class == Class::Shaman {
            for id in IDS {
                assert!(deck.contains(&CardId::from(id)), "{id}");
            }
        } else {
            assert_eq!(
                deck,
                fixed_deck_for("classic-4944-classes-v46", class).unwrap()
            );
        }
        for id in DERIVATIVES {
            assert!(!deck.contains(&CardId::from(id)), "{id}");
        }
    }
}

#[test]
fn v47_tokens_and_overload_are_source_exact_not_modern_races() {
    let catalog = classic_classes_v47().unwrap();
    assert_eq!(
        catalog.card(&"hexfrog".into()).unwrap().race,
        Some(Race::Beast)
    );
    assert_eq!(catalog.card(&"EX1_tk11".into()).unwrap().race, None);
    for id in [
        "CS2_050", "CS2_051", "CS2_052", "NEW1_009", "EX1_565", "EX1_575",
    ] {
        assert_eq!(catalog.card(&id.into()).unwrap().race, Some(Race::Totem));
    }
    let source = archive(ENGLISH);
    for id in IDS {
        assert_eq!(
            u64::from(catalog.card(&id.into()).unwrap().overload),
            source[id]["overload"].as_u64().unwrap_or(0),
            "{id}"
        );
    }
}

#[test]
fn v47_loader_rejects_all_new_cost_and_closed_behavior_mutations() {
    let cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    for card in &cards[405..] {
        reject(
            card["id"].as_str().unwrap(),
            "cost",
            json!(card["cost"].as_u64().unwrap() + 1),
        );
        reject(
            card["id"].as_str().unwrap(),
            "effects",
            json!([{ "op": "UnknownShamanOp" }]),
        );
    }
    for (id, field, value) in [
        ("EX1_238", "overload", json!(2)),
        ("EX1_247", "overload", json!(0)),
        ("EX1_258", "overload_play_stats", json!(0)),
        ("EX1_565", "adjacent_attack_aura", json!(1)),
        ("EX1_567", "keywords", json!([])),
        ("NEW1_010", "keywords", json!(["Windfury"])),
        ("EX1_tk11", "race", json!("Beast")),
        ("hexfrog", "keywords", json!([])),
        ("CS2_050", "race", json!("Beast")),
        (
            "CS2_053",
            "effects",
            json!([{ "op": "DrawWithCostReduction", "amount": 2 }]),
        ),
        (
            "EX1_587",
            "effects",
            json!([{ "op": "GrantWindfury", "friendly_only": false }]),
        ),
    ] {
        reject(id, field, value);
    }
}

#[test]
fn v47_missing_tokens_and_unknown_or_old_new_field_cards_fail_closed() {
    for id in DERIVATIVES {
        let mut cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
        cards.retain(|card| card["id"] != id);
        let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
        manifest["card_ids"]
            .as_array_mut()
            .unwrap()
            .retain(|cid| cid != id);
        assert!(
            load_json(
                &serde_json::to_string(&manifest).unwrap(),
                &serde_json::to_string(&cards).unwrap()
            )
            .is_err(),
            "{id}"
        );
    }
    reject("CS2_168", "overload", json!(1));
    reject("CS2_168", "overload_play_stats", json!(1));
    let mut cards: Vec<Value> = serde_json::from_str(CARDS).unwrap();
    let mut unknown = cards
        .iter()
        .find(|card| card["id"] == "EX1_238")
        .unwrap()
        .clone();
    unknown["id"] = json!("unknown_shaman");
    cards.push(unknown);
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["card_ids"]
        .as_array_mut()
        .unwrap()
        .push(json!("unknown_shaman"));
    assert!(load_json(
        &serde_json::to_string(&manifest).unwrap(),
        &serde_json::to_string(&cards).unwrap()
    )
    .is_err());
}

#[test]
fn v47_explicit_previous_catalog_remains_loadable_without_new_fields() {
    let old = classic_classes_v46().unwrap();
    assert_eq!(old.identity().release_id, "classic-4944-classes-v46");
    assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v108");
    let cards: Vec<Value> = serde_json::from_str(OLD_CARDS).unwrap();
    assert_eq!(cards.len(), 405);
    assert_eq!(
        cards
            .iter()
            .filter(|card| card["collectible"] == true)
            .count(),
        332
    );
    for card in cards {
        assert!(card.get("overload").is_none());
        assert!(card.get("overload_play_stats").is_none());
    }
}
