//! Real catalog/config observations; deliberate malformed DTO probes are labeled.
use super::*;

fn actual_game(content: Arc<ContentCatalog>, classes: [Class; 2]) -> Game {
    let decks = classes
        .map(|class| game_content::fixed_deck_for(&content.identity().release_id, class).unwrap());
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 47,
            classes,
            decks,
        },
    )
    .unwrap();
    for player in PlayerId::ALL {
        game.apply(
            player,
            ActionRequest {
                expected_revision: game.revision(),
                action: Action::Mulligan { cards: vec![] },
            },
        )
        .unwrap();
    }
    game
}
fn actual_hidden(game: &Game, viewer: PlayerId) -> HiddenHypothesis {
    HiddenHypothesis {
        decks: std::array::from_fn(|i| {
            game.state.players[i]
                .deck
                .iter()
                .map(|card| card.card.clone())
                .collect()
        }),
        opponent_hand: game
            .p(viewer.other())
            .hand
            .iter()
            .map(|card| card.card.clone())
            .collect(),
        opponent_secrets: game
            .p(viewer.other())
            .secrets
            .iter()
            .map(|s| s.card.card.clone())
            .collect(),
        simulation_seed: 47,
    }
}
fn public_minion_prefix(content: Arc<ContentCatalog>, classes: [Class; 2]) -> Game {
    let mut game = actual_game(content, classes);
    for _ in 0..64 {
        let player = game.active_player();
        let view = game.observe(player);
        let play = view.legal_actions.iter().find_map(|legal| {
            let Action::PlayCard { card, .. } = &legal.action else {
                return None;
            };
            let held = view.hand.iter().find(|held| held.handle == *card)?;
            (game.def(&held.card_id).kind == CardKind::Minion).then(|| legal.action.clone())
        });
        let done = play.is_some();
        game.apply(
            player,
            ActionRequest {
                expected_revision: game.revision(),
                action: play.unwrap_or(Action::EndTurn),
            },
        )
        .unwrap();
        if done {
            return game;
        }
    }
    panic!("no public minion prefix in fixed 64-action budget");
}

#[test]
fn shaman_ancestral_source_query_real_v47_class_pairs_and_readonly_projection() {
    let content = Arc::new(game_content::classic_classes_v47().unwrap());
    for (classes, expected) in [
        ([Class::Warrior, Class::Warrior], false),
        ([Class::Warrior, Class::Hunter], false),
        ([Class::Priest, Class::Warrior], false),
        ([Class::Shaman, Class::Warrior], true),
        ([Class::Warrior, Class::Shaman], true),
        ([Class::Priest, Class::Shaman], true),
        ([Class::Shaman, Class::Priest], true),
    ] {
        let game = actual_game(content.clone(), classes);
        let digest = game.full_information_digest();
        for viewer in PlayerId::ALL {
            let view = game.observe(viewer);
            let wire = serde_json::to_string(&view).unwrap();
            assert_eq!(
                ancestral_spirit_source_is_reachable(&content, &view),
                Ok(expected),
                "{classes:?}"
            );
            assert_eq!(serde_json::to_string(&view).unwrap(), wire);
        }
        assert_eq!(game.full_information_digest(), digest);
    }
}

#[test]
fn shaman_ancestral_source_query_ability117_and_older_are_false() {
    for content in [
        game_content::classic_classes_v46().unwrap(),
        game_content::classic_classes_v45().unwrap(),
    ] {
        let content = Arc::new(content);
        for classes in [
            [Class::Shaman, Class::Warrior],
            [Class::Warrior, Class::Shaman],
        ] {
            let game = actual_game(content.clone(), classes);
            assert_eq!(
                ancestral_spirit_source_is_reachable(&content, &game.observe(game.active_player())),
                Ok(false)
            );
        }
    }
}

#[test]
fn shaman_ancestral_source_query_invalid_dto_propagates_existing_helper_error() {
    let content = Arc::new(game_content::classic_classes_v47().unwrap());
    let game = actual_game(content.clone(), [Class::Warrior, Class::Hunter]);
    let mut view = game.observe(game.active_player());
    // Deliberate DTO-only error propagation probe, NOT a legal gameplay prefix.
    view.players[0].class = Class::Neutral;
    let authority = warlock_either_source_is_reachable(&content, &view, "CS2_038");
    assert!(authority.is_err());
    assert_eq!(
        ancestral_spirit_source_is_reachable(&content, &view),
        authority
    );
}

#[test]
fn shaman_ancestral_source_query_agrees_with_source_less_marker_rejection() {
    let content = Arc::new(game_content::classic_classes_v47().unwrap());
    for classes in [
        [Class::Warrior, Class::Warrior],
        [Class::Warrior, Class::Hunter],
        [Class::Priest, Class::Warrior],
    ] {
        let game = public_minion_prefix(content.clone(), classes);
        let player = game.active_player();
        let view = game.observe(player);
        Game::from_hypothesis(content.clone(), &view, actual_hidden(&game, player)).unwrap();
        assert_eq!(
            ancestral_spirit_source_is_reachable(&content, &view),
            Ok(false)
        );
        // Forge only the DTO marker after a real legal Action prefix.
        let mut bad = view;
        bad.players[player.index()].board[0].ancestral_spirits = 1;
        assert_eq!(
            ancestral_spirit_source_is_reachable(&content, &bad),
            Ok(false)
        );
        assert!(
            Game::from_hypothesis(content.clone(), &bad, actual_hidden(&game, player)).is_err()
        );
    }
}

#[test]
fn shaman_ancestral_source_query_does_not_redefine_old_candidate_upper_bound() {
    let content = Arc::new(game_content::classic_classes_v47().unwrap());
    let game = actual_game(content.clone(), [Class::Warrior, Class::Hunter]);
    let view = game.observe(game.active_player());
    let before = generated_hand_choices_for_view(&content, Class::Warrior, &view).unwrap();
    assert!(
        before.contains(&CardId::from("CS2_038")),
        "existing approximate candidate API stays approximate"
    );
    assert_eq!(
        ancestral_spirit_source_is_reachable(&content, &view),
        Ok(false)
    );
    assert_eq!(
        generated_hand_choices_for_view(&content, Class::Warrior, &view).unwrap(),
        before
    );
}
