use super::*;
use game_model::{CardKind, Class, Race, Rarity};

#[test]
fn v37_keeps_v36_and_has_three_archive_beasts() {
    let old = classic_classes_v36().unwrap();
    let next = classic_classes_v37().unwrap();
    assert_eq!((old.cards().len(), next.cards().len()), (305, 308));
    assert_eq!(next.identity().ruleset_id, "classic-slice-rules-v99");
    for (id, card) in old.cards() {
        assert_eq!(next.card(id), Some(card));
    }
    for (id, cost, attack, health, death, draw, charge) in [
        ("EX1_531", 2, 2, 2, 1, 0, false),
        ("CS2_237", 2, 2, 1, 0, 1, false),
        ("DS1_178", 5, 2, 5, 0, 0, true),
    ] {
        let c = next.card(&id.into()).unwrap();
        assert_eq!(
            (
                c.class,
                c.kind,
                c.rarity,
                c.race,
                c.collectible,
                c.cost,
                c.attack,
                c.health
            ),
            (
                Class::Hunter,
                CardKind::Minion,
                Some(Rarity::Common),
                Some(Race::Beast),
                true,
                cost,
                attack,
                health
            )
        );
        assert_eq!(
            (
                c.friendly_beast_death_stats,
                c.friendly_beast_summon_draw,
                c.friendly_beast_charge_aura
            ),
            (death, draw, charge)
        );
        assert!(c.effects.is_empty());
    }
    let deck = fixed_deck_for("classic-4944-classes-v37", Class::Hunter).unwrap();
    for id in ["EX1_531", "CS2_237", "DS1_178"] {
        assert!(deck.iter().any(|c| c.0 == id));
    }
}

#[test]
fn v37_rejects_whiteboard_wrong_stats_and_old_rules() {
    let manifest = include_str!("../../../content/releases/classic-4944-classes-v37.json");
    let raw = include_str!("../../../content/cards/classic-4944-classes-v37.json");
    for (id, key, value) in [
        (
            "EX1_531",
            "friendly_beast_death_stats",
            serde_json::json!(0),
        ),
        (
            "CS2_237",
            "friendly_beast_summon_draw",
            serde_json::json!(0),
        ),
        (
            "DS1_178",
            "friendly_beast_charge_aura",
            serde_json::json!(false),
        ),
        ("CS2_237", "cost", serde_json::json!(5)),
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
    old["ruleset_id"] = serde_json::json!("classic-slice-rules-v98");
    assert!(load_json(&old.to_string(), raw).is_err());
}
