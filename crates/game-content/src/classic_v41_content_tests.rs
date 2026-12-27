use super::*;
use game_model::{Class, Race, Rarity, SecretEffect};
#[test]
fn v41_archive_and_immutable_predecessor() {
    let old = classic_classes_v40().unwrap();
    let new = classic_classes_v41().unwrap();
    assert_eq!((old.cards().len(), new.cards().len()), (314, 317));
    assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v103");
    for (id, def) in old.cards() {
        assert_eq!(new.card(id), Some(def));
    }
    let snake = new.card(&"EX1_554t".into()).unwrap();
    assert_eq!(
        (snake.cost, snake.attack, snake.health, snake.collectible),
        (0, 1, 1, false)
    );
    assert_eq!(snake.race, Some(Race::Beast));
    assert_eq!(snake.rarity, Some(Rarity::Common));
    assert_eq!(
        new.card(&"EX1_554".into()).unwrap().secret,
        Some(SecretEffect::SummonSnakesOnMinionAttacked)
    );
    assert_eq!(
        new.card(&"EX1_611".into()).unwrap().secret,
        Some(SecretEffect::ReturnAttackingMinion)
    );
    let deck = fixed_deck_for("classic-4944-classes-v41", Class::Hunter).unwrap();
    assert!(deck.contains(&"EX1_554".into()) && deck.contains(&"EX1_611".into()));
    assert!(!deck.contains(&"EX1_554t".into()));
}
#[test]
fn v41_rejects_missing_or_misgated_rules() {
    let release = include_str!("../../../content/releases/classic-4944-classes-v41.json");
    let raw = include_str!("../../../content/cards/classic-4944-classes-v41.json");
    for id in ["EX1_609", "EX1_610", "EX1_554", "EX1_611"] {
        let mut cards: serde_json::Value = serde_json::from_str(raw).unwrap();
        cards
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|c| c["id"] == id)
            .unwrap()["secret"] = serde_json::Value::Null;
        assert!(load_json(release, &cards.to_string()).is_err(), "{id}");
    }
    let mut manifest: serde_json::Value = serde_json::from_str(release).unwrap();
    manifest["ruleset_id"] = serde_json::json!("classic-slice-rules-v102");
    assert!(load_json(&manifest.to_string(), raw).is_err());
}
