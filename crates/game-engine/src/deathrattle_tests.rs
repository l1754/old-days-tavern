use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup() -> Game {
    setup_with_decks(&[])
}

fn setup_with_decks(extras: &[&str]) -> Game {
    let content = Arc::new(game_content::tgt_deathrattle().unwrap());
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
    // Minions played this test were summoned on turn 10; advance so they can act.
    game.state.turn = 11;
}

fn deaths(result: &Transition) -> Vec<String> {
    result
        .events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Died { card, .. } => Some(card.0.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn combat_death_triggers_the_rattle_once_and_counts_once() {
    let mut game = setup();
    play(&mut game, PlayerId::One, "EX1_029", 0);
    play(&mut game, PlayerId::Two, "CS2_120", 0);
    ready(&mut game, PlayerId::One);
    let gnome = game.p(PlayerId::One).board[0].card.id;
    let croc = game.p(PlayerId::Two).board[0].card.id;
    let attacker = Target::Minion(game.handle(PlayerId::One, gnome));
    let defender = Target::Minion(game.handle(PlayerId::One, croc));
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::Attack { attacker, defender },
    );
    assert!(game.p(PlayerId::One).board.is_empty());
    assert_eq!(game.p(PlayerId::Two).board[0].damage, 2);
    assert_eq!(game.p(PlayerId::Two).health, 28);
    assert_eq!(game.p(PlayerId::One).health, 30);
    assert_eq!(game.state.minions_died_this_turn, 1);
    assert_eq!(deaths(&result), ["EX1_029"]);
    assert!(result.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Damaged {
            target: Target::Hero(PlayerId::Two),
            amount: 2,
            ..
        }
    )));
}

