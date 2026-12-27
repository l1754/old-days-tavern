use super::tests::{apply, assert_invariants, begin, hand, minion, set_active};
use super::*;

fn setup(mage: PlayerId, extras: &[&str]) -> Game {
    let content = Arc::new(game_content::classic_spell_damage().unwrap());
    let classes = PlayerId::ALL.map(|p| {
        if p == mage {
            Class::Mage
        } else {
            Class::Warrior
        }
    });
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for deck in &mut decks {
        let mut slot = 0;
        for id in extras {
            if !deck.contains(&(*id).into()) {
                deck[slot] = (*id).into();
                slot += 1;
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
    let position = (game.def(&id.into()).kind == CardKind::Minion).then_some(0);
    let card = hand(game, actor, id);
    apply(
        game,
        actor,
        Action::PlayCard {
            card,
            target,
            position,
            choice: None,
        },
    )
}
fn simulation(game: &Game, owner: PlayerId) -> Game {
    let view = game.observe(owner);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[owner.other().index()].hand_count],

        simulation_seed: 123,
    };
    let sim = Game::from_hypothesis(game.content.clone(), &view, hidden).unwrap();
    assert_eq!(sim.observe(owner), view);
    sim
}

#[test]
fn spell_damage_stacks_for_caster_only_and_silence_removes_its_contribution() {
    for actor in PlayerId::ALL {
        let mut game = setup(actor, &[]);
        set_active(&mut game, actor);
        let kobold = minion(&mut game, actor, "CS2_142");
        minion(&mut game, actor, "CS2_197");
        minion(&mut game, actor.other(), "CS2_142");
        let card = hand(&mut game, actor, "CS2_029");
        let action = Action::PlayCard {
            card,
            target: Some(Target::Hero(actor.other())),
            position: None,
            choice: None,
        };
        let mut sim = simulation(&game, actor);
        apply(&mut sim, actor, action.clone());
        apply(&mut game, actor, action);
        assert_eq!(game.p(actor.other()).health, 22);
        assert_eq!(sim.observe(actor), game.observe(actor));
        assert_eq!(game.observe(actor).players[actor.index()].spell_damage, 2);
        let chosen = Target::Minion(game.handle(actor, kobold));
        play(&mut game, actor, "CS2_203", Some(chosen));
        assert_eq!(game.observe(actor).players[actor.index()].spell_damage, 1);
        play(
            &mut game,
            actor,
            "CS2_029",
            Some(Target::Hero(actor.other())),
        );
        assert_eq!(game.p(actor.other()).health, 15);
        assert_invariants(&game);
    }
}

#[test]
fn damage_bonus_does_not_change_battlecries_hero_powers_healing_or_attacks() {
    let mut game = setup(PlayerId::One, &["CS2_189", "CS2_117"]);
    let actor = PlayerId::One;
    set_active(&mut game, actor);
    let kobold = minion(&mut game, actor, "CS2_142");
    minion(&mut game, actor, "CS2_197");
    let enemy = actor.other();
    apply(
        &mut game,
        actor,
        Action::UseHeroPower {
            target: Some(Target::Hero(enemy)),
        },
    );
    assert_eq!(game.p(enemy).health, 29);
    play(&mut game, actor, "CS2_189", Some(Target::Hero(enemy)));
    assert_eq!(game.p(enemy).health, 28);
    game.pm(actor).health = 20;
    play(&mut game, actor, "CS2_117", Some(Target::Hero(actor)));
    assert_eq!(game.p(actor).health, 23);
    let action = Action::Attack {
        attacker: Target::Minion(game.handle(actor, kobold)),
        defender: Target::Hero(enemy),
    };
    apply(&mut game, actor, action);
    assert_eq!(game.p(enemy).health, 26);
    assert_invariants(&game);
}

#[test]
fn batch_snapshots_damage_bonus_even_when_friendly_source_dies_first() {
    let mut game = setup(PlayerId::Two, &["EX1_028"]);
    let actor = PlayerId::One; // Warrior casts Whirlwind.
    set_active(&mut game, actor);
    let kobold = minion(&mut game, actor, "CS2_142");
    minion(&mut game, actor, "CS2_197");
    minion(&mut game, actor.other(), "EX1_028");
    minion(&mut game, actor.other(), "CS2_142");
    let result = play(&mut game, actor, "EX1_400", None);
    let damage: Vec<_> = result
        .events
        .iter()
        .filter_map(|e| {
            if let PlayerEvent::Damaged { amount, .. } = e {
                Some(*amount)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(damage, vec![3, 3, 3, 3]);
    assert!(game.locate(kobold).is_none());
    assert_eq!(game.p(actor).board[0].damage, 3);
    assert_eq!(game.p(actor.other()).board[0].damage, 3);
    let first_death = result
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Died { .. }))
        .unwrap();
    let last_hit = result
        .events
        .iter()
        .rposition(|e| matches!(e, PlayerEvent::Damaged { .. }))
        .unwrap();
    assert!(last_hit < first_death);
    assert_eq!(game.observe(actor).players[0].spell_damage, 1);
    assert_eq!(game.p(actor).health, 30);
    assert_eq!(game.p(actor.other()).health, 30);
    assert_invariants(&game);
}

#[test]
fn boosted_blizzard_keeps_shield_freeze_and_lethal_checkpoint_semantics() {
    let mut game = setup(PlayerId::One, &["EX1_028", "CS2_120", "EX1_020"]);
    let actor = PlayerId::One;
    set_active(&mut game, actor);
    minion(&mut game, actor, "CS2_142");
    let tiger = minion(&mut game, actor.other(), "EX1_028");
    let shield = minion(&mut game, actor.other(), "EX1_020");
    let croc = minion(&mut game, actor.other(), "CS2_120");
    let croc_target = Target::Minion(game.handle(actor, croc));
    let result = play(&mut game, actor, "CS2_028", None);
    assert!(game.locate(croc).is_none());
    assert!(!result.events.contains(&PlayerEvent::Frozen {
        target: croc_target,
        target_card: Some("CS2_120".into())
    }));
    let (p, i) = game.locate(tiger).unwrap();
    assert_eq!(game.p(p).board[i].damage, 3);
    assert!(game.p(p).board[i].stealth && game.p(p).board[i].frozen);
    let (p, i) = game.locate(shield).unwrap();
    assert!(!game.p(p).board[i].divine_shield && game.p(p).board[i].frozen);
    assert_eq!(game.p(p).board[i].damage, 0);
    assert_eq!(game.p(actor).board[0].damage, 0);
    assert_invariants(&game);
}

#[test]
fn azure_drake_enters_with_spell_damage_draws_and_fatigue_stays_unmodified() {
    let mut game = setup(PlayerId::One, &[]);
    let actor = PlayerId::One;
    set_active(&mut game, actor);
    let card = hand(&mut game, actor, "EX1_284");
    let deck_count = game.p(actor).deck.len();
    apply(
        &mut game,
        actor,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(game.p(actor).deck.len(), deck_count - 1);
    assert_eq!(game.spell_damage(actor), 1);
    let card = hand(&mut game, actor, "EX1_284");
    let remaining = std::mem::take(&mut game.pm(actor).deck);
    game.pm(actor).graveyard.extend(remaining);
    apply(
        &mut game,
        actor,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(game.spell_damage(actor), 2);
    assert_eq!(game.p(actor).health, 29);
    assert_invariants(&game);
}

#[test]
fn old_rules_reject_bonus_content_and_hypotheses_reject_forged_bonus_totals() {
    let mut game = setup(PlayerId::One, &[]);
    for rules in [
        RULESET,
        BATCH_RULESET,
        SHIELD_RULESET,
        FREEZE_RULESET,
        SILENCE_RULESET,
        WINDFURY_RULESET,
        STEALTH_RULESET,
    ] {
        let mut manifest = game.content.manifest().clone();
        manifest.ruleset_id = rules.into();
        let content =
            ContentCatalog::checked_parts(manifest, game.content.cards().clone(), "test".into())
                .unwrap();
        assert_eq!(semantics_for(&content), None);
    }
    let actor = PlayerId::One;
    set_active(&mut game, actor);
    minion(&mut game, actor, "CS2_142");
    for fake_minion in [false, true] {
        let mut view = game.observe(actor);
        if fake_minion {
            view.players[0].board[0].spell_damage = 2;
        } else {
            view.players[0].spell_damage = 2;
        }
        let hidden = HiddenHypothesis {
            opponent_secrets: Vec::new(),
            decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
            opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],

            simulation_seed: 123,
        };
        assert!(Game::from_hypothesis(game.content.clone(), &view, hidden).is_err());
    }
}
