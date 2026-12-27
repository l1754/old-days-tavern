use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_rampage().unwrap());
    let classes = [Class::Warrior, Class::Mage];
    let decks = classes.map(|class| {
        let wanted: &[&str] = if class == Class::Warrior {
            &[
                "CS2_104", "CS2_104", "CS2_182", "CS2_200", "EX1_393", "EX1_414", "EX1_402",
                "EX1_604", "EX1_391", "EX1_392", "GVG_091", "CS2_231", "FP1_013", "CS2_142",
            ]
        } else {
            &[
                "EX1_277", "EX1_277", "CS2_182", "CS2_200", "EX1_010", "GVG_091", "CS2_231",
            ]
        };
        let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
        for c in deck_rules(&content, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                deck.push(c.card_id.clone());
            }
        }
        deck
    });
    let mut g = Game::new(
        content,
        GameConfig {
            seed,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn cast(g: &mut Game, id: EntityId) -> Transition {
    let card = hand(g, PlayerId::One, "CS2_104");
    let target = Some(Target::Minion(g.handle(PlayerId::One, id)));
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    )
}
fn silence(g: &mut Game, id: EntityId) -> Vec<Event> {
    let mut e = vec![];
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut e,
    );
    e
}
fn hidden(v: &PlayerObservation) -> HiddenHypothesis {
    HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); v.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); v.players[v.viewer.other().index()].hand_count],
        simulation_seed: 1,
    }
}
#[test]
fn damaged_body_gains_stats_without_damage_or_heal_and_spellpower_does_not_scale_buff() {
    let mut g = setup(1);
    let id = minion(&mut g, PlayerId::One, "CS2_182");
    g.pm(PlayerId::One).board[0].damage = 1;
    minion(&mut g, PlayerId::One, "CS2_142");
    let t = cast(&mut g, id);
    let v = g.observe(PlayerId::One);
    let m = &v.players[0].board[0];
    assert_eq!((m.attack, m.health, m.max_health), (7, 7, 8));
    assert!(!t
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { .. } | PlayerEvent::Healed { .. })));
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &v, hidden(&v))
            .unwrap()
            .observe(PlayerId::One),
        v
    );
}
#[test]
fn both_sides_damaged_targets_only_and_illegal_healthy_hero_protection_are_atomic() {
    let mut g = setup(2);
    let own = minion(&mut g, PlayerId::One, "CS2_182");
    let enemy = minion(&mut g, PlayerId::Two, "CS2_200");
    let protected = minion(&mut g, PlayerId::One, "GVG_091");
    let healthy = minion(&mut g, PlayerId::One, "CS2_231");
    g.pm(PlayerId::One).board[0].damage = 1;
    g.pm(PlayerId::One).board[1].damage = 1;
    g.pm(PlayerId::Two).board[0].damage = 1;
    let card = hand(&mut g, PlayerId::One, "CS2_104");
    let choices = g.effect_target_choices(g.def(&"CS2_104".into()), PlayerId::One);
    assert_eq!(choices.len(), 2);
    assert!(choices.contains(&Some(Target::Minion(g.handle(PlayerId::One, own)))));
    assert!(choices.contains(&Some(Target::Minion(g.handle(PlayerId::One, enemy)))));
    for target in [
        Target::Hero(PlayerId::One),
        Target::Minion(g.handle(PlayerId::One, healthy)),
        Target::Minion(g.handle(PlayerId::One, protected)),
    ] {
        let before = g.full_information_digest();
        assert!(g
            .apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: Action::PlayCard {
                        card,
                        target: Some(target),
                        position: None,
                        choice: None,
                    }
                }
            )
            .is_err());
        assert_eq!(g.full_information_digest(), before);
    }
    cast(&mut g, enemy);
    assert_eq!(g.minion_max_health(&g.p(PlayerId::Two).board[0]), 10);
}
#[test]
fn stacking_then_healing_uses_dynamic_max_and_full_body_cannot_be_buffed_again() {
    let mut g = setup(3);
    let id = minion(&mut g, PlayerId::One, "CS2_182");
    g.pm(PlayerId::One).board[0].damage = 1;
    cast(&mut g, id);
    cast(&mut g, id);
    let m = &g.p(PlayerId::One).board[0];
    assert_eq!(
        (g.minion_attack(m), g.minion_max_health(m), m.damage),
        (10, 11, 1)
    );
    let mut e = vec![];
    g.effects(
        PlayerId::One,
        &[EffectOp::Heal {
            amount: 30,
            target: EffectTarget::Chosen,
        }],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut e,
    );
    assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
    assert!(g
        .effect_target_choices(g.def(&"CS2_104".into()), PlayerId::One)
        .is_empty());
    let v = g.observe(PlayerId::One);
    assert_eq!(v.players[0].board[0].health, 11);
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &v, hidden(&v))
            .unwrap()
            .observe(PlayerId::One),
        v
    );
}
#[test]
fn silence_clamps_only_above_base_and_preserves_low_current_health_without_events() {
    for (damage, health) in [(1, 5), (6, 2)] {
        let mut g = setup(4);
        let id = minion(&mut g, PlayerId::One, "CS2_182");
        g.pm(PlayerId::One).board[0].damage = 1;
        cast(&mut g, id);
        g.pm(PlayerId::One).board[0].damage = damage;
        let e = silence(&mut g, id);
        let m = &g.observe(PlayerId::One).players[0].board[0];
        assert_eq!((m.attack, m.health, m.max_health), (4, health, 5));
        assert!(!e
            .iter()
            .any(|e| matches!(e, Event::Damage { .. } | Event::Heal { .. })));
    }
}
#[test]
fn new_buff_after_silence_works_and_second_silence_clears_both_bonuses() {
    let mut g = setup(5);
    let id = minion(&mut g, PlayerId::One, "CS2_182");
    g.pm(PlayerId::One).board[0].damage = 1;
    silence(&mut g, id);
    cast(&mut g, id);
    let v = g.observe(PlayerId::One);
    assert_eq!(
        (
            v.players[0].board[0].attack,
            v.players[0].board[0].max_health
        ),
        (7, 8)
    );
    assert!(v.players[0].board[0].silenced);
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &v, hidden(&v))
            .unwrap()
            .observe(PlayerId::One),
        v
    );
    silence(&mut g, id);
    assert_eq!(g.p(PlayerId::One).board[0].health_bonus, 0);
}
#[test]
fn enrage_stays_on_after_buff_and_turns_off_only_when_healed_to_dynamic_max() {
    let mut g = setup(6);
    let id = minion(&mut g, PlayerId::One, "EX1_393");
    g.pm(PlayerId::One).board[0].damage = 1;
    cast(&mut g, id);
    let v = g.observe(PlayerId::One);
    assert_eq!(
        (
            v.players[0].board[0].attack,
            v.players[0].board[0].health,
            v.players[0].board[0].max_health
        ),
        (8, 5, 6)
    );
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &v, hidden(&v))
            .unwrap()
            .observe(PlayerId::One),
        v
    );
    let mut e = vec![];
    g.effects(
        PlayerId::One,
        &[EffectOp::Heal {
            amount: 1,
            target: EffectTarget::Chosen,
        }],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut e,
    );
    assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[0]), 5);
}
#[test]
fn slam_survival_and_death_checkpoint_use_buffed_maximum() {
    let mut g = setup(7);
    let id = minion(&mut g, PlayerId::One, "CS2_182");
    g.pm(PlayerId::One).board[0].damage = 1;
    cast(&mut g, id);
    g.pm(PlayerId::One).board[0].damage = 5;
    let card = hand(&mut g, PlayerId::One, "EX1_391");
    let count = g.p(PlayerId::One).deck.len();
    let target = Some(Target::Minion(g.handle(PlayerId::One, id)));
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).deck.len(), count - 1);
    assert!(g.locate(id).is_some());
    assert_eq!(g.observe(PlayerId::One).players[0].board[0].health, 1);
}
#[test]
fn control_preserves_health_and_transform_and_resurrection_clear_it() {
    let mut g = setup(8);
    let id = minion(&mut g, PlayerId::One, "CS2_182");
    g.pm(PlayerId::One).board[0].damage = 1;
    cast(&mut g, id);
    let mut e = vec![];
    g.take_control(PlayerId::Two, &mut e);
    assert_eq!(g.p(PlayerId::Two).board[0].health_bonus, 3);
    g.transform_minion(InternalTarget::Minion(id), &"CS2_tk1".into(), &mut e);
    assert_eq!(g.p(PlayerId::Two).board[0].health_bonus, 0);
    let mut g = setup(9);
    let id = minion(&mut g, PlayerId::One, "CS2_182");
    g.pm(PlayerId::One).board[0].damage = 1;
    cast(&mut g, id);
    minion(&mut g, PlayerId::One, "FP1_013");
    g.checkpoint_with_destroyed(&mut e, &[id]);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let m = g
        .p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.card.0 == "CS2_182")
        .unwrap();
    assert_eq!(m.health_bonus, 0);
    assert_eq!(m.attack_bonus, 0);
}
#[test]
fn wide_public_health_rebuilds_but_forged_increment_and_resource_excess_are_rejected() {
    let mut g = setup(10);
    let id = minion(&mut g, PlayerId::One, "CS2_182");
    g.pm(PlayerId::One).board[0].damage = 1;
    let mut e = vec![];
    for _ in 0..100 {
        g.effects(
            PlayerId::One,
            &[EffectOp::BuffDamagedMinion {
                attack: 3,
                health: 3,
            }],
            Some(InternalTarget::Minion(id)),
            false,
            None,
            &mut e,
        );
    }
    let v = g.observe(PlayerId::One);
    assert_eq!(
        (
            v.players[0].board[0].health,
            v.players[0].board[0].max_health
        ),
        (304, 305)
    );
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &v, hidden(&v))
            .unwrap()
            .observe(PlayerId::One),
        v
    );
    for max in [306, 100_001] {
        let mut bad = v.clone();
        bad.players[0].board[0].max_health = max;
        assert!(Game::from_hypothesis(g.content.clone(), &bad, hidden(&bad)).is_err());
    }
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v36".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
}

