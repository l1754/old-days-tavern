use super::*;
use game_model::{CardKind, Class, EffectOp, Rarity};
#[test]
fn v42_archive_and_frozen_v41() {
    let old = classic_classes_v41().unwrap();
    let new = classic_classes_v42().unwrap();
    assert_eq!((old.cards().len(), new.cards().len()), (317, 319));
    assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v104");
    for (id, def) in old.cards() {
        assert_eq!(new.card(id), Some(def));
    }
    let flare = new.card(&"EX1_544".into()).unwrap();
    assert_eq!(
        (flare.kind, flare.cost, flare.rarity),
        (CardKind::Spell, 1, Some(Rarity::Rare))
    );
    assert_eq!(flare.effects, vec![EffectOp::Flare]);
    let bow = new.card(&"EX1_536".into()).unwrap();
    assert_eq!(
        (bow.kind, bow.cost, bow.attack, bow.durability, bow.rarity),
        (CardKind::Weapon, 3, 3, 2, Some(Rarity::Rare))
    );
    let deck = fixed_deck_for("classic-4944-classes-v42", Class::Hunter).unwrap();
    assert!(deck.contains(&"EX1_536".into()) && deck.contains(&"EX1_544".into()));
    assert!(new.card(&"EX1_533".into()).is_none());
}
#[test]
fn v42_rejects_whiteboard_wrong_fields_and_old_rules() {
    let release = include_str!("../../../content/releases/classic-4944-classes-v42.json");
    let raw = include_str!("../../../content/cards/classic-4944-classes-v42.json");
    for (id, key, value) in [
        ("EX1_544", "effects", serde_json::json!([])),
        ("EX1_544", "cost", serde_json::json!(2)),
        ("EX1_536", "durability", serde_json::json!(3)),
    ] {
        let mut cards: serde_json::Value = serde_json::from_str(raw).unwrap();
        cards
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|c| c["id"] == id)
            .unwrap()[key] = value;
        assert!(load_json(release, &cards.to_string()).is_err());
    }
    assert!(load_json(&release.replace("rules-v104", "rules-v103"), raw).is_err());
    // Future semantics inherit the >=104 contracts rather than relying on exact ruleset equality.
    assert!(load_json(&release.replace("rules-v104", "rules-v105"), raw).is_ok());
}
