//! Additional prepared rule units only; NOT legal opening prefixes, AI or GUI evidence.
#[path = "shaman_instance_tests.rs"]
mod instances;
#[path = "shaman_source_guard_tests.rs"]
mod temporary_sources;
use super::*;

fn fresh(release: &str, classes: [Class; 2]) -> Game {
    let c = Arc::new(
        game_content::available_catalogs()
            .unwrap()
            .into_iter()
            .find(|c| c.identity().release_id == release)
            .unwrap(),
    );
    let decks = classes.map(|class| game_content::fixed_deck_for(release, class).unwrap());
    let mut g = Game::new(
        c,
        GameConfig {
            seed: 47,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, ONE);
    for p in PlayerId::ALL {
        let s = g.pm(p);
        s.hand.clear();
        s.deck.clear();
        s.board.clear();
        s.graveyard.clear();
        s.mana = 10;
        s.max_mana = 10;
        s.fatigue = 0;
    }
    g.state.revision = 100;
    g.refresh_handles();
    g
}
fn reconstruct(g: &Game, v: &PlayerObservation) -> Result<Game, RuleError> {
    Game::from_hypothesis(
        g.content.clone(),
        v,
        HiddenHypothesis {
            decks: std::array::from_fn(|i| {
                g.state.players[i]
                    .deck
                    .iter()
                    .map(|c| c.card.clone())
                    .collect()
            }),
            opponent_hand: g
                .p(v.viewer.other())
                .hand
                .iter()
                .map(|c| c.card.clone())
                .collect(),
            opponent_secrets: g
                .p(v.viewer.other())
                .secrets
                .iter()
                .map(|s| s.card.card.clone())
                .collect(),
            simulation_seed: 42,
        },
    )
}
fn both_roundtrip(g: &Game) {
    let p = g.active_player();
    let v = g.observe(p);
    let h = reconstruct(g, &v).expect("active viewer reconstruction");
    assert_eq!(h.observe(p), v);
    assert_eq!(h.legal_actions(p), g.legal_actions(p));
    // Non-active reconstruction is deliberately unsupported; compare both projected marker sets.
    assert!(reconstruct(g, &g.observe(p.other())).is_err());
    for owner in PlayerId::ALL {
        let a = g.observe(p.other());
        let b = h.observe(p.other());
        let markers = |v: &PlayerObservation| {
            v.players[owner.index()]
                .board
                .iter()
                .map(|m| {
                    (
                        m.card_id.clone(),
                        m.cost_reduction,
                        m.granted_windfury,
                        m.ancestral_spirits,
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(markers(&a), markers(&b));
    }
}
#[test]
fn shaman_ancestral_healing_auchenai_damage_shield_and_velen() {
    for shield in [false, true] {
        let mut g = prepared(30);
        body(&mut g, ONE, "EX1_591");
        body(&mut g, ONE, "EX1_350");
        body(&mut g, ONE, "CS2_052");
        let id = body(&mut g, TWO, if shield { "EX1_008" } else { "EX1_563" });
        play(&mut g, "CS2_041", Some(InternalTarget::Minion(id)));
        if shield {
            let (p, i) = g.locate(id).unwrap();
            assert!(!g.p(p).board[i].divine_shield);
            assert!(g.minion_taunt(&g.p(p).board[i]));
            assert_eq!(g.p(p).board[i].damage, 0);
        } else {
            assert!(g.locate(id).is_none());
        }
    }
    let mut g = prepared(31);
    let id = body(&mut g, ONE, "CS2_182");
    body(&mut g, TWO, "EX1_591");
    g.pm(ONE).board[0].damage = 4;
    play(&mut g, "CS2_041", Some(InternalTarget::Minion(id)));
    assert_eq!(stats(&g, id), (4, 5));
}
#[test]
fn shaman_far_sight_actual_full_hand_burn_after_gadgetzan_trigger() {
    let mut g = prepared(32);
    body(&mut g, ONE, "EX1_095");
    deck(&mut g, ONE, &["CS2_182", "CS2_120"]);
    for _ in 0..9 {
        give(&mut g, ONE, "CS2_120");
    }
    let id = give(&mut g, ONE, "CS2_053");
    let transitions = play_id(&mut g, ONE, id, None);
    assert_eq!(g.p(ONE).hand.len(), 10);
    assert!(g.p(ONE).deck.is_empty());
    assert!(g.p(ONE).hand.iter().all(|c| c.cost_reduction == 0));
    let burned = g
        .p(ONE)
        .graveyard
        .iter()
        .find(|c| c.card.0 == "CS2_182")
        .expect("Far Sight draw burned");
    assert_eq!(burned.cost_reduction, 0);
    assert!(transitions[0]
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Burned { .. })));
}
#[test]
fn shaman_far_sight_floor_instance_bounce_and_new_copy_reset() {
    let mut g = prepared(33);
    deck(&mut g, ONE, &["CS2_120"]);
    let sibling = give(&mut g, ONE, "CS2_120");
    play(&mut g, "CS2_053", None);
    let drawn = g.p(ONE).hand.last().unwrap().clone();
    assert_ne!(drawn.id, sibling);
    assert_eq!(g.instance_cost(ONE, &drawn), 0);
    assert_eq!(
        g.p(ONE)
            .hand
            .iter()
            .find(|c| c.id == sibling)
            .unwrap()
            .cost_reduction,
        0
    );
    play_id(&mut g, ONE, drawn.id, None);
    g.return_minion_to_owner_hand(drawn.id, 0, &mut vec![]);
    assert_eq!(
        g.p(ONE)
            .hand
            .iter()
            .find(|c| c.id == drawn.id)
            .unwrap()
            .cost_reduction,
        3
    );
    let copy = give(&mut g, ONE, "CS2_120");
    assert_eq!(
        g.p(ONE)
            .hand
            .iter()
            .find(|c| c.id == copy)
            .unwrap()
            .cost_reduction,
        0
    );
    both_roundtrip(&g);
}
#[test]
fn shaman_illegal_overload_play_is_atomic_without_unbound_or_pending() {
    let mut g = prepared(34);
    let id = body(&mut g, ONE, "EX1_258");
    let card = give(&mut g, ONE, "EX1_238");
    g.pm(ONE).mana = 0;
    g.refresh_handles();
    let before = g.full_information_digest();
    let a = Action::PlayCard {
        card: g.handle(ONE, card),
        target: Some(Target::Hero(TWO)),
        position: None,
        choice: None,
    };
    assert!(g
        .apply_for_both(
            ONE,
            ActionRequest {
                expected_revision: g.revision(),
                action: a
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    assert_eq!(stats(&g, id), (2, 4));
    assert_eq!(g.p(ONE).overload_pending, 0);
}
#[test]
fn shaman_each_overload_card_adds_exact_archive_amount_and_unbound_once() {
    for (card, n) in [
        ("EX1_238", 1),
        ("EX1_241", 2),
        ("EX1_243", 2),
        ("EX1_247", 1),
        ("EX1_248", 2),
        ("EX1_250", 3),
        ("EX1_251", 2),
        ("EX1_259", 2),
        ("EX1_567", 2),
    ] {
        let mut g = prepared(35);
        let id = body(&mut g, ONE, "EX1_258");
        body(&mut g, TWO, "EX1_563");
        body(&mut g, TWO, "EX1_563");
        let t = matches!(card, "EX1_238" | "EX1_241").then_some(InternalTarget::Hero(TWO));
        play(&mut g, card, t);
        assert_eq!(g.p(ONE).overload_pending, n, "{card}");
        assert_eq!(stats(&g, id), (3, 5), "{card}");
        both_roundtrip(&g);
    }
}
#[test]
fn shaman_enemy_windfury_and_friendly_windspeaker_grant_without_attack_refresh() {
    let mut g = prepared(36);
    let enemy = body(&mut g, TWO, "CS2_182");
    play(&mut g, "CS2_039", Some(InternalTarget::Minion(enemy)));
    assert!(g.p(TWO).board[0].granted_windfury);
    let friendly = body(&mut g, ONE, "CS2_182");
    attack(&mut g, Some(friendly), InternalTarget::Hero(TWO));
    play(&mut g, "EX1_587", Some(InternalTarget::Minion(friendly)));
    assert_eq!(g.p(ONE).board[0].attacks, 1);
    attack(&mut g, Some(friendly), InternalTarget::Hero(TWO));
    assert_eq!(g.p(ONE).board[0].attacks, 2);
    both_roundtrip(&g);
}
#[test]
fn shaman_ancestral_reborn_battlecry_is_not_played_and_transform_clears_grants() {
    let mut g = prepared(37);
    let id = body(&mut g, ONE, "CS2_042");
    play(&mut g, "CS2_038", Some(InternalTarget::Minion(id)));
    g.checkpoint_with_destroyed(&mut vec![], &[id]);
    assert_eq!(g.p(TWO).health, 30);
    assert_eq!(g.p(ONE).board.len(), 1);
    let id = g.p(ONE).board[0].card.id;
    refresh_mana(&mut g);
    play(&mut g, "CS2_039", Some(InternalTarget::Minion(id)));
    play(&mut g, "CS2_038", Some(InternalTarget::Minion(id)));
    play(&mut g, "EX1_246", Some(InternalTarget::Minion(id)));
    let frog = &g.p(ONE).board[0];
    assert!(!frog.granted_windfury);
    assert_eq!(frog.ancestral_spirits, 0);
    assert_eq!(frog.card.cost_reduction, 0);
}
#[test]
fn shaman_cross_class_transferred_enchants_reconstruct_both_views() {
    let mut g = fresh("classic-4944-classes-v47", [Class::Shaman, Class::Priest]);
    let id = body(&mut g, ONE, "CS2_182");
    play(&mut g, "CS2_039", Some(InternalTarget::Minion(id)));
    play(&mut g, "CS2_038", Some(InternalTarget::Minion(id)));
    g.priest_transfer(id, TWO, true, false, &mut vec![]);
    g.refresh_handles();
    both_roundtrip(&g);
    let (p, i) = g.locate(id).unwrap();
    assert_eq!(p, TWO);
    assert!(g.p(p).board[i].granted_windfury);
    assert_eq!(g.p(p).board[i].ancestral_spirits, 1);
}
#[test]
fn shaman_new_markers_require_reachable_sources_not_merely_catalog_presence() {
    let mut g = fresh("classic-4944-classes-v47", [Class::Warrior; 2]);
    body(&mut g, ONE, "CS2_182");
    give(&mut g, ONE, "CS2_120");
    let v = g.observe(ONE);
    reconstruct(&g, &v).unwrap();
    for marker in 0..6 {
        let mut bad = v.clone();
        match marker {
            0 => {
                bad.players[0].board[0].granted_windfury = true;
                bad.players[0].board[0].windfury = true;
            }
            1 => bad.players[0].board[0].ancestral_spirits = 1,
            2 => bad.players[0].overload_pending = 1,
            3 => bad.players[0].overload_locked = 1,
            4 => bad.hand[0].cost_reduction = 3,
            _ => bad.players[0].board[0].cost_reduction = 3,
        };
        assert!(
            reconstruct(&g, &bad).is_err(),
            "accepted source-less marker {marker}"
        );
    }
}
#[test]
fn shaman_pre118_rejects_all_new_public_markers_and_zero_fields_stay_omitted() {
    let mut g = fresh("classic-4944-classes-v46", [Class::Warrior; 2]);
    body(&mut g, ONE, "CS2_182");
    give(&mut g, ONE, "CS2_120");
    let v = g.observe(ONE);
    reconstruct(&g, &v).unwrap();
    let text = serde_json::to_string(&v).unwrap();
    let state = serde_json::to_string(&g.state).unwrap();
    for key in [
        "overload_pending",
        "overload_locked",
        "cost_reduction",
        "granted_windfury",
        "ancestral_spirits",
    ] {
        assert!(!text.contains(key));
        assert!(!state.contains(key));
    }
    for marker in 0..6 {
        let mut bad = v.clone();
        match marker {
            0 => bad.players[0].overload_pending = 1,
            1 => bad.players[0].overload_locked = 1,
            2 => bad.hand[0].cost_reduction = 3,
            3 => bad.players[0].board[0].cost_reduction = 3,
            4 => {
                bad.players[0].board[0].granted_windfury = true;
                bad.players[0].board[0].windfury = true;
            }
            _ => bad.players[0].board[0].ancestral_spirits = 1,
        };
        assert!(reconstruct(&g, &bad).is_err(), "pre118 marker {marker}");
    }
}
#[test]
fn shaman_observation_hides_opponent_discount_deck_rng_and_secret_identity() {
    let mut g = prepared(38);
    give(&mut g, TWO, "CS2_182");
    g.pm(TWO).hand[0].cost_reduction = 3;
    let a = g.observe(ONE);
    let mut changed = g.clone();
    changed.pm(TWO).hand[0].card = "CS2_120".into();
    changed.pm(TWO).hand[0].cost_reduction = 6;
    changed.pm(TWO).deck.reverse();
    changed.state.rng.next();
    changed.refresh_handles();
    assert_eq!(a, changed.observe(ONE));
    let text = serde_json::to_string(&a).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    for key in ["simulation_seed", "rng", "cost_reduction"] {
        assert!(value.get(key).is_none(), "leaked {key}");
    }
    assert!(!text.contains("cost_reduction"));
}
#[test]
fn shaman_far_sight_fatigue_does_not_discount_existing_hand() {
    let mut g = prepared(39);
    deck(&mut g, ONE, &[]);
    give(&mut g, ONE, "CS2_120");
    play(&mut g, "CS2_053", None);
    assert_eq!(g.p(ONE).fatigue, 1);
    assert_eq!(g.p(ONE).health, 29);
    assert!(g.p(ONE).hand.iter().all(|c| c.cost_reduction == 0));
}