#[test]
fn missiles_reselect_buffed_body_alive_above_its_printed_health_damage_threshold() {
    for seed in 0..64 {
        let mut g = setup(seed);
        let id = minion(&mut g, PlayerId::One, "CS2_182");
        g.pm(PlayerId::One).board[0].damage = 1;
        cast(&mut g, id);
        g.pm(PlayerId::One).board[0].damage = 6;
        set_active(&mut g, PlayerId::Two);
        let h = g.handle(PlayerId::Two, id);
        let card = hand(&mut g, PlayerId::Two, "EX1_277");
        let t = apply(
            &mut g,
            PlayerId::Two,
            Action::PlayCard {
                card,
                target: None,
                position: None,
                choice: None,
            },
        );
        if t.events.iter().any(
            |e| matches!(e,PlayerEvent::Damaged{target:Target::Minion(target),..}if *target==h),
        ) {
            return;
        }
    }
    panic!("buffed live body excluded from missile pool");
}
#[test]
fn battle_rage_counts_damage_relative_to_buffed_health() {
    let mut g = setup(11);
    let id = minion(&mut g, PlayerId::One, "CS2_182");
    g.pm(PlayerId::One).board[0].damage = 1;
    cast(&mut g, id);
    let card = hand(&mut g, PlayerId::One, "EX1_392");
    let count = g.p(PlayerId::One).deck.len();
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).deck.len(), count - 1);
}
