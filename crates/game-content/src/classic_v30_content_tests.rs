use super::*;
use game_model::{CardKind, EffectOp, Keyword, Rarity};

#[test]
fn v30_only_adds_two_spells_and_two_distinct_archived_treants() {
    let old = classic_classes_v29().unwrap();
    let next = classic_classes_v30().unwrap();
    assert_eq!((old.cards().len(), next.cards().len()), (283, 287));
    for (id, prior) in old.cards() {
        assert_eq!(next.card(id), Some(prior), "frozen {id:?}");
    }
    let soul = next.card(&"EX1_158".into()).unwrap();
    let force = next.card(&"EX1_571".into()).unwrap();
    assert_eq!(
        (soul.kind, soul.cost, soul.rarity, soul.collectible),
        (CardKind::Spell, 4, Some(Rarity::Common), true)
    );
    assert_eq!(
        (force.kind, force.cost, force.rarity, force.collectible),
        (CardKind::Spell, 6, Some(Rarity::Epic), true)
    );
    assert_eq!(
        soul.effects,
        [EffectOp::GrantFriendlyDeathrattle {
            card: "EX1_158t".into()
        }]
    );
    assert_eq!(
        force.effects,
        [EffectOp::SummonExpiringToken {
            card: "EX1_tk9".into(),
            count: 3
        }]
    );
    for id in ["EX1_158t", "EX1_tk9"] {
        let card = next.card(&id.into()).unwrap();
        assert_eq!(
            (
                card.kind,
                card.class,
                card.cost,
                card.attack,
                card.health,
                card.collectible
            ),
            (CardKind::Minion, Class::Druid, 1, 2, 2, false)
        );
        assert!(card.race.is_none());
    }
    assert!(next.card(&"EX1_158t".into()).unwrap().keywords.is_empty());
    assert!(next.card(&"EX1_158t".into()).unwrap().rarity.is_none());
    assert_eq!(
        next.card(&"EX1_tk9".into()).unwrap().keywords,
        [Keyword::Charge]
    );
    assert_eq!(
        next.card(&"EX1_tk9".into()).unwrap().rarity,
        Some(Rarity::Common)
    );
    for class in Class::ALL {
        let prev = fixed_deck_for("classic-4944-classes-v29", class).unwrap();
        let now = fixed_deck_for("classic-4944-classes-v30", class).unwrap();
        assert_eq!(now.len(), 30);
        if class != Class::Druid {
            assert_eq!(prev, now);
        } else {
            for id in ["EX1_158", "EX1_571"] {
                assert_eq!(now.iter().filter(|c| c.0 == id).count(), 1);
            }
            for id in ["EX1_158t", "EX1_tk9"] {
                assert!(!now.iter().any(|c| c.0 == id));
            }
        }
    }
}
