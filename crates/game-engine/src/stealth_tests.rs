use super::tests::{apply, assert_invariants, begin, hand, minion, set_active};
use super::*;

fn setup(extra: Option<&str>, taunt_tiger: bool) -> Game {
    let mut content = game_content::classic_stealth().unwrap();
    if taunt_tiger {
        let mut cards = content.cards().clone();
        cards
            .get_mut(&"EX1_028".into())
            .unwrap()
            .keywords
            .push(Keyword::Taunt);
        content = ContentCatalog::checked_parts(
            content.manifest().clone(),
            cards,
            "synthetic-taunt-stealth-test".into(),
        )
        .unwrap();
    }
    let classes = [Class::Mage, Class::Warrior];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    if let Some(id) = extra {
        for deck in &mut decks {
            if !deck.contains(&id.into()) {
                deck[0] = id.into();
            }
        }
    }
    let mut game = Game::new(
        Arc::new(content),
        GameConfig {
            seed: 7,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    game
}
fn target(game: &Game, viewer: PlayerId, entity: EntityId) -> Target {
    Target::Minion(game.handle(viewer, entity))
}
fn simulation(game: &Game, owner: PlayerId) -> Game {
    let view = game.observe(owner);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[owner.other().index()].hand_count],

        simulation_seed: 123,
    };
    let sim = Game::from_hypothesis(game.content.clone(), &view, hidden).unwrap();
    assert_eq!(sim.observe(owner), view);
    sim
}

#[test]
fn stealth_is_public_but_blocks_enemy_targeted_spells_powers_battlecries_and_attacks() {
    for owner in PlayerId::ALL {
        let mut game = setup(Some("CS2_189"), false);
        set_active(&mut game, owner);
        let hidden = minion(&mut game, owner.other(), "EX1_028");
        let attacker = minion(&mut game, owner, "CS2_169");
        let victim = target(&game, owner, hidden);
        let view = game.observe(owner);
        let public = &view.players[owner.other().index()].board[0];
        assert!(public.stealth);
        assert_eq!(public.card_id.0, "EX1_028");
        assert_eq!(public.health, 5);
        assert!(!game.targets(owner).contains(&victim));
        assert!(game
            .targets(owner.other())
            .contains(&target(&game, owner.other(), hidden)));
        let archer = hand(&mut game, owner, "CS2_189");
        let owl = hand(&mut game, owner, "CS2_203");
        let mut actions = vec![
            Action::Attack {
                attacker: target(&game, owner, attacker),
                defender: victim,
            },
            Action::PlayCard {
                card: archer,
                target: Some(victim),
                position: Some(0),
                choice: None,
            },
            Action::PlayCard {
                card: owl,
                target: Some(victim),
                position: Some(0),
                choice: None,
            },
        ];
        if owner == PlayerId::One {
            let bolt = hand(&mut game, owner, "CS2_024");
            actions.push(Action::PlayCard {
                card: bolt,
                target: Some(victim),
                position: None,
                choice: None,
            });
            actions.push(Action::UseHeroPower {
                target: Some(victim),
            });
        }
        let digest = game.full_information_digest();
        for action in actions {
            assert!(game
                .apply(
                    owner,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action
                    }
                )
                .is_err());
            assert_eq!(game.full_information_digest(), digest);
        }
        simulation(&game, owner);
        assert_invariants(&game);
    }
}

#[test]
fn optional_battlecry_ignores_untargetable_enemies_and_can_play_without_a_target() {
    let mut game = setup(None, false);
    let owner = PlayerId::One;
    set_active(&mut game, owner);
    minion(&mut game, owner.other(), "EX1_028");
    let card = hand(&mut game, owner, "CS2_203");
    let result = apply(
        &mut game,
        owner,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert!(game.p(owner.other()).board[0].stealth);
    assert!(!result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Silenced { .. })));
    assert_invariants(&game);
}

