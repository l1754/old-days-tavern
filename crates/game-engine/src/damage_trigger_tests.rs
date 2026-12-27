use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::classic_damage_triggers().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = [
            "EX1_402", "EX1_402", "EX1_604", "EX1_604", "EX1_400", "CS2_114", "CS2_231", "CS2_231",
            "EX1_008",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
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
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 1,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}

#[test]
fn armorsmith_counts_self_friendly_positive_hits_and_stacks_before_death() {
    let mut g = setup();
    let one = minion(&mut g, PlayerId::One, "EX1_402");
    minion(&mut g, PlayerId::One, "EX1_402");
    let wisp = minion(&mut g, PlayerId::One, "CS2_231");
    let enemy = minion(&mut g, PlayerId::Two, "EX1_402");
    let mut events = Vec::new();
    assert!(!g.damage(InternalTarget::Minion(one), 0, None, &mut events));
    g.pm(PlayerId::One).board[0].divine_shield = true;
    assert!(!g.damage(InternalTarget::Minion(one), 3, None, &mut events));
    g.damage(InternalTarget::Hero(PlayerId::One), 1, None, &mut events);
    assert_eq!(g.p(PlayerId::One).armor, 0);
    let targets = [one, wisp, enemy].map(InternalTarget::Minion);
    g.damage_batch(&targets, 4, None, &mut events);
    assert_eq!(g.p(PlayerId::One).armor, 4);
    assert_eq!(g.p(PlayerId::Two).armor, 1);
    let last_damage = events
        .iter()
        .rposition(|e| matches!(e, Event::Damage { .. }))
        .unwrap();
    let first_armor = events
        .iter()
        .position(|e| matches!(e, Event::Armor(_, _)))
        .unwrap();
    assert!(last_damage < first_armor);
    g.checkpoint(&mut events);
    assert!(g.locate(one).is_none() && g.locate(wisp).is_none() && g.locate(enemy).is_none());
}

#[test]
fn armorsmith_silence_and_control_use_current_owner_not_original_seat() {
    let mut g = setup();
    let source = minion(&mut g, PlayerId::One, "EX1_402");
    let target = minion(&mut g, PlayerId::Two, "CS2_231");
    let moved = g.pm(PlayerId::One).board.remove(0);
    g.pm(PlayerId::Two).board.push(moved);
    let mut events = Vec::new();
    g.damage(InternalTarget::Minion(target), 1, None, &mut events);
    assert_eq!(g.p(PlayerId::Two).armor, 1);
    let (p, i) = g.locate(source).unwrap();
    g.pm(p).board[i].silenced = true;
    g.damage(InternalTarget::Minion(source), 1, None, &mut events);
    assert_eq!(g.p(PlayerId::Two).armor, 1);
    assert_eq!(g.p(PlayerId::One).armor, 0);
}

#[test]
fn whirlwind_uses_shared_batch_and_illegal_action_is_atomic() {
    let mut g = setup();
    minion(&mut g, PlayerId::One, "EX1_402");
    minion(&mut g, PlayerId::One, "CS2_231");
    let card = hand(&mut g, PlayerId::One, "EX1_400");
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
    let transition = apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).armor, 2);
    let gain = transition
        .events
        .iter()
        .rposition(|e| matches!(e, PlayerEvent::ArmorGained { .. }))
        .unwrap();
    let death = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Died { .. }))
        .unwrap();
    assert!(gain < death);
}

#[test]
fn frothing_counts_both_sides_in_event_then_source_play_order() {
    let mut g = setup();
    let smith = minion(&mut g, PlayerId::One, "EX1_402");
    let berserker = minion(&mut g, PlayerId::Two, "EX1_604");
    g.pm(PlayerId::One).board[0].play_order = 2;
    g.pm(PlayerId::Two).board[0].play_order = 1;
    let mut events = Vec::new();
    // Target enumeration deliberately opposes event order.
    g.damage_batch(
        &[
            InternalTarget::Minion(smith),
            InternalTarget::Minion(berserker),
        ],
        4,
        None,
        &mut events,
    );
    assert_eq!(g.attack_value(InternalTarget::Minion(berserker)), 4);
    assert_eq!(g.p(PlayerId::One).armor, 1);
    assert!(matches!(events[2], Event::AttackGained(_, 1, _)));
    assert!(matches!(events[3], Event::AttackGained(_, 1, _)));
    assert!(matches!(events[4], Event::Armor(PlayerId::One, 1)));
    g.checkpoint(&mut events);
    assert!(g.locate(smith).is_none() && g.locate(berserker).is_none());
}

