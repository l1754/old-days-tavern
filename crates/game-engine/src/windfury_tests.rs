use super::tests::{apply, assert_invariants, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::classic_windfury().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 42,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    game
}
fn attack(game: &Game, owner: PlayerId, entity: EntityId, defender: Target) -> Action {
    Action::Attack {
        attacker: Target::Minion(game.handle(owner, entity)),
        defender,
    }
}
fn guessed(game: &Game, owner: PlayerId) -> Game {
    let view = game.observe(owner);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[owner.other().index()].hand_count],

        simulation_seed: 7,
    };
    let result = Game::from_hypothesis(game.content.clone(), &view, hidden).unwrap();
    assert_eq!(result.observe(owner), view);
    result
}

#[test]
fn windfury_has_two_attacks_obeys_sickness_and_resets_each_own_turn() {
    for owner in PlayerId::ALL {
        for id in ["CS2_169", "EX1_021", "EX1_033"] {
            let mut game = setup();
            set_active(&mut game, owner);
            let entity = minion(&mut game, owner, id);
            let turn = game.state.turn;
            game.pm(owner).board[0].summoned_turn = turn;
            let action = attack(&game, owner, entity, Target::Hero(owner.other()));
            assert!(
                game.validate_action(owner, &action).is_err(),
                "Windfury does not grant Charge"
            );
            game.pm(owner).board[0].summoned_turn = 0;
            let power = game.def(&id.into()).attack;
            for used in 0..2 {
                let view = game.observe(owner);
                assert!(view.players[owner.index()].board[0].windfury);
                assert!(view.players[owner.index()].board[0].can_attack);
                assert_eq!(view.players[owner.index()].board[0].attacks_used, used);
                let mut simulation = guessed(&game, owner);
                apply(&mut simulation, owner, action.clone());
                apply(&mut game, owner, action.clone());
                assert_eq!(simulation.observe(owner), game.observe(owner));
            }
            assert_eq!(game.p(owner.other()).health, 30 - i32::from(power) * 2);
            let before = game.full_information_digest();
            assert!(game
                .apply(
                    owner,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: action.clone()
                    }
                )
                .is_err());
            assert_eq!(game.full_information_digest(), before);
            apply(&mut game, owner, Action::EndTurn);
            apply(&mut game, owner.other(), Action::EndTurn);
            assert_eq!(game.p(owner).board[0].attacks, 0);
            assert!(game.validate_action(owner, &action).is_ok());
            assert_invariants(&game);
        }
    }
}

#[test]
fn each_windfury_attack_resolves_shield_retaliation_and_death_before_next_attack() {
    let mut game = setup();
    let owner = PlayerId::One;
    set_active(&mut game, owner);
    let harpy = minion(&mut game, owner, "EX1_033");
    let walker = minion(&mut game, owner.other(), "EX1_032");
    let action = attack(
        &game,
        owner,
        harpy,
        Target::Minion(game.handle(owner, walker)),
    );
    let first = apply(&mut game, owner, action.clone());
    assert!(first
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::ShieldLost { .. })));
    assert_eq!(game.p(owner).board[0].damage, 4);
    assert_eq!(game.p(owner.other()).board[0].damage, 0);
    assert!(
        game.validate_action(
            owner,
            &attack(&game, owner, harpy, Target::Hero(owner.other()))
        )
        .is_err(),
        "the second attack still obeys Taunt"
    );
    let second = apply(&mut game, owner, action.clone());
    assert!(second
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Died { .. })));
    assert!(game.locate(harpy).is_none());
    assert_eq!(game.p(owner.other()).board[0].damage, 4);
    assert!(game.validate_action(owner, &action).is_err());
    assert_invariants(&game);
}

#[test]
fn silence_reduces_attack_limit_without_resetting_spent_attacks() {
    for used in 0..=2 {
        let mut game = setup();
        let owner = PlayerId::One;
        set_active(&mut game, owner);
        let entity = minion(&mut game, owner, "EX1_021");
        for _ in 0..used {
            let action = attack(&game, owner, entity, Target::Hero(owner.other()));
            apply(&mut game, owner, action);
        }
        let card = hand(&mut game, owner, "CS2_203");
        let action = Action::PlayCard {
            card,
            target: Some(Target::Minion(game.handle(owner, entity))),
            position: Some(0),
            choice: None,
        };
        let mut simulation = guessed(&game, owner);
        apply(&mut game, owner, action.clone());
        apply(&mut simulation, owner, action);
        assert_eq!(simulation.observe(owner), game.observe(owner));
        let view = game.observe(owner);
        let m = view.players[0]
            .board
            .iter()
            .find(|m| m.card_id.0 == "EX1_021")
            .unwrap();
        assert!(!m.windfury && m.silenced);
        assert_eq!(m.attacks_used, used);
        assert_eq!(m.can_attack, used == 0);
        guessed(&game, owner); // Two spent attacks remain valid even after losing Windfury.
        assert_invariants(&game);
    }
}

#[test]
fn freezing_between_attacks_blocks_the_second_and_keeps_legacy_thaw_boundary() {
    let mut game = setup();
    let owner = PlayerId::One;
    set_active(&mut game, owner);
    let entity = minion(&mut game, owner, "EX1_021");
    let action = attack(&game, owner, entity, Target::Hero(owner.other()));
    apply(&mut game, owner, action.clone());
    game.freeze(InternalTarget::Minion(entity), &mut vec![]);
    assert!(game.validate_action(owner, &action).is_err());
    guessed(&game, owner);
    apply(&mut game, owner, Action::EndTurn);
    assert!(game.p(owner).board[0].frozen);
    apply(&mut game, owner.other(), Action::EndTurn);
    assert!(game.p(owner).board[0].frozen);
    assert_eq!(game.p(owner).board[0].attacks, 0);
    apply(&mut game, owner, Action::EndTurn);
    assert!(!game.p(owner).board[0].frozen);
    assert_invariants(&game);
}

#[test]
fn windfury_requires_new_semantics_and_rejects_impossible_attack_counts() {
    let mut game = setup();
    for rules in [
        RULESET,
        BATCH_RULESET,
        SHIELD_RULESET,
        FREEZE_RULESET,
        SILENCE_RULESET,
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
    minion(&mut game, owner, "EX1_021");
    let mut view = game.observe(owner);
    view.players[0].board[0].attacks_used = 3;
    view.players[0].board[0].can_attack = false;
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],

        simulation_seed: 7,
    };
    assert!(Game::from_hypothesis(game.content.clone(), &view, hidden).is_err());
}
