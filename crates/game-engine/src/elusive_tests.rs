use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::naxx_slice().unwrap());
    let classes = [Class::Mage, Class::Mage];
    let mut deck =
        game_content::fixed_deck_for(&content.identity().release_id, Class::Mage).unwrap();
    for id in &mut deck {
        if id.0 == "EX1_010" {
            *id = "CS2_189".into();
        } else if id.0 == "EX1_017" {
            *id = "CS2_117".into();
        }
    }
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 6284,
            classes,
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

#[test]
fn spells_and_powers_cannot_target_either_side_but_attacks_and_battlecries_can() {
    for owner in PlayerId::ALL {
        for id in ["NEW1_023", "FP1_008"] {
            let mut g = setup();
            let entity = minion(&mut g, owner, id);
            let target = Target::Minion(g.handle(PlayerId::One, entity));
            let fireball = hand(&mut g, PlayerId::One, "CS2_029");
            let archer = hand(&mut g, PlayerId::One, "CS2_189");
            let actions = g.legal_actions(PlayerId::One);
            assert!(g.observe(PlayerId::One).players[owner.index()].board[0].elusive);
            assert!(actions.iter().any(|a| matches!(a.action, Action::PlayCard { card, target: Some(t), .. } if card == archer && t == target)));
            assert!(actions.iter().any(|a| a.action
                == Action::UseHeroPower {
                    target: Some(Target::Hero(owner))
                }));
            for action in [
                Action::UseHeroPower {
                    target: Some(target),
                },
                Action::PlayCard {
                    card: fireball,
                    target: Some(target),
                    position: None,
                    choice: None,
                },
            ] {
                assert!(!actions.iter().any(|a| a.action == action));
                let before = g.full_information_digest();
                let rng = g.state.rng.clone();
                assert!(g
                    .apply(
                        PlayerId::One,
                        ActionRequest {
                            expected_revision: g.revision(),
                            action
                        }
                    )
                    .is_err());
                assert_eq!(g.full_information_digest(), before);
                assert_eq!(g.state.rng, rng);
            }
            let attacker_owner = owner.other();
            let attacker_id = minion(&mut g, attacker_owner, "NEW1_041");
            set_active(&mut g, attacker_owner);
            let action = Action::Attack {
                attacker: Target::Minion(g.handle(attacker_owner, attacker_id)),
                defender: Target::Minion(g.handle(attacker_owner, entity)),
            };
            assert!(g
                .legal_actions(attacker_owner)
                .iter()
                .any(|a| a.action == action));
            let result = apply(&mut g, attacker_owner, action);
            assert!(result
                .events
                .iter()
                .any(|e| matches!(e, PlayerEvent::Damaged { .. })));
        }
    }
}

#[test]
fn damage_heal_and_silence_battlecries_work_then_silence_allows_magic_targets() {
    let mut g = setup();
    let p = PlayerId::One;
    let entity = minion(&mut g, p.other(), "FP1_008");
    let target = Target::Minion(g.handle(p, entity));
    let archer = hand(&mut g, p, "CS2_189");
    apply(
        &mut g,
        p,
        Action::PlayCard {
            card: archer,
            target: Some(target),
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.observe(p).players[1].board[0].health, 5);
    let healer = hand(&mut g, p, "CS2_117");
    apply(
        &mut g,
        p,
        Action::PlayCard {
            card: healer,
            target: Some(target),
            position: Some(0),
            choice: None,
        },
    );
    let knight = &g.observe(p).players[1].board[0];
    assert_eq!(knight.health, 6);
    assert!(knight.elusive);
    let owl = hand(&mut g, p, "CS2_203");
    apply(
        &mut g,
        p,
        Action::PlayCard {
            card: owl,
            target: Some(target),
            position: Some(0),
            choice: None,
        },
    );
    let knight = &g.observe(p).players[1].board[0];
    assert!(knight.silenced && !knight.elusive);
    assert_eq!(knight.health, 6);
    let fireball = hand(&mut g, p, "CS2_029");
    assert!(g.legal_actions(p).iter().any(|a| matches!(a.action, Action::PlayCard { card, target: Some(t), .. } if card == fireball && t == target)));
    apply(
        &mut g,
        p,
        Action::UseHeroPower {
            target: Some(target),
        },
    );
    assert_eq!(g.observe(p).players[1].board[0].health, 5);
}

#[test]
fn area_damage_and_freeze_ignore_direct_target_protection() {
    let mut g = setup();
    let p = PlayerId::One;
    minion(&mut g, p, "NEW1_023");
    minion(&mut g, p.other(), "NEW1_023");
    minion(&mut g, p.other(), "FP1_008");
    let blizzard = hand(&mut g, p, "CS2_028");
    apply(
        &mut g,
        p,
        Action::PlayCard {
            card: blizzard,
            target: None,
            position: None,
            choice: None,
        },
    );
    let view = g.observe(p);
    assert_eq!(view.players[0].board[0].health, 2);
    assert!(!view.players[0].board[0].frozen);
    assert_eq!(view.players[1].board.len(), 1);
    let knight = &view.players[1].board[0];
    assert_eq!(knight.health, 4);
    assert!(knight.elusive && knight.frozen);
}

fn guessed(view: &PlayerObservation) -> HiddenHypothesis {
    HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[view.viewer.other().index()].hand_count],

        simulation_seed: 7,
    }
}

#[test]
fn hypotheses_preserve_protection_reject_forgery_and_old_rules_reject_new_keyword() {
    let mut g = setup();
    minion(&mut g, PlayerId::One, "NEW1_023");
    minion(&mut g, PlayerId::Two, "FP1_008");
    let view = g.observe(PlayerId::One);
    let simulation = Game::from_hypothesis(g.content.clone(), &view, guessed(&view)).unwrap();
    assert_eq!(simulation.observe(PlayerId::One), view);
    for owner in PlayerId::ALL {
        let mut forged = view.clone();
        forged.players[owner.index()].board[0].elusive = false;
        assert!(Game::from_hypothesis(g.content.clone(), &forged, guessed(&forged)).is_err());
    }
    for rules in [
        RULESET,
        BATCH_RULESET,
        SHIELD_RULESET,
        FREEZE_RULESET,
        SILENCE_RULESET,
        WINDFURY_RULESET,
        STEALTH_RULESET,
        SPELL_DAMAGE_RULESET,
        RANDOM_DESTROY_RULESET,
        GVG_RULESET,
        TGT_RULESET,
        "naxx-slice-rules-v2",
    ] {
        let mut manifest = g.content.manifest().clone();
        manifest.ruleset_id = rules.into();
        let content =
            ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "test".into())
                .unwrap();
        assert_eq!(semantics_for(&content), None);
    }
    let owl = hand(&mut g, PlayerId::One, "CS2_203");
    let target = Target::Minion(g.observe(PlayerId::One).players[0].board[0].handle);
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: owl,
            target: Some(target),
            position: Some(1),
            choice: None,
        },
    );
    let silenced = g.observe(PlayerId::One);
    assert!(silenced.players[0].board[0].silenced && !silenced.players[0].board[0].elusive);
    let simulation =
        Game::from_hypothesis(g.content.clone(), &silenced, guessed(&silenced)).unwrap();
    assert_eq!(simulation.observe(PlayerId::One), silenced);
    let mut forged = silenced.clone();
    forged.players[0].board[0].elusive = true;
    assert!(Game::from_hypothesis(g.content.clone(), &forged, guessed(&forged)).is_err());
}
