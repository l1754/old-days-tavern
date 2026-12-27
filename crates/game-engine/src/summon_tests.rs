use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup_with(extras: &[&str]) -> Game {
    let content = Arc::new(game_content::tgt_summon().unwrap());
    setup_with_content(content, extras)
}

fn setup_with_content(content: Arc<ContentCatalog>, extras: &[&str]) -> Game {
    let classes = [Class::Warrior; 2];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for extra in extras {
        decks[0][0] = (*extra).into();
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
    game
}

fn play(game: &mut Game, actor: PlayerId, id: &str, position: u8) -> Transition {
    set_active(game, actor);
    let card = hand(game, actor, id);
    apply(
        game,
        actor,
        Action::PlayCard {
            card,
            target: None,
            position: Some(position),
            choice: None,
        },
    )
}

fn ready(game: &mut Game, actor: PlayerId) {
    set_active(game, actor);
    game.state.turn = 11;
}

fn board_ids(game: &Game, p: PlayerId) -> Vec<String> {
    game.p(p)
        .board
        .iter()
        .map(|m| m.card.card.0.clone())
        .collect()
}

fn interesting(result: &Transition) -> Vec<String> {
    result
        .events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Died { card, .. } => Some(format!("Died:{}", card.0)),
            PlayerEvent::Summoned { card, .. } => Some(format!("Summoned:{}", card.0)),
            _ => None,
        })
        .collect()
}

#[test]
fn harvest_golem_token_spawns_at_the_remembered_position() {
    let mut game = setup_with(&[]);
    play(&mut game, PlayerId::One, "CS2_120", 0);
    play(&mut game, PlayerId::One, "EX1_556", 1);
    play(&mut game, PlayerId::One, "CS2_120", 2);
    play(&mut game, PlayerId::Two, "FP1_012", 0);
    ready(&mut game, PlayerId::One);
    let golem = game.p(PlayerId::One).board[1].card.id;
    let belcher = game.p(PlayerId::Two).board[0].card.id;
    let max_order = game
        .state
        .players
        .iter()
        .flat_map(|p| p.board.iter().map(|m| m.play_order))
        .max()
        .unwrap();
    let rng = game.state.rng.clone();
    let attacker = Target::Minion(game.handle(PlayerId::One, golem));
    let defender = Target::Minion(game.handle(PlayerId::One, belcher));
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::Attack { attacker, defender },
    );
    assert_eq!(
        board_ids(&game, PlayerId::One),
        ["CS2_120", "skele21", "CS2_120"]
    );
    assert_eq!(interesting(&result), ["Died:EX1_556", "Summoned:skele21"]);
    let token = &game.observe(PlayerId::One).players[0].board[1];
    assert_eq!((token.attack, token.health), (2, 1));
    assert!(token.summoning_sick && !token.can_attack);
    assert!(token.play_order > max_order);
    assert_eq!(game.state.minions_died_this_turn, 1);
    assert_eq!(game.state.rng, rng);
    assert_eq!(game.p(PlayerId::Two).board[0].damage, 2);
}

#[test]
fn haunted_creeper_spawns_two_adjacent_spiders() {
    let mut game = setup_with(&[]);
    play(&mut game, PlayerId::One, "CS2_120", 0);
    play(&mut game, PlayerId::One, "FP1_002", 1);
    play(&mut game, PlayerId::One, "CS2_120", 2);
    play(&mut game, PlayerId::Two, "FP1_012", 0);
    ready(&mut game, PlayerId::One);
    let creeper = game.p(PlayerId::One).board[1].card.id;
    let belcher = game.p(PlayerId::Two).board[0].card.id;
    let attacker = Target::Minion(game.handle(PlayerId::One, creeper));
    let defender = Target::Minion(game.handle(PlayerId::One, belcher));
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::Attack { attacker, defender },
    );
    assert_eq!(
        board_ids(&game, PlayerId::One),
        ["CS2_120", "FP1_002t", "FP1_002t", "CS2_120"]
    );
    assert_eq!(
        interesting(&result),
        ["Died:FP1_002", "Summoned:FP1_002t", "Summoned:FP1_002t"]
    );
    let spiders = &game.observe(PlayerId::One).players[0].board;
    assert!(spiders[1].play_order < spiders[2].play_order);
}

#[test]
fn full_board_refuses_the_extra_spider() {
    let mut game = setup_with(&[]);
    for (id, index) in [
        ("CS2_120", 0),
        ("CS2_120", 1),
        ("EX1_556", 2),
        ("EX1_556", 3),
        ("FP1_012", 4),
        ("FP1_012", 5),
        ("FP1_002", 6),
    ] {
        play(&mut game, PlayerId::One, id, index);
    }
    play(&mut game, PlayerId::Two, "FP1_012", 0);
    ready(&mut game, PlayerId::One);
    let creeper = game.p(PlayerId::One).board[6].card.id;
    let belcher = game.p(PlayerId::Two).board[0].card.id;
    let attacker = Target::Minion(game.handle(PlayerId::One, creeper));
    let defender = Target::Minion(game.handle(PlayerId::One, belcher));
    apply(
        &mut game,
        PlayerId::One,
        Action::Attack { attacker, defender },
    );
    let ids = board_ids(&game, PlayerId::One);
    assert_eq!(ids.len(), 7);
    assert_eq!(ids.iter().filter(|id| *id == "FP1_002t").count(), 1);
    assert_eq!(ids[6], "FP1_002t");
    assert_eq!(game.state.minions_died_this_turn, 1);
}