#[test]
fn random_destroy_triggers_the_rattle_as_its_own_death() {
    let mut game = setup_with_decks(&["NEW1_041"]);
    play(&mut game, PlayerId::Two, "EX1_029", 0);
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
    assert!(game.p(PlayerId::Two).board.is_empty());
    assert_eq!(game.p(PlayerId::One).health, 28);
    assert_eq!(game.state.minions_died_this_turn, 1);
    let sequence: Vec<_> = result
        .events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Died { card, .. } if card.0 == "EX1_029" => Some("died".to_string()),
            PlayerEvent::Damaged {
                target: Target::Hero(PlayerId::One),
                amount: 2,
                ..
            } => Some("gnome:2".to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(sequence, ["died", "gnome:2"]);
}

#[test]
fn simultaneous_deaths_follow_public_play_order_across_both_sides() {
    for first_owner in [PlayerId::One, PlayerId::Two] {
        let mut game = setup();
        let second_owner = first_owner.other();
        play(&mut game, first_owner, "EX1_029", 0);
        play(&mut game, second_owner, "EX1_096", 0);
        set_active(&mut game, second_owner);
        let whirlwind = hand(&mut game, second_owner, "EX1_400");
        let deck_second = game.p(second_owner).deck.len();
        let hand_second = game.p(second_owner).hand.len();
        let result = apply(
            &mut game,
            second_owner,
            Action::PlayCard {
                card: whirlwind,
                target: None,
                position: None,
                choice: None,
            },
        );
        assert_eq!(deaths(&result), ["EX1_029", "EX1_096"]);
        assert_eq!(game.p(first_owner).health, 30);
        assert_eq!(game.p(second_owner).health, 28);
        assert_eq!(game.p(second_owner).deck.len(), deck_second - 1);
        assert_eq!(game.p(second_owner).hand.len(), hand_second);
        assert_eq!(game.state.minions_died_this_turn, 2);
        let hit = result
            .events
            .iter()
            .position(|e| {
                matches!(e, PlayerEvent::Damaged { target: Target::Hero(p), amount: 2, .. } if *p == second_owner)
            })
            .unwrap();
        let draw = result
            .events
            .iter()
            .position(|e| matches!(e, PlayerEvent::Drawn { player, .. } if *player == second_owner))
            .unwrap();
        assert!(
            hit < draw,
            "the earlier gnome resolves before the later hoarder"
        );
    }
}

#[test]
fn same_side_deaths_keep_enter_order_and_silence_removes_the_rattle() {
    let mut game = setup();
    play(&mut game, PlayerId::One, "EX1_029", 0);
    play(&mut game, PlayerId::One, "EX1_096", 1);
    set_active(&mut game, PlayerId::One);
    let whirlwind = hand(&mut game, PlayerId::One, "EX1_400");
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card: whirlwind,
            target: None,
            position: None,
            choice: None,
        },
    );
    let interesting: Vec<_> = result
        .events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Died { card, .. } => Some(format!("Died:{}", card.0)),
            PlayerEvent::Damaged {
                target: Target::Hero(PlayerId::Two),
                amount: 2,
                ..
            } => Some("EnemyHero:2".to_string()),
            PlayerEvent::Drawn {
                player: PlayerId::One,
                ..
            } => Some("SelfDraw".into()),
            _ => None,
        })
        .collect();
    assert_eq!(
        interesting,
        ["Died:EX1_029", "Died:EX1_096", "EnemyHero:2", "SelfDraw"]
    );

    // Silence removes the rattle but keeps the death and its count.
    let mut game = setup();
    play(&mut game, PlayerId::One, "EX1_029", 0);
    set_active(&mut game, PlayerId::Two);
    let owl = hand(&mut game, PlayerId::Two, "CS2_203");
    let gnome = game.p(PlayerId::One).board[0].card.id;
    let silenced = Target::Minion(game.handle(PlayerId::Two, gnome));
    apply(
        &mut game,
        PlayerId::Two,
        Action::PlayCard {
            card: owl,
            target: Some(silenced),
            position: Some(0),
            choice: None,
        },
    );
    set_active(&mut game, PlayerId::One);
    let whirlwind = hand(&mut game, PlayerId::One, "EX1_400");
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card: whirlwind,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert!(result.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Died { card, .. } if card.0 == "EX1_029"
    )));
    assert!(!result.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Damaged {
            target: Target::Hero(PlayerId::Two),
            amount: 2,
            ..
        }
    )));
    assert_eq!(game.p(PlayerId::Two).health, 30);
    // The silenced gnome and the owl both die to the whirlwind; only one has a rattle.
    assert_eq!(game.state.minions_died_this_turn, 2);
}

#[test]
fn hoarder_draw_is_private_burns_when_full_and_counts_fatigue() {
    // Privacy from the opponent's view.
    let mut game = setup();
    play(&mut game, PlayerId::Two, "EX1_096", 0);
    set_active(&mut game, PlayerId::One);
    let whirlwind = hand(&mut game, PlayerId::One, "EX1_400");
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card: whirlwind,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert!(
        result.events.iter().any(|e| matches!(
            e,
            PlayerEvent::Drawn {
                player: PlayerId::Two,
                card: None,
                ..
            }
        )),
        "private draws must not leak the card"
    );

    // Burned draw when the owner's hand is full.
    let mut game = setup();
    play(&mut game, PlayerId::Two, "EX1_096", 0);
    while game.p(PlayerId::Two).hand.len() < 10 {
        let card = game.pm(PlayerId::Two).deck.pop().unwrap();
        game.pm(PlayerId::Two).hand.push(card);
    }
    set_active(&mut game, PlayerId::One);
    let whirlwind = hand(&mut game, PlayerId::One, "EX1_400");
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card: whirlwind,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert!(result.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Burned {
            player: PlayerId::Two,
            ..
        }
    )));
    assert_eq!(game.state.minions_died_this_turn, 1);

    // Fatigue: the draw damages the owner and the batch finishes before the game ends.
    let mut game = setup();
    play(&mut game, PlayerId::One, "EX1_029", 0);
    play(&mut game, PlayerId::Two, "EX1_096", 0);
    game.pm(PlayerId::Two).deck.clear();
    game.pm(PlayerId::Two).fatigue = 5;
    game.pm(PlayerId::Two).health = 4;
    set_active(&mut game, PlayerId::One);
    let whirlwind = hand(&mut game, PlayerId::One, "EX1_400");
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card: whirlwind,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(game.p(PlayerId::Two).fatigue, 6);
    assert_eq!(game.p(PlayerId::Two).health, -4);
    assert_eq!(game.outcome(), Some(Outcome::Winner(PlayerId::One)));
    let sequence: Vec<_> = result
        .events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Died { card, .. } if card.0 == "EX1_029" => Some("gnome".to_string()),
            PlayerEvent::Damaged {
                target: Target::Hero(PlayerId::Two),
                amount: 2,
                ..
            } => Some("gnome:2".into()),
            PlayerEvent::Damaged {
                target: Target::Hero(PlayerId::Two),
                amount: 6,
                ..
            } => Some("fatigue:6".into()),
            PlayerEvent::Finished { .. } => Some("finished".into()),
            _ => None,
        })
        .collect();
    assert_eq!(sequence, ["gnome", "gnome:2", "fatigue:6", "finished"]);
}

