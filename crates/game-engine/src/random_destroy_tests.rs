use super::tests::{apply, assert_invariants, begin, hand, minion, set_active};
use super::*;

fn setup(extras: &[&str]) -> (Game, GameConfig) {
    let content = Arc::new(game_content::classic_random_destroy().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for deck in &mut decks {
        let mut slot = 0;
        for id in extras {
            if !deck.contains(&(*id).into()) {
                deck[slot] = (*id).into();
                slot += 1;
            }
        }
    }
    let config = GameConfig {
        seed: 4944,
        classes,
        decks,
    };
    (Game::new(content, config.clone()).unwrap(), config)
}
fn play(game: &mut Game, actor: PlayerId) -> Transition {
    let card = hand(game, actor, "NEW1_041");
    apply(
        game,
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
fn no_eligible_enemy_means_body_only_and_no_rng_consumption() {
    for actor in PlayerId::ALL {
        for big_enemy in [false, true] {
            let (mut game, _) = setup(&[]);
            begin(&mut game);
            set_active(&mut game, actor);
            minion(&mut game, actor, "CS2_142"); // A friendly eligible-size minion is never a candidate.
            if big_enemy {
                minion(&mut game, actor.other(), "CS2_197");
            }
            let rng = game.state.rng.clone();
            let result = play(&mut game, actor);
            assert_eq!(game.state.rng, rng);
            assert_eq!(game.p(actor).board.len(), 2);
            assert!(!result
                .events
                .iter()
                .any(|e| matches!(e, PlayerEvent::Died { .. })));
            assert_invariants(&game);
        }
    }
}

#[test]
fn random_destruction_includes_zero_attack_stealth_and_shield_but_is_not_damage() {
    for actor in PlayerId::ALL {
        for id in ["EX1_405", "EX1_008", "EX1_010", "CS2_120"] {
            let (mut game, _) = setup(&[id]);
            begin(&mut game);
            set_active(&mut game, actor);
            let victim = minion(&mut game, actor.other(), id);
            let high = minion(&mut game, actor.other(), "CS2_197");
            let own = minion(&mut game, actor, "CS2_142");
            let calls = game.state.rng.calls;
            let result = play(&mut game, actor);
            assert!(game.locate(victim).is_none());
            assert!(game.locate(high).is_some() && game.locate(own).is_some());
            assert_eq!(game.state.rng.calls, calls + 1);
            assert_eq!(
                result
                    .events
                    .iter()
                    .filter(|e| matches!(e, PlayerEvent::Died { .. }))
                    .count(),
                1
            );
            assert!(!result.events.iter().any(|e| matches!(
                e,
                PlayerEvent::Damaged { .. }
                    | PlayerEvent::ShieldLost { .. }
                    | PlayerEvent::Revealed { .. }
            )));
            assert_invariants(&game);
        }
    }
}

#[test]
fn same_state_and_command_choose_same_candidate_and_hypotheses_stay_private() {
    let (mut game, _) = setup(&["EX1_405", "CS2_120"]);
    begin(&mut game);
    let actor = PlayerId::One;
    set_active(&mut game, actor);
    let candidates = [
        minion(&mut game, actor.other(), "EX1_405"),
        minion(&mut game, actor.other(), "CS2_120"),
        minion(&mut game, actor.other(), "EX1_010"),
    ];
    minion(&mut game, actor.other(), "CS2_197");
    let card = hand(&mut game, actor, "NEW1_041");
    let action = Action::PlayCard {
        card,
        target: None,
        position: Some(0),
        choice: None,
    };
    let view = game.observe(actor);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],

        simulation_seed: 999,
    };
    let mut simulation = Game::from_hypothesis(game.content.clone(), &view, hidden).unwrap();
    assert_eq!(simulation.observe(actor), view);
    let digest = game.full_information_digest();
    apply(&mut simulation, actor, action.clone());
    assert_eq!(
        game.full_information_digest(),
        digest,
        "simulation cannot consume authority RNG"
    );
    let mut twin = game.clone();
    let a = apply(&mut game, actor, action.clone());
    let b = apply(&mut twin, actor, action);
    assert_eq!(a, b);
    assert_eq!(
        game.full_information_digest(),
        twin.full_information_digest()
    );
    assert_eq!(
        candidates
            .iter()
            .filter(|id| game.locate(**id).is_none())
            .count(),
        1
    );
    assert_invariants(&game);
}

#[test]
fn invalid_random_effect_commands_leave_rng_and_state_untouched() {
    let (mut game, _) = setup(&[]);
    begin(&mut game);
    let actor = PlayerId::One;
    set_active(&mut game, actor);
    minion(&mut game, actor.other(), "CS2_142");
    let card = hand(&mut game, actor, "NEW1_041");
    for action in [
        Action::PlayCard {
            card,
            target: Some(Target::Hero(actor.other())),
            position: Some(0),
            choice: None,
        },
        Action::PlayCard {
            card,
            target: None,
            position: Some(7),
            choice: None,
        },
    ] {
        let digest = game.full_information_digest();
        let rng = game.state.rng.clone();
        assert!(game
            .apply(
                actor,
                ActionRequest {
                    expected_revision: game.revision(),
                    action
                }
            )
            .is_err());
        assert_eq!(game.full_information_digest(), digest);
        assert_eq!(game.state.rng, rng);
    }
    game.pm(actor).mana = 4;
    let digest = game.full_information_digest();
    assert!(game
        .apply(
            actor,
            ActionRequest {
                expected_revision: game.revision(),
                action: Action::PlayCard {
                    card,
                    target: None,
                    position: Some(0),
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(game.full_information_digest(), digest);
}

#[test]
fn full_recorded_matches_replay_random_consumption_and_every_digest() {
    let mut choices = 0;
    for seed in 0..4 {
        let (template, mut config) = setup(&[]);
        config.seed = seed;
        let mut game = Game::new(template.content.clone(), config.clone()).unwrap();
        let initial_calls = game.state.rng.calls;
        let mut replay = FullReplay::new(&game, config).unwrap();
        for _ in 0..2000 {
            if game.phase() == Phase::Finished {
                break;
            }
            let actor = if game.phase() == Phase::Mulligan {
                PlayerId::ALL
                    .into_iter()
                    .find(|p| {
                        game.legal_actions(*p)
                            .iter()
                            .any(|a| matches!(a.action, Action::Mulligan { .. }))
                    })
                    .unwrap()
            } else {
                game.active_player()
            };
            let action = game
                .legal_actions(actor)
                .into_iter()
                .find(|a| !matches!(a.action, Action::Concede))
                .unwrap()
                .action;
            replay.apply_and_record(&mut game, actor, action).unwrap();
        }
        assert_eq!(game.phase(), Phase::Finished);
        choices += game.state.rng.calls - initial_calls;
        let restored = replay.replay(game.content.clone()).unwrap();
        assert_eq!(
            restored.full_information_digest(),
            game.full_information_digest()
        );
    }
    assert!(
        choices > 0,
        "fixtures must actually exercise random choices"
    );
}

#[test]
fn explicit_profiles_reject_old_random_content_and_unknown_future_versions() {
    let (game, _) = setup(&[]);
    for rules in [
        RULESET,
        BATCH_RULESET,
        SHIELD_RULESET,
        FREEZE_RULESET,
        SILENCE_RULESET,
        WINDFURY_RULESET,
        STEALTH_RULESET,
        SPELL_DAMAGE_RULESET,
        "classic-slice-rules-v999999",
    ] {
        let mut manifest = game.content.manifest().clone();
        manifest.ruleset_id = rules.into();
        let content =
            ContentCatalog::checked_parts(manifest, game.content.cards().clone(), "test".into())
                .unwrap();
        assert_eq!(semantics_for(&content), None);
    }
}
