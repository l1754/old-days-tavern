use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_mountain_giant().unwrap());
    let classes = [Class::Mage; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = [
            "EX1_105", "EX1_105", "CS2_231", "CS2_231", "CS2_023", "CS2_023",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        for c in deck_rules(&content, class).unwrap().choices {
            while d.len() < 30
                && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                d.push(c.card_id.clone());
            }
        }
        d
    });
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 8,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn arrange(g: &mut Game, wanted: &[&str], count: usize) -> Vec<EntityHandle> {
    let old = std::mem::take(&mut g.pm(PlayerId::One).hand);
    g.pm(PlayerId::One).deck.extend(old);
    let handles = wanted.iter().map(|id| hand(g, PlayerId::One, id)).collect();
    while g.p(PlayerId::One).hand.len() < count {
        let card = g.pm(PlayerId::One).deck.pop().unwrap();
        g.pm(PlayerId::One).hand.push(card);
    }
    g.refresh_handles();
    handles
}
fn cost(g: &Game) -> u8 {
    g.card_cost(PlayerId::One, g.def(&"EX1_105".into()))
}
fn action(card: EntityHandle, position: u8) -> Action {
    Action::PlayCard {
        card,
        target: None,
        position: Some(position),
        choice: None,
    }
}
#[test]
fn mountain_giant_excludes_self_once_for_one_to_ten_cards_and_pays_before_hand_removal() {
    for n in 1..=10 {
        let mut g = setup();
        let handles = arrange(&mut g, &["EX1_105"], n);
        let expected = 13 - n as u8;
        assert_eq!(cost(&g), expected);
        let v = g.observe(PlayerId::One);
        assert_eq!(
            v.hand.iter().find(|c| c.handle == handles[0]).unwrap().cost,
            expected
        );
        let a = action(handles[0], 0);
        assert_eq!(
            v.legal_actions.iter().any(|l| l.action == a),
            expected <= 10
        );
        if expected <= 10 {
            g.pm(PlayerId::One).mana = expected;
            apply(&mut g, PlayerId::One, a);
            assert_eq!(g.p(PlayerId::One).mana, 0);
            assert_eq!(g.p(PlayerId::One).hand.len(), n - 1);
            let m = &g.p(PlayerId::One).board[0];
            assert_eq!((g.minion_attack(m), g.minion_max_health(m)), (8, 8));
        }
    }
}
#[test]
fn mountain_giant_second_copy_gets_more_expensive_and_stale_cheap_action_is_atomic() {
    let mut g = setup();
    let handles = arrange(&mut g, &["EX1_105", "EX1_105"], 10);
    g.pm(PlayerId::One).mana = 6;
    assert_eq!(cost(&g), 3);
    let second = action(handles[1], 1);
    apply(&mut g, PlayerId::One, action(handles[0], 0));
    assert_eq!(g.p(PlayerId::One).mana, 3);
    assert_eq!(cost(&g), 4);
    let before = g.full_information_digest();
    let rng = g.state.rng.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: second.clone()
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    assert_eq!(g.state.rng, rng);
    g.pm(PlayerId::One).mana = 4;
    apply(&mut g, PlayerId::One, second);
    assert_eq!(g.p(PlayerId::One).mana, 0);
}
#[test]
fn mountain_giant_other_plays_reprice_draws_reduce_and_burned_cards_do_not_discount() {
    for n in [8, 10] {
        let mut g = setup();
        let handles = arrange(&mut g, &["EX1_105", "CS2_231", "CS2_023"], n);
        let original = cost(&g);
        apply(&mut g, PlayerId::One, action(handles[1], 0));
        assert_eq!(cost(&g), original + 1);
        let deck = g.p(PlayerId::One).deck.len();
        apply(
            &mut g,
            PlayerId::One,
            Action::PlayCard {
                card: handles[2],
                target: None,
                position: None,
                choice: None,
            },
        );
        assert_eq!(g.p(PlayerId::One).deck.len(), deck - 2);
        assert_eq!(g.p(PlayerId::One).hand.len(), n);
        assert_eq!(cost(&g), original);
    }
    let mut g = setup();
    let handles = arrange(&mut g, &["EX1_105", "CS2_023"], 10);
    let deck = g.p(PlayerId::One).deck.len();
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: handles[1],
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).deck.len(), deck - 2);
    assert_eq!(g.p(PlayerId::One).hand.len(), 10);
    assert_eq!(cost(&g), 3);
}
#[test]
fn mountain_giant_ignores_other_public_counts_full_board_and_rejects_old_profile() {
    let mut g = setup();
    let handles = arrange(&mut g, &["EX1_105"], 10);
    g.pm(PlayerId::One).health = 1;
    g.pm(PlayerId::One).armor = 40;
    g.state.minions_died_this_turn = 100;
    let old = std::mem::take(&mut g.pm(PlayerId::Two).hand);
    g.pm(PlayerId::Two).deck.extend(old);
    for _ in 0..7 {
        g.summon_token(PlayerId::One, &"CS2_231".into(), 0, &mut vec![]);
        g.summon_token(PlayerId::Two, &"CS2_231".into(), 0, &mut vec![]);
    }
    assert_eq!(cost(&g), 3);
    g.refresh_handles();
    assert!(!g
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| matches!(a.action,Action::PlayCard{card,..}if card==handles[0])));
    let mut m = g.content.manifest().clone();
    m.ruleset_id = "tgt-slice-rules-v56".into();
    let c = ContentCatalog::checked_parts(m, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&c).is_none());
}