#[test]
fn kodo_destroy_spawns_the_token_at_the_destroyed_position() {
    let mut game = setup_with(&["NEW1_041"]);
    // Only the golem is a legal random-destroy target (attack <= 2).
    play(&mut game, PlayerId::Two, "FP1_012", 0);
    play(&mut game, PlayerId::Two, "EX1_556", 1);
    play(&mut game, PlayerId::Two, "FP1_012", 2);
    set_active(&mut game, PlayerId::One);
    let kodo = hand(&mut game, PlayerId::One, "NEW1_041");
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card: kodo,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(
        board_ids(&game, PlayerId::Two),
        ["FP1_012", "skele21", "FP1_012"]
    );
    assert_eq!(interesting(&result), ["Died:EX1_556", "Summoned:skele21"]);
}

#[test]
fn summoned_tokens_are_public_and_hypotheses_rebuild_them() {
    let mut game = setup_with(&[]);
    play(&mut game, PlayerId::One, "FP1_002", 0);
    play(&mut game, PlayerId::Two, "FP1_012", 0);
    ready(&mut game, PlayerId::One);
    let creeper = game.p(PlayerId::One).board[0].card.id;
    let belcher = game.p(PlayerId::Two).board[0].card.id;
    let attacker = Target::Minion(game.handle(PlayerId::One, creeper));
    let defender = Target::Minion(game.handle(PlayerId::One, belcher));
    apply(
        &mut game,
        PlayerId::One,
        Action::Attack { attacker, defender },
    );
    let view = game.observe(PlayerId::One);
    assert_eq!(
        view.players[0]
            .board
            .iter()
            .map(|m| m.card_id.0.as_str())
            .collect::<Vec<_>>(),
        ["FP1_002t", "FP1_002t"]
    );
    assert!(view.players[0].board.iter().all(|m| m.summoning_sick));
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: [
            vec!["CS2_231".into(); view.players[0].deck_count],
            vec!["CS2_231".into(); view.players[1].deck_count],
        ],
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 7,
    };
    let simulation = Game::from_hypothesis(game.content.clone(), &view, hidden).unwrap();
    assert_eq!(simulation.observe(PlayerId::One), view);
}

#[test]
fn hypothesis_death_cap_grows_only_for_summon_content() {
    // 60 constructed bodies plus twice each class's own per-deck summon potential.
    for (catalog, cap) in [
        (game_content::classic_summon().unwrap(), 64u32),
        (game_content::classic_summon2().unwrap(), 66),
        (game_content::tgt_summon().unwrap(), 76),
        (game_content::tgt_summon2().unwrap(), 82),
    ] {
        let content = Arc::new(catalog);
        let mut game = setup_with_content(content.clone(), &[]);
        ready(&mut game, PlayerId::One);
        for deaths in [cap, cap + 1] {
            game.state.minions_died_this_turn = deaths;
            let view = game.observe(PlayerId::One);
            let hidden = HiddenHypothesis {
                opponent_secrets: Vec::new(),
                decks: [
                    vec!["CS2_231".into(); view.players[0].deck_count],
                    vec!["CS2_231".into(); view.players[1].deck_count],
                ],
                opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
                simulation_seed: 7,
            };
            let rebuilt = Game::from_hypothesis(content.clone(), &view, hidden);
            if deaths == cap {
                assert_eq!(rebuilt.unwrap().observe(PlayerId::One), view);
            } else {
                assert!(rebuilt.is_err(), "{cap}: {deaths} must be rejected");
            }
        }
    }
    let old = Arc::new(game_content::tgt_deathrattle().unwrap());
    let classes = [Class::Warrior; 2];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&old.identity().release_id, c).unwrap());
    let mut game = Game::new(
        old.clone(),
        GameConfig {
            seed: 4944,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    ready(&mut game, PlayerId::One);
    game.state.minions_died_this_turn = 61;
    let view = game.observe(PlayerId::One);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: [
            vec!["CS2_231".into(); view.players[0].deck_count],
            vec!["CS2_231".into(); view.players[1].deck_count],
        ],
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 7,
    };
    assert!(Game::from_hypothesis(old, &view, hidden).is_err());
}

