//! v45 source-stage regressions. Prepared fixtures are not full initial replays.
include!("priest_boundary_tests.rs");
use super::tests::{begin, set_active};
use super::*;
fn setup() -> Game {
    let classes = [Class::Priest; 2];
    let mut g = Game::new(
        Arc::new(game_content::classic_classes_v45().unwrap()),
        GameConfig {
            seed: 45,
            classes,
            decks: classes
                .map(|c| game_content::fixed_deck_for("classic-4944-classes-v45", c).unwrap()),
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    for p in PlayerId::ALL {
        g.pm(p).hand.clear();
        g.pm(p).deck.clear();
        g.pm(p).board.clear();
        g.pm(p).mana = 10;
        g.pm(p).max_mana = 10;
        g.pm(p).health = 30;
        g.pm(p).fatigue = 0;
    }
    g.refresh_handles();
    g
}
fn body(g: &mut Game, p: PlayerId, card: &str) -> EntityId {
    let id = g
        .summon_token(p, &card.into(), g.p(p).board.len(), &mut vec![])
        .unwrap();
    let i = g.locate(id).unwrap().1;
    g.pm(p).board[i].summoned_turn = 0;
    g.refresh_handles();
    id
}
fn instance(g: &mut Game, card: &str) -> CardInstance {
    let id = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    CardInstance {
        card: card.into(),
        id,
        cost_reduction: 0,
        cost_increase: 0,
    }
}
fn cast(g: &mut Game, p: PlayerId, card: &str, target: Option<InternalTarget>) -> Vec<Event> {
    let d = g.def(&card.into()).clone();
    let mut events = vec![];
    g.effects(
        p,
        &d.effects,
        target,
        d.kind == CardKind::Spell,
        Some(LogSource::Card {
            owner: p,
            card: card.into(),
        }),
        &mut events,
    );
    g.checkpoint(&mut events);
    g.refresh_handles();
    events
}
fn stats(g: &Game, id: EntityId) -> (u32, u32, u32) {
    let (p, i) = g.locate(id).unwrap();
    let m = &g.p(p).board[i];
    (g.minion_attack(m), g.minion_max_health(m), m.damage)
}
fn damage_mark(g: &mut Game, id: EntityId, amount: u32) {
    let (p, i) = g.locate(id).unwrap();
    g.pm(p).board[i].damage = amount;
}
fn layer(g: &mut Game, id: EntityId, to: PlayerId, seq: u32) {
    let (p, i) = g.locate(id).unwrap();
    let turn = g.state.turn;
    g.pm(p).board[i]
        .temporary_control
        .push(TemporaryControlView {
            return_to: to,
            expires_turn: turn,
            sequence: seq,
        });
}
fn roundtrip(g: &Game) {
    for viewer in PlayerId::ALL {
        let mut g = g.clone();
        g.state.active = viewer;
        g.refresh_handles();
        let view = g.observe(viewer);
        let hidden = HiddenHypothesis {
            decks: std::array::from_fn(|i| {
                g.state.players[i]
                    .deck
                    .iter()
                    .map(|c| c.card.clone())
                    .collect()
            }),
            opponent_hand: g
                .p(viewer.other())
                .hand
                .iter()
                .map(|c| c.card.clone())
                .collect(),
            opponent_secrets: vec![],
            simulation_seed: 91,
        };
        let rebuilt = Game::from_hypothesis(g.content.clone(), &view, hidden).unwrap();
        assert_eq!(rebuilt.observe(viewer), view);
    }
}
#[test]
fn v45_all_twenty_five_archived_contracts_execute() {
    let g = setup();
    let cards: Vec<_> = g
        .content
        .cards()
        .values()
        .filter(|c| c.class == Class::Priest && c.collectible)
        .map(|c| c.id.clone())
        .collect();
    assert_eq!(cards.len(), 25);
    for card in cards {
        let mut g = setup();
        let own = body(&mut g, PlayerId::One, "CS2_120");
        let foe = body(&mut g, PlayerId::Two, "CS2_120");
        let (p, i) = g.locate(foe).unwrap();
        g.pm(p).board[i].attack_reduction = 3;
        let d = g.def(&card).clone();
        if d.kind == CardKind::Minion {
            body(&mut g, PlayerId::One, &card.0);
        }
        let target = if d.needs_target() {
            Some(InternalTarget::Minion(if card.0 == "EX1_623" {
                own
            } else {
                foe
            }))
        } else {
            None
        };
        let _ = cast(&mut g, PlayerId::One, &card.0, target);
        assert!(g.state.pending_rattles.is_empty(), "{}", card.0);
    }
}
#[test]
fn v45_plain_damage_shield_and_temple_buff() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_182");
    cast(
        &mut g,
        PlayerId::One,
        "CS2_004",
        Some(InternalTarget::Minion(id)),
    );
    assert_eq!(stats(&g, id).1, 7);
    cast(
        &mut g,
        PlayerId::One,
        "EX1_623",
        Some(InternalTarget::Minion(id)),
    );
    assert_eq!(stats(&g, id).1, 10);
    cast(
        &mut g,
        PlayerId::One,
        "CS1_130",
        Some(InternalTarget::Hero(PlayerId::Two)),
    );
    cast(&mut g, PlayerId::One, "DS1_233", None);
    assert_eq!(g.p(PlayerId::Two).health, 23);
}
#[test]
fn v45_divine_spirit_preserves_damage_and_lightspawn_is_live() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "EX1_335");
    damage_mark(&mut g, id, 2);
    assert_eq!(stats(&g, id).0, 3);
    cast(
        &mut g,
        PlayerId::One,
        "CS2_236",
        Some(InternalTarget::Minion(id)),
    );
    assert_eq!(stats(&g, id), (6, 8, 2));
    let (p, i) = g.locate(id).unwrap();
    g.pm(p).board[i].attack_bonus = 50;
    assert_eq!(stats(&g, id).0, 6);
    cast(&mut g, PlayerId::One, "EX1_621", None);
    assert_eq!(stats(&g, id).0, 8);
    cast(
        &mut g,
        PlayerId::One,
        "EX1_332",
        Some(InternalTarget::Minion(id)),
    );
    assert_eq!(stats(&g, id).0, 0);
}
#[test]
fn v45_inner_fire_is_once_and_external_aura_remains_additive() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_182");
    body(&mut g, PlayerId::One, "CS2_122");
    g.recompute_auras();
    cast(
        &mut g,
        PlayerId::One,
        "CS1_129",
        Some(InternalTarget::Minion(id)),
    );
    assert_eq!(stats(&g, id).0, 6);
    damage_mark(&mut g, id, 2);
    assert_eq!(stats(&g, id).0, 6);
}
#[test]
fn v45_velen_and_auchenai_multiply_once_without_spellpower_healing() {
    let mut g = setup();
    body(&mut g, PlayerId::One, "EX1_350");
    body(&mut g, PlayerId::One, "EX1_350");
    body(&mut g, PlayerId::One, "EX1_591");
    body(&mut g, PlayerId::One, "CS2_052");
    cast(
        &mut g,
        PlayerId::One,
        "EX1_624",
        Some(InternalTarget::Hero(PlayerId::Two)),
    );
    assert_eq!(g.p(PlayerId::Two).health, 6);
    assert_eq!(g.p(PlayerId::One).health, 10);
}
#[test]
fn v45_conversion_uses_source_controller_not_heal_target() {
    let mut g = setup();
    body(&mut g, PlayerId::One, "EX1_591");
    let t = InternalTarget::Hero(PlayerId::Two);
    let origin = LogSource::HeroPower {
        owner: PlayerId::One,
    };
    g.heal(t, 2, Some(&origin), &mut vec![]);
    assert_eq!(g.p(PlayerId::Two).health, 28);
    let origin = LogSource::HeroPower {
        owner: PlayerId::Two,
    };
    g.heal(
        InternalTarget::Hero(PlayerId::One),
        2,
        Some(&origin),
        &mut vec![],
    );
    assert_eq!(g.p(PlayerId::One).health, 30);
}
#[test]
fn v45_circle_snapshots_conversion_when_auchenai_dies_first() {
    let mut g = setup();
    let a = body(&mut g, PlayerId::One, "EX1_591");
    let b = body(&mut g, PlayerId::One, "CS2_120");
    damage_mark(&mut g, a, 4);
    damage_mark(&mut g, b, 1);
    let ev = cast(&mut g, PlayerId::One, "EX1_621", None);
    assert!(g.locate(a).is_none());
    assert!(g.locate(b).is_none());
    assert!(!ev.iter().any(|e| matches!(e, Event::Heal { .. })));
}
#[test]
fn v45_existing_friendly_character_group_snapshots_conversion() {
    let mut g = setup();
    let a = body(&mut g, PlayerId::One, "EX1_591");
    let b = body(&mut g, PlayerId::One, "CS2_182");
    damage_mark(&mut g, a, 4);
    damage_mark(&mut g, b, 1);
    let mut ev = vec![];
    g.effects(
        PlayerId::One,
        &[EffectOp::HealFriendlyCharacters { amount: 2 }],
        None,
        false,
        Some(LogSource::Card {
            owner: PlayerId::One,
            card: "DS1_055".into(),
        }),
        &mut ev,
    );
    assert!(g.locate(a).is_none());
    assert_eq!(stats(&g, b).2, 3);
    assert!(!ev.iter().any(|e| matches!(e, Event::Heal { .. })));
}
#[test]
fn v45_existing_end_turn_group_snapshots_conversion() {
    let mut g = setup();
    let a = body(&mut g, PlayerId::One, "EX1_591");
    let b = body(&mut g, PlayerId::One, "CS2_120");
    body(&mut g, PlayerId::One, "NEW1_009");
    damage_mark(&mut g, a, 4);
    damage_mark(&mut g, b, 1);
    let mut ev = vec![];
    g.end_of_turn_triggers(PlayerId::One, &mut ev);
    g.checkpoint(&mut ev);
    assert!(g.locate(a).is_none());
    assert_eq!(stats(&g, b).2, 2);
    assert!(!ev.iter().any(|e| matches!(e, Event::Heal { .. })));
}
#[test]
fn v45_two_casts_circle_actor_first_and_dual_cleric_fatigue_order() {
    let mut g = setup();
    let a = body(&mut g, PlayerId::One, "CS2_235");
    let b = body(&mut g, PlayerId::Two, "CS2_235");
    damage_mark(&mut g, a, 1);
    damage_mark(&mut g, b, 1);
    let ev = cast(&mut g, PlayerId::Two, "EX1_621", None);
    let healed: Vec<_> = ev
        .iter()
        .filter_map(|e| {
            if let Event::Heal { target_owner, .. } = e {
                *target_owner
            } else {
                None
            }
        })
        .collect();
    assert_eq!(healed, vec![PlayerId::Two, PlayerId::One]);
    let fatigue: Vec<_> = ev
        .iter()
        .filter_map(|e| {
            if let Event::Damage {
                source: Some(LogSource::Fatigue { owner }),
                ..
            } = e
            {
                Some(*owner)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        fatigue,
        vec![PlayerId::One, PlayerId::Two, PlayerId::One, PlayerId::Two]
    );
}
#[test]
fn v45_cleric_ignores_hero_full_health_and_converted_heals() {
    let mut g = setup();
    body(&mut g, PlayerId::One, "CS2_235");
    let origin = LogSource::HeroPower {
        owner: PlayerId::One,
    };
    g.pm(PlayerId::One).health = 20;
    g.heal(
        InternalTarget::Hero(PlayerId::One),
        2,
        Some(&origin),
        &mut vec![],
    );
    cast(&mut g, PlayerId::One, "EX1_621", None);
    assert_eq!(g.p(PlayerId::One).fatigue, 0);
    body(&mut g, PlayerId::One, "EX1_591");
    let _ = cast(&mut g, PlayerId::One, "EX1_621", None);
    assert_eq!(g.p(PlayerId::One).fatigue, 0);
}
#[test]
fn v45_lightwell_no_candidates_keeps_rng_and_silence_disables_it() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "EX1_341");
    let rng = serde_json::to_string(&g.state.rng).unwrap();
    g.start_of_turn_triggers(PlayerId::One, &mut vec![]);
    assert_eq!(rng, serde_json::to_string(&g.state.rng).unwrap());
    g.pm(PlayerId::One).health = 20;
    g.start_of_turn_triggers(PlayerId::One, &mut vec![]);
    assert_eq!(g.p(PlayerId::One).health, 23);
    cast(
        &mut g,
        PlayerId::One,
        "EX1_332",
        Some(InternalTarget::Minion(id)),
    );
    g.start_of_turn_triggers(PlayerId::One, &mut vec![]);
    assert_eq!(g.p(PlayerId::One).health, 23);
}
#[test]
fn v45_holy_fire_has_one_death_checkpoint_and_nova_hits_enemy_hero() {
    let mut g = setup();
    g.pm(PlayerId::One).health = 5;
    cast(
        &mut g,
        PlayerId::One,
        "EX1_624",
        Some(InternalTarget::Hero(PlayerId::One)),
    );
    assert_eq!(g.p(PlayerId::One).health, 5);
    assert!(g.outcome().is_none());
    g.pm(PlayerId::Two).health = 2;
    cast(&mut g, PlayerId::One, "CS1_112", None);
    assert!(g.outcome().is_some());
}
#[test]
fn v45_wide_healing_records_actual_delta_without_u8_or_i32_overflow() {
    let mut g = setup();
    g.pm(PlayerId::One).health = i32::MIN + 8;
    let origin = LogSource::Card {
        owner: PlayerId::One,
        card: "CS1_112".into(),
    };
    let mut ev = vec![];
    g.priest_plan(
        PlayerId::One,
        true,
        Some(&origin),
        vec![],
        vec![(InternalTarget::Hero(PlayerId::One), u32::MAX)],
        &mut ev,
    );
    assert_eq!(g.p(PlayerId::One).health, 30);
    assert!(ev.iter().any(|e|matches!(e,Event::Heal{amount,life_before,life_after,..}if u64::from(*amount)==(i64::from(*life_after)-i64::from(*life_before)) as u64 && *amount>255)));
}
#[test]
fn v45_shadowform_only_real_replacement_refreshes_and_roundtrips() {
    let mut g = setup();
    g.pm(PlayerId::One).power_used = true;
    cast(&mut g, PlayerId::One, "EX1_625", None);
    assert_eq!(g.power(PlayerId::One).id.0, "EX1_625t");
    assert!(!g.p(PlayerId::One).power_used);
    g.pm(PlayerId::One).power_used = true;
    cast(&mut g, PlayerId::One, "EX1_625", None);
    assert_eq!(g.power(PlayerId::One).id.0, "EX1_625t2");
    assert!(!g.p(PlayerId::One).power_used);
    g.pm(PlayerId::One).power_used = true;
    cast(&mut g, PlayerId::One, "EX1_625", None);
    assert!(g.p(PlayerId::One).power_used);
    roundtrip(&g);
}
#[test]
fn v45_private_copy_resets_enchantments_and_does_not_modify_source() {
    let mut g = setup();
    let mut c = instance(&mut g, "CS2_023");
    c.cost_increase = 7;
    g.pm(PlayerId::Two).hand.push(c);
    let source = g.p(PlayerId::Two).hand.clone();
    let ev = cast(&mut g, PlayerId::One, "CS2_003", None);
    assert_eq!(g.p(PlayerId::Two).hand, source);
    assert_eq!(g.p(PlayerId::One).hand[0].cost_increase, 0);
    for viewer in PlayerId::ALL {
        let projected: Vec<_> = ev
            .iter()
            .map(|e| {
                g.project_event(
                    e,
                    viewer,
                    &g.state.handles,
                    &mut BTreeMap::new(),
                    &mut 1_000_000,
                )
            })
            .collect();
        assert!(projected.iter().any(
            |e| matches!(e,PlayerEvent::Created{card,..}if card.is_some()==(viewer==PlayerId::One))
        ));
    }
    roundtrip(&g);
}
#[test]
fn v45_thoughtsteal_is_instance_without_replacement_and_full_hand_still_samples() {
    let mut g = setup();
    for name in ["CS2_120", "CS2_120"] {
        let c = instance(&mut g, name);
        g.pm(PlayerId::Two).deck.push(c);
    }
    let deck = g.p(PlayerId::Two).deck.clone();
    cast(&mut g, PlayerId::One, "EX1_339", None);
    assert_eq!(g.p(PlayerId::One).hand.len(), 2);
    assert_eq!(g.p(PlayerId::Two).deck, deck);
    g.pm(PlayerId::Two).deck.pop();
    g.pm(PlayerId::One).hand.clear();
    cast(&mut g, PlayerId::One, "EX1_339", None);
    assert_eq!(g.p(PlayerId::One).hand.len(), 1);
    while g.p(PlayerId::One).hand.len() < 10 {
        let c = instance(&mut g, "CS2_120");
        g.pm(PlayerId::One).hand.push(c);
    }
    let rng = serde_json::to_string(&g.state.rng).unwrap();
    let ev = cast(&mut g, PlayerId::One, "EX1_339", None);
    assert_eq!(g.p(PlayerId::One).hand.len(), 10);
    assert!(ev.iter().any(|e| matches!(e, Event::CreationFailed(_))));
    let mut reference = g.clone();
    reference.state.rng = serde_json::from_str(&rng).unwrap();
    reference.state.rng.below(1);
    assert_eq!(g.state.rng, reference.state.rng);
}
#[test]
fn v45_mindgames_summons_base_without_battlecry_and_uses_shadow_fallback() {
    let mut g = setup();
    let c = instance(&mut g, "EX1_623");
    g.pm(PlayerId::Two).deck.push(c);
    let ev = cast(&mut g, PlayerId::One, "EX1_345", None);
    assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "EX1_623");
    assert_eq!(g.p(PlayerId::Two).deck.len(), 1);
    assert!(ev.iter().any(|e| matches!(e, Event::Summoned(..))));
    g.pm(PlayerId::Two).deck.clear();
    cast(&mut g, PlayerId::One, "EX1_345", None);
    assert_eq!(g.p(PlayerId::One).board[1].card.card.0, "EX1_345t");
}
#[test]
fn v45_control_capacity_and_threshold_legal_actions() {
    let mut g = setup();
    let t = body(&mut g, PlayerId::Two, "CS2_120");
    let (p, i) = g.locate(t).unwrap();
    g.pm(p).board[i].attack_reduction = 2;
    for name in ["CS2_234", "EX1_622", "EX1_091", "EX1_334", "CS1_113"] {
        let d = g.def(&name.into());
        let options = g.effect_target_choices(d, PlayerId::One);
        let included = options.contains(&Some(Target::Minion(g.handle(PlayerId::One, t))));
        assert_eq!(included, name != "EX1_622", "{name}");
    }
    for _ in 0..6 {
        body(&mut g, PlayerId::One, "CS2_101t");
    }
    let d = g.def(&"EX1_091".into());
    assert_eq!(g.effect_target_choices(d, PlayerId::One), vec![None]);
    body(&mut g, PlayerId::One, "CS2_101t");
    for name in ["EX1_334", "CS1_113", "EX1_345"] {
        assert!(g
            .effect_target_choices(g.def(&name.into()), PlayerId::One)
            .is_empty());
    }
}
#[test]
fn v45_madness_silence_returns_immediately_and_transform_keeps_controller() {
    for silence in [true, false] {
        let mut g = setup();
        let id = body(&mut g, PlayerId::Two, "CS2_120");
        let (p, i) = g.locate(id).unwrap();
        g.pm(p).board[i].attack_reduction = 2;
        cast(
            &mut g,
            PlayerId::One,
            "EX1_334",
            Some(InternalTarget::Minion(id)),
        );
        assert_eq!(g.locate(id).unwrap().0, PlayerId::One);
        assert!(g.minion_charge(PlayerId::One, &g.p(PlayerId::One).board[0]));
        if silence {
            cast(
                &mut g,
                PlayerId::One,
                "EX1_332",
                Some(InternalTarget::Minion(id)),
            );
            assert_eq!(g.locate(id).unwrap().0, PlayerId::Two);
        } else {
            g.transform_minion(InternalTarget::Minion(id), &"CS2_tk1".into(), &mut vec![]);
        }
        g.priest_expire_control(&mut vec![]);
        assert_eq!(
            g.p(if silence {
                PlayerId::Two
            } else {
                PlayerId::One
            })
            .board
            .len(),
            1
        );
    }
}
#[test]
fn v45_permanent_control_clears_old_temporary_layer() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::Two, "CS2_120");
    let (p, i) = g.locate(id).unwrap();
    g.pm(p).board[i].attack_reduction = 2;
    cast(
        &mut g,
        PlayerId::One,
        "EX1_334",
        Some(InternalTarget::Minion(id)),
    );
    cast(
        &mut g,
        PlayerId::Two,
        "CS1_113",
        Some(InternalTarget::Minion(id)),
    );
    assert!(g.p(PlayerId::Two).board[0].temporary_control.is_empty());
    g.priest_expire_control(&mut vec![]);
    assert_eq!(g.locate(id).unwrap().0, PlayerId::Two);
}
#[test]
fn v45_control_expiry_is_global_reverse_layer_order_not_per_entity() {
    let mut g = setup();
    let a = body(&mut g, PlayerId::Two, "CS2_120");
    let b = body(&mut g, PlayerId::One, "CS2_200");
    layer(&mut g, a, PlayerId::Two, 1);
    layer(&mut g, b, PlayerId::Two, 2);
    layer(&mut g, a, PlayerId::One, 3);
    let mut ev = vec![];
    g.priest_expire_control(&mut ev);
    let cards: Vec<_> = ev
        .iter()
        .filter_map(|e| {
            if let Event::ControlChanged(_, _, c) = e {
                Some(c.0.as_str())
            } else {
                None
            }
        })
        .collect();
    assert_eq!(cards, vec!["CS2_120", "CS2_200", "CS2_120"]);
    assert_eq!(g.locate(a).unwrap().0, PlayerId::Two);
    assert_eq!(g.locate(b).unwrap().0, PlayerId::Two);
}
#[test]
fn v45_forced_full_return_dies_for_current_owner_with_granted_rattle() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_120");
    let (p, i) = g.locate(id).unwrap();
    g.pm(p).board[i].forest_deathrattles = 1;
    layer(&mut g, id, PlayerId::Two, 1);
    for _ in 0..7 {
        body(&mut g, PlayerId::Two, "CS2_101t");
    }
    let mut ev = vec![];
    g.priest_expire_control(&mut ev);
    g.checkpoint(&mut ev);
    assert!(g.locate(id).is_none());
    assert!(ev
        .iter()
        .any(|e| matches!(e,Event::Died(PlayerId::One,c)if c.0=="CS2_120")));
    assert!(g
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.card.0 == "EX1_158t"));
}
#[test]
fn v45_live_control_and_foreign_generated_minion_roundtrip_without_deck_slack() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::Two, "CS2_120");
    let (p, i) = g.locate(id).unwrap();
    g.pm(p).board[i].attack_reduction = 2;
    cast(
        &mut g,
        PlayerId::One,
        "EX1_334",
        Some(InternalTarget::Minion(id)),
    );
    for _ in 0..3 {
        let c = instance(&mut g, "EX1_091");
        g.pm(PlayerId::One).hand.push(c);
    }
    let c = instance(&mut g, "EX1_414");
    g.pm(PlayerId::One).hand.push(c);
    g.refresh_handles();
    roundtrip(&g);
    assert!(generated_hand_choices(&g.content, Class::Priest)
        .unwrap()
        .contains(&"EX1_414".into()));
    assert!(!inspect_deck(&g.content, Class::Priest, &vec!["EX1_414".into(); 30]).is_empty());
}
#[test]
fn v45_mass_dispel_closes_sources_and_draws_once() {
    let mut g = setup();
    let a = body(&mut g, PlayerId::Two, "EX1_350");
    let b = body(&mut g, PlayerId::Two, "EX1_335");
    damage_mark(&mut g, b, 1);
    cast(&mut g, PlayerId::One, "EX1_626", None);
    assert!(g.p(PlayerId::Two).board.iter().all(|m| m.silenced));
    assert_eq!(stats(&g, b).0, 0);
    assert!(g.locate(a).is_some());
    assert_eq!(g.p(PlayerId::One).fatigue, 1);
}
#[test]
fn v45_legacy_zero_fields_and_healed_wire_numbers_stay_byte_equal() {
    let mut g = setup();
    g.content = Arc::new(game_content::classic_classes_v44().unwrap());
    let state = serde_json::to_string(&g.state).unwrap();
    assert!(!state.contains("shadowform_rank"));
    assert!(!state.contains("temporary_control"));
    assert!(g
        .observe(PlayerId::One)
        .players
        .iter()
        .all(|p| p.hero_power_card_id.is_none()));
    let e = PlayerEvent::Healed {
        target: Target::Hero(PlayerId::One),
        amount: 2,
        target_card: None,
        target_owner: None,
        source: None,
        life_before: None,
        life_after: None,
    };
    assert_eq!(
        serde_json::to_string(&e).unwrap(),
        "{\"Healed\":{\"target\":{\"Hero\":\"One\"},\"amount\":2}}"
    );
}

