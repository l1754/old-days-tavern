use super::*;
use game_model::{CardKind, Class, EffectOp, Rarity};

#[test]
fn v38_inherits_v37_exactly_and_adds_three_hunter_cards() {
    let old = classic_classes_v37().unwrap();
    let next = classic_classes_v38().unwrap();
    assert_eq!((old.cards().len(), next.cards().len()), (308, 311));
    assert_eq!(next.identity().ruleset_id, "classic-slice-rules-v100");
    for (id, card) in old.cards() {
        assert_eq!(next.card(id), Some(card));
    }
    for (id, kind, cost, attack, durability, rarity, op) in [
        (
            "CS2_084",
            CardKind::Spell,
            0,
            0,
            0,
            Rarity::Common,
            Some(EffectOp::SetMinionHealthOne),
        ),
        (
            "EX1_549",
            CardKind::Spell,
            1,
            0,
            0,
            Rarity::Epic,
            Some(EffectOp::GiveBeastAttackAndImmuneThisTurn { attack: 2 }),
        ),
        ("DS1_188", CardKind::Weapon, 7, 5, 2, Rarity::Epic, None),
    ] {
        let c = next.card(&id.into()).unwrap();
        assert_eq!(
            (c.class, c.kind, c.cost, c.attack, c.durability, c.rarity),
            (Class::Hunter, kind, cost, attack, durability, Some(rarity))
        );
        assert_eq!(c.effects.first(), op.as_ref());
        assert!(c.collectible);
    }
    let deck = fixed_deck_for("classic-4944-classes-v38", Class::Hunter).unwrap();
    for id in ["CS2_084", "EX1_549", "DS1_188"] {
        assert!(deck.iter().any(|c| c.0 == id));
    }
}

#[test]
fn v38_rejects_whiteboard_and_old_rules() {
    let manifest = include_str!("../../../content/releases/classic-4944-classes-v38.json");
    let raw = include_str!("../../../content/cards/classic-4944-classes-v38.json");
    for (id, key, value) in [
        ("CS2_084", "effects", serde_json::json!([])),
        ("EX1_549", "effects", serde_json::json!([])),
        ("DS1_188", "durability", serde_json::json!(3)),
    ] {
        let mut cards: serde_json::Value = serde_json::from_str(raw).unwrap();
        cards
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|c| c["id"] == id)
            .unwrap()[key] = value;
        assert!(
            load_json(manifest, &cards.to_string()).is_err(),
            "{id}/{key}"
        );
    }
    let mut old: serde_json::Value = serde_json::from_str(manifest).unwrap();
    old["ruleset_id"] = serde_json::json!("classic-slice-rules-v99");
    assert!(load_json(&old.to_string(), raw).is_err());
}
