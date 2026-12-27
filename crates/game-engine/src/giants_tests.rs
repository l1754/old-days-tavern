use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_giants().unwrap());
    let classes = [Class::Mage; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = [
            "EX1_620", "EX1_620", "EX1_586", "EX1_586", "EX1_011", "EX1_561",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        for c in deck_rules(&content, class).unwrap().choices {
            while d.len() < 30
                && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                d.push(c.card_id.clone());
            }
        }
        d
    });
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 8,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn cost(g: &Game, id: &str) -> u8 {
    g.card_cost(PlayerId::One, g.def(&id.into()))
}
#[test]
fn molten_giant_current_missing_health_not_armor_or_opponent_damage_and_zero_payment() {
    for (health, expected) in [(30, 20), (29, 19), (20, 10), (11, 1), (10, 0), (1, 0)] {
        let mut g = setup();
        g.pm(PlayerId::One).health = health;
        g.pm(PlayerId::One).armor = 40;
        g.pm(PlayerId::Two).health = 1;
        g.state.minions_died_this_turn = 100;
        let card = hand(&mut g, PlayerId::One, "EX1_620");
        g.pm(PlayerId::One).mana = expected.min(10);
        assert_eq!(cost(&g, "EX1_620"), expected);
        assert_eq!(
            g.observe(PlayerId::One)
                .hand
                .iter()
                .find(|c| c.handle == card)
                .unwrap()
                .cost,
            expected
        );
        let action = Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        };
        assert_eq!(
            g.legal_actions(PlayerId::One)
                .iter()
                .any(|a| a.action == action),
            expected <= 10
        );
        if expected <= 10 {
            apply(&mut g, PlayerId::One, action);
            assert_eq!(g.p(PlayerId::One).mana, 0);
            assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[0]), 8);
        }
    }
}
#[test]
fn molten_giant_healing_reprices_and_stale_cheap_action_is_atomic() {
    let mut g = setup();
    g.pm(PlayerId::One).health = 10;
    let giant = hand(&mut g, PlayerId::One, "EX1_620");
    let healer = hand(&mut g, PlayerId::One, "EX1_011");
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: healer,
            target: Some(Target::Hero(PlayerId::One)),
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).health, 12);
    assert_eq!(cost(&g, "EX1_620"), 2);
    g.pm(PlayerId::One).mana = 0;
    let before = g.full_information_digest();
    let rng = g.state.rng.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card: giant,
                    target: None,
                    position: Some(1),
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(before, g.full_information_digest());
    assert_eq!(rng, g.state.rng);
    // An explicit health-setting battlecry changes current damage, not a lifetime total.
    let alex = hand(&mut g, PlayerId::One, "EX1_561");
    g.pm(PlayerId::One).mana = 10;
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: alex,
            target: Some(Target::Hero(PlayerId::One)),
            position: Some(1),
            choice: None,
        },
    );
    assert_eq!(cost(&g, "EX1_620"), 5);
}
#[test]
fn molten_giant_armor_absorbed_damage_and_actual_health_damage_are_distinct() {
    let mut g = setup();
    g.pm(PlayerId::One).armor = 4;
    g.damage(InternalTarget::Hero(PlayerId::One), 3, None, &mut vec![]);
    assert_eq!(cost(&g, "EX1_620"), 20);
    assert_eq!(g.p(PlayerId::One).health, 30);
    g.damage(InternalTarget::Hero(PlayerId::One), 4, None, &mut vec![]);
    assert_eq!(cost(&g, "EX1_620"), 17);
    assert_eq!(g.p(PlayerId::One).armor, 0);
}
#[test]
fn sea_giant_counts_both_boards_before_payment_including_tokens_and_other_giant() {
    for (own, enemy) in [(0, 0), (2, 3), (3, 7), (6, 7)] {
        let mut g = setup();
        for _ in 0..own {
            g.summon_token(PlayerId::One, &"CS2_231".into(), 0, &mut vec![]);
        }
        for _ in 0..enemy {
            g.summon_token(PlayerId::Two, &"CS2_mirror".into(), 0, &mut vec![]);
        }
        let expected = 10u8.saturating_sub(own + enemy);
        assert_eq!(cost(&g, "EX1_586"), expected);
        let card = hand(&mut g, PlayerId::One, "EX1_586");
        g.pm(PlayerId::One).mana = expected;
        apply(
            &mut g,
            PlayerId::One,
            Action::PlayCard {
                card,
                target: None,
                position: Some(0),
                choice: None,
            },
        );
        assert_eq!(g.p(PlayerId::One).mana, 0);
        assert_eq!(cost(&g, "EX1_586"), expected.saturating_sub(1));
        assert_eq!(cost(&g, "EX1_620"), 20);
    }
}
#[test]
fn sea_giant_deaths_reprice_without_using_death_counter_and_full_board_stays_illegal() {
    let mut g = setup();
    for _ in 0..7 {
        g.summon_token(PlayerId::One, &"CS2_231".into(), 0, &mut vec![]);
    }
    for _ in 0..7 {
        g.summon_token(PlayerId::Two, &"CS2_231".into(), 0, &mut vec![]);
    }
    let card = hand(&mut g, PlayerId::One, "EX1_586");
    assert_eq!(cost(&g, "EX1_586"), 0);
    assert!(!g
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| matches!(a.action,Action::PlayCard{card:c,..}if c==card)));
    for m in &mut g.pm(PlayerId::Two).board {
        m.damage = 1;
    }
    g.checkpoint(&mut vec![]);
    assert_eq!(g.state.minions_died_this_turn, 7);
    assert_eq!(cost(&g, "EX1_586"), 3);
    for m in &mut g.pm(PlayerId::One).board {
        m.damage = 1;
    }
    g.checkpoint(&mut vec![]);
    assert_eq!(cost(&g, "EX1_586"), 10);
}
#[test]
fn giants_require_new_rules_and_old_cost_inputs_remain_unchanged() {
    let g = setup();
    let mut m = g.content.manifest().clone();
    m.ruleset_id = "tgt-slice-rules-v55".into();
    let c = ContentCatalog::checked_parts(m, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&c).is_none());
    assert_eq!(
        effective_cost(g.def(&"NEW1_022".into()), 100, 3, 29, 14, 9),
        1
    );
    assert_eq!(effective_cost(g.def(&"BRM_003".into()), 2, 7, 29, 14, 9), 3);
    assert_eq!(
        effective_cost(g.def(&"CS2_029".into()), 100, 7, 29, 14, 9),
        4
    );
}
