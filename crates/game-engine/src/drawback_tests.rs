use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup_with_seed(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_drawback().unwrap());
    let classes = [Class::Warrior; 2];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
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

fn play(game: &mut Game, actor: PlayerId, id: &str, position: Option<u8>) {
    set_active(game, actor);
    let card = hand(game, actor, id);
    apply(
        game,
        actor,
        Action::PlayCard {
            card,
            target: None,
            position,
            choice: None,
        },
    );
}

/// Mortally wounds the first minion of `owner` and triggers a Death Phase.
fn kill_first_minion(game: &mut Game, owner: PlayerId, id: &str) -> Transition {
    let health = game.content.card(&CardId::from(id)).unwrap().health;
    let index = game
        .p(owner)
        .board
        .iter()
        .position(|m| m.card.card.0 == id)
        .expect("victim on board");
    game.pm(owner).board[index].damage = u32::from(health);
    set_active(game, PlayerId::One);
    let card = hand(game, PlayerId::One, "EX1_400");
    apply(
        game,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    )
}

#[test]
fn zombie_chow_heals_the_enemy_hero_and_respects_the_cap() {
    let mut game = setup_with_seed(4944);
    play(&mut game, PlayerId::One, "FP1_001", Some(0));
    game.pm(PlayerId::Two).health = 20;
    kill_first_minion(&mut game, PlayerId::One, "FP1_001");
    assert_eq!(
        game.p(PlayerId::Two).health,
        25,
        "chow heals the enemy hero"
    );
    assert_eq!(game.p(PlayerId::One).health, 30, "our hero is untouched");
    assert_eq!(game.state.minions_died_this_turn, 1);

    // The heal is capped at 30.
    let mut capped = setup_with_seed(4944);
    play(&mut capped, PlayerId::One, "FP1_001", Some(0));
    capped.pm(PlayerId::Two).health = 28;
    kill_first_minion(&mut capped, PlayerId::One, "FP1_001");
    assert_eq!(capped.p(PlayerId::Two).health, 30);
}

#[test]
fn dancing_swords_makes_the_opponent_draw() {
    let mut game = setup_with_seed(4944);
    play(&mut game, PlayerId::One, "FP1_029", Some(0));
    let before_hand = game.p(PlayerId::Two).hand.len();
    let before_deck = game.p(PlayerId::Two).deck.len();
    let result = kill_first_minion(&mut game, PlayerId::One, "FP1_029");
    assert_eq!(game.p(PlayerId::Two).hand.len(), before_hand + 1);
    assert_eq!(game.p(PlayerId::Two).deck.len(), before_deck - 1);
    // The draw is the opponent's, so only they see the card in the log.
    assert!(result.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Drawn {
            player: PlayerId::Two,
            card: None,
            ..
        }
    )));
}

#[test]
fn deathlord_gives_the_opponent_a_minion_from_their_deck() {
    let mut game = setup_with_seed(4944);
    play(&mut game, PlayerId::One, "FP1_009", Some(0));
    play(&mut game, PlayerId::Two, "CS2_120", Some(0));
    let deck_before: Vec<CardId> = game
        .p(PlayerId::Two)
        .deck
        .iter()
        .map(|c| c.card.clone())
        .collect();
    let before_deck = deck_before.len();
    kill_first_minion(&mut game, PlayerId::One, "FP1_009");
    assert_eq!(
        game.p(PlayerId::Two).deck.len(),
        before_deck - 1,
        "the body comes out of their deck"
    );
    let board = &game.p(PlayerId::Two).board;
    assert_eq!(board.len(), 2, "the real minion plus the summoned body");
    let summoned = &board[1];
    assert_eq!(summoned.damage, 0, "the body arrives fresh");
    assert_eq!(summoned.summoned_turn, game.state.turn);
    assert!(
        deck_before.contains(&summoned.card.card),
        "the body must be one of their deck cards"
    );
    assert_eq!(
        game.p(PlayerId::One).board.len(),
        0,
        "our board stays empty"
    );
}

#[test]
fn abomination_hits_minions_and_both_heroes() {
    let mut game = setup_with_seed(4944);
    play(&mut game, PlayerId::One, "EX1_097", Some(0));
    play(&mut game, PlayerId::Two, "EX1_015", Some(0));
    let result = kill_first_minion(&mut game, PlayerId::One, "EX1_097");
    assert_eq!(game.p(PlayerId::One).health, 28);
    assert_eq!(game.p(PlayerId::Two).health, 28);
    assert!(game.p(PlayerId::Two).board.is_empty(), "the 2/2 body dies");
    assert_eq!(game.state.minions_died_this_turn, 2);
    assert!(result.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Damaged {
            target: Target::Hero(PlayerId::Two),
            amount: 2,
            ..
        }
    )));

    // A lethal sweep ends the game only after the whole deathrattle resolves.
    let mut lethal = setup_with_seed(4944);
    play(&mut lethal, PlayerId::One, "EX1_097", Some(0));
    lethal.pm(PlayerId::Two).health = 2;
    kill_first_minion(&mut lethal, PlayerId::One, "EX1_097");
    assert_eq!(lethal.outcome(), Some(Outcome::Winner(PlayerId::One)));
}

#[test]
fn drawback_deathrattles_need_level_twenty_four() {
    let content = Arc::new(game_content::tgt_drawback().unwrap());
    let warrior =
        game_content::fixed_deck_for(&content.identity().release_id, Class::Warrior).unwrap();
    for ruleset in [TGT_RANDOM_SUMMON2_RULESET, TGT_RANDOM_SUMMON_RULESET] {
        let mut manifest = content.manifest().clone();
        manifest.ruleset_id = ruleset.into();
        let forged =
            ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into())
                .unwrap();
        assert_eq!(semantics_for(&forged), None, "{ruleset}");
        assert!(matches!(
            Game::new(
                Arc::new(forged),
                GameConfig {
                    seed: 1,
                    classes: [Class::Warrior; 2],
                    decks: [warrior.clone(), warrior.clone()],
                }
            ),
            Err(RuleError::UnsupportedRules)
        ));
    }
}
