//! Physical-instance regressions: prepared rule fixtures, not legal opening prefixes.
#[path = "shaman_public_prefix_tests.rs"]
mod public_prefix;
use super::*;
fn bounce(g: &mut Game, actor: PlayerId, id: EntityId) {
    set_active(g, actor);
    g.pm(actor).mana = 10;
    let brewer = give(g, actor, "EX1_049");
    play_id(g, actor, brewer, Some(InternalTarget::Minion(id)));
}
fn hand_cost(g: &Game, p: PlayerId, id: EntityId) -> (u8, u8) {
    let card = g.p(p).hand.iter().find(|c| c.id == id).unwrap();
    (card.cost_reduction, g.instance_cost(p, card))
}
#[test]
fn shaman_instance_mirror_entity_new_copy_resets_reduction_then_legal_bounce() {
    let mut g = fresh("classic-4944-classes-v47", [Class::Shaman, Class::Mage]);
    deck(&mut g, ONE, &["CS2_182"]);
    play(&mut g, "CS2_053", None);
    let original = g.p(ONE).hand[0].id;
    assert_eq!(hand_cost(&g, ONE, original), (3, 1));
    set_active(&mut g, TWO);
    let secret = give(&mut g, TWO, "EX1_294");
    play_id(&mut g, TWO, secret, None);
    set_active(&mut g, ONE);
    play_id(&mut g, ONE, original, None);
    let copy = g.p(TWO).board[0].card.id;
    assert_ne!(copy, original);
    assert_eq!(g.p(ONE).board[0].card.cost_reduction, 3);
    assert_eq!(
        g.p(TWO).board[0].card.cost_reduction,
        0,
        "new Mirror Entity instance cannot inherit Far Sight"
    );
    both_roundtrip(&g);
    bounce(&mut g, TWO, copy);
    assert_eq!(hand_cost(&g, TWO, copy), (0, 4));
    both_roundtrip(&g);
    bounce(&mut g, ONE, original);
    assert_eq!(hand_cost(&g, ONE, original), (3, 1));
    both_roundtrip(&g);
}
fn faceless(target_discount: bool) {
    let mut g = fresh("classic-4944-classes-v47", [Class::Shaman; 2]);
    let target = if target_discount {
        deck(&mut g, ONE, &["CS2_182"]);
        play(&mut g, "CS2_053", None);
        let id = g.p(ONE).hand[0].id;
        play_id(&mut g, ONE, id, None);
        id
    } else {
        play(&mut g, "CS2_182", None)
    };
    refresh_mana(&mut g);
    let source = if target_discount {
        give(&mut g, ONE, "EX1_564")
    } else {
        deck(&mut g, ONE, &["EX1_564"]);
        play(&mut g, "CS2_053", None);
        g.p(ONE).hand[0].id
    };
    let expected = if target_discount { 0 } else { 3 };
    assert_eq!(
        g.p(ONE)
            .hand
            .iter()
            .find(|c| c.id == source)
            .unwrap()
            .cost_reduction,
        expected
    );
    play_id(&mut g, ONE, source, Some(InternalTarget::Minion(target)));
    let m = g.p(ONE).board.iter().find(|m| m.card.id == source).unwrap();
    assert_eq!(m.card.card.0, "CS2_182");
    assert_eq!(
        m.card.cost_reduction, expected,
        "Faceless retains its physical instance, not target's draw modifier"
    );
    both_roundtrip(&g);
    bounce(&mut g, ONE, source);
    assert_eq!(hand_cost(&g, ONE, source), (expected, 4 - expected));
    both_roundtrip(&g);
}
#[test]
fn shaman_instance_faceless_target3_source0_does_not_inherit_target_discount() {
    faceless(true);
}
#[test]
fn shaman_instance_faceless_target0_source3_retains_own_discount() {
    faceless(false);
}
#[test]
fn shaman_instance_legacy_v46_copy_and_bounce_keep_zero_fields_and_roundtrip() {
    let mut g = fresh("classic-4944-classes-v46", [Class::Shaman, Class::Mage]);
    set_active(&mut g, TWO);
    let secret = give(&mut g, TWO, "EX1_294");
    play_id(&mut g, TWO, secret, None);
    set_active(&mut g, ONE);
    let original = play(&mut g, "CS2_182", None);
    let copy = g.p(TWO).board[0].card.id;
    assert_ne!(copy, original);
    both_roundtrip(&g);
    bounce(&mut g, TWO, copy);
    assert_eq!(hand_cost(&g, TWO, copy), (0, 4));
    both_roundtrip(&g);
    set_active(&mut g, ONE);
    g.pm(ONE).mana = 10;
    let source = play(&mut g, "EX1_564", Some(InternalTarget::Minion(original)));
    both_roundtrip(&g);
    bounce(&mut g, ONE, source);
    assert_eq!(hand_cost(&g, ONE, source), (0, 4));
    both_roundtrip(&g);
    let state = serde_json::to_string(&g.state).unwrap();
    for p in PlayerId::ALL {
        assert!(!serde_json::to_string(&g.observe(p))
            .unwrap()
            .contains("cost_reduction"));
    }
    assert!(!state.contains("cost_reduction"));
}
