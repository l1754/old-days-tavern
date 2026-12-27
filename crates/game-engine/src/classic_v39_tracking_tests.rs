use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup() -> Game {
    let classes = [Class::Hunter; 2];
    let mut game = Game::new(
        Arc::new(game_content::classic_classes_v39().unwrap()),
        GameConfig {
            seed: 39,
            classes,
            decks: classes.map(|class| {
                game_content::fixed_deck_for("classic-4944-classes-v39", class).unwrap()
            }),
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}
fn play(game: &mut Game, cards: &[&str]) -> [Transition; 2] {
    let actor = PlayerId::One;
    let handle = hand(game, actor, "DS1_184");
    game.pm(actor).deck.clear();
    for id in cards.iter().rev() {
        let entity = EntityId(game.state.next_entity);
        game.state.next_entity += 1;
        game.pm(actor).deck.push(CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id: entity,
            card: (*id).into(),
        });
    }
    game.pm(actor).mana = 10;
    let rev = game.revision();
    game.apply_for_both(
        actor,
        ActionRequest {
            expected_revision: rev,
            action: Action::PlayCard {
                card: handle,
                target: None,
                position: None,
                choice: None,
            },
        },
    )
    .unwrap()
}
#[test]
fn tracking_inspects_only_top_three_and_keeps_uninspected_order() {
    let mut game = setup();
    play(
        &mut game,
        &["CS2_172", "CS2_182", "CS2_120", "CS2_172", "CS2_182"],
    );
    let owner = game.observe(PlayerId::One);
    assert_eq!(
        owner
            .tracking_candidates
            .iter()
            .map(|card| card.card_id.0.as_str())
            .collect::<Vec<_>>(),
        vec!["CS2_172", "CS2_182", "CS2_120"]
    );
    assert_eq!(
        game.p(PlayerId::One)
            .deck
            .iter()
            .rev()
            .map(|card| card.card.0.as_str())
            .collect::<Vec<_>>(),
        vec!["CS2_172", "CS2_182"]
    );
    let expected = game.p(PlayerId::One).deck.clone();
    apply(
        &mut game,
        PlayerId::One,
        Action::ChooseTracking {
            card: owner.tracking_candidates[1].handle,
        },
    );
    assert_eq!(game.p(PlayerId::One).deck, expected);
}

#[test]
fn tracking_zero_to_three_preserves_order_and_hides_candidates() {
    for cards in [
        vec![],
        vec!["CS2_172"],
        vec!["CS2_172", "CS2_182"],
        vec!["CS2_172", "CS2_182", "CS2_120"],
    ] {
        let mut g = setup();
        let hand_before = g.p(PlayerId::One).hand.len();
        let fatigue = g.p(PlayerId::One).fatigue;
        let transitions = play(&mut g, &cards);
        assert_eq!(g.p(PlayerId::One).deck.len(), 0);
        assert_eq!(g.p(PlayerId::One).fatigue, fatigue);
        assert_eq!(
            g.observe(PlayerId::One).tracking_candidates.len(),
            cards.len()
        );
        assert_eq!(g.observe(PlayerId::Two).tracking_candidates.len(), 0);
        let opponent = serde_json::to_string(&transitions[1]).unwrap();
        for id in &cards {
            assert!(!opponent.contains(id), "opponent saw private candidate");
        }
        if cards.is_empty() {
            assert_eq!(g.p(PlayerId::One).hand.len(), hand_before);
            continue;
        }
        let pending = g.observe(PlayerId::One).tracking_candidates;
        assert_eq!(
            pending
                .iter()
                .map(|c| c.card_id.0.as_str())
                .collect::<Vec<_>>(),
            cards
        );
        let choice = Action::ChooseTracking {
            card: pending.last().unwrap().handle,
        };
        assert_eq!(g.legal_actions(PlayerId::Two).len(), 1);
        let digest = g.full_information_digest();
        for (actor, illegal) in [
            (PlayerId::Two, choice.clone()),
            (
                PlayerId::One,
                Action::ChooseTracking {
                    card: EntityHandle(999999),
                },
            ),
            (PlayerId::One, Action::EndTurn),
        ] {
            assert!(g
                .apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: illegal
                    }
                )
                .is_err());
            assert_eq!(g.full_information_digest(), digest);
        }
        let state = serde_json::to_string(&g.state).unwrap();
        let mut loaded = g.clone();
        loaded.state = serde_json::from_str(&state).unwrap();
        assert_eq!(loaded.observe(PlayerId::One), g.observe(PlayerId::One));
        let result = loaded
            .apply_for_both(
                PlayerId::One,
                ActionRequest {
                    expected_revision: loaded.revision(),
                    action: choice,
                },
            )
            .unwrap();
        assert_eq!(loaded.p(PlayerId::One).hand.len(), hand_before + 1);
        assert_eq!(
            loaded.p(PlayerId::One).hand.last().unwrap().card.0,
            *cards.last().unwrap()
        );
        assert_eq!(
            loaded.p(PlayerId::One).graveyard.len(),
            g.p(PlayerId::One).graveyard.len() + cards.len() - 1
        );
        assert!(loaded.observe(PlayerId::One).tracking_candidates.is_empty());
        let owner_events = serde_json::to_string(&result[0].events).unwrap();
        assert!(
            owner_events.contains(cards.last().unwrap()),
            "owner sees chosen draw"
        );
        let opponent_events = serde_json::to_string(&result[1].events).unwrap();
        for card in &cards {
            assert!(
                !opponent_events.contains(card),
                "opponent learned private selected or discarded card"
            );
        }
    }
}

