use super::classic_v94_tests::{action, fixture, setup};
use super::tests::{apply, hand};
use super::*;

#[test]
fn copied_buff_survives_transfer_until_silenced() {
    let mut g = setup();
    let old = fixture(&mut g, PlayerId::One, "CS2_231");
    let card = hand(&mut g, PlayerId::One, "EX1_573");
    apply(&mut g, PlayerId::One, action(card, Some("EX1_573a"), 1));
    let copy = fixture(&mut g, PlayerId::One, "CS2_168");
    g.copy_minion_state(copy, old, &mut vec![]);
    let cloned = g
        .p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.id == copy)
        .unwrap();
    assert_eq!(
        (g.minion_attack(cloned), g.minion_max_health(cloned)),
        (3, 3)
    );
    let pos = g
        .p(PlayerId::One)
        .board
        .iter()
        .position(|m| m.card.id == copy)
        .unwrap();
    let body = g.pm(PlayerId::One).board.remove(pos);
    g.pm(PlayerId::Two).board.push(body);
    let moved = &g.p(PlayerId::Two).board[0];
    assert_eq!((g.minion_attack(moved), g.minion_max_health(moved)), (3, 3));
    g.effects(
        PlayerId::Two,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(copy)),
        false,
        None,
        &mut vec![],
    );
    let silenced = &g.p(PlayerId::Two).board[0];
    assert_eq!(
        (g.minion_attack(silenced), g.minion_max_health(silenced)),
        (1, 1)
    );
}

#[test]
fn copied_and_controlled_treant_keeps_taunt_until_silenced_then_dies() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "EX1_573");
    apply(&mut g, PlayerId::One, action(card, Some("EX1_573b"), 0));
    let original = g.p(PlayerId::One).board[1].card.id;
    let copy = g.p(PlayerId::One).board[2].card.id;
    g.copy_minion_state(copy, original, &mut vec![]);
    assert!(g.minion_taunt(&g.p(PlayerId::One).board[2]));
    let body = g.pm(PlayerId::One).board.remove(2);
    g.pm(PlayerId::Two).board.push(body);
    assert!(g.minion_taunt(&g.p(PlayerId::Two).board[0]));
    g.effects(
        PlayerId::Two,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(copy)),
        false,
        None,
        &mut vec![],
    );
    assert!(!g.minion_taunt(&g.p(PlayerId::Two).board[0]));
    g.checkpoint_with_destroyed(&mut vec![], &[original, copy]);
    for p in PlayerId::ALL {
        assert!(!g
            .p(p)
            .board
            .iter()
            .any(|m| ["EX1_573t", "EX1_tk9", "EX1_158t"].contains(&m.card.card.0.as_str())));
    }
}
