use super::tests::{apply, assert_invariants, begin, hand, minion, set_active};
use super::*;

fn setup(extra: Option<&str>) -> Game {
    let content = Arc::new(game_content::classic_freeze().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let mut decks = classes
        .map(|class| game_content::fixed_deck_for(&content.identity().release_id, class).unwrap());
    if let Some(id) = extra {
        for deck in &mut decks {
            if !deck.contains(&id.into()) {
                deck[0] = id.into();
            }
        }
    }
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 4944,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    game
}
fn play(game: &mut Game, actor: PlayerId, id: &str, target: Option<Target>) -> Transition {
    let card = hand(game, actor, id);
    apply(
        game,
        actor,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    )
}

#[test]
fn frostbolt_freezes_through_shield_but_not_after_lethal_damage() {
    let mut game = setup(None);
    let actor = PlayerId::One;
    let enemy = actor.other();
    set_active(&mut game, actor);
    let shield = minion(&mut game, enemy, "EX1_008");
    let target = Target::Minion(game.handle(actor, shield));
    let result = play(&mut game, actor, "CS2_024", Some(target));
    assert!(result.events.contains(&PlayerEvent::ShieldLost {
        target,
        target_card: Some("EX1_008".into()),
        amount: Some(3)
    }));
    assert!(result.events.contains(&PlayerEvent::Frozen {
        target,
        target_card: Some("EX1_008".into())
    }));
    assert!(!result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { .. })));
    assert_eq!(game.p(enemy).board[0].damage, 0);
    assert!(game.p(enemy).board[0].frozen);
    let weak = minion(&mut game, enemy, "CS2_173");
    let target = Target::Minion(game.handle(actor, weak));
    let result = play(&mut game, actor, "CS2_024", Some(target));
    assert!(game.locate(weak).is_none());
    assert!(!result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Frozen { .. })));
    assert_invariants(&game);

    let mut game = setup(None);
    set_active(&mut game, actor);
    game.pm(enemy).armor = 5;
    play(&mut game, actor, "CS2_024", Some(Target::Hero(enemy)));
    assert_eq!((game.p(enemy).health, game.p(enemy).armor), (30, 2));
    assert!(
        game.p(enemy).frozen,
        "armor absorbing damage does not cancel Frostbolt's explicit Freeze"
    );
}

