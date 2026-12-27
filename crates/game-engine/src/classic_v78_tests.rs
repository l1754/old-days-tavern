use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game() -> Game {
    let content = Arc::new(game_content::classic_classes_v13().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v13", Class::Mage).unwrap();
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 78,
            classes: [Class::Mage, Class::Mage],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

fn stock(game: &mut Game, owner: PlayerId, id: &str) {
    let entity = EntityId(game.state.next_entity);
    game.state.next_entity += 1;
    game.pm(owner).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: id.into(),
    });
}

fn play(game: &mut Game, actor: PlayerId, id: &str, target: Option<Target>) -> Transition {
    set_active(game, actor);
    let card = hand(game, actor, id);
    let position = game.p(actor).board.len() as u8;
    apply(
        game,
        actor,
        Action::PlayCard {
            card,
            target,
            position: Some(position),
            choice: None,
        },
    )
}

#[test]
fn cult_master_draws_once_for_each_other_friendly_death_only() {
    let mut game = game();
    let cult = minion(&mut game, PlayerId::One, "EX1_595");
    stock(&mut game, PlayerId::One, "CS2_231");
    stock(&mut game, PlayerId::One, "CS2_231");
    let a = minion(&mut game, PlayerId::One, "CS2_231");
    let b = minion(&mut game, PlayerId::One, "CS2_231");
    stock(&mut game, PlayerId::Two, "CS2_231");
    let enemy = minion(&mut game, PlayerId::Two, "CS2_231");
    let before = game.p(PlayerId::One).hand.len();
    let mut events = vec![];
    game.checkpoint_with_destroyed(&mut events, &[a, b, enemy]);
    assert!(game.locate(cult).is_some());
    assert_eq!(game.p(PlayerId::One).hand.len(), before + 2);
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::Drawn(PlayerId::One, ..)))
            .count(),
        2
    );
    game.checkpoint_with_destroyed(&mut Vec::new(), &[cult]);
    assert_eq!(game.p(PlayerId::One).hand.len(), before + 2);
}

#[test]
fn doomed_ghoul_has_no_attack_event_in_v78_but_v77_replay_semantics_remain() {
    let mut latest = game();
    stock(&mut latest, PlayerId::One, "CS2_231");
    let first = minion(&mut latest, PlayerId::One, "CS2_231");
    let ghoul = minion(&mut latest, PlayerId::One, "tt_004");
    latest.pm(PlayerId::One).board[0].play_order = 1;
    latest.pm(PlayerId::One).board[1].play_order = 2;
    let mut events = vec![];
    latest.checkpoint_with_destroyed(&mut events, &[first, ghoul]);
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::AttackGained(InternalTarget::Minion(id), ..) if *id == ghoul)));
    let content = Arc::new(game_content::classic_classes_v12().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v12", Class::Mage).unwrap();
    let mut old = Game::new(
        content,
        GameConfig {
            seed: 77,
            classes: [Class::Mage, Class::Mage],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    begin(&mut old);
    set_active(&mut old, PlayerId::One);
    stock(&mut old, PlayerId::One, "CS2_231");
    let first = minion(&mut old, PlayerId::One, "CS2_231");
    let ghoul = minion(&mut old, PlayerId::One, "tt_004");
    old.pm(PlayerId::One).board[0].play_order = 1;
    old.pm(PlayerId::One).board[1].play_order = 2;
    let mut old_events = vec![];
    old.checkpoint_with_destroyed(&mut old_events, &[first, ghoul]);
    assert!(old_events.iter().any(
        |e| matches!(e, Event::AttackGained(InternalTarget::Minion(id), 1, _) if *id == ghoul)
    ));
}

#[test]
fn alchemist_swaps_damaged_minion_and_silence_clears_the_exchange() {
    let mut game = game();
    stock(&mut game, PlayerId::Two, "CS2_182");
    let victim = minion(&mut game, PlayerId::Two, "CS2_182");
    let (_, i) = game.locate(victim).unwrap();
    game.pm(PlayerId::Two).board[i].damage = 2;
    let target = Target::Minion(game.handle(PlayerId::One, victim));
    play(&mut game, PlayerId::One, "EX1_059", Some(target));
    let (p, i) = game.locate(victim).unwrap();
    assert_eq!(
        (
            game.minion_attack(&game.p(p).board[i]),
            game.minion_max_health(&game.p(p).board[i]),
            game.p(p).board[i].damage
        ),
        (3, 4, 0)
    );
    game.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(victim)),
        false,
        None,
        &mut vec![],
    );
    let (p, i) = game.locate(victim).unwrap();
    assert_eq!(
        (
            game.minion_attack(&game.p(p).board[i]),
            game.minion_max_health(&game.p(p).board[i])
        ),
        (4, 5)
    );
}

