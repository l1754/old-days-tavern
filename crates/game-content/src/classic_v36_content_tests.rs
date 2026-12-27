use super::*;
use game_model::{CardKind, Class, EffectOp, Rarity};

#[test]
fn v36_carries_all_v35_cards_with_three_real_hunter_cards() {
    let old = classic_classes_v35().unwrap();
    let next = classic_classes_v36().unwrap();
    assert_eq!((old.cards().len(), next.cards().len()), (302, 305));
    assert_eq!(next.identity().ruleset_id, "classic-slice-rules-v98");
    for (id, card) in old.cards() {
        assert_eq!(next.card(id), Some(card));
    }
    for (id, cost, kind, rarity, effect) in [
        (
            "EX1_539",
            3,
            CardKind::Spell,
            Rarity::Common,
            EffectOp::DamageIfFriendlyBeast {
                normal: 3,
                with_beast: 5,
            },
        ),
        (
            "DS1_070",
            4,
            CardKind::Minion,
            Rarity::Free,
            EffectOp::BuffFriendlyBeastAndTaunt {
                attack: 2,
                health: 2,
            },
        ),
        (
            "EX1_537",
            5,
            CardKind::Spell,
            Rarity::Rare,
            EffectOp::DamageChosenAndAdjacent {
                primary: 5,
                adjacent: 2,
            },
        ),
    ] {
        let card = next.card(&id.into()).unwrap();
        assert_eq!(
            (
                card.class,
                card.cost,
                card.kind,
                card.rarity,
                card.collectible
            ),
            (Class::Hunter, cost, kind, Some(rarity), true)
        );
        assert_eq!(card.effects, vec![effect]);
        assert!(old.card(&id.into()).is_none());
    }
    let deck = fixed_deck_for("classic-4944-classes-v36", Class::Hunter).unwrap();
    for id in [
        "EX1_539", "DS1_070", "EX1_537", "DS1_185", "EX1_543", "DS1_183", "EX1_617", "EX1_534",
        "DS1_175", "NEW1_031", "EX1_538",
    ] {
        assert!(
            deck.iter().any(|c| c.0 == id),
            "missing Hunter preset card {id}"
        );
    }
}

#[test]
fn v36_rejects_forged_effects_and_old_ruleset() {
    let manifest = include_str!("../../../content/releases/classic-4944-classes-v36.json");
    let raw = include_str!("../../../content/cards/classic-4944-classes-v36.json");
    for id in ["EX1_539", "DS1_070", "EX1_537"] {
        let mut cards: serde_json::Value = serde_json::from_str(raw).unwrap();
        cards
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|c| c["id"] == id)
            .unwrap()["effects"] = serde_json::json!([]);
        assert!(load_json(manifest, &cards.to_string()).is_err(), "{id}");
    }
    let mut old: serde_json::Value = serde_json::from_str(manifest).unwrap();
    old["ruleset_id"] = "classic-slice-rules-v97".into();
    assert!(load_json(&old.to_string(), raw).is_err());
}
