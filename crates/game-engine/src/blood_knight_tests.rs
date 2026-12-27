use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::classic_classes_v6().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let mut decks = classes
        .map(|class| game_content::fixed_deck_for("classic-4944-classes-v6", class).unwrap());
    // Keep the preset unchanged; add one more legal shield to each test deck.
    for deck in &mut decks {
        deck[0] = "EX1_023".into();
    }
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 71,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

fn play_knight(game: &mut Game) -> (EntityId, Transition) {
    let handle = hand(game, PlayerId::One, "EX1_590");
    let id = game.resolve(PlayerId::One, handle).unwrap();
    let transition = apply(
        game,
        PlayerId::One,
        Action::PlayCard {
            card: handle,
            target: None,
            position: Some(game.p(PlayerId::One).board.len() as u8),
            choice: None,
        },
    );
    (id, transition)
}

#[test]
fn battlecry_consumes_both_players_shields_once_and_gains_three_per_shield() {
    let mut game = setup();
    let own_a = minion(&mut game, PlayerId::One, "EX1_023");
    let own_b = minion(&mut game, PlayerId::One, "EX1_023");
    let enemy = minion(&mut game, PlayerId::Two, "EX1_023");
    let (knight, result) = play_knight(&mut game);
    let losses: Vec<_> = result
        .events
        .iter()
        .filter_map(|event| match event {
            PlayerEvent::ShieldLost { target, .. } => Some(*target),
            _ => None,
        })
        .collect();
    assert_eq!(
        losses,
        [own_a, own_b, enemy].map(|id| Target::Minion(game.handle(PlayerId::One, id)))
    );
    assert!(result.events.iter().any(|event| matches!(
        event,
        PlayerEvent::AttackGained {
            target: Target::Minion(_),
            amount: 9,
            ..
        }
    )));
    for player in PlayerId::ALL {
        assert!(game.p(player).board.iter().all(|m| !m.divine_shield));
    }
    let (owner, at) = game.locate(knight).unwrap();
    let body = &game.p(owner).board[at];
    assert_eq!(
        (game.minion_attack(body), game.minion_max_health(body)),
        (12, 12)
    );
    assert_eq!((body.attack_bonus, body.health_bonus), (9, 9));
}

#[test]
fn preconsumed_shield_does_not_count_and_silence_clears_bonus() {
    let mut game = setup();
    let spent = minion(&mut game, PlayerId::One, "EX1_023");
    minion(&mut game, PlayerId::One, "EX1_023");
    minion(&mut game, PlayerId::Two, "EX1_023");
    game.damage(InternalTarget::Minion(spent), 1, None, &mut Vec::new());
    let (knight, result) = play_knight(&mut game);
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::ShieldLost { .. }))
            .count(),
        2
    );
    let (owner, at) = game.locate(knight).unwrap();
    assert_eq!(game.minion_attack(&game.p(owner).board[at]), 9);
    game.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(knight)),
        false,
        None,
        &mut Vec::new(),
    );
    let (owner, at) = game.locate(knight).unwrap();
    let body = &game.p(owner).board[at];
    assert_eq!(
        (game.minion_attack(body), game.minion_max_health(body)),
        (3, 3)
    );
    assert!(!body.divine_shield);
}

#[test]
fn no_shields_no_buff_no_shield_loss_event() {
    let mut game = setup();
    let (knight, result) = play_knight(&mut game);
    assert!(!result.events.iter().any(|e| matches!(
        e,
        PlayerEvent::ShieldLost { .. } | PlayerEvent::AttackGained { .. }
    )));
    let (owner, at) = game.locate(knight).unwrap();
    assert_eq!(
        (
            game.minion_attack(&game.p(owner).board[at]),
            game.minion_max_health(&game.p(owner).board[at])
        ),
        (3, 3)
    );
}

#[test]
fn old_ruleset_rejects_blood_knight_and_bad_multiplier_is_invalid() {
    let old = game_content::classic_classes_v5().unwrap();
    let classes = [Class::Mage, Class::Warrior];
    let old_decks = classes
        .map(|class| game_content::fixed_deck_for("classic-4944-classes-v5", class).unwrap());
    assert!(Game::new(
        Arc::new(old),
        GameConfig {
            seed: 71,
            classes,
            decks: old_decks
        }
    )
    .is_ok());
    let content = game_content::classic_classes_v6().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v70".into();
    let forged = Arc::new(
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap(),
    );
    let decks = classes
        .map(|class| game_content::fixed_deck_for("classic-4944-classes-v6", class).unwrap());
    assert!(matches!(
        Game::new(
            forged,
            GameConfig {
                seed: 71,
                classes,
                decks
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
    let mut cards = content.cards().clone();
    cards.get_mut(&"EX1_590".into()).unwrap().effects =
        vec![EffectOp::ConsumeAllDivineShields { per_shield: 2 }];
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );
}
