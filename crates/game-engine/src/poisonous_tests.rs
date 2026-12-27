use super::tests::{apply, assert_invariants, begin, hand, minion, set_active};
use super::*;

fn setup(extras: &[&str]) -> Game {
    let content = Arc::new(game_content::tgt_poisonous().unwrap());
    let classes = [Class::Warrior; 2];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for deck in &mut decks {
        for id in extras {
            if !deck.contains(&(*id).into()) {
                let slot = deck
                    .iter()
                    .position(|c| c.0 != "EX1_170" && !extras.contains(&c.0.as_str()))
                    .unwrap();
                deck[slot] = (*id).into();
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
    set_active(&mut game, PlayerId::One);
    game
}

fn attack(game: &mut Game, actor: PlayerId, attacker: EntityId, defender: EntityId) -> Transition {
    apply(
        game,
        actor,
        Action::Attack {
            attacker: Target::Minion(game.handle(actor, attacker)),
            defender: Target::Minion(game.handle(actor, defender)),
        },
    )
}

#[test]
fn dying_cobra_still_destroys_a_large_target_without_fake_damage_or_extra_rng() {
    let mut game = setup(&["CS2_200"]);
    let cobra = minion(&mut game, PlayerId::One, "EX1_170");
    let ogre = minion(&mut game, PlayerId::Two, "CS2_200");
    let rng = game.state.rng.clone();
    let result = attack(&mut game, PlayerId::One, cobra, ogre);
    assert!(game.p(PlayerId::One).board.is_empty() && game.p(PlayerId::Two).board.is_empty());
    let damage: Vec<_> = result
        .events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Damaged { amount, .. } => Some(*amount),
            _ => None,
        })
        .collect();
    assert_eq!(damage, [2, 6]);
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Died { .. }))
            .count(),
        2
    );
    assert_eq!(game.state.minions_died_this_turn, 2);
    assert_eq!(game.state.rng, rng);
    assert_invariants(&game);
}

#[test]
fn shielded_hits_do_not_poison_in_either_combat_direction() {
    let mut game = setup(&["EX1_032", "EX1_008"]);
    let cobra = minion(&mut game, PlayerId::One, "EX1_170");
    let shield = minion(&mut game, PlayerId::Two, "EX1_032");
    let result = attack(&mut game, PlayerId::One, cobra, shield);
    let survivor = &game.observe(PlayerId::One).players[1].board[0];
    assert_eq!(survivor.health, 5);
    assert!(!survivor.divine_shield);
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::ShieldLost { .. }))
            .count(),
        1
    );
    assert_eq!(game.state.minions_died_this_turn, 1);

    let mut game = setup(&["EX1_008"]);
    let shield = minion(&mut game, PlayerId::One, "EX1_008");
    let cobra = minion(&mut game, PlayerId::Two, "EX1_170");
    attack(&mut game, PlayerId::One, shield, cobra);
    let view = game.observe(PlayerId::One);
    assert_eq!(view.players[0].board[0].health, 1);
    assert!(!view.players[0].board[0].divine_shield);
    assert_eq!(view.players[1].board[0].health, 2);
    assert_eq!(game.state.minions_died_this_turn, 0);
}

#[test]
fn zero_attack_poisonous_retaliation_neither_breaks_shield_nor_destroys() {
    let template = setup(&["EX1_008"]);
    let mut cards = template.content.cards().clone();
    // A synthetic zero-attack source tests the damage boundary, not a historical revision.
    cards.get_mut(&"EX1_170".into()).unwrap().attack = 0;
    let content = Arc::new(
        ContentCatalog::checked_parts(
            template.content.manifest().clone(),
            cards,
            "synthetic-zero-attack".into(),
        )
        .unwrap(),
    );
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|c| {
        let mut deck = game_content::fixed_deck_for(&content.identity().release_id, c).unwrap();
        deck[0] = "EX1_008".into();
        deck
    });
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
    set_active(&mut game, PlayerId::One);
    let squire = minion(&mut game, PlayerId::One, "EX1_008");
    let cobra = minion(&mut game, PlayerId::Two, "EX1_170");
    let result = attack(&mut game, PlayerId::One, squire, cobra);
    let view = game.observe(PlayerId::One);
    assert!(view.players[0].board[0].divine_shield);
    assert_eq!(view.players[0].board[0].health, 1);
    assert_eq!(view.players[1].board[0].health, 2);
    assert!(!result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::ShieldLost { .. } | PlayerEvent::Died { .. })));
}

#[test]
fn frozen_defender_retaliates_with_poison_but_silence_removes_it() {
    for silenced in [false, true] {
        let mut game = setup(&["CS2_120", "CS2_203"]);
        let croc = minion(&mut game, PlayerId::One, "CS2_120");
        let cobra = minion(&mut game, PlayerId::Two, "EX1_170");
        game.pm(PlayerId::Two).board[0].frozen = true;
        if silenced {
            let owl = hand(&mut game, PlayerId::One, "CS2_203");
            let target = Target::Minion(game.handle(PlayerId::One, cobra));
            apply(
                &mut game,
                PlayerId::One,
                Action::PlayCard {
                    card: owl,
                    target: Some(target),
                    position: Some(0),
                    choice: None,
                },
            );
        }
        assert_eq!(
            game.observe(PlayerId::One).players[1].board[0].poisonous,
            !silenced
        );
        attack(&mut game, PlayerId::One, croc, cobra);
        assert_eq!(game.locate(croc).is_some(), silenced);
        assert_eq!(game.p(PlayerId::Two).board[0].damage, 2);
        assert_eq!(game.state.minions_died_this_turn, u32::from(!silenced));
    }
}

