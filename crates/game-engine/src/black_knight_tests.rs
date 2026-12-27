use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_black_knight().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = [
            "EX1_002", "EX1_032", "GVG_091", "FP1_012", "CS2_179", "CS2_200", "EX1_067",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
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
fn choices(g: &mut Game) -> (EntityHandle, Vec<Option<Target>>) {
    let card = hand(g, PlayerId::One, "EX1_002");
    let mut targets: Vec<_> = g
        .legal_actions(PlayerId::One)
        .iter()
        .filter_map(|a| {
            if let Action::PlayCard {
                card: c, target, ..
            } = a.action
            {
                (c == card).then_some(target)
            } else {
                None
            }
        })
        .collect();
    targets.dedup();
    (card, targets)
}
fn play(g: &mut Game, target: Option<Target>) -> Transition {
    let card = hand(g, PlayerId::One, "EX1_002");
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: Some(0),
            choice: None,
        },
    )
}
#[test]
fn own_taunt_and_enemy_non_taunt_allow_empty_battlecry() {
    let mut g = setup(1);
    minion(&mut g, PlayerId::One, "CS2_179");
    minion(&mut g, PlayerId::Two, "CS2_200");
    assert_eq!(choices(&mut g).1, vec![None]);
    play(&mut g, None);
    assert_eq!(g.p(PlayerId::One).board.len(), 2);
    assert_eq!(g.p(PlayerId::Two).board.len(), 1);
}
#[test]
fn enemy_taunt_requires_that_target_and_all_other_actions_fail_atomically() {
    let mut g = setup(2);
    let own = minion(&mut g, PlayerId::One, "CS2_179");
    let other = minion(&mut g, PlayerId::Two, "CS2_200");
    let enemy = minion(&mut g, PlayerId::Two, "CS2_179");
    let (card, targets) = choices(&mut g);
    assert_eq!(
        targets,
        vec![Some(Target::Minion(g.handle(PlayerId::One, enemy)))]
    );
    for target in [
        None,
        Some(Target::Hero(PlayerId::Two)),
        Some(Target::Minion(g.handle(PlayerId::One, own))),
        Some(Target::Minion(g.handle(PlayerId::One, other))),
    ] {
        let before = g.full_information_digest();
        assert!(g
            .apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: Action::PlayCard {
                        card,
                        target,
                        position: Some(0),
                        choice: None,
                    }
                }
            )
            .is_err());
        assert_eq!(before, g.full_information_digest());
    }
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: targets[0],
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::Two).board.len(), 1);
}
#[test]
fn silence_updates_taunt_observation_attack_and_battlecry_choices_together() {
    let mut g = setup(3);
    let enemy = minion(&mut g, PlayerId::Two, "CS2_179");
    let attacker = minion(&mut g, PlayerId::One, "EX1_067");
    assert!(g.observe(PlayerId::One).players[1].board[0].taunt);
    assert!(!choices(&mut g).1.contains(&None));
    let mut events = vec![];
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(enemy)),
        false,
        None,
        &mut events,
    );
    assert!(!g.observe(PlayerId::One).players[1].board[0].taunt);
    assert_eq!(choices(&mut g).1, vec![None]);
    assert!(g.legal_actions(PlayerId::One).iter().any(|a|matches!(a.action,Action::Attack{attacker:Target::Minion(h),defender:Target::Hero(PlayerId::Two)}if h==g.handle(PlayerId::One,attacker))));
}
#[test]
fn minion_battlecry_ignores_elusive_and_shield_and_preserves_belcher_deathrattle() {
    for id in ["GVG_091", "EX1_032", "FP1_012"] {
        let mut g = setup(4);
        let enemy = minion(&mut g, PlayerId::Two, id);
        let target = Some(Target::Minion(g.handle(PlayerId::One, enemy)));
        assert_eq!(choices(&mut g).1, vec![target]);
        let t = play(&mut g, target);
        assert!(!t.events.iter().any(|e| matches!(
            e,
            PlayerEvent::Damaged { .. } | PlayerEvent::ShieldLost { .. }
        )));
        if id == "FP1_012" {
            assert_eq!(g.p(PlayerId::Two).board.len(), 1);
            assert_eq!(g.p(PlayerId::Two).board[0].card.card.0, "FP1_012t");
        } else {
            assert!(g.p(PlayerId::Two).board.is_empty());
        }
    }
}
#[test]
fn synthetic_stealth_taunt_enemy_is_not_a_target_even_though_it_has_taunt() {
    let mut g = setup(5);
    let mut cards = g.content.cards().clone();
    cards
        .get_mut(&"CS2_179".into())
        .unwrap()
        .keywords
        .push(Keyword::Stealth);
    g.content = Arc::new(
        ContentCatalog::checked_parts(
            g.content.manifest().clone(),
            cards,
            "synthetic-stealth-taunt".into(),
        )
        .unwrap(),
    );
    minion(&mut g, PlayerId::Two, "CS2_179");
    assert_eq!(choices(&mut g).1, vec![None]);
}
#[test]
fn generated_body_skips_battlecry_legendary_limit_and_old_profile_are_checked() {
    let mut found = false;
    for seed in 0..128 {
        let mut g = setup(seed);
        minion(&mut g, PlayerId::Two, "CS2_179");
        let mut events = vec![];
        g.summon_random(PlayerId::One, Some(6), None, 0, &mut events);
        if g.p(PlayerId::One).board[0].card.card.0 == "EX1_002" {
            assert_eq!(g.p(PlayerId::Two).board.len(), 1);
            found = true;
            break;
        }
    }
    assert!(found);
    let g = setup(6);
    for class in [Class::Mage, Class::Warrior] {
        assert_eq!(
            deck_rules(&g.content, class)
                .unwrap()
                .choices
                .iter()
                .find(|c| c.card_id.0 == "EX1_002")
                .unwrap()
                .max_copies,
            1
        );
    }
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v40".into();
    let bad = Arc::new(
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "bad".into()).unwrap(),
    );
    assert!(matches!(
        Game::new(
            bad,
            GameConfig {
                seed: 1,
                classes: [Class::Warrior; 2],
                decks: [vec![], vec![]]
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
}
