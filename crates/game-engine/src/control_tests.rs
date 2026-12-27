use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup_with(seed: u64, catalog: Result<ContentCatalog, String>) -> Game {
    let content = Arc::new(catalog.unwrap());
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

fn classic(seed: u64) -> Game {
    setup_with(seed, game_content::classic_control())
}

fn tgt(seed: u64) -> Game {
    setup_with(seed, game_content::tgt_control())
}

/// The recommended deck with two creepers swapped in: the slice needs a
/// deathrattle that summons two bodies before a full board can be observed.
fn tgt_with_creepers(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_control().unwrap());
    let classes = [Class::Warrior; 2];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for deck in &mut decks {
        deck[0] = "FP1_002".into();
        deck[1] = "FP1_002".into();
    }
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

/// Mortally wounds every requested minion of `owner`, then runs a Death Phase
/// through a real Whirlwind play so the public action path is exercised.
fn kill_all(game: &mut Game, owner: PlayerId, ids: &[&str]) -> Transition {
    for id in ids {
        let health = game.content.card(&CardId::from(*id)).unwrap().health;
        let index = game
            .p(owner)
            .board
            .iter()
            .position(|m| m.card.card.0 == *id)
            .expect("victim on board");
        game.pm(owner).board[index].damage = u32::from(health);
    }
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

fn board_ids(game: &Game, p: PlayerId) -> Vec<String> {
    game.p(p)
        .board
        .iter()
        .map(|m| m.card.card.0.clone())
        .collect()
}

#[test]
fn sylvanas_moves_a_random_enemy_minion_without_dying_or_being_summoned() {
    for (label, mut game) in [("classic", classic(4944)), ("tgt", tgt(4944))] {
        play(&mut game, PlayerId::One, "EX1_016", Some(0));
        play(&mut game, PlayerId::Two, "CS2_120", Some(0));
        let victim = game.p(PlayerId::Two).board[0].card.id;
        let result = kill_all(&mut game, PlayerId::One, &["EX1_016"]);

        assert!(game.p(PlayerId::Two).board.is_empty(), "{label}");
        assert_eq!(board_ids(&game, PlayerId::One), ["CS2_120"], "{label}");
        assert_eq!(game.p(PlayerId::One).board[0].card.id, victim, "{label}");
        assert!(game.p(PlayerId::Two).graveyard.is_empty(), "{label}");
        assert!(!game.p(PlayerId::One).graveyard.is_empty(), "{label}");
        // One corpse (Sylvanas), one side change, and nothing else.
        assert_eq!(
            result
                .events
                .iter()
                .filter(|e| matches!(e, PlayerEvent::Died { .. }))
                .count(),
            1,
            "{label}"
        );
        assert!(result.events.iter().any(|e| matches!(
            e,
            PlayerEvent::ControlChanged {
                from: PlayerId::Two,
                to: PlayerId::One,
                ..
            }
        )));
        assert!(!result.events.iter().any(|e| matches!(
            e,
            PlayerEvent::Summoned { card, .. } if card.0 == "CS2_120"
        )));
        assert_eq!(game.state.minions_died_this_turn, 1, "{label}");
    }
}

#[test]
fn stolen_minion_keeps_damage_swing_state_and_public_order() {
    let mut game = tgt(7);
    play(&mut game, PlayerId::One, "EX1_016", Some(0));
    play(&mut game, PlayerId::Two, "FP1_012", Some(0));
    let before = game.p(PlayerId::Two).board[0].clone();
    game.pm(PlayerId::Two).board[0].damage = 3;
    game.pm(PlayerId::Two).board[0].attacks = 1;
    game.pm(PlayerId::Two).board[0].frozen = true;
    game.pm(PlayerId::One).board[0].damage =
        u32::from(game.content.card(&CardId::from("EX1_016")).unwrap().health);
    let mut events = vec![];
    game.checkpoint(&mut events);

    let stolen = &game.p(PlayerId::One).board[0];
    assert_eq!(stolen.card.id, before.card.id, "same entity, new side");
    assert_eq!(stolen.card.card.0, "FP1_012");
    assert_eq!(stolen.damage, 3);
    assert_eq!(stolen.attacks, 1);
    assert!(stolen.frozen);
    assert_eq!(stolen.play_order, before.play_order);
    assert_eq!(stolen.summoned_turn, before.summoned_turn);
    assert_eq!(game.state.minions_died_this_turn, 1);
}

#[test]
fn control_transfer_without_candidates_consumes_no_randomness() {
    let mut game = tgt(11);
    play(&mut game, PlayerId::One, "EX1_016", Some(0));
    game.pm(PlayerId::One).board[0].damage =
        u32::from(game.content.card(&CardId::from("EX1_016")).unwrap().health);
    let rng_before = game.state.rng.clone();
    let mut events = vec![];
    game.checkpoint(&mut events);
    assert!(game.p(PlayerId::Two).board.is_empty());
    assert!(game.p(PlayerId::One).board.is_empty());
    assert_eq!(game.state.rng, rng_before, "an empty board draws nothing");
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::ControlChanged(..))));
}

