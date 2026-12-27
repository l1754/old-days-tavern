use super::*;
use game_model::{CardKind, EffectOp, Keyword, Race, Rarity, TargetKind, TargetRequirement};

#[test]
fn v33_adds_only_archived_hunter_cards_and_preserves_v32() {
    let old = classic_classes_v32().unwrap();
    let next = classic_classes_v33().unwrap();
    assert_eq!((old.cards().len(), next.cards().len()), (289, 291));
    assert_eq!(old.identity().ruleset_id, next.identity().ruleset_id);
    assert_eq!(next.identity().ruleset_id, "classic-slice-rules-v95");
    for (id, prior) in old.cards() {
        assert_eq!(next.card(id), Some(prior), "frozen {id:?}");
    }
    let shot = next.card(&"DS1_185".into()).unwrap();
    assert_eq!(
        (
            shot.class,
            shot.kind,
            shot.cost,
            shot.rarity,
            shot.collectible
        ),
        (Class::Hunter, CardKind::Spell, 1, Some(Rarity::Free), true)
    );
    assert_eq!(
        shot.effects,
        [EffectOp::Damage {
            amount: 2,
            target: game_model::EffectTarget::Chosen
        }]
    );
    assert_eq!(
        (
            shot.targeting.unwrap().kind,
            shot.targeting.unwrap().requirement
        ),
        (TargetKind::Character, TargetRequirement::Required)
    );
    let krush = next.card(&"EX1_543".into()).unwrap();
    assert_eq!(
        (
            krush.class,
            krush.kind,
            krush.cost,
            krush.attack,
            krush.health,
            krush.rarity
        ),
        (
            Class::Hunter,
            CardKind::Minion,
            9,
            8,
            8,
            Some(Rarity::Legendary)
        )
    );
    assert_eq!(krush.race, Some(Race::Beast));
    assert_eq!(krush.keywords, [Keyword::Charge]);
    for class in Class::ALL {
        let prev = fixed_deck_for("classic-4944-classes-v32", class).unwrap();
        let now = fixed_deck_for("classic-4944-classes-v33", class).unwrap();
        assert_eq!(now.len(), 30);
        if class == Class::Hunter {
            assert_eq!(now.iter().filter(|id| id.0 == "DS1_185").count(), 2);
            assert_eq!(now.iter().filter(|id| id.0 == "EX1_543").count(), 1);
        } else {
            assert_eq!(prev, now);
        }
    }
}

#[test]
fn v33_rejects_whiteboard_and_manifest_card_mismatch() {
    let release = include_str!("../../../content/releases/classic-4944-classes-v33.json");
    let cards = include_str!("../../../content/cards/classic-4944-classes-v33.json");
    let mut data: serde_json::Value = serde_json::from_str(cards).unwrap();
    let shot = data
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|card| card["id"] == "DS1_185")
        .unwrap();
    shot["effects"] = serde_json::json!([]);
    assert!(load_json(release, &data.to_string()).is_err());
    let mut manifest: serde_json::Value = serde_json::from_str(release).unwrap();
    manifest["card_ids"].as_array_mut().unwrap().pop();
    assert!(load_json(&manifest.to_string(), cards).is_err());
}
