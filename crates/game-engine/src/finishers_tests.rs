use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::classic_finishers().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    if !decks[0].iter().any(|id| id.0 == "CS2_142") {
        decks[0][0] = "CS2_142".into();
    }
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 3,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}
#[test]
fn pyroblast_uses_unified_cost_spell_damage_armor_and_atomic_legality() {
    let mut game = setup();
    minion(&mut game, PlayerId::One, "EX1_608");
    minion(&mut game, PlayerId::One, "CS2_142");
    let card = hand(&mut game, PlayerId::One, "EX1_279");
    assert_eq!(
        game.observe(PlayerId::One)
            .hand
            .iter()
            .find(|c| c.handle == card)
            .unwrap()
            .cost,
        9
    );
    game.pm(PlayerId::One).mana = 8;
    let action = Action::PlayCard {
        card,
        target: Some(Target::Hero(PlayerId::Two)),
        position: None,
        choice: None,
    };
    let before = game.full_information_digest();
    assert!(game
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: game.revision(),
                action: action.clone()
            }
        )
        .is_err());
    assert_eq!(before, game.full_information_digest());
    assert!(!game
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| a.action == action));
    game.pm(PlayerId::One).mana = 9;
    game.pm(PlayerId::Two).armor = 4;
    game.pm(PlayerId::Two).health = 7;
    let rng = game.state.rng.clone();
    let result = apply(&mut game, PlayerId::One, action);
    assert_eq!(game.p(PlayerId::One).mana, 0);
    assert_eq!(game.p(PlayerId::Two).armor, 0);
    assert_eq!(game.state.rng, rng);
    assert!(result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { amount: 11, .. })));
    assert_eq!(
        game.observe(PlayerId::One).outcome,
        Some(Outcome::Winner(PlayerId::One))
    );
}
#[test]
fn reaper_replacement_retains_spent_hero_attack_then_deals_five_next_turn() {
    let mut game = setup();
    set_active(&mut game, PlayerId::Two);
    let axe = hand(&mut game, PlayerId::Two, "CS2_106");
    apply(
        &mut game,
        PlayerId::Two,
        Action::PlayCard {
            card: axe,
            target: None,
            position: None,
            choice: None,
        },
    );
    let attack = Action::Attack {
        attacker: Target::Hero(PlayerId::Two),
        defender: Target::Hero(PlayerId::One),
    };
    apply(&mut game, PlayerId::Two, attack.clone());
    let reaper = hand(&mut game, PlayerId::Two, "CS2_112");
    apply(
        &mut game,
        PlayerId::Two,
        Action::PlayCard {
            card: reaper,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(game.p(PlayerId::Two).weapon.as_ref().unwrap().durability, 2);
    assert!(!game
        .legal_actions(PlayerId::Two)
        .iter()
        .any(|a| a.action == attack));
    apply(&mut game, PlayerId::Two, Action::EndTurn);
    apply(&mut game, PlayerId::One, Action::EndTurn);
    let before = game.p(PlayerId::One).health;
    apply(&mut game, PlayerId::Two, attack);
    assert_eq!(game.p(PlayerId::One).health, before - 5);
    assert_eq!(game.p(PlayerId::Two).weapon.as_ref().unwrap().durability, 1);
}
