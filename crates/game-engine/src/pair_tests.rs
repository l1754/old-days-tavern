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

fn pair(seed: u64) -> Game {
    setup_with(seed, game_content::tgt_pair())
}

/// The pair deck with two creepers swapped in: the full-board refusal needs a
/// deathrattle that refills the board before the conditional summon resolves.
fn pair_with_creepers(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_pair().unwrap());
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

/// Mortally wounds the named minions and runs a Death Phase through a real
/// Whirlwind play, so the public action path is exercised.
fn kill(game: &mut Game, owner: PlayerId, ids: &[&str]) -> Transition {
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
fn the_pair_only_summons_once_the_partner_has_died() {
    let mut game = pair(4944);
    play(&mut game, PlayerId::One, "FP1_014", Some(0));
    let first = kill(&mut game, PlayerId::One, &["FP1_014"]);
    // Feugen never died, so the cache check fails and nothing is summoned.
    assert!(game.p(PlayerId::One).board.is_empty());
    assert!(first
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Died { card, .. } if card.0 == "FP1_014")));
    assert!(!first
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Summoned { card, .. } if card.0 == "FP1_014t")));
    assert_eq!(
        game.observe(PlayerId::One).died_this_game,
        ["FP1_014".into()],
        "the death event cache is public"
    );

    play(&mut game, PlayerId::One, "FP1_015", Some(0));
    let second = kill(&mut game, PlayerId::One, &["FP1_015"]);
    assert_eq!(board_ids(&game, PlayerId::One), ["FP1_014t"]);
    assert!(second.events.iter().any(
        |e| matches!(e, PlayerEvent::Summoned { owner: PlayerId::One, card, .. } if card.0 == "FP1_014t")
    ));
    let view = game.observe(PlayerId::One);
    assert_eq!(view.players[0].board[0].attack, 11);
    assert_eq!(view.players[0].board[0].max_health, 11);
    assert!(
        view.players[0].board[0].summoning_sick,
        "the summoned body is summoning sick"
    );
    assert_eq!(game.state.minions_died_this_turn, 2);
}

#[test]
fn a_shared_death_phase_summons_one_body_for_each_rattle() {
    let mut game = pair(7);
    play(&mut game, PlayerId::One, "FP1_014", Some(0));
    play(&mut game, PlayerId::One, "FP1_015", Some(1));
    for id in ["FP1_014", "FP1_015"] {
        let health = game.content.card(&CardId::from(id)).unwrap().health;
        let index = game
            .p(PlayerId::One)
            .board
            .iter()
            .position(|m| m.card.card.0 == id)
            .unwrap();
        game.pm(PlayerId::One).board[index].damage = u32::from(health);
    }
    let mut events = vec![];
    game.checkpoint(&mut events);
    // Both Death Events are recorded before either deathrattle resolves, so the
    // cache check (rulebook DEC3) succeeds for both.
    assert_eq!(board_ids(&game, PlayerId::One), ["FP1_014t", "FP1_014t"]);
    assert_eq!(game.state.minions_died_this_turn, 2);
    let orders: Vec<u32> = game
        .p(PlayerId::One)
        .board
        .iter()
        .map(|m| m.play_order)
        .collect();
    assert!(orders[0] < orders[1], "each body gets its own public order");
}

#[test]
fn the_conditional_body_arrives_on_the_right_side() {
    let mut game = pair(11);
    play(&mut game, PlayerId::One, "FP1_014", Some(0));
    play(&mut game, PlayerId::One, "FP1_015", Some(1));
    // Stalagg dies first, so nothing is summoned yet; Feugen then dies with two
    // other bodies in front of it.
    kill(&mut game, PlayerId::One, &["FP1_014"]);
    minion(&mut game, PlayerId::One, "CS2_120");
    minion(&mut game, PlayerId::One, "FP1_001");
    kill(&mut game, PlayerId::One, &["FP1_015"]);
    // The rulebook lists Stalagg and Feugen among the deathrattles that summon
    // on the right side instead of the dying minion's remembered position.
    assert_eq!(
        board_ids(&game, PlayerId::One),
        ["CS2_120", "FP1_001", "FP1_014t"]
    );
}