#[test]
fn nova_and_blizzard_scope_and_batch_order_preserve_friendly_characters() {
    let mut game = setup(None);
    let actor = PlayerId::One;
    let enemy = actor.other();
    set_active(&mut game, actor);
    minion(&mut game, actor, "EX1_008");
    minion(&mut game, enemy, "EX1_008");
    minion(&mut game, enemy, "CS2_173");
    let result = play(&mut game, actor, "CS2_028", None);
    assert_eq!(game.p(enemy).board.len(), 1);
    assert!(game.p(enemy).board[0].frozen && !game.p(enemy).board[0].divine_shield);
    assert!(!game.p(actor).board[0].frozen && game.p(actor).board[0].divine_shield);
    assert!(!game.p(actor).frozen && !game.p(enemy).frozen);
    let death = result
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Died { .. }))
        .unwrap();
    let freeze = result
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Frozen { .. }))
        .unwrap();
    assert!(death < freeze);
    let result = play(&mut game, actor, "CS2_026", None);
    assert!(
        !result
            .events
            .iter()
            .any(|e| matches!(e, PlayerEvent::Frozen { .. })),
        "re-freezing is idempotent"
    );
    let before = game.state.clone();
    let card = hand(&mut game, actor, "CS2_026");
    let before_invalid = game.state.clone();
    assert!(game
        .apply(
            actor,
            ActionRequest {
                expected_revision: game.revision(),
                action: Action::PlayCard {
                    card,
                    target: Some(Target::Hero(enemy)),
                    position: None,
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(game.state, before_invalid);
    assert_eq!(game.state.rng, before.rng);
    assert_invariants(&game);
    let mut empty = setup(None);
    set_active(&mut empty, actor);
    let result = play(&mut empty, actor, "CS2_026", None);
    assert_eq!(empty.p(actor).mana, 7);
    assert!(!result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Frozen { .. })));
}

#[test]
fn legacy_thaw_reference_uses_owner_and_attack_counter_including_fresh_minions() {
    for owner in PlayerId::ALL {
        for id in ["EX1_008", "CS2_213", "EX1_405"] {
            for fresh in [false, true] {
                for attacks in [0, 1] {
                    let mut game = setup(Some(id));
                    set_active(&mut game, owner);
                    let def = game.def(&id.into()).clone();
                    if attacks > 0
                        && (def.attack == 0 || (fresh && !def.keywords.contains(&Keyword::Charge)))
                    {
                        continue;
                    }
                    let entity = minion(&mut game, owner, id);
                    let turn = game.state.turn;
                    let body = &mut game.pm(owner).board[0];
                    body.attacks = attacks;
                    body.summoned_turn = if fresh { turn } else { 0 };
                    let mut events = vec![];
                    game.freeze(InternalTarget::Minion(entity), &mut events);
                    game.freeze(InternalTarget::Minion(entity), &mut events);
                    assert_eq!(events.len(), 1);
                    let result = apply(&mut game, owner, Action::EndTurn);
                    assert_eq!(game.p(owner).board[0].frozen, attacks > 0);
                    assert_eq!(
                        result
                            .events
                            .iter()
                            .filter(|e| matches!(e, PlayerEvent::Thawed { .. }))
                            .count(),
                        usize::from(attacks == 0)
                    );
                    if attacks > 0 {
                        apply(&mut game, owner.other(), Action::EndTurn);
                        assert!(game.p(owner).board[0].frozen);
                        assert!(!game.ready(owner, &game.p(owner).board[0]));
                        apply(&mut game, owner, Action::EndTurn);
                        assert!(!game.p(owner).board[0].frozen);
                    }
                    assert_invariants(&game);
                }
            }
        }
    }
}

#[test]
fn frozen_hero_keeps_powers_and_equipment_but_cannot_attack() {
    for attacked in [false, true] {
        let mut game = setup(None);
        let owner = PlayerId::Two;
        set_active(&mut game, owner);
        let card = hand(&mut game, owner, "CS2_106");
        apply(
            &mut game,
            owner,
            Action::PlayCard {
                card,
                target: None,
                position: None,
                choice: None,
            },
        );
        if attacked {
            apply(
                &mut game,
                owner,
                Action::Attack {
                    attacker: Target::Hero(owner),
                    defender: Target::Hero(owner.other()),
                },
            );
        }
        game.freeze(InternalTarget::Hero(owner), &mut vec![]);
        assert!(!game.legal_actions(owner).iter().any(|a| matches!(
            a.action,
            Action::Attack {
                attacker: Target::Hero(_),
                ..
            }
        )));
        apply(&mut game, owner, Action::UseHeroPower { target: None });
        let card = hand(&mut game, owner, "CS2_106");
        apply(
            &mut game,
            owner,
            Action::PlayCard {
                card,
                target: None,
                position: None,
                choice: None,
            },
        );
        assert!(game.p(owner).frozen);
        assert_eq!(game.p(owner).armor, 2);
        assert_eq!(game.p(owner).weapon.as_ref().unwrap().durability, 2);
        apply(&mut game, owner, Action::EndTurn);
        assert_eq!(game.p(owner).frozen, attacked);
        if attacked {
            apply(&mut game, owner.other(), Action::EndTurn);
            assert!(game.p(owner).frozen);
            apply(&mut game, owner, Action::EndTurn);
        }
        assert!(!game.p(owner).frozen);
        assert_invariants(&game);
    }
}

#[test]
fn frozen_minions_still_retaliate_and_hypotheses_keep_public_activity() {
    let mut game = setup(None);
    let owner = PlayerId::One;
    set_active(&mut game, owner);
    let defender = minion(&mut game, owner.other(), "CS2_182");
    play(&mut game, owner, "CS2_026", None);
    let card = hand(&mut game, owner, "CS2_213");
    apply(
        &mut game,
        owner,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    let attacker = game.p(owner).board[0].card.id;
    let attacker = Target::Minion(game.handle(owner, attacker));
    let defender = Target::Minion(game.handle(owner, defender));
    apply(&mut game, owner, Action::Attack { attacker, defender });
    assert!(game.p(owner).board.is_empty() && game.p(owner.other()).board.is_empty());
    assert_invariants(&game);

    let mut game = setup(None);
    set_active(&mut game, owner);
    let entity = minion(&mut game, owner, "EX1_008");
    game.pm(owner).board[0].summoned_turn = game.state.turn;
    game.freeze(InternalTarget::Minion(entity), &mut vec![]);
    let view = game.observe(owner);
    assert!(view.players[0].board[0].summoning_sick);
    assert_eq!(view.players[0].board[0].attacks_used, 0);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],

        simulation_seed: 7,
    };
    let mut simulated = Game::from_hypothesis(game.content.clone(), &view, hidden).unwrap();
    assert_eq!(simulated.observe(owner), view);
    apply(&mut game, owner, Action::EndTurn);
    apply(&mut simulated, owner, Action::EndTurn);
    assert_eq!(
        game.observe(owner).players,
        simulated.observe(owner).players
    );
    assert!(!simulated.p(owner).board[0].frozen);
}