#[test]
fn recursive_generation_uses_a_simulation_guard_instead_of_original_deck_production() {
    for catalog in [
        game_content::tgt_random_summon().unwrap(),
        game_content::tgt_random_summon2().unwrap(),
        game_content::tgt_drawback().unwrap(),
        game_content::tgt_control().unwrap(),
        game_content::tgt_pair().unwrap(),
    ] {
        let content = Arc::new(catalog);
        let mut game = setup_with_content(content.clone(), &[]);
        ready(&mut game, PlayerId::One);
        let (level, _) = rules_profile(&content.identity().ruleset_id).unwrap();
        if level >= 26 {
            game.state.death_event_cache.insert("CS2_120".into());
        }
        for (deaths, accepted) in [(97, true), (100_000, true), (100_001, false)] {
            game.state.minions_died_this_turn = deaths;
            let view = game.observe(PlayerId::One);
            let hidden = HiddenHypothesis {
                opponent_secrets: Vec::new(),
                decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
                opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
                simulation_seed: 7,
            };
            // These are constructor boundary probes, not claims that the
            // fabricated death count was reached in a historical game.
            let rebuilt = Game::from_hypothesis(content.clone(), &view, hidden);
            assert_eq!(rebuilt.is_ok(), accepted, "level {level}, deaths {deaths}");
            if let Ok(simulation) = rebuilt {
                assert_eq!(simulation.observe(PlayerId::One), view);
            }
        }
    }
}

#[test]
fn cairne_summons_baine_into_the_remembered_slot() {
    let mut game = setup_with_content(Arc::new(game_content::tgt_summon2().unwrap()), &[]);
    play(&mut game, PlayerId::One, "CS2_120", 0);
    play(&mut game, PlayerId::One, "EX1_110", 1);
    play(&mut game, PlayerId::One, "CS2_120", 2);
    play(&mut game, PlayerId::Two, "EX1_558", 0);
    ready(&mut game, PlayerId::One);
    let cairne = game.p(PlayerId::One).board[1].card.id;
    let harrison = game.p(PlayerId::Two).board[0].card.id;
    let attacker = Target::Minion(game.handle(PlayerId::One, cairne));
    let defender = Target::Minion(game.handle(PlayerId::One, harrison));
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::Attack { attacker, defender },
    );
    assert_eq!(
        board_ids(&game, PlayerId::One),
        ["CS2_120", "EX1_110t", "CS2_120"]
    );
    assert_eq!(
        interesting(&result),
        ["Died:EX1_110", "Died:EX1_558", "Summoned:EX1_110t"]
    );
    let token = &game.observe(PlayerId::One).players[0].board[1];
    assert_eq!(token.attack, 4);
    assert_eq!((token.health, token.max_health), (5, 5));
    assert!(token.summoning_sick && !token.can_attack);
    assert_eq!(game.state.minions_died_this_turn, 2);
    // The legendary token stays out of every deck-builder choice list.
    for class in [Class::Mage, Class::Warrior] {
        let rules = crate::deck_rules(&game.content, class).unwrap();
        assert!(rules.choices.iter().all(|c| c.card_id.0 != "EX1_110t"));
    }
}

#[test]
fn nerubian_egg_cannot_attack_and_hatches_a_four_four() {
    let mut game = setup_with_content(Arc::new(game_content::tgt_summon2().unwrap()), &[]);
    play(&mut game, PlayerId::One, "FP1_007", 0);
    play(&mut game, PlayerId::Two, "FP1_012", 0);
    ready(&mut game, PlayerId::One);
    let egg = game.p(PlayerId::One).board[0].card.id;
    let view = game.observe(PlayerId::One);
    let egg_view = &view.players[0].board[0];
    assert_eq!((egg_view.attack, egg_view.health), (0, 2));
    assert!(!egg_view.can_attack);
    assert!(!view.legal_actions.iter().any(|a| matches!(
        &a.action,
        Action::Attack { attacker, .. } if *attacker == Target::Minion(egg_view.handle)
    )));
    let belcher = game.p(PlayerId::Two).board[0].card.id;
    ready(&mut game, PlayerId::Two);
    let attacker = Target::Minion(game.handle(PlayerId::Two, belcher));
    let defender = Target::Minion(game.handle(PlayerId::Two, egg));
    let result = apply(
        &mut game,
        PlayerId::Two,
        Action::Attack { attacker, defender },
    );
    assert_eq!(board_ids(&game, PlayerId::One), ["FP1_007t"]);
    assert_eq!(interesting(&result), ["Died:FP1_007", "Summoned:FP1_007t"]);
    let token = &game.observe(PlayerId::One).players[0].board[0];
    assert_eq!(token.card_id.0, "FP1_007t");
    assert_eq!((token.attack, token.health, token.max_health), (4, 4, 4));
    assert!(token.summoning_sick && !token.can_attack);
    assert_eq!(game.p(PlayerId::Two).board[0].damage, 0);
    assert_eq!(game.state.minions_died_this_turn, 1);
}

#[test]
fn summon_content_needs_level_eighteen_and_old_lists_have_no_summons() {
    let content = game_content::tgt_summon().unwrap();
    for ruleset in [TGT_DEATHRATTLE_RULESET, DEATHRATTLE_RULESET] {
        let mut manifest = content.manifest().clone();
        manifest.ruleset_id = ruleset.into();
        let forged =
            ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into())
                .unwrap();
        assert_eq!(semantics_for(&forged), None);
    }
    let old = game_content::tgt_deathrattle().unwrap();
    assert!(old.cards().values().all(|c| {
        c.deathrattle
            .iter()
            .all(|e| !matches!(e, EffectOp::SummonToken { .. }))
    }));
}
