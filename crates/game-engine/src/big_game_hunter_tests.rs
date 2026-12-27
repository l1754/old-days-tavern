use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_big_game_hunter().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = [
            "EX1_005", "EX1_005", "EX1_067", "CS2_200", "EX1_561", "EX1_414", "EX1_110", "CS2_161",
            "NEW1_023",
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
    let card = hand(g, PlayerId::One, "EX1_005");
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
    let card = hand(g, PlayerId::One, "EX1_005");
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
fn no_eligible_body_can_be_played_but_six_attack_is_not_an_eligible_target() {
    let mut g = setup(1);
    let id = minion(&mut g, PlayerId::Two, "CS2_200");
    let (card, targets) = choices(&mut g);
    assert_eq!(targets, vec![None]);
    let before = g.full_information_digest();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: Some(Target::Minion(g.handle(PlayerId::One, id))),
                    position: Some(0),
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(before, g.full_information_digest());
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
    assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "EX1_005");
    assert_eq!(g.p(PlayerId::Two).board.len(), 1);
}
#[test]
fn permanent_attack_seven_includes_both_sides_and_forces_target_atomically() {
    for owner in PlayerId::ALL {
        let mut g = setup(2);
        minion(&mut g, owner, "CS2_200");
        g.pm(owner).board[0].attack_bonus = 1;
        let (card, targets) = choices(&mut g);
        assert_eq!(targets.len(), 1);
        assert!(matches!(targets[0], Some(Target::Minion(_))));
        for target in [None, Some(Target::Hero(PlayerId::Two))] {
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
        assert!(!g.p(owner).board.iter().any(|m| m.card.card.0 == "CS2_200"));
    }
}
#[test]
fn enrage_and_silence_recompute_the_dynamic_threshold() {
    let mut g = setup(3);
    let id = minion(&mut g, PlayerId::Two, "EX1_414");
    assert_eq!(choices(&mut g).1, vec![None]);
    g.pm(PlayerId::Two).board[0].damage = 1;
    let (_, targets) = choices(&mut g);
    assert_eq!(
        targets,
        vec![Some(Target::Minion(g.handle(PlayerId::One, id)))]
    );
    let mut events = vec![];
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut events,
    );
    assert_eq!(choices(&mut g).1, vec![None]);
}
#[test]
fn enemy_stealth_blocks_targeting_but_friendly_stealth_and_elusive_do_not() {
    for owner in PlayerId::ALL {
        let mut g = setup(4);
        let id = minion(&mut g, owner, "CS2_161");
        let (_, targets) = choices(&mut g);
        assert_eq!(
            targets,
            if owner == PlayerId::One {
                vec![Some(Target::Minion(g.handle(PlayerId::One, id)))]
            } else {
                vec![None]
            }
        );
    }
    let mut g = setup(5);
    let id = minion(&mut g, PlayerId::Two, "NEW1_023");
    g.pm(PlayerId::Two).board[0].attack_bonus = 4;
    assert_eq!(
        choices(&mut g).1,
        vec![Some(Target::Minion(g.handle(PlayerId::One, id)))]
    );
}
#[test]
fn destroy_ignores_shield_does_not_fake_damage_and_deathrattle_uses_checkpoint() {
    let mut g = setup(6);
    let id = minion(&mut g, PlayerId::Two, "EX1_067");
    g.pm(PlayerId::Two).board[0].attack_bonus = 4;
    let target = Target::Minion(g.handle(PlayerId::One, id));
    let t = play(&mut g, Some(target));
    assert!(g.p(PlayerId::Two).board.is_empty());
    assert!(!t.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Damaged { .. } | PlayerEvent::ShieldLost { .. }
    )));
    let mut g = setup(7);
    let id = minion(&mut g, PlayerId::Two, "EX1_110");
    g.pm(PlayerId::Two).board[0].attack_bonus = 3;
    g.pm(PlayerId::Two).board[0].health_bonus = 3;
    let target = Target::Minion(g.handle(PlayerId::One, id));
    play(&mut g, Some(target));
    assert_eq!(g.p(PlayerId::Two).board.len(), 1);
    assert_eq!(g.p(PlayerId::Two).board[0].card.card.0, "EX1_110t");
}
#[test]
fn random_body_does_not_cast_battlecry_and_old_profile_rejects_new_primitive() {
    for seed in 0..128 {
        let mut g = setup(seed);
        minion(&mut g, PlayerId::Two, "EX1_561");
        let mut events = vec![];
        g.summon_random(PlayerId::One, Some(3), None, 0, &mut events);
        if g.p(PlayerId::One).board[0].card.card.0 == "EX1_005" {
            assert_eq!(g.p(PlayerId::Two).board.len(), 1);
            break;
        }
        assert!(seed < 127, "new hunter body was never selected");
    }
    let g = setup(8);
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v39".into();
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
