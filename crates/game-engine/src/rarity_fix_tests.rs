use super::tests::{begin, set_active};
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
    set_active(&mut game, PlayerId::One);
    game
}

#[test]
fn rarity_fix_changes_only_the_intended_random_rarity_pool() {
    let old = Arc::new(game_content::tgt_class_minion().unwrap());
    let corrected = Arc::new(game_content::tgt_class_minion_v2().unwrap());
    let mut found = false;
    for seed in 0..512 {
        let mut game = setup(corrected.clone(), seed);
        let mut events = Vec::new();
        game.summon_random(PlayerId::One, None, Some(Rarity::Common), 0, &mut events);
        if game.p(PlayerId::One).board[0].card.card.0 == "NEW1_011" {
            found = true;
            let before = game.state.rng.clone();
            let length = game.p(PlayerId::One).board.len();
            events.clear();
            game.summon_random(PlayerId::One, None, Some(Rarity::Free), 1, &mut events);
            assert_eq!(game.p(PlayerId::One).board.len(), length);
            assert_eq!(
                game.state.rng, before,
                "empty Free pool consumes no randomness"
            );
            assert!(events.is_empty());
            break;
        }
    }
    assert!(found, "the corrected Common pool includes Kor'kron Elite");
    let mut legacy = setup(old, 7);
    let mut events = Vec::new();
    legacy.summon_random(PlayerId::One, None, Some(Rarity::Free), 0, &mut events);
    assert_eq!(
        legacy.p(PlayerId::One).board[0].card.card.0,
        "NEW1_011",
        "old snapshot retains its published pool for compatibility"
    );
}

#[test]
fn old_desktop_actions_still_work_but_replays_require_their_exact_content() {
    let envelope: serde_json::Value = serde_json::from_str(include_str!(
        "../../game-storage/tests/fixtures/desktop-0.39-class-minion.json"
    ))
    .unwrap();
    let replay: FullReplay = serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
    let old = Arc::new(game_content::tgt_class_minion().unwrap());
    let corrected = Arc::new(game_content::tgt_class_minion_v2().unwrap());
    assert!(matches!(
        replay.replay(corrected.clone()),
        Err(RuleError::InvalidReplay)
    ));
    let mut old_game = Game::new(old, replay.config.clone()).unwrap();
    let mut new_game = Game::new(corrected.clone(), replay.config.clone()).unwrap();
    for step in &replay.steps {
        old_game.apply(step.actor, step.request.clone()).unwrap();
        new_game.apply(step.actor, step.request.clone()).unwrap();
        assert_eq!(old_game.full_information_digest(), step.digest);
        for viewer in PlayerId::ALL {
            let mut expected = old_game.observe(viewer);
            expected.release = corrected.identity().clone();
            assert_eq!(new_game.observe(viewer), expected);
        }
    }
}
