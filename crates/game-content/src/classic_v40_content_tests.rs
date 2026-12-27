use super::*;
use game_model::{Class, SecretEffect};

#[test]
fn archived_secrets_are_real_and_previous_snapshot_is_untouched() {
    let old = classic_classes_v39().unwrap();
    let new = classic_classes_v40().unwrap();
    assert_eq!((old.cards().len(), new.cards().len()), (312, 314));
    assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v102");
    for (id, def) in old.cards() {
        assert_eq!(new.card(id), Some(def));
    }
    for (id, effect, name) in [
        (
            "EX1_609",
            SecretEffect::DamagePlayedMinion { amount: 4 },
            "狙击",
        ),
        (
            "EX1_610",
            SecretEffect::DamageAllEnemiesOnHeroAttacked { amount: 2 },
            "爆炸陷阱",
        ),
    ] {
        let def = new.card(&id.into()).unwrap();
        assert_eq!(def.secret, Some(effect));
        assert_eq!((def.cost, def.name.as_str()), (2, name));
        assert!(old.card(&id.into()).is_none());
    }
    let deck = fixed_deck_for("classic-4944-classes-v40", Class::Hunter).unwrap();
    assert!(deck.contains(&"EX1_609".into()) && deck.contains(&"EX1_610".into()));
    let release = include_str!("../../../content/releases/classic-4944-classes-v40.json");
    let raw = include_str!("../../../content/cards/classic-4944-classes-v40.json");
    let mut cards: serde_json::Value = serde_json::from_str(raw).unwrap();
    cards
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|c| c["id"] == "EX1_609")
        .unwrap()["secret"] = serde_json::Value::Null;
    assert!(load_json(release, &cards.to_string()).is_err());
    let mut manifest: serde_json::Value = serde_json::from_str(release).unwrap();
    manifest["ruleset_id"] = serde_json::json!("classic-slice-rules-v101");
    assert!(load_json(&manifest.to_string(), raw).is_err());
}