#[test]
fn combat_snapshots_attack_before_both_hits_then_triggers_and_deaths() {
    let mut g = setup();
    let source = minion(&mut g, PlayerId::One, "EX1_604");
    let defender = minion(&mut g, PlayerId::Two, "EX1_402");
    let a = g.handle(PlayerId::One, source);
    let d = Target::Minion(g.handle(PlayerId::One, defender));
    apply(
        &mut g,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Minion(a),
            defender: d,
        },
    );
    assert_eq!(g.p(PlayerId::One).board[0].damage, 1);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 2);
    assert_eq!(g.attack_value(InternalTarget::Minion(source)), 4);
    assert_eq!(g.p(PlayerId::Two).armor, 1);
}

#[test]
fn frothing_excludes_heroes_shields_zero_and_silenced_sources() {
    let mut g = setup();
    let source = minion(&mut g, PlayerId::One, "EX1_604");
    let target = minion(&mut g, PlayerId::Two, "CS2_231");
    let mut events = Vec::new();
    g.damage(InternalTarget::Hero(PlayerId::Two), 2, None, &mut events);
    g.damage(InternalTarget::Minion(target), 0, None, &mut events);
    g.pm(PlayerId::Two).board[0].divine_shield = true;
    g.damage(InternalTarget::Minion(target), 1, None, &mut events);
    assert_eq!(g.attack_value(InternalTarget::Minion(source)), 2);
    g.damage(InternalTarget::Minion(target), 1, None, &mut events);
    assert_eq!(g.attack_value(InternalTarget::Minion(source)), 3);
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(source)),
        false,
        None,
        &mut events,
    );
    g.damage(InternalTarget::Minion(source), 1, None, &mut events);
    assert_eq!(g.attack_value(InternalTarget::Minion(source)), 2);
}

#[test]
fn cleave_and_nested_deathrattle_damage_share_trigger_entry_without_new_targets() {
    let mut g = setup();
    let source = minion(&mut g, PlayerId::One, "EX1_604");
    minion(&mut g, PlayerId::Two, "CS2_231");
    minion(&mut g, PlayerId::Two, "CS2_231");
    let card = hand(&mut g, PlayerId::One, "CS2_114");
    let mut same = g.clone();
    let action = Action::PlayCard {
        card,
        target: None,
        position: None,
        choice: None,
    };
    apply(&mut g, PlayerId::One, action.clone());
    apply(&mut same, PlayerId::One, action);
    assert_eq!(g.full_information_digest(), same.full_information_digest());
    assert_eq!(g.attack_value(InternalTarget::Minion(source)), 4);
    let mut events = Vec::new();
    g.run_deathrattle(
        PlayerId::Two,
        &[EffectOp::DamageMinions {
            amount: 1,
            scope: MinionScope::All,
        }],
        0,
        None,
        &mut events,
    );
    assert_eq!(g.attack_value(InternalTarget::Minion(source)), 5);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 1);
}

#[test]
fn public_large_bonus_rebuilds_and_old_rules_reject_new_triggers() {
    let mut g = setup();
    let source = minion(&mut g, PlayerId::One, "EX1_604");
    g.pm(PlayerId::One).board[0].attack_bonus = 300;
    let mut events = Vec::new();
    g.damage(InternalTarget::Minion(source), 1, None, &mut events);
    let view = g.observe(PlayerId::One);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 9,
    };
    let rebuilt = Game::from_hypothesis(g.content.clone(), &view, hidden).unwrap();
    assert_eq!(rebuilt.observe(PlayerId::One), view);
    assert_eq!(view.players[0].board[0].attack, 303);
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v25".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
}