#[test]
fn both_poisonous_sources_die_once_and_hero_hits_remain_normal_damage() {
    let mut game = setup(&[]);
    let one = minion(&mut game, PlayerId::One, "EX1_170");
    let two = minion(&mut game, PlayerId::Two, "EX1_170");
    let result = attack(&mut game, PlayerId::One, one, two);
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Died { .. }))
            .count(),
        2
    );
    assert_eq!(game.state.minions_died_this_turn, 2);
    let mut game = setup(&[]);
    let cobra = minion(&mut game, PlayerId::One, "EX1_170");
    game.pm(PlayerId::Two).armor = 1;
    let attacker = Target::Minion(game.handle(PlayerId::One, cobra));
    apply(
        &mut game,
        PlayerId::One,
        Action::Attack {
            attacker,
            defender: Target::Hero(PlayerId::Two),
        },
    );
    assert_eq!(game.p(PlayerId::Two).health, 29);
    assert_eq!(game.p(PlayerId::Two).armor, 0);
    assert!(game.outcome().is_none());
}

#[test]
fn poisonous_attacks_respect_taunt_and_protection_and_feed_the_existing_death_discount() {
    let mut game = setup(&["GVG_091", "BRM_025"]);
    let cobra = minion(&mut game, PlayerId::One, "EX1_170");
    let target = minion(&mut game, PlayerId::Two, "GVG_091");
    let attacker = Target::Minion(game.handle(PlayerId::One, cobra));
    let before = game.full_information_digest();
    assert!(game
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: game.revision(),
                action: Action::Attack {
                    attacker,
                    defender: Target::Hero(PlayerId::Two)
                }
            }
        )
        .is_err());
    assert_eq!(game.full_information_digest(), before);
    attack(&mut game, PlayerId::One, cobra, target);
    assert_eq!(game.state.minions_died_this_turn, 1);
    let drake = hand(&mut game, PlayerId::One, "BRM_025");
    assert_eq!(
        game.observe(PlayerId::One)
            .hand
            .iter()
            .find(|c| c.handle == drake)
            .unwrap()
            .cost,
        5
    );
    apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card: drake,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(game.p(PlayerId::One).mana, 5);
    assert_invariants(&game);
}

#[test]
fn random_destroying_cobra_is_not_outgoing_damage_and_summoning_sickness_is_unchanged() {
    let mut game = setup(&["NEW1_041"]);
    minion(&mut game, PlayerId::Two, "EX1_170");
    let kodo = hand(&mut game, PlayerId::One, "NEW1_041");
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card: kodo,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert!(game.p(PlayerId::Two).board.is_empty());
    assert_eq!(game.p(PlayerId::One).board.len(), 1);
    assert!(!result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { .. })));
    let cobra = hand(&mut game, PlayerId::One, "EX1_170");
    apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card: cobra,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    let view = game.observe(PlayerId::One);
    let source = &view.players[0].board[0];
    assert!(source.poisonous && source.summoning_sick && !source.can_attack);
    let before = game.full_information_digest();
    assert!(game
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: game.revision(),
                action: Action::Attack {
                    attacker: Target::Minion(source.handle),
                    defender: Target::Hero(PlayerId::Two)
                }
            }
        )
        .is_err());
    assert_eq!(game.full_information_digest(), before);
}

#[test]
fn hypotheses_rebuild_current_poison_and_reject_forgery_and_unsupported_sources() {
    let mut game = setup(&[]);
    minion(&mut game, PlayerId::One, "EX1_170");
    minion(&mut game, PlayerId::Two, "EX1_170");
    game.pm(PlayerId::One).board[0].silenced = true;
    let view = game.observe(PlayerId::One);
    let hidden = |v: &PlayerObservation| HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); v.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); v.players[1].hand_count],
        simulation_seed: 7,
    };
    assert_eq!(
        Game::from_hypothesis(game.content.clone(), &view, hidden(&view))
            .unwrap()
            .observe(PlayerId::One),
        view
    );
    for owner in 0..2 {
        let mut forged = view.clone();
        forged.players[owner].board[0].poisonous = !forged.players[owner].board[0].poisonous;
        assert!(Game::from_hypothesis(game.content.clone(), &forged, hidden(&forged)).is_err());
    }
    let mut manifest = game.content.manifest().clone();
    manifest.ruleset_id = TGT_BATTLECRY_RULESET.into();
    let mut cards = game.content.cards().clone();
    let old =
        ContentCatalog::checked_parts(manifest.clone(), cards.clone(), "test".into()).unwrap();
    assert_eq!(semantics_for(&old), None);
    cards.get_mut(&"EX1_170".into()).unwrap().keywords.clear();
    assert_eq!(
        semantics_for(&ContentCatalog::checked_parts(manifest, cards, "test".into()).unwrap()),
        Some(TGT_BATTLECRY_SEMANTICS_VERSION)
    );
    let mut cards = game.content.cards().clone();
    cards
        .get_mut(&"EX1_170".into())
        .unwrap()
        .effects
        .push(EffectOp::Damage {
            amount: 1,
            target: EffectTarget::OpposingHero,
        });
    let unsupported =
        ContentCatalog::checked_parts(game.content.manifest().clone(), cards, "test".into())
            .unwrap();
    assert_eq!(semantics_for(&unsupported), None);
}