#[test]
fn a_full_board_refuses_the_conditional_summon() {
    let mut game = pair_with_creepers(3);
    play(&mut game, PlayerId::One, "FP1_014", Some(0));
    play(&mut game, PlayerId::One, "FP1_015", Some(1));
    let creepers: Vec<EntityId> = ["FP1_002"; 2]
        .into_iter()
        .map(|id| minion(&mut game, PlayerId::One, id))
        .collect();
    for id in ["CS2_120", "FP1_012", "FP1_001"] {
        minion(&mut game, PlayerId::One, id);
    }
    assert_eq!(game.p(PlayerId::One).board.len(), 7);
    // The creepers must resolve first, so they take the lowest public orders.
    for m in game.pm(PlayerId::One).board.iter_mut() {
        m.play_order = if creepers.contains(&m.card.id) {
            if m.card.id == creepers[0] {
                1
            } else {
                2
            }
        } else {
            match m.card.card.0.as_str() {
                "FP1_015" => 3,
                "FP1_014" => 4,
                _ => 5 + m.play_order,
            }
        };
    }
    // Stalagg dies alone first: the partner is still alive, so nothing happens.
    kill(&mut game, PlayerId::One, &["FP1_014"]);
    assert_eq!(game.p(PlayerId::One).board.len(), 6);
    assert!(!board_ids(&game, PlayerId::One).contains(&"FP1_014t".into()));
    // The two creepers' spiders then refill the board before Feugen resolves.
    let lethals: Vec<(EntityId, u32)> = game
        .p(PlayerId::One)
        .board
        .iter()
        .filter(|m| ["FP1_015", "FP1_002"].contains(&m.card.card.0.as_str()))
        .map(|m| {
            (
                m.card.id,
                u32::from(game.content.card(&m.card.card).unwrap().health),
            )
        })
        .collect();
    assert_eq!(lethals.len(), 3, "Feugen plus both creepers");
    for m in game.pm(PlayerId::One).board.iter_mut() {
        if let Some((_, health)) = lethals.iter().find(|(id, _)| *id == m.card.id) {
            m.damage = *health;
        }
    }
    set_active(&mut game, PlayerId::One);
    let card = hand(&mut game, PlayerId::One, "EX1_400");
    apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    let ids = board_ids(&game, PlayerId::One);
    assert_eq!(ids.len(), 7);
    assert_eq!(
        ids.iter().filter(|id| *id == "FP1_002t").count(),
        4,
        "the two creepers refill the board"
    );
    assert!(
        !ids.iter().any(|id| id == "FP1_014t"),
        "a full board refuses the conditional body without creating an entity"
    );
    assert_eq!(game.state.minions_died_this_turn, 4);
}

#[test]
fn the_public_cache_rebuilds_a_hypothesis_and_older_levels_reject_the_op() {
    let mut game = pair(4944);
    play(&mut game, PlayerId::One, "FP1_014", Some(0));
    kill(&mut game, PlayerId::One, &["FP1_014"]);
    play(&mut game, PlayerId::One, "FP1_015", Some(0));
    let view = game.observe(PlayerId::One);
    let guessed = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_120".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_120".into(); view.players[1].hand_count],
        simulation_seed: 5,
    };
    let simulated = Game::from_hypothesis(game.content.clone(), &view, guessed).unwrap();
    assert_eq!(simulated.observe(PlayerId::One), view);
    assert_eq!(simulated.state.death_event_cache.len(), 1);

    // The op arrives at level 26: the previous level must refuse the catalog.
    let content = game_content::tgt_pair().unwrap();
    for (ruleset, supported) in [
        ("tgt-slice-rules-v16", false),
        ("tgt-slice-rules-v17", true),
        ("classic-slice-rules-v18", false),
    ] {
        let mut manifest = content.manifest().clone();
        manifest.ruleset_id = ruleset.into();
        let rebuilt =
            ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into())
                .ok()
                .and_then(|c| semantics_for(&c))
                .is_some();
        assert_eq!(rebuilt, supported, "{ruleset}");
    }
}