#[test]
fn the_same_seed_picks_the_same_minion_and_seeds_still_matter() {
    let mut picks = std::collections::BTreeSet::new();
    for seed in 0..12u64 {
        let run = |seed: u64| -> String {
            let mut game = tgt(seed);
            play(&mut game, PlayerId::One, "EX1_016", Some(0));
            for (index, id) in ["CS2_120", "FP1_001", "FP1_029"].into_iter().enumerate() {
                play(&mut game, PlayerId::Two, id, Some(index as u8));
            }
            let result = kill_all(&mut game, PlayerId::One, &["EX1_016"]);
            let stolen = board_ids(&game, PlayerId::One);
            assert_eq!(stolen.len(), 1);
            assert!(result.events.iter().any(|e| matches!(
                e,
                PlayerEvent::ControlChanged {
                    from: PlayerId::Two,
                    to: PlayerId::One,
                    ..
                }
            )));
            assert_eq!(game.p(PlayerId::Two).board.len(), 2);
            stolen[0].clone()
        };
        let first = run(seed);
        assert_eq!(first, run(seed), "same seed, same candidate");
        picks.insert(first);
    }
    assert!(
        picks.len() > 1,
        "the choice comes from the match RNG, not a fixed slot"
    );
}

#[test]
fn a_full_board_makes_the_stolen_minion_die_instead() {
    let mut game = tgt_with_creepers(3);
    play(&mut game, PlayerId::One, "EX1_016", Some(0));
    let creeper = minion(&mut game, PlayerId::One, "FP1_002");
    game.pm(PlayerId::One).board.last_mut().unwrap().play_order = 1;
    for (index, id) in ["GVG_096", "FP1_012", "EX1_170", "EX1_110", "FP1_001"]
        .into_iter()
        .enumerate()
    {
        minion(&mut game, PlayerId::One, id);
        game.pm(PlayerId::One).board.last_mut().unwrap().play_order = 3 + index as u32;
    }
    assert_eq!(game.p(PlayerId::One).board.len(), 7);
    game.pm(PlayerId::One).board.iter_mut().for_each(|m| {
        if m.card.id != creeper {
            m.play_order += 10;
        }
    });
    play(&mut game, PlayerId::Two, "CS2_120", Some(0));
    let stolen = game.p(PlayerId::Two).board[0].card.id;
    let result = kill_all(&mut game, PlayerId::One, &["EX1_016", "FP1_002"]);

    // Sylvanas and the creeper die; the spiders refill to seven; the transfer
    // then cannot happen at all and the victim dies instead.
    assert_eq!(game.p(PlayerId::Two).board.len(), 0);
    assert_eq!(game.p(PlayerId::One).board.len(), 7);
    assert!(game
        .p(PlayerId::Two)
        .graveyard
        .iter()
        .any(|c| c.id == stolen));
    assert_eq!(game.state.minions_died_this_turn, 3);
    assert!(result.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Died { owner: PlayerId::Two, card } if card.0 == "CS2_120"
    )));
    assert!(!result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::ControlChanged { .. })));
}

#[test]
fn a_deathrattle_from_the_discarded_body_still_resolves() {
    let mut game = tgt_with_creepers(3);
    play(&mut game, PlayerId::One, "EX1_016", Some(0));
    let creeper = minion(&mut game, PlayerId::One, "FP1_002");
    game.pm(PlayerId::One).board.last_mut().unwrap().play_order = 1;
    for (index, id) in ["GVG_096", "FP1_012", "EX1_170", "EX1_110", "FP1_001"]
        .into_iter()
        .enumerate()
    {
        minion(&mut game, PlayerId::One, id);
        game.pm(PlayerId::One).board.last_mut().unwrap().play_order = 3 + index as u32;
    }
    assert_eq!(game.p(PlayerId::One).board.len(), 7);
    game.pm(PlayerId::One).board.iter_mut().for_each(|m| {
        if m.card.id != creeper {
            m.play_order += 10;
        }
    });
    // The swords' own deathrattle makes their opponent draw a card.
    play(&mut game, PlayerId::Two, "FP1_029", Some(0));
    let hand = game.p(PlayerId::One).hand.len();
    for id in ["EX1_016", "FP1_002"] {
        let index = game
            .p(PlayerId::One)
            .board
            .iter()
            .position(|m| m.card.card.0 == id)
            .unwrap();
        let health_of = u32::from(game.content.card(&CardId::from(id)).unwrap().health);
        game.pm(PlayerId::One).board[index].damage = health_of;
    }
    let mut events = vec![];
    game.checkpoint(&mut events);
    assert!(game.p(PlayerId::Two).board.is_empty());
    assert_eq!(game.p(PlayerId::One).board.len(), 7);
    assert_eq!(game.p(PlayerId::Two).graveyard.len(), 1);
    assert_eq!(
        game.p(PlayerId::One).hand.len(),
        hand + 1,
        "the discarded body's deathrattle still runs"
    );
    assert_eq!(game.state.minions_died_this_turn, 3);
}

#[test]
fn control_transfer_stays_invisible_to_the_old_levels() {
    // The op arrives at level 25: earlier profiles must refuse the catalog.
    let content = game_content::classic_control().unwrap();
    let cards = content.cards().clone();
    for ruleset in [
        "classic-slice-rules-v17",
        "tgt-slice-rules-v15",
        "classic-slice-rules-v18",
        "tgt-slice-rules-v16",
    ] {
        let mut manifest = content.manifest().clone();
        manifest.ruleset_id = ruleset.into();
        let supported = ContentCatalog::checked_parts(manifest, cards.clone(), "test".into())
            .ok()
            .and_then(|c| semantics_for(&c))
            .is_some();
        let expectation = !ruleset.ends_with("v17") && !ruleset.ends_with("v15");
        assert_eq!(supported, expectation, "{ruleset}");
    }
}
