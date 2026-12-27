use super::*;
use game_model::{CardKind, Class, EffectOp, Keyword, Race, Rarity};

#[test]
fn v35_rejects_whiteboard_collectible_tokens_and_old_ruleset() {
    let manifest = include_str!("../../../content/releases/classic-4944-classes-v35.json");
    let raw = include_str!("../../../content/cards/classic-4944-classes-v35.json");
    for (id, field, value) in [
        ("DS1_175", "race_other_attack_aura", serde_json::json!(0)),
        ("NEW1_031", "effects", serde_json::json!([])),
        ("NEW1_032", "collectible", serde_json::json!(true)),
        (
            "NEW1_033",
            "friendly_other_attack_aura",
            serde_json::json!(0),
        ),
        ("EX1_538", "effects", serde_json::json!([])),
        ("EX1_538t", "collectible", serde_json::json!(true)),
    ] {
        let mut cards: serde_json::Value = serde_json::from_str(raw).unwrap();
        cards
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|card| card["id"] == id)
            .unwrap()[field] = value;
        assert!(
            load_json(manifest, &cards.to_string()).is_err(),
            "{id}/{field}"
        );
    }
    let mut old: serde_json::Value = serde_json::from_str(manifest).unwrap();
    old["ruleset_id"] = "classic-slice-rules-v96".into();
    assert!(load_json(&old.to_string(), raw).is_err());
}

#[test]
fn v35_archived_hunter_cards_and_immutable_v34() {
    let old = classic_classes_v34().unwrap();
    let next = classic_classes_v35().unwrap();
    assert_eq!((old.cards().len(), next.cards().len()), (295, 302));
    assert_eq!(next.identity().ruleset_id, "classic-slice-rules-v97");
    for (id, card) in old.cards() {
        assert_eq!(next.card(id), Some(card));
    }
    for (id, cost, attack, health, collectible, rarity) in [
        ("DS1_175", 1, 1, 1, true, Some(Rarity::Free)),
        ("NEW1_031", 3, 0, 0, true, Some(Rarity::Common)),
        ("NEW1_032", 3, 4, 4, false, Some(Rarity::Common)),
        ("NEW1_033", 3, 2, 4, false, Some(Rarity::Common)),
        ("NEW1_034", 3, 4, 2, false, Some(Rarity::Common)),
        ("EX1_538", 2, 0, 0, true, Some(Rarity::Common)),
        ("EX1_538t", 1, 1, 1, false, None),
    ] {
        let c = next.card(&id.into()).unwrap();
        assert_eq!(
            (c.class, c.cost, c.attack, c.health, c.collectible, c.rarity),
            (Class::Hunter, cost, attack, health, collectible, rarity),
            "{id}"
        );
        assert!(old.card(&id.into()).is_none());
        if c.kind == CardKind::Minion {
            assert_eq!(c.race, Some(Race::Beast));
        }
    }
    assert_eq!(
        next.card(&"DS1_175".into()).unwrap().race_other_attack_aura,
        1
    );
    assert!(
        next.card(&"DS1_175".into())
            .unwrap()
            .race_other_friendly_only
    );
    assert_eq!(
        next.card(&"NEW1_033".into())
            .unwrap()
            .friendly_other_attack_aura,
        1
    );
    assert!(next
        .card(&"NEW1_032".into())
        .unwrap()
        .keywords
        .contains(&Keyword::Taunt));
    for id in ["NEW1_034", "EX1_538t"] {
        assert!(next
            .card(&id.into())
            .unwrap()
            .keywords
            .contains(&Keyword::Charge));
    }
    assert!(
        matches!(next.card(&"NEW1_031".into()).unwrap().effects.as_slice(), [EffectOp::SummonRandomCompanion { cards }] if cards.iter().map(|c|c.0.as_str()).collect::<Vec<_>>() == ["NEW1_032", "NEW1_033", "NEW1_034"])
    );
    assert_eq!(
        next.card(&"EX1_538".into()).unwrap().effects,
        [EffectOp::SummonHoundsForEnemyMinions {
            card: "EX1_538t".into()
        }]
    );
    for class in Class::ALL {
        let old_deck = fixed_deck_for("classic-4944-classes-v34", class).unwrap();
        let deck = fixed_deck_for("classic-4944-classes-v35", class).unwrap();
        assert_eq!(deck.len(), 30);
        if class == Class::Hunter {
            for id in ["DS1_175", "NEW1_031", "EX1_538"] {
                assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 1);
            }
            for id in ["NEW1_032", "NEW1_033", "NEW1_034", "EX1_538t"] {
                assert!(!deck.iter().any(|c| c.0 == id));
            }
        } else {
            assert_eq!(deck, old_deck);
        }
    }
}
