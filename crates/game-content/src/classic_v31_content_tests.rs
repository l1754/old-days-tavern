use super::*;
use game_model::{CardKind, EffectOp, Keyword, Rarity};

#[test]
fn v31_only_adds_cenarius_and_his_archived_taunt_treant() {
    let old = classic_classes_v30().unwrap();
    let next = classic_classes_v31().unwrap();
    assert_eq!((old.cards().len(), next.cards().len()), (287, 289));
    for (id, prior) in old.cards() {
        assert_eq!(next.card(id), Some(prior), "frozen {id:?}");
    }
    let c = next.card(&"EX1_573".into()).unwrap();
    assert_eq!(
        (c.kind, c.cost, c.attack, c.health, c.rarity, c.collectible),
        (CardKind::Minion, 9, 5, 8, Some(Rarity::Legendary), true)
    );
    assert_eq!(c.choices[0].id.0, "EX1_573a");
    assert_eq!(
        c.choices[0].effects,
        [EffectOp::BuffOtherFriendlyMinions {
            attack: 2,
            health: 2
        }]
    );
    assert_eq!(c.choices[1].id.0, "EX1_573b");
    assert_eq!(
        c.choices[1].effects,
        [EffectOp::SummonToken {
            card: "EX1_573t".into(),
            count: 2
        }]
    );
    for branch in ["EX1_573a", "EX1_573b"] {
        assert!(next.card(&branch.into()).is_none());
    }
    let token = next.card(&"EX1_573t".into()).unwrap();
    assert_eq!(
        (
            token.kind,
            token.cost,
            token.attack,
            token.health,
            token.collectible,
            token.rarity,
            token.race
        ),
        (CardKind::Minion, 1, 2, 2, false, None, None)
    );
    assert_eq!(token.keywords, [Keyword::Taunt]);
    for id in ["EX1_158t", "EX1_tk9"] {
        assert_ne!(token.id.0, id);
    }
    for class in Class::ALL {
        let prev = fixed_deck_for("classic-4944-classes-v30", class).unwrap();
        let now = fixed_deck_for("classic-4944-classes-v31", class).unwrap();
        assert_eq!(now.len(), 30);
        if class != Class::Druid {
            assert_eq!(prev, now);
        } else {
            assert_eq!(now.iter().filter(|id| id.0 == "EX1_573").count(), 1);
            assert_eq!(now.iter().filter(|id| id.0 == "EX1_557").count(), 0);
        }
        for id in ["EX1_573a", "EX1_573b", "EX1_573t"] {
            assert!(!now.iter().any(|c| c.0 == id));
        }
    }
}

#[test]
fn rejects_mutated_branch_and_old_ruleset_without_accepting_options_as_cards() {
    let release = include_str!("../../../content/releases/classic-4944-classes-v31.json");
    let cards = include_str!("../../../content/cards/classic-4944-classes-v31.json");
    let mut data: serde_json::Value = serde_json::from_str(cards).unwrap();
    let list = data.as_array_mut().unwrap();
    let c = list.iter_mut().find(|c| c["id"] == "EX1_573").unwrap();
    c["choices"][0]["effects"][0]["attack"] = 3.into();
    assert!(load_json(release, &data.to_string()).is_err());
    let old = release.replace("classic-slice-rules-v94", "classic-slice-rules-v93");
    assert!(load_json(&old, cards).is_err());
}