#[test]
fn both_heroes_brought_below_zero_by_rattles_end_in_a_draw() {
    let mut game = setup();
    play(&mut game, PlayerId::One, "EX1_029", 0);
    play(&mut game, PlayerId::Two, "EX1_029", 0);
    game.pm(PlayerId::One).health = 2;
    game.pm(PlayerId::Two).health = 2;
    set_active(&mut game, PlayerId::One);
    let whirlwind = hand(&mut game, PlayerId::One, "EX1_400");
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card: whirlwind,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(game.outcome(), Some(Outcome::Draw));
    let order: Vec<_> = result
        .events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Damaged {
                target: Target::Hero(p),
                amount: 2,
                ..
            } => Some(format!("hit:{p:?}")),
            _ => None,
        })
        .collect();
    assert_eq!(order, ["hit:Two", "hit:One"]);
}

#[test]
fn hypotheses_rebuild_play_order_and_rattle_resolution() {
    let mut game = setup();
    play(&mut game, PlayerId::One, "EX1_029", 0);
    play(&mut game, PlayerId::Two, "EX1_096", 0);
    ready(&mut game, PlayerId::One);
    let whirlwind = hand(&mut game, PlayerId::One, "EX1_400");
    let view = game.observe(PlayerId::One);
    assert!(view.players[0].board[0].play_order < view.players[1].board[0].play_order);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: [
            vec!["CS2_231".into(); view.players[0].deck_count],
            vec!["CS2_231".into(); view.players[1].deck_count],
        ],
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 7,
    };
    let mut simulation = Game::from_hypothesis(game.content.clone(), &view, hidden).unwrap();
    let action = Action::PlayCard {
        card: whirlwind,
        target: None,
        position: None,
        choice: None,
    };
    apply(&mut game, PlayerId::One, action.clone());
    apply(&mut simulation, PlayerId::One, action);
    assert_eq!(
        game.observe(PlayerId::One),
        simulation.observe(PlayerId::One)
    );
}

#[test]
fn old_profiles_reject_deathrattle_content_without_touching_legacy_lists() {
    let content = game_content::tgt_deathrattle().unwrap();
    for ruleset in [TGT_WEAPON_DRAW_RULESET, WEAPON_DRAW_RULESET] {
        let mut manifest = content.manifest().clone();
        manifest.ruleset_id = ruleset.into();
        let forged =
            ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into())
                .unwrap();
        assert_eq!(semantics_for(&forged), None);
    }
    assert!(game_content::tgt_weapon_draw()
        .unwrap()
        .cards()
        .values()
        .all(|c| c.deathrattle.is_empty()));
}
