use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup(actor: PlayerId) -> Game {
    let content = Arc::new(game_content::tgt_coldlight().unwrap());
    let classes = [Class::Mage; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = vec![
            "EX1_050".into(),
            "EX1_050".into(),
            "EX1_105".into(),
            "EX1_105".into(),
        ];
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
    set_active(&mut g, actor);
    g
}
fn play(g: &mut Game, actor: PlayerId, card: EntityHandle) -> Transition {
    apply(
        g,
        actor,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    )
}
#[test]
fn coldlight_both_actor_sides_draw_two_in_explicit_actor_then_other_order() {
    for actor in PlayerId::ALL {
        let mut g = setup(actor);
        let card = hand(&mut g, actor, "EX1_050");
        let before = PlayerId::ALL.map(|p| (g.p(p).hand.len(), g.p(p).deck.len()));
        let rng = g.state.rng.clone();
        let result = play(&mut g, actor, card);
        assert_eq!(g.state.rng, rng);
        for p in PlayerId::ALL {
            assert_eq!(
                g.p(p).hand.len(),
                before[p.index()].0 + 2 - usize::from(p == actor)
            );
            assert_eq!(g.p(p).deck.len(), before[p.index()].1 - 2);
        }
        let drawn: Vec<_> = result
            .events
            .iter()
            .filter_map(|e| {
                if let PlayerEvent::Drawn { player, .. } = e {
                    Some(*player)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(drawn, vec![actor, actor, actor.other(), actor.other()]);
        assert_eq!(g.p(actor).mana, 7);
        assert_eq!(g.p(actor).board.len(), 1);
    }
}
#[test]
fn coldlight_full_hands_use_freed_play_slot_and_burn_without_extra_draws() {
    let mut g = setup(PlayerId::One);
    let card = hand(&mut g, PlayerId::One, "EX1_050");
    hand(&mut g, PlayerId::One, "EX1_105");
    for p in PlayerId::ALL {
        while g.p(p).hand.len() < 10 {
            let c = g.pm(p).deck.pop().unwrap();
            g.pm(p).hand.push(c);
        }
    }
    g.refresh_handles();
    assert_eq!(g.card_cost(PlayerId::One, g.def(&"EX1_105".into())), 3);
    let before = PlayerId::ALL.map(|p| g.p(p).deck.len());
    let result = play(&mut g, PlayerId::One, card);
    assert_eq!(g.card_cost(PlayerId::One, g.def(&"EX1_105".into())), 3);
    for p in PlayerId::ALL {
        assert_eq!(g.p(p).hand.len(), 10);
        assert_eq!(g.p(p).deck.len(), before[p.index()] - 2);
        assert_eq!(g.p(p).fatigue, 0);
    }
    for (p, expected) in [(PlayerId::One, 1), (PlayerId::Two, 2)] {
        assert_eq!(
            result
                .events
                .iter()
                .filter(|e| matches!(e,PlayerEvent::Burned{player,..}if *player==p))
                .count(),
            expected
        );
    }
}
#[test]
fn coldlight_lethal_fatigue_never_truncates_other_draws_and_armor_changes_final_outcome() {
    for (other_health, armor, expected) in [
        (1, 0, Outcome::Draw),
        (30, 0, Outcome::Winner(PlayerId::Two)),
        (1, 3, Outcome::Winner(PlayerId::One)),
    ] {
        let mut g = setup(PlayerId::One);
        let card = hand(&mut g, PlayerId::One, "EX1_050");
        for p in PlayerId::ALL {
            let deck = std::mem::take(&mut g.pm(p).deck);
            g.pm(p).graveyard.extend(deck);
            g.pm(p).health = if p == PlayerId::One { 1 } else { other_health };
        }
        g.pm(PlayerId::One).armor = armor;
        let result = play(&mut g, PlayerId::One, card);
        assert_eq!(g.outcome(), Some(expected));
        assert_eq!(g.p(PlayerId::One).fatigue, 2);
        assert_eq!(g.p(PlayerId::Two).fatigue, 2);
        let hits: Vec<_> = result
            .events
            .iter()
            .filter_map(|e| {
                if let PlayerEvent::Damaged {
                    target: Target::Hero(p),
                    amount,
                    ..
                } = e
                {
                    Some((*p, *amount))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(
            hits,
            vec![
                (PlayerId::One, 1),
                (PlayerId::One, 2),
                (PlayerId::Two, 1),
                (PlayerId::Two, 2)
            ]
        );
    }
}
#[test]
fn coldlight_full_board_is_atomic_and_old_rules_reject_the_new_battlecry() {
    let mut g = setup(PlayerId::One);
    for i in 0..7 {
        g.summon_token(PlayerId::One, &"CS2_231".into(), i, &mut vec![]);
    }
    let card = hand(&mut g, PlayerId::One, "EX1_050");
    let before = g.full_information_digest();
    let rng = g.state.rng.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: None,
                    position: Some(0),
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    assert_eq!(g.state.rng, rng);
    let mut m = g.content.manifest().clone();
    m.ruleset_id = "tgt-slice-rules-v58".into();
    let c = ContentCatalog::checked_parts(m, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&c).is_none());
}