#[test]
fn arcane_golem_grants_only_a_capped_future_mana_crystal() {
    let mut game = game();
    game.pm(PlayerId::Two).max_mana = 9;
    game.pm(PlayerId::Two).mana = 4;
    play(&mut game, PlayerId::One, "EX1_089", None);
    assert_eq!(
        (game.p(PlayerId::Two).max_mana, game.p(PlayerId::Two).mana),
        (10, 4)
    );
    stock(&mut game, PlayerId::One, "EX1_089");
    play(&mut game, PlayerId::One, "EX1_089", None);
    assert_eq!(game.p(PlayerId::Two).max_mana, 10);
}

#[test]
fn both_brewmasters_return_only_other_friends_and_preserve_entity_identity() {
    for brewer in ["EX1_049", "EX1_057"] {
        let mut game = game();
        stock(&mut game, PlayerId::One, "CS2_231");
        let target_id = minion(&mut game, PlayerId::One, "CS2_231");
        stock(&mut game, PlayerId::Two, "CS2_231");
        let enemy = minion(&mut game, PlayerId::Two, "CS2_231");
        let card = hand(&mut game, PlayerId::One, brewer);
        let legal = game.legal_actions(PlayerId::One);
        assert!(legal.iter().any(|l| matches!(&l.action, Action::PlayCard { card: c, target: Some(Target::Minion(h)), .. } if *c == card && *h == game.handle(PlayerId::One, target_id))));
        assert!(!legal.iter().any(|l| matches!(&l.action, Action::PlayCard { card: c, target: Some(Target::Minion(h)), .. } if *c == card && *h == game.handle(PlayerId::One, enemy))));
        let chosen = Target::Minion(game.handle(PlayerId::One, target_id));
        let result = apply(
            &mut game,
            PlayerId::One,
            Action::PlayCard {
                card,
                target: Some(chosen),
                position: Some(1),
                choice: None,
            },
        );
        assert!(result.events.iter().any(|e| matches!(e, PlayerEvent::Returned { owner: PlayerId::One, card } if card.0 == "CS2_231")));
        assert!(game.p(PlayerId::One).hand.iter().any(|c| c.id == target_id));
        assert!(game
            .p(PlayerId::One)
            .board
            .iter()
            .any(|m| m.card.card.0 == brewer));
        assert!(game.locate(enemy).is_some());
    }
}

#[test]
fn brewmaster_can_be_played_without_another_friend_and_full_hand_return_burns() {
    let mut game = game();
    let card = hand(&mut game, PlayerId::One, "EX1_049");
    assert!(game
        .legal_actions(PlayerId::One)
        .iter()
        .any(|l| matches!(l.action, Action::PlayCard { card: c, target: None, .. } if c == card)));
    apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    stock(&mut game, PlayerId::One, "CS2_231");
    let target = minion(&mut game, PlayerId::One, "CS2_231");
    while game.p(PlayerId::One).hand.len() < 10 {
        game.create_hand_card(PlayerId::One, "CS2_231".into(), &mut vec![]);
    }
    let mut events = vec![];
    game.effects(
        PlayerId::One,
        &[EffectOp::ReturnOtherFriendlyMinionToHand],
        Some(InternalTarget::Minion(target)),
        false,
        None,
        &mut events,
    );
    assert!(game.locate(target).is_none());
    assert!(game
        .p(PlayerId::One)
        .graveyard
        .iter()
        .any(|c| c.id == target));
    assert_eq!(game.p(PlayerId::One).hand.len(), 10);
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Burned(PlayerId::One, id, ..) if id.0 == "CS2_231")));
    assert!(!events.iter().any(|e| matches!(e, Event::Died(..))));
}

#[test]
fn alchemist_swapped_public_stats_survive_hypothesis_reconstruction() {
    let mut game = game();
    stock(&mut game, PlayerId::Two, "CS2_182");
    let victim = minion(&mut game, PlayerId::Two, "CS2_182");
    game.pm(PlayerId::Two).board[0].play_order = 1;
    game.state.next_play_order = 1;
    game.pm(PlayerId::Two).board[0].damage = 2;
    let target = Target::Minion(game.handle(PlayerId::One, victim));
    play(&mut game, PlayerId::One, "EX1_059", Some(target));
    let view = game.observe(PlayerId::One);
    let guess = HiddenHypothesis {
        opponent_secrets: vec![],
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 101,
    };
    let hypothetical = Game::from_hypothesis(game.content.clone(), &view, guess).unwrap();
    let restored = hypothetical.observe(PlayerId::One);
    assert_eq!(view.players[1].board, restored.players[1].board);
}
#[test]
fn old_v77_rejects_new_effects_and_model_rejects_bad_draw_trigger() {
    let content = game_content::classic_classes_v13().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v77".into();
    let forged = Arc::new(
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap(),
    );
    let deck = game_content::fixed_deck_for("classic-4944-classes-v13", Class::Mage).unwrap();
    assert!(matches!(
        Game::new(
            forged,
            GameConfig {
                seed: 78,
                classes: [Class::Mage, Class::Mage],
                decks: [deck.clone(), deck]
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
    let mut cards = content.cards().clone();
    cards
        .get_mut(&"EX1_595".into())
        .unwrap()
        .friendly_minion_death_draw = 2;
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );
}
