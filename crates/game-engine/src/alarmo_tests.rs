use super::tests::{begin, hand, minion, set_active};
use super::*;

fn game() -> Game {
    let content = Arc::new(game_content::classic_classes_v12().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v12", Class::Mage).unwrap();
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 77,
            classes: [Class::Mage, Class::Mage],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    stock(&mut game, PlayerId::One, "CS2_231", 8);
    stock(&mut game, PlayerId::Two, "CS2_231", 8);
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

fn attack_of(game: &Game, id: EntityId) -> u32 {
    let (owner, index) = game.locate(id).unwrap();
    game.minion_attack(&game.p(owner).board[index])
}

#[test]
fn alarm_o_bot_swaps_itself_with_a_random_hand_minion() {
    let mut game = game();
    minion(&mut game, PlayerId::One, "EX1_006");
    stock(&mut game, PlayerId::One, "CS2_120", 1);
    hand(&mut game, PlayerId::One, "CS2_120");
    let before: Vec<String> = game
        .p(PlayerId::One)
        .hand
        .iter()
        .map(|c| c.card.0.clone())
        .collect();
    let before_len = before.len();
    game.start_turn(PlayerId::One, &mut Vec::new());
    assert_eq!(game.p(PlayerId::One).board.len(), 1);
    let incoming = game.p(PlayerId::One).board[0].card.card.0.clone();
    assert!(before.contains(&incoming), "{incoming} was not in hand");
    assert!(!game
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.card.0 == "EX1_006"));
    assert!(game
        .p(PlayerId::One)
        .hand
        .iter()
        .any(|c| c.card.0 == "EX1_006"));
    // The swap itself keeps hand size; start_turn also draws one card.
    assert_eq!(game.p(PlayerId::One).hand.len(), before_len + 1);
}

#[test]
fn silenced_alarm_o_bot_does_not_swap() {
    let mut game = game();
    let bot = minion(&mut game, PlayerId::One, "EX1_006");
    stock(&mut game, PlayerId::One, "CS2_120", 1);
    hand(&mut game, PlayerId::One, "CS2_120");
    game.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(bot)),
        false,
        None,
        &mut Vec::new(),
    );
    game.start_turn(PlayerId::One, &mut Vec::new());
    assert!(game
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.card.0 == "EX1_006"));
}

#[test]
fn flesheating_ghoul_gains_attack_for_each_death_and_loses_it_to_silence() {
    let mut game = game();
    let ghoul = minion(&mut game, PlayerId::One, "tt_004");
    let victim = minion(&mut game, PlayerId::Two, "CS2_231");
    game.checkpoint_with_destroyed(&mut Vec::new(), &[victim]);
    assert_eq!(attack_of(&game, ghoul), 3);
    let second = minion(&mut game, PlayerId::Two, "CS2_231");
    game.checkpoint_with_destroyed(&mut Vec::new(), &[second]);
    assert_eq!(attack_of(&game, ghoul), 4);
    game.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(ghoul)),
        false,
        None,
        &mut Vec::new(),
    );
    assert_eq!(attack_of(&game, ghoul), 2);
}

#[test]
fn old_rules_reject_v77_and_the_model_rejects_bad_values() {
    let content = game_content::classic_classes_v12().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v76".into();
    let forged = Arc::new(
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap(),
    );
    let deck = game_content::fixed_deck_for("classic-4944-classes-v12", Class::Mage).unwrap();
    assert!(matches!(
        Game::new(
            forged,
            GameConfig {
                seed: 77,
                classes: [Class::Mage, Class::Mage],
                decks: [deck.clone(), deck]
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
    let mut cards = content.cards().clone();
    cards.get_mut(&"tt_004".into()).unwrap().minion_death_attack = 2;
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );
    let old = game_content::classic_classes_v11().unwrap();
    assert!(old.card(&"EX1_006".into()).is_none());
    assert!(old.card(&"tt_004".into()).is_none());
}
