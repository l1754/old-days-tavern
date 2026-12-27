use super::*;
use game_model::{Class, EffectOp};

#[test]
fn tracking_is_only_v39_addition_and_archived_shape_is_enforced() {
    let old = classic_classes_v38().unwrap();
    let new = classic_classes_v39().unwrap();
    assert_eq!((old.cards().len(), new.cards().len()), (311, 312));
    assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v101");
    for (id, def) in old.cards() {
        assert_eq!(new.card(id), Some(def));
    }
    let card = new.card(&"DS1_184".into()).unwrap();
    assert_eq!(card.effects, vec![EffectOp::Tracking]);
    assert_eq!(card.name, "追踪术");
    let hunter = fixed_deck_for("classic-4944-classes-v39", Class::Hunter).unwrap();
    assert_eq!(hunter[12].0, "DS1_184");
    assert!(!fixed_deck_for("classic-4944-classes-v38", Class::Hunter)
        .unwrap()
        .contains(&"DS1_184".into()));
    let release = include_str!("../../../content/releases/classic-4944-classes-v39.json");
    let raw = include_str!("../../../content/cards/classic-4944-classes-v39.json");
    let mut cards: serde_json::Value = serde_json::from_str(raw).unwrap();
    cards
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|c| c["id"] == "DS1_184")
        .unwrap()["effects"] = serde_json::json!([]);
    assert!(
        load_json(release, &cards.to_string()).is_err(),
        "whiteboard must be unavailable"
    );
    let mut manifest: serde_json::Value = serde_json::from_str(release).unwrap();
    manifest["ruleset_id"] = serde_json::json!("classic-slice-rules-v100");
    assert!(
        load_json(&manifest.to_string(), raw).is_err(),
        "old semantics must reject Tracking"
    );
}