#[test]
fn tracking_timeout_never_selects_card_for_owner() {
    let mut game = setup();
    play(&mut game, &["CS2_172", "CS2_182"]);
    let hand = game.p(PlayerId::One).hand.len();
    let graveyard = game.p(PlayerId::One).graveyard.len();
    let result = game
        .apply_for_both(
            PlayerId::One,
            ActionRequest {
                expected_revision: game.revision(),
                action: Action::TurnTimeout,
            },
        )
        .unwrap();
    assert_eq!(game.state.outcome, Some(Outcome::Winner(PlayerId::Two)));
    assert!(game.observe(PlayerId::One).tracking_candidates.is_empty());
    assert_eq!(game.p(PlayerId::One).hand.len(), hand);
    assert_eq!(game.p(PlayerId::One).graveyard.len(), graveyard + 2);
    let opponent = serde_json::to_string(&result[1].events).unwrap();
    assert!(!opponent.contains("CS2_172") && !opponent.contains("CS2_182"));
}

#[test]
fn tracking_replay_records_exact_private_choice_and_matches_digest() {
    let catalog = Arc::new(game_content::classic_classes_v39().unwrap());
    let classes = [Class::Hunter; 2];
    let mut selected = None;
    for seed in 0..128 {
        let config = GameConfig {
            seed,
            classes,
            decks: classes.map(|class| {
                game_content::fixed_deck_for("classic-4944-classes-v39", class).unwrap()
            }),
        };
        let game = Game::new(catalog.clone(), config.clone()).unwrap();
        if game
            .p(game.state.first)
            .hand
            .iter()
            .any(|c| c.card.0 == "DS1_184")
        {
            selected = Some((config, game));
            break;
        }
    }
    let (config, mut game) = selected.expect("one of 128 seeds starts with Tracking");
    let mut replay = FullReplay::new(&game, config).unwrap();
    for player in PlayerId::ALL {
        replay
            .apply_and_record(&mut game, player, Action::Mulligan { cards: vec![] })
            .unwrap();
    }
    let actor = game.state.active;
    let tracking = game
        .observe(actor)
        .hand
        .iter()
        .find(|c| c.card_id.0 == "DS1_184")
        .unwrap()
        .handle;
    replay
        .apply_and_record(
            &mut game,
            actor,
            Action::PlayCard {
                card: tracking,
                target: None,
                position: None,
                choice: None,
            },
        )
        .unwrap();
    let choices = &game.observe(actor).tracking_candidates;
    assert_eq!(choices.len(), 3);
    let last = choices[2].handle;
    replay
        .apply_and_record(&mut game, actor, Action::ChooseTracking { card: last })
        .unwrap();
    let serialized = serde_json::to_string(&replay).unwrap();
    let restored: FullReplay = serde_json::from_str(&serialized).unwrap();
    assert_eq!(
        restored.replay(catalog).unwrap().full_information_digest(),
        game.full_information_digest()
    );
}

#[test]
fn tracking_full_hand_discards_privately_and_legacy_action_json_unchanged() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "DS1_184");
    // The played spell frees one hand slot; fill to ten first.
    while g.p(PlayerId::One).hand.len() < 10 {
        let entity = EntityId(g.state.next_entity);
        g.state.next_entity += 1;
        g.pm(PlayerId::One).hand.push(CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id: entity,
            card: "CS2_172".into(),
        });
    }
    g.refresh_handles();
    g.pm(PlayerId::One).deck.clear();
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(PlayerId::One).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: "CS2_182".into(),
    });
    g.pm(PlayerId::One).mana = 10;
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    // Another effect can fill the freed slot before selection.
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(PlayerId::One).hand.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: "CS2_172".into(),
    });
    g.refresh_handles();
    let choice = g.observe(PlayerId::One).tracking_candidates[0].handle;
    let result = g
        .apply_for_both(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::ChooseTracking { card: choice },
            },
        )
        .unwrap();
    assert_eq!(g.p(PlayerId::One).hand.len(), 10);
    assert!(!serde_json::to_string(&result[1])
        .unwrap()
        .contains("CS2_182"));
    assert_eq!(
        serde_json::to_string(&Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None
        })
        .unwrap(),
        format!(
            "{{\"type\":\"PlayCard\",\"card\":{},\"target\":null,\"position\":null}}",
            card.0
        )
    );
}
