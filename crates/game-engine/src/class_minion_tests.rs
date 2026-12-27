use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup(content: Arc<ContentCatalog>, seed: u64) -> Game {
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes
        .map(|class| game_content::fixed_deck_for(&content.identity().release_id, class).unwrap());
    let mut game = Game::new(
        content,
        GameConfig {
            seed,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    game
}

fn rebuild(game: &Game) {
    let view = game.observe(game.active_player());
    let before = game.full_information_digest();
    let simulation = Game::from_hypothesis(
        game.content.clone(),
        &view,
        HiddenHypothesis {
            opponent_secrets: Vec::new(),
            decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
            opponent_hand: vec![
                "CS2_231".into();
                view.players[view.viewer.other().index()].hand_count
            ],
            simulation_seed: 999,
        },
    )
    .unwrap();
    assert_eq!(simulation.observe(view.viewer), view);
    assert_eq!(game.full_information_digest(), before);
}

#[test]
fn warrior_class_charge_is_ready_pays_four_mana_and_exhausts_after_attack() {
    for catalog in [
        game_content::classic_class_minion().unwrap(),
        game_content::tgt_class_minion().unwrap(),
    ] {
        let mut game = setup(Arc::new(catalog), 7);
        set_active(&mut game, PlayerId::Two);
        let card = hand(&mut game, PlayerId::Two, "NEW1_011");
        apply(
            &mut game,
            PlayerId::Two,
            Action::PlayCard {
                card,
                target: None,
                position: Some(0),
                choice: None,
            },
        );
        assert_eq!(game.p(PlayerId::Two).mana, 6);
        let view = game.observe(PlayerId::Two);
        let body = &view.players[1].board[0];
        assert_eq!((body.attack, body.health), (4, 3));
        assert!(body.summoned_this_turn && body.can_attack && !body.summoning_sick);
        let handle = body.handle;
        rebuild(&game);
        apply(
            &mut game,
            PlayerId::Two,
            Action::Attack {
                attacker: Target::Minion(handle),
                defender: Target::Hero(PlayerId::One),
            },
        );
        assert_eq!(game.p(PlayerId::One).health, 26);
        assert!(!game.observe(PlayerId::Two).players[1].board[0].can_attack);
    }
}

#[test]
fn sylvanas_can_steal_the_actual_warrior_class_body_and_rebuild_it_for_a_mage() {
    for catalog in [
        game_content::classic_class_minion().unwrap(),
        game_content::tgt_class_minion().unwrap(),
    ] {
        let mut game = setup(Arc::new(catalog), 11);
        let sylvanas = minion(&mut game, PlayerId::One, "EX1_016");
        let elite = minion(&mut game, PlayerId::Two, "NEW1_011");
        set_active(&mut game, PlayerId::One);
        game.pm(PlayerId::One).board[0].damage = 5;
        let mut events = Vec::new();
        game.checkpoint(&mut events);
        game.refresh_handles();
        set_active(&mut game, PlayerId::One);
        assert!(game.locate(sylvanas).is_none());
        assert_eq!(game.locate(elite).unwrap().0, PlayerId::One);
        assert_eq!(game.def(&"NEW1_011".into()).class, Class::Warrior);
        assert!(events
            .iter()
            .any(|event| matches!(event, Event::ControlChanged(..))));
        assert!(!events
            .iter()
            .any(|event| matches!(event, Event::Summoned(..))));
        rebuild(&game);
        let mut illegal =
            game_content::fixed_deck_for(&game.content.identity().release_id, Class::Mage).unwrap();
        illegal[0] = "NEW1_011".into();
        assert!(!inspect_deck(&game.content, Class::Mage, &illegal).is_empty());
    }
}

#[test]
fn mage_random_four_cost_pool_includes_the_warrior_body_without_class_filtering() {
    let content = Arc::new(game_content::tgt_class_minion().unwrap());
    let mut found = false;
    for seed in 0..256 {
        let mut game = setup(content.clone(), seed);
        set_active(&mut game, PlayerId::One);
        let mut events = Vec::new();
        game.summon_random(PlayerId::One, Some(4), None, 0, &mut events);
        if game.p(PlayerId::One).board[0].card.card.0 == "NEW1_011" {
            game.refresh_handles();
            assert!(game.observe(PlayerId::One).players[0].board[0].can_attack);
            rebuild(&game);
            found = true;
            break;
        }
    }
    assert!(
        found,
        "fixed seeds exercise the actual new class minion in the random pool"
    );
}
