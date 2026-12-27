use super::tests::{apply, assert_invariants, begin, hand, minion, set_active};
use super::*;

fn setup(extra: Option<&str>) -> Game {
    let content = Arc::new(game_content::classic_silence().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let mut decks = classes
        .map(|class| game_content::fixed_deck_for(&content.identity().release_id, class).unwrap());
    if let Some(id) = extra {
        for deck in &mut decks {
            if !deck.contains(&id.into()) {
                deck[0] = id.into();
            }
        }
    }
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 4944,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}
fn play(game: &mut Game, id: &str, target: Option<Target>) -> Transition {
    let card = hand(game, PlayerId::One, id);
    apply(
        game,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: Some(0),
            choice: None,
        },
    )
}

#[test]
fn optional_minion_battlecry_plays_on_empty_board_but_requires_existing_target() {
    for id in ["CS2_203", "EX1_048"] {
        let mut game = setup(None);
        let card = hand(&mut game, PlayerId::One, id);
        let action = Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        };
        assert!(game.validate_action(PlayerId::One, &action).is_ok());
        let before = game.full_information_digest();
        for target in [
            Target::Hero(PlayerId::One),
            Target::Hero(PlayerId::Two),
            Target::Minion(EntityHandle(u32::MAX)),
        ] {
            assert!(game
                .apply(
                    PlayerId::One,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::PlayCard {
                            card,
                            target: Some(target),
                            position: Some(0),
                            choice: None,
                        }
                    }
                )
                .is_err());
            assert_eq!(game.full_information_digest(), before);
        }
        let result = apply(&mut game, PlayerId::One, action);
        assert!(!result
            .events
            .iter()
            .any(|e| matches!(e, PlayerEvent::Silenced { .. })));
        assert!(
            !game.p(PlayerId::One).board[0].silenced,
            "the battlecry source was not an available target"
        );
        let second = hand(&mut game, PlayerId::One, id);
        assert!(game
            .validate_action(
                PlayerId::One,
                &Action::PlayCard {
                    card: second,
                    target: None,
                    position: Some(0),
                    choice: None,
                }
            )
            .is_err());
        let target = Target::Minion(game.observe(PlayerId::One).players[0].board[0].handle);
        play(&mut game, id, Some(target));
        assert!(game.p(PlayerId::One).board[1].silenced);
        assert_invariants(&game);
    }
}

#[test]
fn silence_removes_current_keywords_and_freeze_without_healing_or_damage_events() {
    let mut game = setup(Some("CS2_124"));
    let entity = minion(&mut game, PlayerId::Two, "EX1_032");
    game.pm(PlayerId::Two).board[0].damage = 2;
    game.pm(PlayerId::Two).board[0].attacks = 1;
    game.freeze(InternalTarget::Minion(entity), &mut vec![]);
    let target = Target::Minion(game.handle(PlayerId::One, entity));
    let result = play(&mut game, "CS2_203", Some(target));
    let m = &game.observe(PlayerId::One).players[1].board[0];
    assert!(m.silenced);
    assert!(!m.taunt && !m.divine_shield && !m.frozen);
    assert_eq!(
        (m.attack, m.health, m.max_health, m.attacks_used),
        (4, 3, 5, 1)
    );
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Silenced { .. }))
            .count(),
        1
    );
    assert!(!result.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Damaged { .. }
            | PlayerEvent::Healed { .. }
            | PlayerEvent::ShieldLost { .. }
            | PlayerEvent::Thawed { .. }
    )));
    let attacker = minion(&mut game, PlayerId::One, "CS2_124");
    assert!(
        game.validate_action(
            PlayerId::One,
            &Action::Attack {
                attacker: Target::Minion(game.handle(PlayerId::One, attacker)),
                defender: Target::Hero(PlayerId::Two)
            }
        )
        .is_ok(),
        "silenced Taunt no longer restricts attacks"
    );
    game.freeze(InternalTarget::Minion(entity), &mut vec![]);
    assert!(
        game.p(PlayerId::Two).board[0].frozen,
        "silence does not grant freeze immunity"
    );
    play(&mut game, "EX1_048", Some(target));
    assert!(!game.p(PlayerId::Two).board[0].frozen);
    assert_invariants(&game);
}

#[test]
fn silence_charge_preserves_age_and_attack_exhaustion() {
    for fresh in [false, true] {
        for attacked in [0, 1] {
            let mut game = setup(Some("CS2_124"));
            let entity = minion(&mut game, PlayerId::One, "CS2_124");
            let turn = game.state.turn;
            let m = &mut game.pm(PlayerId::One).board[0];
            m.summoned_turn = if fresh { turn } else { 0 };
            m.attacks = attacked;
            game.freeze(InternalTarget::Minion(entity), &mut vec![]);
            let target = Target::Minion(game.handle(PlayerId::One, entity));
            let card = hand(&mut game, PlayerId::One, "CS2_203");
            let root = game.observe(PlayerId::One);
            let hidden = HiddenHypothesis {
                opponent_secrets: Vec::new(),
                decks: std::array::from_fn(|i| vec!["CS2_231".into(); root.players[i].deck_count]),
                opponent_hand: vec!["CS2_231".into(); root.players[1].hand_count],

                simulation_seed: 321,
            };
            let mut predicted = Game::from_hypothesis(game.content.clone(), &root, hidden).unwrap();
            assert_eq!(predicted.observe(PlayerId::One), root);
            let action = Action::PlayCard {
                card,
                target: Some(target),
                position: Some(0),
                choice: None,
            };
            apply(&mut game, PlayerId::One, action.clone());
            apply(&mut predicted, PlayerId::One, action);
            assert_eq!(
                predicted.observe(PlayerId::One),
                game.observe(PlayerId::One),
                "silencing fresh Charge must not gain an attack in search"
            );
            let view = game.observe(PlayerId::One);
            let m = view.players[0]
                .board
                .iter()
                .find(|m| m.card_id.0 == "CS2_124")
                .unwrap();
            assert_eq!(m.can_attack, !fresh && attacked == 0);
            assert_eq!(m.summoning_sick, fresh);
            assert_eq!(m.attacks_used, attacked);
            let hidden = HiddenHypothesis {
                opponent_secrets: Vec::new(),
                decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
                opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],

                simulation_seed: 123,
            };
            let simulated = Game::from_hypothesis(game.content.clone(), &view, hidden).unwrap();
            assert_eq!(
                simulated.observe(PlayerId::One),
                view,
                "public silenced Charge and attack age must survive reconstruction"
            );
            assert_invariants(&game);
        }
    }
}

#[test]
fn old_semantics_reject_silence_content_and_silenced_observations() {
    let mut game = setup(None);
    let mut manifest = game.content.manifest().clone();
    for rules in [RULESET, BATCH_RULESET, SHIELD_RULESET, FREEZE_RULESET] {
        manifest.ruleset_id = rules.into();
        let content = ContentCatalog::checked_parts(
            manifest.clone(),
            game.content.cards().clone(),
            "test".into(),
        )
        .unwrap();
        assert_eq!(semantics_for(&content), None);
    }
    game.content = Arc::new(game_content::classic_freeze().unwrap());
    let entity = minion(&mut game, PlayerId::One, "CS2_182");
    let mut view = game.observe(PlayerId::One);
    view.players[0]
        .board
        .iter_mut()
        .find(|m| m.handle == game.handle(PlayerId::One, entity))
        .unwrap()
        .silenced = true;
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],

        simulation_seed: 123,
    };
    assert!(Game::from_hypothesis(game.content.clone(), &view, hidden).is_err());
}
