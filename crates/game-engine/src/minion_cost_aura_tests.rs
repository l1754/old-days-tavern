use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::classic_classes_v5().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for("classic-4944-classes-v5", c).unwrap());
    if !decks[0].iter().any(|card| card.0 == "CS2_120") {
        decks[0][2] = "CS2_120".into();
    }
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 70,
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
fn global_and_friendly_taxes_stack_for_only_minions_and_match_payment() {
    let mut game = setup();
    minion(&mut game, PlayerId::One, "EX1_616");
    minion(&mut game, PlayerId::Two, "EX1_616");
    minion(&mut game, PlayerId::One, "CS2_227");
    let own = hand(&mut game, PlayerId::One, "CS2_120");
    let enemy = hand(&mut game, PlayerId::Two, "CS2_120");
    let own_cost = game
        .observe(PlayerId::One)
        .hand
        .iter()
        .find(|c| c.handle == own)
        .unwrap()
        .cost;
    let enemy_cost = game
        .observe(PlayerId::Two)
        .hand
        .iter()
        .find(|c| c.handle == enemy)
        .unwrap()
        .cost;
    assert_eq!((own_cost, enemy_cost), (7, 4));
    assert_eq!(
        game.card_cost(PlayerId::One, game.def(&"CS2_029".into())),
        4
    );
    assert_eq!(game.card_cost(PlayerId::One, game.power(PlayerId::One)), 2);
    let action = Action::PlayCard {
        card: own,
        target: None,
        position: Some(2),
        choice: None,
    };
    game.pm(PlayerId::One).mana = 6;
    assert!(!game
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| a.action == action));
    game.pm(PlayerId::One).mana = 7;
    assert!(game
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| a.action == action));
    apply(&mut game, PlayerId::One, action);
    assert_eq!(game.p(PlayerId::One).mana, 0);
}

#[test]
fn silence_death_and_control_recalculate_tax_without_caches() {
    for change in ["silence", "death", "control"] {
        let mut game = setup();
        let venture = minion(&mut game, PlayerId::One, "CS2_227");
        let croc = game.def(&"CS2_120".into());
        assert_eq!(
            (
                game.card_cost(PlayerId::One, croc),
                game.card_cost(PlayerId::Two, croc)
            ),
            (5, 2)
        );
        match change {
            "silence" => game.effects(
                PlayerId::One,
                &[EffectOp::Silence],
                Some(InternalTarget::Minion(venture)),
                false,
                None,
                &mut Vec::new(),
            ),
            "death" => game.checkpoint_with_destroyed(&mut Vec::new(), &[venture]),
            _ => game.take_control(PlayerId::Two, &mut Vec::new()),
        }
        let croc = game.def(&"CS2_120".into());
        assert_eq!(game.card_cost(PlayerId::One, croc), 2);
        assert_eq!(
            game.card_cost(PlayerId::Two, croc),
            if change == "control" { 5 } else { 2 }
        );
    }
}

#[test]
fn v70_conditional_reduction_precedes_static_taxes_without_a_ten_mana_cap() {
    let mut game = setup();
    minion(&mut game, PlayerId::One, "EX1_616");
    minion(&mut game, PlayerId::One, "CS2_227");
    assert_eq!(
        game.card_cost(PlayerId::One, game.def(&"EX1_620".into())),
        24
    );
    assert_eq!(
        game.card_cost(PlayerId::Two, game.def(&"EX1_620".into())),
        21
    );
    game.pm(PlayerId::One).health = 10;
    assert_eq!(
        game.card_cost(PlayerId::One, game.def(&"EX1_620".into())),
        4
    );
    game.pm(PlayerId::One).health = 1;
    assert_eq!(
        game.card_cost(PlayerId::One, game.def(&"EX1_620".into())),
        4
    );
}

#[test]
fn old_catalogs_load_but_old_ruleset_rejects_new_aura_fields() {
    for old in [
        game_content::classic_classes_v3().unwrap(),
        game_content::classic_classes_v4().unwrap(),
    ] {
        let classes = [Class::Mage, Class::Warrior];
        let decks =
            classes.map(|c| game_content::fixed_deck_for(&old.identity().release_id, c).unwrap());
        assert!(Game::new(
            Arc::new(old),
            GameConfig {
                seed: 70,
                classes,
                decks
            }
        )
        .is_ok());
    }
    let content = game_content::classic_classes_v5().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v69".into();
    let forged = Arc::new(
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap(),
    );
    let classes = [Class::Mage, Class::Warrior];
    let decks =
        classes.map(|c| game_content::fixed_deck_for("classic-4944-classes-v5", c).unwrap());
    assert!(matches!(
        Game::new(
            forged,
            GameConfig {
                seed: 70,
                classes,
                decks
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
}
