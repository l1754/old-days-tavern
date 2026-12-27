use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_adjacent_taunt().unwrap());
    let classes = [Class::Mage; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = [
            "EX1_058", "EX1_058", "EX1_093", "EX1_093", "CS2_203", "CS2_203", "CS2_231", "CS2_231",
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
            seed: 4,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn add(g: &mut Game, p: PlayerId, id: &str) -> EntityId {
    let index = g.p(p).board.len();
    g.summon_token(p, &id.into(), index, &mut vec![]);
    g.refresh_handles();
    g.p(p).board[index].card.id
}
fn play(g: &mut Game, id: &str, position: u8) -> Transition {
    let card = hand(g, PlayerId::One, id);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(position),
            choice: None,
        },
    )
}
#[test]
fn sunfury_grants_only_direct_neighbors_ignores_target_protection_and_stealth_taunt_does_not_block()
{
    let mut g = setup();
    let left = add(&mut g, PlayerId::One, "NEW1_023");
    let right = add(&mut g, PlayerId::One, "EX1_017");
    let far = add(&mut g, PlayerId::One, "CS2_120");
    add(&mut g, PlayerId::Two, "CS2_124");
    let rng = g.state.rng.clone();
    let result = play(&mut g, "EX1_058", 1);
    assert_eq!(g.state.rng, rng);
    let board = &g.p(PlayerId::One).board;
    assert!(board[0].granted_taunt && board[2].granted_taunt);
    assert!(!board[1].granted_taunt && !board[3].granted_taunt);
    assert_eq!(board[0].card.id, left);
    assert_eq!(board[2].card.id, right);
    assert_eq!(board[3].card.id, far);
    assert!(board[2].stealth);
    assert_eq!(board[0].attack_bonus, 0);
    assert_eq!(board[0].health_bonus, 0);
    let gained: Vec<_> = result
        .events
        .iter()
        .filter_map(|e| {
            if let PlayerEvent::TauntGained { target, .. } = e {
                Some(*target)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        gained,
        vec![
            Target::Minion(g.handle(PlayerId::One, left)),
            Target::Minion(g.handle(PlayerId::One, right))
        ]
    );
    assert!(!result.events.iter().any(|e| matches!(
        e,
        PlayerEvent::AttackGained { .. } | PlayerEvent::Healed { .. } | PlayerEvent::Damaged { .. }
    )));
    set_active(&mut g, PlayerId::Two);
    let left_target = Target::Minion(g.handle(PlayerId::Two, left));
    let attacks: Vec<_> = g
        .legal_actions(PlayerId::Two)
        .into_iter()
        .filter_map(|a| {
            if let Action::Attack { defender, .. } = a.action {
                Some(defender)
            } else {
                None
            }
        })
        .collect();
    assert!(!attacks.is_empty());
    assert!(attacks.iter().all(|t| *t == left_target));
    let (_, i) = g.locate(left).unwrap();
    g.pm(PlayerId::One).board[i].damage = 2;
    g.checkpoint(&mut vec![]);
    g.refresh_handles();
    assert!(g.legal_actions(PlayerId::Two).iter().any(|a| matches!(
        a.action,
        Action::Attack {
            defender: Target::Hero(PlayerId::One),
            ..
        }
    )));
}
#[test]
fn argus_adds_permanent_stats_without_healing_or_resetting_damage_freeze_attacks_or_enrage() {
    let mut g = setup();
    let left = add(&mut g, PlayerId::One, "EX1_412");
    add(&mut g, PlayerId::One, "CS2_231");
    add(&mut g, PlayerId::One, "CS2_120");
    let m = &mut g.pm(PlayerId::One).board[0];
    m.damage = 1;
    m.frozen = true;
    m.attacks = 1;
    let before = g.minion_attack(&g.p(PlayerId::One).board[0]);
    let rng = g.state.rng.clone();
    let result = play(&mut g, "EX1_093", 1);
    assert_eq!(g.state.rng, rng);
    let m = &g.p(PlayerId::One).board[0];
    assert_eq!(m.card.id, left);
    assert_eq!(
        (m.damage, m.attacks, m.attack_bonus, m.health_bonus),
        (1, 1, 1, 1)
    );
    assert!(m.frozen && m.granted_taunt && g.minion_windfury(m));
    assert_eq!(g.minion_attack(m), before + 1);
    assert_eq!(g.minion_max_health(m), 4);
    assert!(!g.p(PlayerId::One).board[3].granted_taunt);
    assert!(!result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Healed { .. } | PlayerEvent::Damaged { .. })));
    g.pm(PlayerId::One).board[1].damage = 3;
    g.checkpoint(&mut vec![]);
    assert!(g.p(PlayerId::One).board[0].granted_taunt);
    assert_eq!(g.p(PlayerId::One).board[0].health_bonus, 1);
}
#[test]
fn adjacent_taunt_empty_edges_six_bodies_and_full_board_atomicity_and_old_profile() {
    for n in 0..=6 {
        let mut g = setup();
        for _ in 0..n {
            add(&mut g, PlayerId::One, "CS2_231");
        }
        play(&mut g, "EX1_058", 0);
        assert!(!g.p(PlayerId::One).board[0].granted_taunt);
        assert_eq!(
            g.p(PlayerId::One)
                .board
                .iter()
                .filter(|m| m.granted_taunt)
                .count(),
            usize::from(n > 0)
        );
    }
    let mut g = setup();
    for _ in 0..7 {
        add(&mut g, PlayerId::One, "CS2_231");
    }
    let card = hand(&mut g, PlayerId::One, "EX1_093");
    let before = g.full_information_digest();
    let rng = g.state.rng.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: None,
                    position: Some(3),
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    assert_eq!(g.state.rng, rng);
    let mut m = g.content.manifest().clone();
    m.ruleset_id = "tgt-slice-rules-v57".into();
    let c = ContentCatalog::checked_parts(m, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&c).is_none());
}
#[test]
fn silence_clears_grant_and_stats_and_silenced_minion_accepts_new_taunt() {
    let mut g = setup();
    let id = add(&mut g, PlayerId::One, "CS2_231");
    play(&mut g, "EX1_093", 1);
    g.pm(PlayerId::One).board[0].damage = 1;
    let owl = hand(&mut g, PlayerId::One, "CS2_203");
    let target = Target::Minion(g.handle(PlayerId::One, id));
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: owl,
            target: Some(target),
            position: Some(2),
            choice: None,
        },
    );
    let m = &g.p(PlayerId::One).board[0];
    assert!(m.silenced);
    assert!(!m.granted_taunt && !g.minion_taunt(m));
    assert_eq!((m.attack_bonus, m.health_bonus, m.damage), (0, 0, 0));
    play(&mut g, "EX1_058", 1);
    let m = &g.p(PlayerId::One).board[0];
    assert!(m.silenced && m.granted_taunt && g.minion_taunt(m));
    assert_eq!(m.health_bonus, 0);
}
#[test]
fn control_preserves_granted_taunt_stats_and_attack_history_transform_or_revive_resets_enchantments(
) {
    for revive in [false, true] {
        let mut g = setup();
        let id = add(&mut g, PlayerId::One, "CS2_231");
        play(&mut g, "EX1_093", 1);
        g.pm(PlayerId::One).board[0].damage = 1;
        g.pm(PlayerId::One).board[0].attacks = 1;
        g.pm(PlayerId::One).board[1].damage = 3;
        g.checkpoint(&mut vec![]);
        g.take_control(PlayerId::Two, &mut vec![]);
        let m = &g.p(PlayerId::Two).board[0];
        assert_eq!(m.card.id, id);
        assert!(m.granted_taunt && m.control_changed_this_turn);
        assert_eq!(
            (m.attack_bonus, m.health_bonus, m.damage, m.attacks),
            (1, 1, 1, 1)
        );
        if revive {
            g.pm(PlayerId::Two).board[0].damage = 2;
            g.checkpoint(&mut vec![]);
            g.summon_died_this_turn(PlayerId::Two, &mut vec![]);
        } else {
            g.transform_minion(InternalTarget::Minion(id), &"CS2_tk1".into(), &mut vec![]);
        }
        let m = &g.p(PlayerId::Two).board[0];
        assert_ne!(m.card.id, id);
        assert!(!m.granted_taunt);
        assert_eq!((m.attack_bonus, m.health_bonus, m.damage), (0, 0, 0));
        assert_eq!(m.control_changed_this_turn, !revive);
        assert_eq!(m.attacks, if revive { 0 } else { 1 });
    }
}
#[test]
fn summoned_or_transformed_sources_do_not_trigger_and_repeated_taunt_is_not_a_fake_gain() {
    let mut g = setup();
    let id = add(&mut g, PlayerId::One, "CS2_231");
    add(&mut g, PlayerId::One, "EX1_058");
    add(&mut g, PlayerId::One, "CS2_231");
    assert!(g.p(PlayerId::One).board.iter().all(|m| !m.granted_taunt));
    let source = g.p(PlayerId::One).board[1].card.id;
    g.transform_minion(
        InternalTarget::Minion(source),
        &"EX1_093".into(),
        &mut vec![],
    );
    assert!(!g.p(PlayerId::One).board[0].granted_taunt);
    g.effects_from(
        PlayerId::One,
        &[EffectOp::GrantAdjacentTaunt { stats: 0 }],
        None,
        false,
        Some(id),
        None,
        &mut vec![],
    );
    let mut events = vec![];
    g.effects_from(
        PlayerId::One,
        &[EffectOp::GrantAdjacentTaunt { stats: 0 }],
        None,
        false,
        Some(id),
        None,
        &mut events,
    );
    assert!(!events.iter().any(|e| matches!(e, Event::TauntGained(..))));
}

