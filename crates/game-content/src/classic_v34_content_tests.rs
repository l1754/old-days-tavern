use super::*;
use game_model::{CardKind, Class, EffectOp, Race, Rarity};

#[test]
fn v34_three_archived_collectibles_and_token_preserve_v33() {
    let old = classic_classes_v33().unwrap();
    let next = classic_classes_v34().unwrap();
    assert_eq!((old.cards().len(), next.cards().len()), (291, 295));
    assert_eq!(next.identity().ruleset_id, "classic-slice-rules-v96");
    for (id, prior) in old.cards() {
        assert_eq!(next.card(id), Some(prior), "frozen {id:?}");
    }
    for (id, cost, rarity) in [
        ("DS1_183", 4, Rarity::Free),
        ("EX1_617", 3, Rarity::Common),
        ("EX1_534", 6, Rarity::Rare),
    ] {
        let card = next.card(&id.into()).unwrap();
        assert_eq!(card.class, Class::Hunter);
        assert_eq!(
            (card.cost, card.rarity, card.collectible),
            (cost, Some(rarity), true)
        );
        assert!(old.card(&id.into()).is_none());
    }
    assert_eq!(
        next.card(&"DS1_183".into()).unwrap().effects,
        [EffectOp::DamageRandomEnemyMinions {
            amount: 3,
            count: 2
        }]
    );
    assert_eq!(
        next.card(&"EX1_617".into()).unwrap().effects,
        [EffectOp::DestroyRandomEnemyMinionAny]
    );
    let lion = next.card(&"EX1_534".into()).unwrap();
    assert_eq!(
        (lion.kind, lion.attack, lion.health, lion.race),
        (CardKind::Minion, 6, 5, Some(Race::Beast))
    );
    assert_eq!(
        lion.deathrattle,
        [EffectOp::SummonToken {
            card: "EX1_534t".into(),
            count: 2
        }]
    );
    let token = next.card(&"EX1_534t".into()).unwrap();
    assert_eq!(
        (token.collectible, token.attack, token.health, token.race),
        (false, 2, 2, Some(Race::Beast))
    );
    for class in Class::ALL {
        let prev = fixed_deck_for("classic-4944-classes-v33", class).unwrap();
        let now = fixed_deck_for("classic-4944-classes-v34", class).unwrap();
        assert_eq!(now.len(), 30);
        if class == Class::Hunter {
            for id in ["DS1_183", "EX1_617", "EX1_534"] {
                assert_eq!(now.iter().filter(|c| c.0 == id).count(), 1);
            }
            assert!(!now.iter().any(|c| c.0 == "EX1_534t"));
        } else {
            assert_eq!(prev, now);
        }
    }
}

#[test]
fn v34_rejects_whiteboard_and_unrestricted_destroy_on_v33() {
    let release = include_str!("../../../content/releases/classic-4944-classes-v34.json");
    let cards = include_str!("../../../content/cards/classic-4944-classes-v34.json");
    let mut values: serde_json::Value = serde_json::from_str(cards).unwrap();
    let shot = values
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|card| card["id"] == "EX1_617")
        .unwrap();
    shot["effects"] = serde_json::json!([]);
    assert!(load_json(release, &values.to_string()).is_err());
    let mut prior: serde_json::Value = serde_json::from_str(release).unwrap();
    prior["ruleset_id"] = "classic-slice-rules-v95".into();
    assert!(load_json(&prior.to_string(), cards).is_err());
    prior["ruleset_id"] = "classic-slice-rules-v97".into();
    assert!(
        load_json(&prior.to_string(), cards).is_ok(),
        "future ruleset inherits Hunter effects"
    );
}
