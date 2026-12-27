use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::tgt_conditional_damage().unwrap());
    let classes = [Class::Warrior, Class::Mage];
    let decks = classes.map(|class| {
        let wanted: &[&str] = if class == Class::Warrior {
            &[
                "EX1_410", "EX1_410", "EX1_408", "EX1_408", "EX1_402", "EX1_604", "CS2_142",
                "EX1_563", "CS2_200", "CS2_200", "EX1_008",
            ]
        } else {
            &["CS2_200", "CS2_200", "EX1_008", "EX1_010", "FP1_008"]
        };
        let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
        for option in deck_rules(&content, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == option.card_id).count()
                    < usize::from(option.max_copies)
            {
                deck.push(option.card_id.clone());
            }
        }
        deck
    });
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 4,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

fn cast(g: &mut Game, id: &str, target: Target) -> Transition {
    let card = hand(g, PlayerId::One, id);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(target),
            position: None,
            choice: None,
        },
    )
}
fn target(g: &Game, id: EntityId) -> Target {
    Target::Minion(g.handle(PlayerId::One, id))
}

#[test]
fn shield_slam_zero_armor_requires_a_minion_and_zero_does_not_break_shield() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "EX1_410");
    assert!(!g
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| matches!(a.action, Action::PlayCard {card: c, ..} if c == card)));
    let before = g.state.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: Some(Target::Hero(PlayerId::Two)),
                    position: None,
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.state, before);
    let shield = minion(&mut g, PlayerId::Two, "EX1_008");
    let t = target(&g, shield);
    let transition = cast(&mut g, "EX1_410", t);
    assert_eq!(g.p(PlayerId::One).mana, 9);
    assert!(g.p(PlayerId::Two).board[0].divine_shield);
    assert!(!transition.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Damaged { .. } | PlayerEvent::ShieldLost { .. }
    )));
    minion(&mut g, PlayerId::One, "CS2_142");
    let t = target(&g, shield);
    let transition = cast(&mut g, "EX1_410", t);
    assert!(!g.p(PlayerId::Two).board[0].divine_shield);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 0);
    assert!(transition
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::ShieldLost { .. })));
}

#[test]
fn shield_slam_snapshots_armor_before_smith_gain_and_keeps_full_width_damage() {
    let mut g = setup();
    let smith = minion(&mut g, PlayerId::One, "EX1_402");
    let berserker = minion(&mut g, PlayerId::One, "EX1_604");
    g.pm(PlayerId::One).armor = 2;
    let t = target(&g, smith);
    cast(&mut g, "EX1_410", t);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 2);
    assert_eq!(g.p(PlayerId::One).armor, 3);
    assert_eq!(g.attack_value(InternalTarget::Minion(berserker)), 3);
    let victim = minion(&mut g, PlayerId::Two, "CS2_200");
    g.pm(PlayerId::One).armor = 300;
    let t = target(&g, victim);
    let mut same = g.clone();
    let transition = cast(&mut g, "EX1_410", t);
    cast(&mut same, "EX1_410", t);
    assert_eq!(g.full_information_digest(), same.full_information_digest());
    assert!(g.locate(victim).is_none());
    assert_eq!(g.p(PlayerId::One).armor, 300);
    assert!(transition
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { amount: 300, .. })));
}

#[test]
fn shield_slam_zero_armor_still_receives_spell_damage_and_silence_removes_bonus() {
    for silenced in [false, true] {
        let mut g = setup();
        minion(&mut g, PlayerId::One, "EX1_563");
        g.pm(PlayerId::One).board[0].silenced = silenced;
        let victim = minion(&mut g, PlayerId::Two, "CS2_200");
        let t = target(&g, victim);
        cast(&mut g, "EX1_410", t);
        assert_eq!(
            g.p(PlayerId::Two).board[0].damage,
            if silenced { 0 } else { 5 }
        );
    }
}

#[test]
fn shield_slam_inherits_stealth_elusive_target_filter_and_rejects_atomically() {
    let mut g = setup();
    let stealth = minion(&mut g, PlayerId::Two, "EX1_010");
    let elusive = minion(&mut g, PlayerId::Two, "FP1_008");
    let card = hand(&mut g, PlayerId::One, "EX1_410");
    for id in [stealth, elusive] {
        let action = Action::PlayCard {
            card,
            target: Some(target(&g, id)),
            position: None,
            choice: None,
        };
        assert!(!g
            .legal_actions(PlayerId::One)
            .iter()
            .any(|a| a.action == action));
        let before = g.state.clone();
        assert!(g
            .apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: g.revision(),
                    action
                }
            )
            .is_err());
        assert_eq!(g.state, before);
    }
}

#[test]
fn mortal_strike_uses_health_threshold_not_health_plus_armor_and_adds_spell_damage() {
    for (health, base) in [(13, 4), (12, 6), (11, 6)] {
        for bonus in [0, 1] {
            let mut g = setup();
            g.pm(PlayerId::One).health = health;
            g.pm(PlayerId::One).armor = 100;
            g.pm(PlayerId::Two).armor = 3;
            if bonus > 0 {
                minion(&mut g, PlayerId::One, "CS2_142");
            }
            cast(&mut g, "EX1_408", Target::Hero(PlayerId::Two));
            assert_eq!(g.p(PlayerId::Two).health, 30 - (base + bonus - 3));
            assert_eq!(g.p(PlayerId::One).health, health);
        }
    }
    let mut g = setup();
    g.pm(PlayerId::One).health = 13;
    cast(&mut g, "EX1_408", Target::Hero(PlayerId::One));
    assert_eq!(
        g.p(PlayerId::One).health,
        9,
        "the hit itself does not upgrade its snapshotted amount"
    );
}

#[test]
fn mortal_strike_lethal_and_minion_damage_use_common_checkpoint_and_trigger_path() {
    let mut g = setup();
    let smith = minion(&mut g, PlayerId::One, "EX1_402");
    let berserker = minion(&mut g, PlayerId::One, "EX1_604");
    let t = target(&g, smith);
    cast(&mut g, "EX1_408", t);
    assert!(g.locate(smith).is_none());
    assert_eq!(g.p(PlayerId::One).armor, 1);
    assert_eq!(g.attack_value(InternalTarget::Minion(berserker)), 3);
    g.pm(PlayerId::One).health = 12;
    g.pm(PlayerId::Two).health = 6;
    cast(&mut g, "EX1_408", Target::Hero(PlayerId::Two));
    assert_eq!(g.outcome(), Some(Outcome::Winner(PlayerId::One)));
}

#[test]
fn public_armor_health_and_damage_bonus_rebuild_and_old_profiles_reject_new_ops() {
    let mut g = setup();
    g.pm(PlayerId::One).armor = 300;
    g.pm(PlayerId::One).health = 12;
    minion(&mut g, PlayerId::One, "CS2_142");
    let view = g.observe(PlayerId::One);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 9,
    };
    let rebuilt = Game::from_hypothesis(g.content.clone(), &view, hidden).unwrap();
    assert_eq!(rebuilt.observe(PlayerId::One), view);
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v26".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
}
