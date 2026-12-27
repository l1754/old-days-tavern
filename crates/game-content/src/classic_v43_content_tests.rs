use super::*;
#[test]
fn v43_unique_archived_collectible_hunter_ids_exactly_equal() {
    let source: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../content/sources/4944.enUS.cards.json"
    ))
    .unwrap();
    let archived: std::collections::BTreeSet<String> = source
        .iter()
        .filter(|c| {
            c["collectible"] == true
                && matches!(c["type"].as_str(), Some("SPELL" | "MINION" | "WEAPON"))
                && c["playerClass"] == "HUNTER"
                && (c["set"] == "CORE" || c["set"] == "EXPERT1")
        })
        .map(|c| c["id"].as_str().unwrap().to_owned())
        .collect();
    let new = classic_classes_v43().unwrap();
    let implemented: std::collections::BTreeSet<String> = new
        .cards()
        .values()
        .filter(|c| c.class == Class::Hunter && c.collectible)
        .map(|c| c.id.0.clone())
        .collect();
    assert_eq!(archived.len(), 25);
    assert_eq!(implemented, archived);
}

#[test]
fn v43_frozen_v42_and_hunter_complete() {
    let old = classic_classes_v42().unwrap();
    let new = classic_classes_v43().unwrap();
    assert_eq!((old.cards().len(), new.cards().len()), (319, 320));
    // v43 only adds tribe metadata to nine archived dragons; every other field
    // must stay byte-identical to the frozen v42 definitions.
    let tribe_fixed: std::collections::BTreeSet<&str> = [
        "EX1_043",
        "EX1_116t",
        "EX1_284",
        "EX1_561",
        "EX1_562",
        "EX1_563",
        "NEW1_023",
        "NEW1_030",
        "ds1_whelptoken",
    ]
    .into_iter()
    .collect();
    for (id, def) in old.cards() {
        let mut expected = def.clone();
        if tribe_fixed.contains(id.0.as_str()) {
            expected.race = Some(game_model::Race::Dragon);
        }
        assert_eq!(new.card(id), Some(&expected), "{:?}", id);
    }
    for id in &tribe_fixed {
        assert_eq!(
            new.card(&(*id).into()).unwrap().race,
            Some(game_model::Race::Dragon),
            "{id}"
        );
        assert_eq!(old.card(&(*id).into()).unwrap().race, None, "{id}");
    }
    assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v105");
    assert_eq!(
        new.cards()
            .values()
            .filter(|c| c.class == Class::Hunter && c.collectible)
            .count(),
        25
    );
    assert_eq!(
        new.card(&"EX1_533".into()).unwrap().secret,
        Some(game_model::SecretEffect::RedirectHeroAttack {})
    );
    assert!(fixed_deck_for("classic-4944-classes-v43", Class::Hunter)
        .unwrap()
        .contains(&"EX1_533".into()));
}
#[test]
fn v43_rejects_whiteboard_wrong_fields_old_rules() {
    let release = include_str!("../../../content/releases/classic-4944-classes-v43.json");
    let raw = include_str!("../../../content/cards/classic-4944-classes-v43.json");
    for (key, value) in [
        ("secret", serde_json::Value::Null),
        ("cost", serde_json::json!(3)),
        ("rarity", serde_json::json!("Common")),
        ("class", serde_json::json!("Mage")),
        ("kind", serde_json::json!("Minion")),
        ("attack", serde_json::json!(1)),
        ("health", serde_json::json!(1)),
        ("durability", serde_json::json!(1)),
        ("collectible", serde_json::json!(false)),
        ("race", serde_json::json!("Beast")),
        ("keywords", serde_json::json!(["Stealth"])),
        ("effects", serde_json::json!([{"op":"Draw","count":1}])),
        (
            "start_of_turn",
            serde_json::json!([{"op":"Draw","count":1}]),
        ),
        ("end_of_turn", serde_json::json!([{"op":"Draw","count":1}])),
        ("deathrattle", serde_json::json!([{"op":"Draw","count":1}])),
        ("secret", serde_json::json!({"trigger":"CounterSpell"})),
        (
            "secret",
            serde_json::json!({"trigger":"RedirectHeroAttack","amount":1}),
        ),
    ] {
        let mut cards: serde_json::Value = serde_json::from_str(raw).unwrap();
        cards
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|c| c["id"] == "EX1_533")
            .unwrap()[key] = value;
        assert!(
            load_json(release, &cards.to_string()).is_err(),
            "accepted invalid field: {key}"
        );
    }
    assert!(load_json(&release.replace("rules-v105", "rules-v104"), raw).is_err());
}
