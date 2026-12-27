use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game() -> Game {
    let content = Arc::new(game_content::classic_classes_v7().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v7", Class::Mage).unwrap();
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 72,
            classes: [Class::Mage, Class::Mage],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

fn stats(game: &Game, id: EntityId) -> (u32, u32) {
    let (owner, index) = game.locate(id).unwrap();
    let minion = &game.p(owner).board[index];
    (game.minion_attack(minion), game.minion_max_health(minion))
}

#[test]
fn actual_heals_on_either_side_buff_both_wardens_but_full_health_and_armor_do_not() {
    let mut game = game();
    let own = minion(&mut game, PlayerId::One, "EX1_001");
    let enemy = minion(&mut game, PlayerId::Two, "EX1_001");
    let mut events = Vec::new();
    game.heal(InternalTarget::Hero(PlayerId::Two), 2, None, &mut events);
    assert!(events.is_empty());
    assert_eq!((stats(&game, own), stats(&game, enemy)), ((1, 2), (1, 2)));
    game.pm(PlayerId::One).armor = 5;
    assert_eq!(stats(&game, own), (1, 2));
    game.damage(InternalTarget::Hero(PlayerId::Two), 2, None, &mut events);
    game.heal(InternalTarget::Hero(PlayerId::Two), 2, None, &mut events);
    assert_eq!((stats(&game, own), stats(&game, enemy)), ((3, 2), (3, 2)));
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::Heal { .. }))
            .count(),
        1
    );
    game.damage(InternalTarget::Minion(own), 1, None, &mut events);
    game.heal(InternalTarget::Minion(own), 1, None, &mut events);
    assert_eq!((stats(&game, own), stats(&game, enemy)), ((5, 2), (5, 2)));
    game.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(own)),
        false,
        None,
        &mut events,
    );
    assert_eq!(stats(&game, own), (1, 2));
    game.damage(InternalTarget::Hero(PlayerId::Two), 1, None, &mut events);
    game.heal(InternalTarget::Hero(PlayerId::Two), 1, None, &mut events);
    assert_eq!((stats(&game, own), stats(&game, enemy)), ((1, 2), (7, 2)));
    game.checkpoint_with_destroyed(&mut events, &[enemy]);
    game.damage(InternalTarget::Hero(PlayerId::Two), 1, None, &mut events);
    game.heal(InternalTarget::Hero(PlayerId::Two), 1, None, &mut events);
    assert_eq!(stats(&game, own), (1, 2));
}

#[test]
fn either_players_secret_buffs_both_live_keepers_and_silence_stops_trigger() {
    let mut game = game();
    let own = minion(&mut game, PlayerId::One, "EX1_080");
    let enemy = minion(&mut game, PlayerId::Two, "EX1_080");
    for (player, expected) in [(PlayerId::One, (2, 3)), (PlayerId::Two, (3, 4))] {
        set_active(&mut game, player);
        let card = hand(&mut game, player, "EX1_287");
        let result = apply(
            &mut game,
            player,
            Action::PlayCard {
                card,
                target: None,
                position: None,
                choice: None,
            },
        );
        assert_eq!(stats(&game, own), expected);
        assert_eq!(stats(&game, enemy), expected);
        assert_eq!(
            result
                .events
                .iter()
                .filter(|e| matches!(e, PlayerEvent::AttackGained { amount: 1, .. }))
                .count(),
            2
        );
        assert!(result
            .events
            .iter()
            .any(|e| matches!(e, PlayerEvent::SecretPlayed { .. })));
    }
    game.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(own)),
        false,
        None,
        &mut Vec::new(),
    );
    assert_eq!(stats(&game, own), (1, 2));
    set_active(&mut game, PlayerId::One);
    let card = hand(&mut game, PlayerId::One, "EX1_294");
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
    assert_eq!((stats(&game, own), stats(&game, enemy)), ((1, 2), (4, 5)));
}

#[test]
fn old_rules_reject_both_triggers_and_model_rejects_bad_values() {
    let content = game_content::classic_classes_v25().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v71".into();
    let forged = Arc::new(
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap(),
    );
    let deck = game_content::fixed_deck_for("classic-4944-classes-v7", Class::Mage).unwrap();
    assert!(matches!(
        Game::new(
            forged,
            GameConfig {
                seed: 72,
                classes: [Class::Mage, Class::Mage],
                decks: [deck.clone(), deck],
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
    for (id, bad) in [("EX1_001", 3), ("EX1_080", 2)] {
        let mut cards = content.cards().clone();
        let card = cards.get_mut(&id.into()).unwrap();
        if id == "EX1_001" {
            card.healed_character_attack = bad;
        } else {
            card.secret_play_stats = bad;
        }
        assert!(
            ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into())
                .is_err()
        );
    }
    let old = game_content::classic_classes_v6().unwrap();
    assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v71");
    assert!(old.card(&"EX1_001".into()).is_none());
    assert!(old.card(&"EX1_080".into()).is_none());
}