#[test]
fn v45_converted_max_healing_damage_uses_wide_hero_and_saturating_minion_paths() {
    let mut g = setup();
    body(&mut g, PlayerId::One, "EX1_591");
    let id = body(&mut g, PlayerId::Two, "CS2_120");
    damage_mark(&mut g, id, 1);
    let source = LogSource::HeroPower {
        owner: PlayerId::One,
    };
    let mut ev = vec![];
    g.priest_plan(
        PlayerId::One,
        true,
        Some(&source),
        vec![],
        vec![
            (InternalTarget::Hero(PlayerId::Two), u32::MAX),
            (InternalTarget::Minion(id), u32::MAX),
        ],
        &mut ev,
    );
    assert_eq!(g.p(PlayerId::Two).health, i32::MIN);
    let (p, i) = g.locate(id).unwrap();
    assert_eq!(g.p(p).board[i].damage, u32::MAX);
    assert!(!ev.iter().any(|e| matches!(e, Event::Heal { .. })));
    assert_eq!(
        ev.iter()
            .filter(|e| matches!(e,Event::Damage{amount,..}if *amount==u32::MAX))
            .count(),
        2
    );
}
#[test]
fn v45_wide_divine_spirit_hypothesis_is_not_capped_at_one_hundred_thousand() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_182");
    for _ in 0..18 {
        cast(
            &mut g,
            PlayerId::One,
            "CS2_236",
            Some(InternalTarget::Minion(id)),
        );
    }
    assert_eq!(stats(&g, id).1, 5 * 262144);
    roundtrip(&g);
}
#[test]
fn v45_hidden_deck_limits_are_not_relaxed_by_copy_hand_allowance() {
    for id in ["EX1_091", "EX1_414"] {
        let mut g = setup();
        for _ in 0..3 {
            let c = instance(&mut g, id);
            g.pm(PlayerId::Two).deck.push(c);
        }
        g.refresh_handles();
        let view = g.observe(PlayerId::One);
        let hidden = HiddenHypothesis {
            decks: std::array::from_fn(|i| {
                g.state.players[i]
                    .deck
                    .iter()
                    .map(|c| c.card.clone())
                    .collect()
            }),
            opponent_hand: vec![],
            opponent_secrets: vec![],
            simulation_seed: 1,
        };
        assert!(
            Game::from_hypothesis(g.content.clone(), &view, hidden).is_err(),
            "{id}"
        );
    }
}
#[test]
fn v45_copied_shadowform_replaces_non_priest_power() {
    let mut g = setup();
    g.pm(PlayerId::One).class = Class::Mage;
    cast(&mut g, PlayerId::One, "EX1_625", None);
    assert_eq!(g.power(PlayerId::One).id.0, "EX1_625t");
    roundtrip(&g);
}
#[test]
fn v45_closed_shapes_reject_drift_foreign_flags_and_legacy_rules() {
    let c = game_content::classic_classes_v45().unwrap();
    assert_eq!(
        rules_profile(&c.identity().ruleset_id),
        Some((116, "engine-slice-v107"))
    );
    for (id, mode) in [
        ("EX1_334", 0),
        ("EX1_345t", 1),
        ("EX1_625t", 2),
        ("EX1_008", 3),
    ] {
        let mut cards = c.cards().clone();
        let d = cards.get_mut(&id.into()).unwrap();
        match mode {
            0 => d.cost = 3,
            1 => d.collectible = true,
            2 => {
                d.effects = vec![EffectOp::Damage {
                    amount: 3,
                    target: EffectTarget::Chosen,
                }]
            }
            _ => d.healing_to_damage = true,
        }
        assert!(
            ContentCatalog::checked_parts(c.manifest().clone(), cards, "drift".into()).is_err(),
            "{id}"
        );
    }
    let mut m = c.manifest().clone();
    m.ruleset_id = "classic-slice-rules-v106".into();
    assert!(ContentCatalog::checked_parts(m, c.cards().clone(), "wrong-profile".into()).is_err());
}
#[test]
fn v45_real_actions_full_replay_and_json_roundtrip() {
    let content = Arc::new(game_content::classic_classes_v45().unwrap());
    let mut deck: Vec<_> = content
        .cards()
        .values()
        .filter(|c| c.class == Class::Priest && c.collectible)
        .map(|c| c.id.clone())
        .collect();
    for id in ["CS2_120", "CS2_120", "CS2_200", "CS2_200", "EX1_008"] {
        deck.push(id.into());
    }
    let mut played = std::collections::BTreeSet::new();
    for seed in 0..4 {
        let config = GameConfig {
            seed,
            classes: [Class::Priest; 2],
            decks: [deck.clone(), deck.clone()],
        };
        let mut g = Game::new(content.clone(), config.clone()).unwrap();
        let mut replay = FullReplay::new(&g, config).unwrap();
        for _ in 0..600 {
            if g.outcome().is_some() {
                break;
            }
            let p = if g.phase() == Phase::Mulligan {
                PlayerId::ALL
                    .into_iter()
                    .find(|p| !g.p(*p).mulligan_done)
                    .unwrap()
            } else {
                g.active_player()
            };
            let view = g.observe(p);
            let action = if g.phase() == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else {
                view.legal_actions
                    .iter()
                    .find(|a| matches!(a.action, Action::PlayCard { .. }))
                    .or_else(|| {
                        view.legal_actions
                            .iter()
                            .find(|a| matches!(a.action, Action::Attack { .. }))
                    })
                    .or_else(|| {
                        view.legal_actions
                            .iter()
                            .find(|a| matches!(a.action, Action::UseHeroPower { .. }))
                    })
                    .map_or(Action::EndTurn, |a| a.action.clone())
            };
            if let Action::PlayCard { card, .. } = &action {
                if let Some(c) = view.hand.iter().find(|c| c.handle == *card) {
                    played.insert(c.card_id.clone());
                }
            }
            replay.apply_and_record(&mut g, p, action).unwrap();
        }
        let wire = serde_json::to_string(&replay).unwrap();
        let decoded: FullReplay = serde_json::from_str(&wire).unwrap();
        assert_eq!(
            decoded
                .replay(content.clone())
                .unwrap()
                .full_information_digest(),
            g.full_information_digest()
        );
    }
    assert!(played
        .iter()
        .any(|id| content.card(id).unwrap().class == Class::Priest));
}
#[test]
fn v45_cloned_runs_copy_rng_and_lifecycles_are_deterministic() {
    let mut a = setup();
    for name in ["CS2_120", "CS2_200", "EX1_091"] {
        let c = instance(&mut a, name);
        a.pm(PlayerId::Two).deck.push(c);
    }
    let mut b = a.clone();
    for card in ["EX1_339", "EX1_345", "CS2_003", "EX1_625"] {
        let ea = cast(&mut a, PlayerId::One, card, None);
        let eb = cast(&mut b, PlayerId::One, card, None);
        assert_eq!(format!("{ea:?}"), format!("{eb:?}"));
        assert_eq!(a.full_information_digest(), b.full_information_digest());
    }
}
// Prepared lifecycle fixtures; the matrix regression replays real initial prefixes.
fn nightmare_fixture(order: &[&str], caster: PlayerId) -> Game {
    let mut g = setup();
    set_active(&mut g, caster);
    let id = body(&mut g, PlayerId::One, "CS2_120");
    for card in order {
        cast(&mut g, caster, card, Some(InternalTarget::Minion(id)));
    }
    g
}
fn nightmare_order_lifecycle(order: &[&str], marked: bool) {
    for caster in PlayerId::ALL {
        let mut actual = nightmare_fixture(order, caster);
        let m = &actual.p(PlayerId::One).board[0];
        assert!(m.silenced);
        assert_eq!(
            m.nightmare_casters,
            if marked { vec![caster] } else { vec![] }
        );
        assert_eq!(actual.minion_attack(m), if marked { 7 } else { 2 });
        assert_eq!(actual.minion_max_health(m), if marked { 8 } else { 3 });
        a2_save_checkpoint(&actual);
        let mut simulated = a2_rebuild(&actual);
        for turn in 0..2 {
            let actor = actual.active_player();
            let revision = actual.observe(actor).revision;
            actual
                .apply(
                    actor,
                    ActionRequest {
                        expected_revision: revision.clone(),
                        action: Action::EndTurn,
                    },
                )
                .unwrap();
            simulated
                .apply(
                    actor,
                    ActionRequest {
                        expected_revision: revision,
                        action: Action::EndTurn,
                    },
                )
                .unwrap();
            assert_eq!(actual.observe(caster), simulated.observe(caster));
            assert_eq!(
                actual.observe(caster).legal_actions,
                simulated.observe(caster).legal_actions
            );
            a2_save_checkpoint(&actual);
            let present = actual
                .p(PlayerId::One)
                .board
                .iter()
                .any(|m| m.card.card.0 == "CS2_120");
            assert_eq!(
                present,
                !marked || turn == 0,
                "correct caster {caster:?}, turn {turn}"
            );
        }
    }
}
#[test]
fn v45_nightmare_after_silence_roundtrips_and_expires_on_caster_turn() {
    nightmare_order_lifecycle(&["EX1_332", "DREAM_05"], true);
}
#[test]
fn v45_nightmare_before_silence_is_cleared_and_does_not_expire() {
    nightmare_order_lifecycle(&["DREAM_05", "EX1_332"], false);
}
#[test]
fn v45_nightmare_between_two_silences_is_cleared() {
    nightmare_order_lifecycle(&["EX1_332", "DREAM_05", "EX1_332"], false);
}
#[test]
fn v45_nightmare_source_marker_bounds_and_legacy_rejections_remain() {
    let g = nightmare_fixture(&["EX1_332", "DREAM_05"], PlayerId::One);
    a2_rebuild(&g);
    for malformed in 0..3 {
        let mut view = g.observe(g.active_player());
        match malformed {
            0 => view.players[0].board[0].nightmare_casters = vec![PlayerId::One; 31],
            1 => view.players[0].board[0].marked_health_reduction = None,
            2 => view.players[0].board[0].marked_attack_reduction = None,
            _ => unreachable!(),
        }
        assert!(matches!(
            Game::from_hypothesis(g.content.clone(), &view, a2_hidden(&g, g.active_player())),
            Err(RuleError::InvalidAction)
        ));
    }
    let mut legacy = g.clone();
    legacy.content = Arc::new(game_content::classic_classes_v44().unwrap());
    let view = legacy.observe(legacy.active_player());
    assert!(matches!(
        Game::from_hypothesis(
            legacy.content.clone(),
            &view,
            a2_hidden(&legacy, legacy.active_player())
        ),
        Err(RuleError::InvalidAction)
    ));
    legacy.pm(PlayerId::One).board[0].silenced = false;
    a2_rebuild(&legacy);
    let mut cards = g.content.cards().clone();
    cards.retain(|id, _| !id.0.starts_with("DREAM_") && id.0 != "EX1_572");
    let mut manifest = g.content.manifest().clone();
    manifest
        .card_ids
        .retain(|id| !id.0.starts_with("DREAM_") && id.0 != "EX1_572");
    let no_source =
        ContentCatalog::checked_parts(manifest, cards, "nightmare-source-removed".into()).unwrap();
    let mut absent = g.clone();
    absent.content = Arc::new(no_source);
    assert!(matches!(
        Game::from_hypothesis(
            absent.content.clone(),
            &absent.observe(absent.active_player()),
            a2_hidden(&absent, absent.active_player())
        ),
        Err(RuleError::InvalidAction)
    ));
    let mut unsupported = g;
    unsupported.content = Arc::new(game_content::classic_classes_v1().unwrap());
    assert!(matches!(
        Game::from_hypothesis(
            unsupported.content.clone(),
            &unsupported.observe(unsupported.active_player()),
            a2_hidden(&unsupported, unsupported.active_player())
        ),
        Err(RuleError::InvalidAction)
    ));
}