#[test]
fn nested_death_phases_remove_dead_sources_before_next_wave_and_weapon_uses_same_entry() {
    let mut g = setup();
    // TGT extends the same underlying definitions; summon test bodies from the
    // catalog so this fixture does not depend on the recommended deck's order.
    g.content = Arc::new(game_content::tgt_damage_triggers().unwrap());
    let mut events = Vec::new();
    for (card, owner) in [
        ("EX1_402", PlayerId::One),
        ("EX1_604", PlayerId::One),
        ("FP1_024", PlayerId::Two),
        ("GVG_076", PlayerId::Two),
    ] {
        g.summon_token(owner, &card.into(), g.p(owner).board.len(), &mut events);
    }
    g.pm(PlayerId::One).board[0].damage = 2;
    g.pm(PlayerId::One).board[1].damage = 1;
    g.pm(PlayerId::Two).board[1].damage = 0;
    let ghoul = g.p(PlayerId::Two).board[0].card.id;
    g.damage(InternalTarget::Minion(ghoul), 3, None, &mut events);
    g.checkpoint(&mut events);
    assert!(g.p(PlayerId::One).board.is_empty());
    assert!(g.p(PlayerId::Two).board.is_empty());
    // Ghoul kills Sheep, which then kills both trigger sources. The smith
    // triggers for both friends in each wave, including its lethal wave.
    assert_eq!(g.p(PlayerId::One).armor, 4);
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::AttackGained(..)))
            .count(),
        6
    );

    let mut g = setup();
    g.content = Arc::new(game_content::tgt_damage_triggers().unwrap());
    minion(&mut g, PlayerId::One, "EX1_402");
    let berserker = minion(&mut g, PlayerId::One, "EX1_604");
    let card = CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: EntityId(g.state.next_entity),
        card: "FP1_021".into(),
    };
    g.state.next_entity += 1;
    g.equip_weapon(PlayerId::One, card, &mut Vec::new());
    g.destroy_weapon(PlayerId::One, &mut Vec::new());
    g.checkpoint(&mut Vec::new());
    assert_eq!(g.p(PlayerId::One).armor, 2);
    assert_eq!(g.attack_value(InternalTarget::Minion(berserker)), 4);
}

#[test]
fn damage_trigger_bonus_lifecycle_control_transform_and_new_body() {
    let mut g = setup();
    let source = minion(&mut g, PlayerId::One, "EX1_604");
    g.damage(InternalTarget::Minion(source), 1, None, &mut Vec::new());
    let moved = g.pm(PlayerId::One).board.remove(0);
    g.pm(PlayerId::Two).board.push(moved);
    g.damage(InternalTarget::Minion(source), 1, None, &mut Vec::new());
    assert_eq!(g.attack_value(InternalTarget::Minion(source)), 4);
    g.summon_token(PlayerId::One, &"EX1_604".into(), 0, &mut Vec::new());
    assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[0]), 2);
    g.transform_minion(
        InternalTarget::Minion(source),
        &"CS2_tk1".into(),
        &mut Vec::new(),
    );
    assert_eq!(g.minion_attack(&g.p(PlayerId::Two).board[0]), 1);
    assert_eq!(g.p(PlayerId::Two).board[0].attack_bonus, 0);
}

#[test]
fn all_character_deathrattle_damage_hits_heroes_before_new_armor_is_earned() {
    let mut g = setup();
    g.content = Arc::new(game_content::tgt_damage_triggers().unwrap());
    minion(&mut g, PlayerId::One, "EX1_402");
    let mut events = Vec::new();
    g.summon_token(PlayerId::Two, &"EX1_097".into(), 0, &mut events);
    let abomination = g.p(PlayerId::Two).board[0].card.id;
    g.pm(PlayerId::One).health = 2;
    g.damage(InternalTarget::Minion(abomination), 4, None, &mut events);
    g.checkpoint(&mut events);
    assert_eq!(g.p(PlayerId::One).health, 0);
    assert_eq!(g.p(PlayerId::One).armor, 1);
    assert_eq!(g.outcome(), Some(Outcome::Winner(PlayerId::Two)));
    let armor = events
        .iter()
        .position(|e| matches!(e, Event::Armor(_, _)))
        .unwrap();
    let hero_hit = events
        .iter()
        .rposition(|e| {
            matches!(
                e,
                Event::Damage {
                    target: InternalTarget::Hero(_),
                    ..
                }
            )
        })
        .unwrap();
    assert!(hero_hit < armor);
}