#[test]
fn warden_reuses_native_taunt_seven_health_retaliation_and_silence_for_both_eras() {
    for catalog in [
        game_content::classic_warden().unwrap(),
        game_content::tgt_warden().unwrap(),
    ] {
        let content = Arc::new(catalog);
        let classes = [Class::Mage; 2];
        let decks = classes.map(|class| {
            let mut d: Vec<CardId> = vec!["EX1_396".into(), "EX1_396".into()];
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
        let result = play(&mut g, "EX1_396", 0);
        assert!(!result
            .events
            .iter()
            .any(|e| matches!(e, PlayerEvent::TauntGained { .. })));
        let id = g.p(PlayerId::One).board[0].card.id;
        assert_eq!(g.minion_max_health(&g.p(PlayerId::One).board[0]), 7);
        assert!(g.minion_taunt(&g.p(PlayerId::One).board[0]));
        assert!(!g.p(PlayerId::One).board[0].granted_taunt);
        let attacker = add(&mut g, PlayerId::Two, "CS2_124");
        set_active(&mut g, PlayerId::Two);
        assert!(!g.legal_actions(PlayerId::Two).iter().any(|a| matches!(
            a.action,
            Action::Attack {
                defender: Target::Hero(PlayerId::One),
                ..
            }
        )));
        let a = Target::Minion(g.handle(PlayerId::Two, attacker));
        let d = Target::Minion(g.handle(PlayerId::Two, id));
        apply(
            &mut g,
            PlayerId::Two,
            Action::Attack {
                attacker: a,
                defender: d,
            },
        );
        assert!(g.p(PlayerId::Two).board.is_empty());
        assert_eq!(g.p(PlayerId::One).board[0].damage, 3);
        g.effects(
            PlayerId::Two,
            &[EffectOp::Silence],
            Some(InternalTarget::Minion(id)),
            false,
            None,
            &mut vec![],
        );
        g.checkpoint(&mut vec![]);
        assert!(!g.minion_taunt(&g.p(PlayerId::One).board[0]));
        assert_eq!(g.minion_max_health(&g.p(PlayerId::One).board[0]), 7);
    }
}
