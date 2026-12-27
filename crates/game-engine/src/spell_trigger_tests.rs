use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::classic_spell_trigger().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    if !decks[0].iter().any(|c| c.0 == "CS2_029") {
        decks[0][2] = "CS2_029".into();
    }
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 0,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

fn cast(game: &mut Game, id: &str, target: Option<Target>) -> Transition {
    let card = hand(game, PlayerId::One, id);
    apply(
        game,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    )
}

#[test]
fn spell_triggers_resolve_in_public_order_before_spell_damage() {
    let mut game = setup();
    let first = minion(&mut game, PlayerId::One, "NEW1_012");
    let second = minion(&mut game, PlayerId::One, "NEW1_012");
    game.pm(PlayerId::One).board[0].play_order = 2;
    game.pm(PlayerId::One).board[1].play_order = 1;
    if let Some(index) = game
        .p(PlayerId::Two)
        .hand
        .iter()
        .position(|c| c.card.0 == "GAME_005")
    {
        let coin = game.pm(PlayerId::Two).hand.remove(index);
        game.pm(PlayerId::One).hand.push(coin);
    }
    let rng = game.state.rng.clone();
    let coin = cast(&mut game, "GAME_005", None);
    assert_eq!(game.minion_attack(&game.p(PlayerId::One).board[0]), 2);
    assert_eq!(
        coin.events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::AttackGained { .. }))
            .count(),
        2
    );
    let targets: Vec<_> = coin
        .events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::AttackGained { target, .. } => Some(*target),
            _ => None,
        })
        .collect();
    assert_eq!(
        targets,
        vec![
            Target::Minion(game.handle(PlayerId::One, second)),
            Target::Minion(game.handle(PlayerId::One, first))
        ]
    );
    let target = Target::Minion(game.handle(PlayerId::One, first));
    let fireball = cast(&mut game, "CS2_029", Some(target));
    assert!(matches!(
        fireball.events[1],
        PlayerEvent::AttackGained { .. }
    ));
    let gains = fireball
        .events
        .iter()
        .rposition(|e| matches!(e, PlayerEvent::AttackGained { .. }))
        .unwrap();
    let hit = fireball
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Damaged { .. }))
        .unwrap();
    assert!(gains < hit);
    assert!(game.locate(first).is_none());
    assert_eq!(game.attack_value(InternalTarget::Minion(second)), 3);
    assert_eq!(game.state.rng, rng);
}

#[test]
fn public_bonus_rebuilds_above_u8_and_silence_removes_it() {
    let mut game = setup();
    minion(&mut game, PlayerId::One, "NEW1_012");
    game.pm(PlayerId::One).board[0].attack_bonus = 300;
    let view = game.observe(PlayerId::One);
    assert_eq!(view.players[0].board[0].attack, 301);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 4,
    };
    let rebuilt = Game::from_hypothesis(game.content.clone(), &view, hidden).unwrap();
    assert_eq!(rebuilt.observe(PlayerId::One), view);
    let id = game.p(PlayerId::One).board[0].card.id;
    game.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut Vec::new(),
    );
    assert_eq!(game.attack_value(InternalTarget::Minion(id)), 1);
    game.card_play_triggers(PlayerId::One, true, &mut Vec::new());
    assert_eq!(game.attack_value(InternalTarget::Minion(id)), 1);
}

#[test]
fn illegal_cast_powers_and_enemy_spells_do_not_trigger() {
    let mut game = setup();
    let source = minion(&mut game, PlayerId::One, "NEW1_012");
    let card = hand(&mut game, PlayerId::One, "CS2_029");
    let before = game.full_information_digest();
    assert!(game
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: game.revision(),
                action: Action::PlayCard {
                    card,
                    target: None,
                    position: None,
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(game.full_information_digest(), before);
    let power = apply(
        &mut game,
        PlayerId::One,
        Action::UseHeroPower {
            target: Some(Target::Hero(PlayerId::Two)),
        },
    );
    assert!(!power
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::AttackGained { .. })));
    set_active(&mut game, PlayerId::Two);
    let armor = hand(&mut game, PlayerId::Two, "EX1_606");
    let enemy = apply(
        &mut game,
        PlayerId::Two,
        Action::PlayCard {
            card: armor,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert!(!enemy
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::AttackGained { .. })));
    assert_eq!(game.attack_value(InternalTarget::Minion(source)), 1);
}

#[test]
fn control_retains_bonus_but_transform_and_resurrection_reset_it() {
    let mut game = setup();
    let source = minion(&mut game, PlayerId::One, "NEW1_012");
    game.pm(PlayerId::One).board[0].attack_bonus = 4;
    game.take_control(PlayerId::Two, &mut Vec::new());
    assert_eq!(game.locate(source).unwrap().0, PlayerId::Two);
    assert_eq!(game.attack_value(InternalTarget::Minion(source)), 5);
    game.card_play_triggers(PlayerId::One, true, &mut Vec::new());
    assert_eq!(game.attack_value(InternalTarget::Minion(source)), 5);
    game.card_play_triggers(PlayerId::Two, true, &mut Vec::new());
    assert_eq!(game.attack_value(InternalTarget::Minion(source)), 6);
    game.checkpoint_with_destroyed(&mut Vec::new(), &[source]);
    assert!(game.locate(source).is_none());
    game.summon_died_this_turn(PlayerId::Two, &mut Vec::new());
    let revived = game.p(PlayerId::Two).board[0].card.id;
    assert_ne!(revived, source);
    assert_eq!(game.attack_value(InternalTarget::Minion(revived)), 1);
    game.card_play_triggers(PlayerId::Two, true, &mut Vec::new());
    game.transform_minion(
        InternalTarget::Minion(revived),
        &CardId::from("CS2_tk1"),
        &mut Vec::new(),
    );
    let sheep = &game.p(PlayerId::Two).board[0];
    assert_eq!(sheep.attack_bonus, 0);
    assert_eq!(game.minion_attack(sheep), 1);
}

#[test]
fn old_semantics_reject_trigger_definitions_and_bonus_observations() {
    let mut game = setup();
    let mut manifest = game.content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v20".into();
    let old = ContentCatalog::checked_parts(manifest, game.content.cards().clone(), "test".into())
        .unwrap();
    assert!(semantics_for(&old).is_none());
    minion(&mut game, PlayerId::One, "NEW1_012");
    game.pm(PlayerId::One).board[0].attack_bonus = 1;
    game.pm(PlayerId::One).board[0].silenced = true;
    let mut view = game.observe(PlayerId::One);
    view.players[0].board[0].attack = 2;
    assert!(Game::from_hypothesis(
        game.content.clone(),
        &view,
        HiddenHypothesis {
            opponent_secrets: Vec::new(),
            decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
            opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
            simulation_seed: 0,
        }
    )
    .is_err());
}
