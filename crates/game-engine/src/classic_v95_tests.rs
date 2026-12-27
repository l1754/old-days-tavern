use super::classic_v94_tests::{action, fixture};
use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup(version: u8) -> Game {
    let (catalog, release) = match version {
        29 => (
            game_content::classic_classes_v29().unwrap(),
            "classic-4944-classes-v29",
        ),
        30 => (
            game_content::classic_classes_v30().unwrap(),
            "classic-4944-classes-v30",
        ),
        31 => (
            game_content::classic_classes_v31().unwrap(),
            "classic-4944-classes-v31",
        ),
        32 => (
            game_content::classic_classes_v32().unwrap(),
            "classic-4944-classes-v32",
        ),
        _ => unreachable!(),
    };
    let mut g = Game::new(
        Arc::new(catalog),
        GameConfig {
            seed: 32,
            classes: [Class::Druid, Class::Warrior],
            decks: [
                game_content::fixed_deck_for(release, Class::Druid).unwrap(),
                game_content::fixed_deck_for(release, Class::Warrior).unwrap(),
            ],
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}

#[test]
fn v95_cat_has_immediate_legal_attack_and_bear_blocks_non_taunt_targets() {
    for (choice, form, health, taunt) in [
        ("EX1_165a", "EX1_165t1", 4, false),
        ("EX1_165b", "EX1_165t2", 6, true),
    ] {
        let mut g = setup(32);
        let card = hand(&mut g, PlayerId::One, "EX1_165");
        let entity = g.resolve(PlayerId::One, card).unwrap();
        apply(&mut g, PlayerId::One, action(card, Some(choice), 0));
        let body = &g.p(PlayerId::One).board[0];
        assert_eq!(body.card.id, entity);
        assert_eq!(body.card.card.0, form);
        assert_eq!(g.minion_max_health(body), health);
        assert_eq!(g.minion_taunt(body), taunt);
        let view = g.observe(PlayerId::One);
        assert_eq!(
            (
                view.players[0].board[0].can_attack,
                view.players[0].board[0].taunt
            ),
            (!taunt, taunt)
        );
        let attack = Action::Attack {
            attacker: Target::Minion(g.handle(PlayerId::One, entity)),
            defender: Target::Hero(PlayerId::Two),
        };
        assert_eq!(
            g.legal_actions(PlayerId::One)
                .iter()
                .any(|a| a.action == attack),
            !taunt
        );
        if !taunt {
            apply(&mut g, PlayerId::One, attack.clone());
            assert_eq!(
                g.validate_action(PlayerId::One, &attack),
                Err(RuleError::InvalidAction)
            );
        } else {
            let attacker = fixture(&mut g, PlayerId::Two, "CS2_231");
            set_active(&mut g, PlayerId::Two);
            let hero = Action::Attack {
                attacker: Target::Minion(g.handle(PlayerId::Two, attacker)),
                defender: Target::Hero(PlayerId::One),
            };
            assert_eq!(
                g.validate_action(PlayerId::Two, &hero),
                Err(RuleError::InvalidAction)
            );
            assert!(g.legal_actions(PlayerId::Two).iter().any(|a| a.action
                == Action::Attack {
                    attacker: Target::Minion(g.handle(PlayerId::Two, attacker)),
                    defender: Target::Minion(g.handle(PlayerId::Two, entity))
                }));
        }
        let id = g.p(PlayerId::One).board[0].card.id;
        g.effects(
            PlayerId::One,
            &[EffectOp::Silence],
            Some(InternalTarget::Minion(id)),
            false,
            None,
            &mut vec![],
        );
        assert!(!g.minion_taunt(&g.p(PlayerId::One).board[0]));
        assert!(!g.minion_charge(PlayerId::One, &g.p(PlayerId::One).board[0]));
    }
}

#[test]
fn v95_cenarius_flanks_parent_at_every_position_and_capacity() {
    let fillers = [
        "CS2_231", "CS2_168", "CS1_042", "CS2_171", "CS2_172", "CS2_120",
    ];
    for occupied in [0, 1, 2, 3, 4, 5, 6] {
        for at in 0..=occupied {
            let mut g = setup(32);
            let prior: Vec<_> = fillers
                .iter()
                .take(occupied)
                .map(|id| fixture(&mut g, PlayerId::One, id))
                .collect();
            let card = hand(&mut g, PlayerId::One, "EX1_573");
            let parent = g.resolve(PlayerId::One, card).unwrap();
            apply(
                &mut g,
                PlayerId::One,
                action(card, Some("EX1_573b"), at as u8),
            );
            let board = &g.p(PlayerId::One).board;
            let open = (6 - occupied).min(2);
            assert_eq!(board.len(), occupied + 1 + open);
            let actual: Vec<_> = board
                .iter()
                .map(|m| m.card.id)
                .filter(|id| *id == parent || prior.contains(id))
                .collect();
            let mut expected = prior.clone();
            expected.insert(at, parent);
            assert_eq!(actual, expected, "old relative order retained");
            let position = board.iter().position(|m| m.card.id == parent).unwrap();
            assert_eq!(position, at + usize::from(open > 0));
            if open > 0 {
                let left = &board[position - 1];
                assert_eq!(left.card.card.0, "EX1_573t");
                assert!(g.minion_taunt(left));
                assert!(!g.ready(PlayerId::One, left));
            }
            if open > 1 {
                let right = &board[position + 1];
                assert_eq!(right.card.card.0, "EX1_573t");
                assert!(g.minion_taunt(right));
            }
            assert_eq!(
                board.iter().filter(|m| m.card.card.0 == "EX1_573t").count(),
                open
            );
            assert!(board.len() <= 7);
        }
    }
}

#[test]
fn old_rulesets_retain_form_and_right_only_treant_behavior() {
    for version in [29, 30, 31] {
        let mut g = setup(version);
        let card = hand(&mut g, PlayerId::One, "EX1_165");
        apply(&mut g, PlayerId::One, action(card, Some("EX1_165b"), 0));
        let body = &g.p(PlayerId::One).board[0];
        assert_eq!(
            body.card.card.0,
            if version == 29 {
                "EX1_165t2"
            } else {
                "EX1_165"
            }
        );
        assert_eq!(g.minion_taunt(body), version == 29);
    }
    let mut g = setup(31);
    fixture(&mut g, PlayerId::One, "CS2_231");
    let card = hand(&mut g, PlayerId::One, "EX1_573");
    apply(&mut g, PlayerId::One, action(card, Some("EX1_573b"), 1));
    let ids: Vec<_> = g
        .p(PlayerId::One)
        .board
        .iter()
        .map(|m| m.card.card.0.as_str())
        .collect();
    assert_eq!(ids, ["CS2_231", "EX1_573", "EX1_573t", "EX1_573t"]);
}

#[test]
fn v95_non_cenarius_summons_keep_right_placement_and_opponent_hand_stays_hidden() {
    let mut g = setup(32);
    fixture(&mut g, PlayerId::One, "CS2_231");
    let other = fixture(&mut g, PlayerId::One, "CS2_168");
    fixture(&mut g, PlayerId::One, "CS1_042");
    g.effects_from(
        PlayerId::One,
        &[EffectOp::SummonToken {
            card: "EX1_573t".into(),
            count: 2,
        }],
        None,
        false,
        Some(other),
        None,
        &mut vec![],
    );
    let ids: Vec<_> = g
        .p(PlayerId::One)
        .board
        .iter()
        .map(|m| m.card.card.0.as_str())
        .collect();
    assert_eq!(
        ids,
        ["CS2_231", "CS2_168", "EX1_573t", "EX1_573t", "CS1_042"]
    );
    let index = g
        .p(PlayerId::Two)
        .deck
        .iter()
        .position(|c| g.def(&c.card).class == Class::Warrior)
        .unwrap();
    let private = g.pm(PlayerId::Two).deck.remove(index);
    let private_id = private.card.0.clone();
    g.pm(PlayerId::Two).hand.push(private);
    g.refresh_handles();
    let observation = g.observe(PlayerId::One);
    assert_eq!(
        observation.players[1].hand_count,
        g.p(PlayerId::Two).hand.len()
    );
    let json = serde_json::to_string(&observation).unwrap();
    assert!(
        !json.contains(&private_id),
        "opponent card identity is private"
    );
    assert!(!json.contains("\"seed\"") && !json.contains("\"rng_state\""));
}

#[test]
fn unchanged_v29_v31_replay_openings_remain_deterministic() {
    for version in [29, 30, 31] {
        let (catalog, release) = match version {
            29 => (
                game_content::classic_classes_v29().unwrap(),
                "classic-4944-classes-v29",
            ),
            30 => (
                game_content::classic_classes_v30().unwrap(),
                "classic-4944-classes-v30",
            ),
            _ => (
                game_content::classic_classes_v31().unwrap(),
                "classic-4944-classes-v31",
            ),
        };
        let content = Arc::new(catalog);
        let config = GameConfig {
            seed: 32,
            classes: [Class::Druid, Class::Warrior],
            decks: [
                game_content::fixed_deck_for(release, Class::Druid).unwrap(),
                game_content::fixed_deck_for(release, Class::Warrior).unwrap(),
            ],
        };
        let mut game = Game::new(content.clone(), config.clone()).unwrap();
        let mut replay = FullReplay::new(&game, config).unwrap();
        for player in PlayerId::ALL {
            replay
                .apply_and_record(&mut game, player, Action::Mulligan { cards: vec![] })
                .unwrap();
        }
        let actor = game.state.active;
        replay
            .apply_and_record(&mut game, actor, Action::EndTurn)
            .unwrap();
        assert_eq!(
            replay.replay(content).unwrap().full_information_digest(),
            game.full_information_digest()
        );
    }
}
