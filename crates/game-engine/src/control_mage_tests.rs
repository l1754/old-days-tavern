use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game() -> Game {
    let content = Arc::new(game_content::classic_classes_v9().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v9", Class::Mage).unwrap();
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 74,
            classes: [Class::Mage, Class::Mage],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    // The Mage preset is spell-only; stock neutral bodies for board fixtures.
    stock(&mut game, PlayerId::One, "CS2_231", 10);
    stock(&mut game, PlayerId::Two, "CS2_231", 10);
    game
}

fn stock(game: &mut Game, owner: PlayerId, id: &str, count: usize) {
    for _ in 0..count {
        let entity = EntityId(game.state.next_entity);
        game.state.next_entity += 1;
        game.pm(owner).deck.push(CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id: entity,
            card: id.into(),
        });
    }
}

fn play(game: &mut Game, actor: PlayerId, id: &str, position: Option<u8>) -> Transition {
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
    )
}

fn play_minion(game: &mut Game, actor: PlayerId, id: &str) -> Transition {
    let position = game.p(actor).board.len() as u8;
    play(game, actor, id, Some(position))
}

#[test]
fn mind_control_tech_needs_four_enemies_and_steals_exactly_one() {
    let mut game = game();
    for _ in 0..3 {
        minion(&mut game, PlayerId::Two, "CS2_231");
    }
    stock(&mut game, PlayerId::One, "EX1_085", 2);
    let first = play_minion(&mut game, PlayerId::One, "EX1_085");
    assert!(!first
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::ControlChanged { .. })));
    assert_eq!(game.p(PlayerId::Two).board.len(), 3);
    assert_eq!(game.p(PlayerId::One).board.len(), 1);

    minion(&mut game, PlayerId::Two, "CS2_231");
    let second = play_minion(&mut game, PlayerId::One, "EX1_085");
    assert_eq!(
        second
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::ControlChanged { .. }))
            .count(),
        1
    );
    assert_eq!(game.p(PlayerId::Two).board.len(), 3);
    // Two technicians plus exactly one stolen Wisp.
    assert_eq!(game.p(PlayerId::One).board.len(), 3);
    assert!(game
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.card.0 == "CS2_231"));
}

#[test]
fn mind_control_tech_on_a_full_board_removes_the_stolen_minion_without_transfer() {
    let mut game = game();
    while game.p(PlayerId::One).board.len() < 6 {
        minion(&mut game, PlayerId::One, "CS2_231");
    }
    for _ in 0..4 {
        minion(&mut game, PlayerId::Two, "CS2_231");
    }
    stock(&mut game, PlayerId::One, "EX1_085", 1);
    let result = play_minion(&mut game, PlayerId::One, "EX1_085");
    assert_eq!(game.p(PlayerId::One).board.len(), 7);
    assert_eq!(game.p(PlayerId::Two).board.len(), 3);
    assert!(!result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::ControlChanged { .. })));
    assert!(result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Died { .. })));
}

#[test]
fn ancient_mage_buffs_adjacent_minions_and_silence_clears_the_bonus() {
    let mut game = game();
    let left = minion(&mut game, PlayerId::One, "CS2_231");
    stock(&mut game, PlayerId::One, "EX1_584", 1);
    play_minion(&mut game, PlayerId::One, "EX1_584");
    minion(&mut game, PlayerId::One, "CS2_231");
    assert_eq!(game.spell_damage(PlayerId::One), 1);
    assert_eq!(game.observe(PlayerId::One).players[0].spell_damage, 1);

    // The far side of the board is out of reach.
    let view = game.observe(PlayerId::One);
    assert_eq!(view.players[0].board[0].spell_damage, 1);
    assert_eq!(view.players[0].board[2].spell_damage, 0);

    // Spell damage is public and applies to damaging spells.
    stock(&mut game, PlayerId::Two, "CS2_120", 1);
    minion(&mut game, PlayerId::Two, "CS2_120");
    stock(&mut game, PlayerId::One, "CS2_025", 1);
    play(&mut game, PlayerId::One, "CS2_025", None);
    assert_eq!(game.p(PlayerId::Two).board[0].damage, 2);

    game.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(left)),
        false,
        None,
        &mut Vec::new(),
    );
    assert_eq!(game.spell_damage(PlayerId::One), 0);
}

#[test]
fn old_rules_reject_v74_effects_and_the_model_rejects_bad_values() {
    let content = game_content::classic_classes_v9().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v73".into();
    let forged = Arc::new(
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap(),
    );
    let deck = game_content::fixed_deck_for("classic-4944-classes-v9", Class::Mage).unwrap();
    assert!(matches!(
        Game::new(
            forged,
            GameConfig {
                seed: 74,
                classes: [Class::Mage, Class::Mage],
                decks: [deck.clone(), deck],
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));

    let mut cards = content.cards().clone();
    cards.get_mut(&"EX1_085".into()).unwrap().effects =
        vec![EffectOp::ControlRandomEnemyMinionIfAtLeast { count: 3 }];
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );

    let mut cards = content.cards().clone();
    cards.get_mut(&"EX1_584".into()).unwrap().effects =
        vec![EffectOp::GrantAdjacentSpellDamage { amount: 2 }];
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );

    let old = game_content::classic_classes_v8().unwrap();
    assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v73");
    assert!(old.card(&"EX1_085".into()).is_none());
    assert!(old.card(&"EX1_584".into()).is_none());
}
