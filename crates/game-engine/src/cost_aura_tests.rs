use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::classic_cost_aura().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    if !decks[0].iter().any(|id| id.0 == "CS2_029") {
        decks[0][2] = "CS2_029".into();
    }
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 1,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

#[test]
fn stacked_aura_costs_match_observation_legality_and_payment_before_source_dies() {
    let mut game = setup();
    let first = minion(&mut game, PlayerId::One, "EX1_608");
    let mirror = hand(&mut game, PlayerId::One, "CS2_027");
    assert_eq!(
        game.observe(PlayerId::One)
            .hand
            .iter()
            .find(|c| c.handle == mirror)
            .unwrap()
            .cost,
        0
    );
    assert_eq!(
        game.card_cost(PlayerId::One, game.def(&"GAME_005".into())),
        0
    );
    assert_eq!(
        game.card_cost(PlayerId::One, game.def(&"EX1_608".into())),
        2
    );
    assert_eq!(game.card_cost(PlayerId::One, game.power(PlayerId::One)), 2);
    assert_eq!(
        game.card_cost(PlayerId::Two, game.def(&"CS2_029".into())),
        4
    );
    minion(&mut game, PlayerId::One, "EX1_608");
    let fireball = hand(&mut game, PlayerId::One, "CS2_029");
    game.pm(PlayerId::One).mana = 2;
    let action = Action::PlayCard {
        card: fireball,
        target: Some(Target::Minion(game.handle(PlayerId::One, first))),
        position: None,
        choice: None,
    };
    assert!(game
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| a.action == action));
    assert_eq!(
        game.observe(PlayerId::One)
            .hand
            .iter()
            .find(|c| c.handle == fireball)
            .unwrap()
            .cost,
        2
    );
    apply(&mut game, PlayerId::One, action);
    assert_eq!(game.p(PlayerId::One).mana, 0);
    assert!(game.locate(first).is_none());
    assert_eq!(
        game.card_cost(PlayerId::One, game.def(&"CS2_029".into())),
        3
    );
}

#[test]
fn silence_death_transform_and_control_change_recompute_without_caches() {
    for change in ["silence", "death", "transform", "control"] {
        let mut game = setup();
        let id = minion(&mut game, PlayerId::One, "EX1_608");
        assert_eq!(
            game.card_cost(PlayerId::One, game.def(&"CS2_029".into())),
            3
        );
        match change {
            "silence" => game.effects(
                PlayerId::One,
                &[EffectOp::Silence],
                Some(InternalTarget::Minion(id)),
                false,
                None,
                &mut Vec::new(),
            ),
            "death" => game.checkpoint_with_destroyed(&mut Vec::new(), &[id]),
            "transform" => game.transform_minion(
                InternalTarget::Minion(id),
                &"CS2_tk1".into(),
                &mut Vec::new(),
            ),
            _ => game.take_control(PlayerId::Two, &mut Vec::new()),
        }
        assert_eq!(
            game.card_cost(PlayerId::One, game.def(&"CS2_029".into())),
            4
        );
        if change == "control" {
            assert_eq!(
                game.card_cost(PlayerId::Two, game.def(&"CS2_029".into())),
                3
            );
        }
    }
}

#[test]
fn board_dependent_cost_rebuild_rejects_forged_costs_and_old_semantics() {
    let mut game = setup();
    minion(&mut game, PlayerId::One, "EX1_608");
    let card = hand(&mut game, PlayerId::One, "CS2_027");
    let view = game.observe(PlayerId::One);
    let hidden = |view: &PlayerObservation| HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 3,
    };
    let rebuilt = Game::from_hypothesis(game.content.clone(), &view, hidden(&view)).unwrap();
    assert_eq!(rebuilt.observe(PlayerId::One), view);
    let mut forged = view.clone();
    forged
        .hand
        .iter_mut()
        .find(|c| c.handle == card)
        .unwrap()
        .cost = 1;
    assert!(Game::from_hypothesis(game.content.clone(), &forged, hidden(&forged)).is_err());
    let mut manifest = game.content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v21".into();
    let old = ContentCatalog::checked_parts(manifest, game.content.cards().clone(), "test".into())
        .unwrap();
    assert!(semantics_for(&old).is_none());
}

#[test]
fn free_spell_is_playable_but_invalid_target_still_fails_atomically() {
    let mut game = setup();
    minion(&mut game, PlayerId::One, "EX1_608");
    let fireball = hand(&mut game, PlayerId::One, "CS2_029");
    let before = game.full_information_digest();
    assert!(game
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: game.revision(),
                action: Action::PlayCard {
                    card: fireball,
                    target: None,
                    position: None,
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(game.full_information_digest(), before);
    let mirror = hand(&mut game, PlayerId::One, "CS2_027");
    game.pm(PlayerId::One).mana = 0;
    let rng = game.state.rng.clone();
    let action = Action::PlayCard {
        card: mirror,
        target: None,
        position: None,
        choice: None,
    };
    assert!(game
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| a.action == action));
    apply(&mut game, PlayerId::One, action);
    assert_eq!(game.p(PlayerId::One).mana, 0);
    assert_eq!(game.p(PlayerId::One).board.len(), 3);
    assert_eq!(game.state.rng, rng);
}