#[test]
fn own_targeting_and_area_damage_freeze_do_not_reveal_but_silence_clears_stealth() {
    let mut game = setup(None, false);
    let owner = PlayerId::One;
    set_active(&mut game, owner);
    let own = minion(&mut game, owner, "EX1_028");
    let enemy = minion(&mut game, owner.other(), "EX1_028");
    let card = hand(&mut game, owner, "CS2_024");
    let own_target = target(&game, owner, own);
    apply(
        &mut game,
        owner,
        Action::PlayCard {
            card,
            target: Some(own_target),
            position: None,
            choice: None,
        },
    );
    assert!(game.p(owner).board[0].stealth && game.p(owner).board[0].frozen);
    assert_eq!(game.p(owner).board[0].damage, 3);
    let blizzard = hand(&mut game, owner, "CS2_028");
    let result = apply(
        &mut game,
        owner,
        Action::PlayCard {
            card: blizzard,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert!(game.p(owner.other()).board[0].stealth && game.p(owner.other()).board[0].frozen);
    assert_eq!(game.p(owner.other()).board[0].damage, 2);
    assert!(!result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Revealed { .. })));
    let owl = hand(&mut game, owner, "CS2_203");
    let action = Action::PlayCard {
        card: owl,
        target: Some(own_target),
        position: Some(0),
        choice: None,
    };
    let mut sim = simulation(&game, owner);
    apply(&mut sim, owner, action.clone());
    let result = apply(&mut game, owner, action);
    assert_eq!(sim.observe(owner), game.observe(owner));
    let m = &game.p(owner).board[1];
    assert!(m.silenced && !m.stealth && !m.frozen);
    assert_eq!(m.damage, 3);
    assert!(result.events.contains(&PlayerEvent::Silenced {
        target: own_target,
        target_card: Some("EX1_028".into())
    }));
    assert_invariants(&game);
    assert!(game.locate(enemy).is_some());
}

#[test]
fn attack_reveals_even_against_shield_and_stealth_taunt_does_not_force_attacks() {
    let mut game = setup(None, true);
    let owner = PlayerId::One;
    set_active(&mut game, owner);
    let tiger = minion(&mut game, owner, "EX1_028");
    let blocker = minion(&mut game, owner.other(), "EX1_032");
    let action = Action::Attack {
        attacker: target(&game, owner, tiger),
        defender: target(&game, owner, blocker),
    };
    let mut sim = simulation(&game, owner);
    let result = apply(&mut game, owner, action.clone());
    apply(&mut sim, owner, action);
    assert_eq!(sim.observe(owner), game.observe(owner));
    assert!(!game.p(owner).board[0].stealth);
    let revealed = result
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Revealed { .. }))
        .unwrap();
    let shield = result
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::ShieldLost { .. }))
        .unwrap();
    assert!(revealed < shield);
    set_active(&mut game, owner.other());
    let attacker = minion(&mut game, owner.other(), "CS2_169");
    let face = Action::Attack {
        attacker: target(&game, owner.other(), attacker),
        defender: Target::Hero(owner),
    };
    assert!(
        game.validate_action(owner.other(), &face).is_err(),
        "revealed Taunt now restricts attacks"
    );
    // A second, still-stealthed Taunt demonstrates that the keyword alone does not block face.
    game.pm(owner).board[0].stealth = true;
    assert!(game.validate_action(owner.other(), &face).is_ok());
    assert_invariants(&game);
}

#[test]
fn old_semantics_reject_stealth_and_public_hypotheses_reject_forged_stealth() {
    let mut game = setup(None, false);
    for rules in [
        RULESET,
        BATCH_RULESET,
        SHIELD_RULESET,
        FREEZE_RULESET,
        SILENCE_RULESET,
        WINDFURY_RULESET,
    ] {
        let mut manifest = game.content.manifest().clone();
        manifest.ruleset_id = rules.into();
        let content =
            ContentCatalog::checked_parts(manifest, game.content.cards().clone(), "test".into())
                .unwrap();
        assert_eq!(semantics_for(&content), None);
    }
    let owner = PlayerId::One;
    set_active(&mut game, owner);
    minion(&mut game, owner, "CS2_169");
    let mut view = game.observe(owner);
    view.players[0].board[0].stealth = true;
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],

        simulation_seed: 123,
    };
    assert!(Game::from_hypothesis(game.content.clone(), &view, hidden).is_err());
}
