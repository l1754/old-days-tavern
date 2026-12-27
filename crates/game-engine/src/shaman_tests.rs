//! Private prepared rule-unit tests; not GUI/replay-prefix acceptance.
#[path = "shaman_convergence_tests.rs"]
mod convergence;
use super::tests::{begin, set_active};
use super::*;
const ONE: PlayerId = PlayerId::One;
const TWO: PlayerId = PlayerId::Two;
fn prepared(seed: u64) -> Game {
    let c = Arc::new(game_content::classic_classes_v47().unwrap());
    let classes = [Class::Shaman; 2];
    prepared_with(c, classes, seed)
}
pub(super) fn prepared_with(c: Arc<ContentCatalog>, classes: [Class; 2], seed: u64) -> Game {
    let decks =
        classes.map(|class| game_content::fixed_deck_for(&c.identity().release_id, class).unwrap());
    let mut g = Game::new(
        c,
        GameConfig {
            seed,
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
        s.health = 30;
        s.armor = 0;
        s.fatigue = 0;
        s.mana = 10;
        s.max_mana = 10;
    }
    for p in PlayerId::ALL {
        deck(&mut g, p, &["CS2_182", "CS2_120"]);
    }
    // Rule-unit fixture has no legal-prefix claim; allow source-history guards to bind to played effects.
    g.state.revision = 100;
    g.refresh_handles();
    g
}
fn instance(g: &mut Game, card: &str) -> CardInstance {
    let id = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    CardInstance {
        id,
        card: card.into(),
        cost_increase: 0,
        cost_reduction: 0,
    }
}
fn deck(g: &mut Game, p: PlayerId, cards: &[&str]) {
    let cs = cards.iter().map(|c| instance(g, c)).collect();
    g.pm(p).deck = cs;
    g.refresh_handles();
}
pub(super) fn give(g: &mut Game, p: PlayerId, card: &str) -> EntityId {
    g.create_hand_card(p, card.into(), &mut vec![]);
    let id = g.p(p).hand.last().unwrap().id;
    g.refresh_handles();
    id
}
pub(super) fn body(g: &mut Game, p: PlayerId, card: &str) -> EntityId {
    let pos = g.p(p).board.len();
    let id = g.summon_token(p, &card.into(), pos, &mut vec![]).unwrap();
    let i = g.locate(id).unwrap().1;
    g.pm(p).board[i].summoned_turn = 0;
    g.refresh_handles();
    id
}
fn apply(g: &mut Game, p: PlayerId, a: Action) -> [Transition; 2] {
    assert!(
        g.legal_actions(p).iter().any(|x| x.action == a),
        "illegal {a:?}"
    );
    g.apply_for_both(
        p,
        ActionRequest {
            expected_revision: g.revision(),
            action: a,
        },
    )
    .unwrap()
}
pub(super) fn play_id(
    g: &mut Game,
    p: PlayerId,
    id: EntityId,
    t: Option<InternalTarget>,
) -> [Transition; 2] {
    g.refresh_handles();
    let c = g.p(p).hand.iter().find(|c| c.id == id).unwrap();
    let pos = (g.def(&c.card).kind == CardKind::Minion).then_some(g.p(p).board.len() as u8);
    let target = t.map(|t| match t {
        InternalTarget::Hero(p) => Target::Hero(p),
        InternalTarget::Minion(id) => Target::Minion(g.handle(p, id)),
    });
    apply(
        g,
        p,
        Action::PlayCard {
            card: g.handle(p, id),
            target,
            position: pos,
            choice: None,
        },
    )
}
pub(super) fn play(g: &mut Game, card: &str, t: Option<InternalTarget>) -> EntityId {
    let id = give(g, ONE, card);
    play_id(g, ONE, id, t);
    id
}
pub(super) fn stats(g: &Game, id: EntityId) -> (u32, u32) {
    let (p, i) = g.locate(id).unwrap();
    let m = &g.p(p).board[i];
    (
        g.minion_attack(m),
        g.minion_max_health(m).saturating_sub(m.damage),
    )
}
pub(super) fn end(g: &mut Game) {
    let p = g.active_player();
    apply(g, p, Action::EndTurn);
}
fn refresh_mana(g: &mut Game) {
    g.pm(ONE).mana = 10;
}
pub(super) fn attack(g: &mut Game, from: Option<EntityId>, to: InternalTarget) {
    g.refresh_handles();
    let attacker = from.map_or(Target::Hero(ONE), |id| Target::Minion(g.handle(ONE, id)));
    let target = match to {
        InternalTarget::Hero(p) => Target::Hero(p),
        InternalTarget::Minion(id) => Target::Minion(g.handle(ONE, id)),
    };
    apply(
        g,
        ONE,
        Action::Attack {
            attacker,
            defender: target,
        },
    );
}
fn hypothesis(g: &Game) -> Result<Game, RuleError> {
    let v = g.observe(g.active_player());
    Game::from_hypothesis(
        g.content.clone(),
        &v,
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
pub(super) fn roundtrip(g: &Game) {
    let h = hypothesis(g).expect("public state must reconstruct");
    assert_eq!(h.observe(g.active_player()), g.observe(g.active_player()));
}
#[test]
fn shaman_all_25_archive_cards_have_executable_legal_actions() {
    for id in [
        "CS2_037", "CS2_038", "CS2_039", "CS2_041", "CS2_042", "CS2_045", "CS2_046", "CS2_053",
        "EX1_238", "EX1_241", "EX1_243", "EX1_244", "EX1_245", "EX1_246", "EX1_247", "EX1_248",
        "EX1_250", "EX1_251", "EX1_258", "EX1_259", "EX1_565", "EX1_567", "EX1_575", "EX1_587",
        "NEW1_010",
    ] {
        let mut g = prepared(7);
        body(&mut g, ONE, "CS2_182");
        body(&mut g, TWO, "CS2_182");
        body(&mut g, TWO, "CS2_120");
        let card = give(&mut g, ONE, id);
        let h = g.handle(ONE, card);
        let a = g
            .legal_actions(ONE)
            .into_iter()
            .find(|a| matches!(a.action,Action::PlayCard{card,..} if card==h))
            .unwrap_or_else(|| panic!("missing {id}"));
        apply(&mut g, ONE, a.action);
        roundtrip(&g);
    }
}
#[test]
fn shaman_frost_shock_targets_only_enemy_and_freezes_with_spell_damage() {
    let mut g = prepared(1);
    body(&mut g, ONE, "CS2_052");
    let c = give(&mut g, ONE, "CS2_037");
    let h = g.handle(ONE, c);
    assert!(!g.legal_actions(ONE).iter().any(|a|matches!(a.action,Action::PlayCard{card,target:Some(Target::Hero(p)),..} if card==h&&p==ONE)));
    play_id(&mut g, ONE, c, Some(InternalTarget::Hero(TWO)));
    assert_eq!(g.p(TWO).health, 28);
    assert!(g.p(TWO).frozen);
}
#[test]
fn shaman_bolt_lava_and_fire_elemental_damage_values() {
    for (card, n) in [("EX1_238", 3), ("EX1_241", 5), ("CS2_042", 3)] {
        let mut g = prepared(2);
        play(&mut g, card, Some(InternalTarget::Hero(TWO)));
        assert_eq!(g.p(TWO).health, 30 - n);
    }
}
#[test]
fn shaman_fire_elemental_optional_target_and_windspeaker_friendly_only() {
    let mut g = prepared(3);
    play(&mut g, "EX1_587", None);
    let enemy = body(&mut g, TWO, "CS2_182");
    refresh_mana(&mut g);
    let id = give(&mut g, ONE, "EX1_587");
    let card = g.handle(ONE, id);
    let e = g.handle(ONE, enemy);
    assert!(!g.legal_actions(ONE).iter().any(|a|matches!(a.action,Action::PlayCard{card:c,target:Some(Target::Minion(t)),..} if c==card&&t==e)));
}
#[test]
fn shaman_overload_accumulates_locks_next_owner_turn_then_clears() {
    let mut g = prepared(4);
    play(&mut g, "EX1_243", None);
    play(&mut g, "EX1_247", None);
    assert_eq!(g.p(ONE).overload_pending, 3);
    assert_eq!(g.p(ONE).overload_locked, 0);
    end(&mut g);
    assert_eq!(g.p(TWO).mana, 10);
    end(&mut g);
    assert_eq!(
        (
            g.p(ONE).overload_pending,
            g.p(ONE).overload_locked,
            g.p(ONE).mana
        ),
        (0, 3, 7)
    );
    roundtrip(&g);
    end(&mut g);
    end(&mut g);
    assert_eq!((g.p(ONE).overload_locked, g.p(ONE).mana), (0, 10));
}
#[test]
fn shaman_overload_growth_and_excess_lock_capped_to_crystals() {
    let mut g = prepared(5);
    g.pm(ONE).max_mana = 2;
    play(&mut g, "EX1_250", None);
    end(&mut g);
    end(&mut g);
    assert_eq!(
        (g.p(ONE).max_mana, g.p(ONE).overload_locked, g.p(ONE).mana),
        (3, 3, 0)
    );
}
#[test]
fn shaman_unbound_play_trigger_not_amount_and_not_summon() {
    let mut g = prepared(6);
    let id = body(&mut g, ONE, "EX1_258");
    body(&mut g, ONE, "EX1_243");
    assert_eq!(stats(&g, id), (2, 4));
    play(&mut g, "EX1_250", None);
    assert_eq!(stats(&g, id), (3, 5));
    g.priest_silence(id, &mut vec![]);
    refresh_mana(&mut g);
    play(&mut g, "EX1_243", None);
    assert_eq!(stats(&g, id), (2, 4));
}
#[test]
fn shaman_counterspell_prevents_pending_overload_but_unbound_play_notification_remains() {
    let mut g = prepared(7);
    let id = body(&mut g, ONE, "EX1_258");
    set_active(&mut g, TWO);
    let c = give(&mut g, TWO, "EX1_287");
    play_id(&mut g, TWO, c, None);
    set_active(&mut g, ONE);
    play(&mut g, "EX1_238", Some(InternalTarget::Hero(TWO)));
    assert_eq!(g.p(TWO).health, 30);
    assert_eq!(g.p(ONE).overload_pending, 0);
    assert_eq!(stats(&g, id), (3, 5));
}
#[test]
fn shaman_forked_requires_two_distinct_minions_and_full_board_wolves_partial() {
    let mut g = prepared(8);
    body(&mut g, TWO, "CS2_182");
    let c = give(&mut g, ONE, "EX1_251");
    let h = g.handle(ONE, c);
    assert!(!g
        .legal_actions(ONE)
        .iter()
        .any(|a| matches!(a.action,Action::PlayCard{card,..} if card==h)));
    body(&mut g, TWO, "CS2_182");
    play_id(&mut g, ONE, c, None);
    assert_eq!(
        g.p(TWO).board.iter().map(|m| m.damage).collect::<Vec<_>>(),
        vec![2, 2]
    );
    for _ in 0..6 {
        body(&mut g, ONE, "CS2_182");
    }
    play(&mut g, "EX1_248", None);
    assert_eq!(g.p(ONE).board.len(), 7);
    assert_eq!(g.p(ONE).board.last().unwrap().card.card.0, "EX1_tk11");
    let c = give(&mut g, ONE, "EX1_248");
    let h = g.handle(ONE, c);
    assert!(!g
        .legal_actions(ONE)
        .iter()
        .any(|a| matches!(a.action,Action::PlayCard{card,..} if card==h)));
}
#[test]
fn shaman_storm_per_target_rolls_repeatable_add_spell_damage_and_velen() {
    let mut saw_mixed = false;
    for seed in 0..16 {
        let mut a = prepared(seed);
        body(&mut a, ONE, "CS2_052");
        body(&mut a, ONE, "EX1_350");
        for _ in 0..4 {
            body(&mut a, TWO, "EX1_563");
        }
        let mut b = a.clone();
        let mut expected_rng = a.state.rng.clone();
        let expected: Vec<_> = (0..4)
            .map(|_| (2 + expected_rng.below(2) as u32 + 1) * 2)
            .collect();
        play(&mut a, "EX1_259", None);
        play(&mut b, "EX1_259", None);
        assert_eq!(a.full_information_digest(), b.full_information_digest());
        let ds = a.p(TWO).board.iter().map(|m| m.damage).collect::<Vec<_>>();
        assert_eq!(ds, expected);
        assert_eq!(
            serde_json::to_value(&a.state.rng).unwrap(),
            serde_json::to_value(&expected_rng).unwrap()
        );
        assert!(ds.iter().all(|n| [6, 8].contains(n)));
        saw_mixed |= ds.windows(2).any(|w| w[0] != w[1]);
    }
    assert!(saw_mixed);
}
#[test]
fn shaman_storm_empty_board_does_not_consume_rng() {
    let mut g = prepared(9);
    let before = serde_json::to_value(&g.state.rng).unwrap();
    play(&mut g, "EX1_259", None);
    assert_eq!(serde_json::to_value(&g.state.rng).unwrap(), before);
}
#[test]
fn shaman_rockbiter_bloodlust_expire_and_no_weapon_attack_mutation() {
    let mut g = prepared(10);
    let id = body(&mut g, ONE, "CS2_182");
    play(&mut g, "EX1_247", None);
    play(&mut g, "CS2_045", Some(InternalTarget::Hero(ONE)));
    play(&mut g, "CS2_046", None);
    assert_eq!(g.attack_value(InternalTarget::Hero(ONE)), 5);
    assert_eq!(stats(&g, id).0, 7);
    assert_eq!(
        g.def(&g.p(ONE).weapon.as_ref().unwrap().card.card).attack,
        2
    );
    roundtrip(&g);
    end(&mut g);
    assert_eq!(g.p(ONE).hero_attack_bonus, 0);
    assert_eq!(stats(&g, id).0, 4);
}
#[test]
fn shaman_granted_windfury_counts_two_total_and_survives_new_grant_after_silence() {
    let mut g = prepared(11);
    let id = body(&mut g, ONE, "CS2_182");
    attack(&mut g, Some(id), InternalTarget::Hero(TWO));
    g.priest_silence(id, &mut vec![]);
    play(&mut g, "CS2_039", Some(InternalTarget::Minion(id)));
    attack(&mut g, Some(id), InternalTarget::Hero(TWO));
    assert_eq!(g.p(TWO).health, 22);
    assert_eq!(g.p(ONE).board[0].attacks, 2);
    refresh_mana(&mut g);
    play(&mut g, "CS2_039", Some(InternalTarget::Minion(id)));
    assert!(!g.legal_actions(ONE).iter().any(|a| matches!(
        a.action,
        Action::Attack {
            attacker: Target::Minion(_),
            ..
        }
    )));
    roundtrip(&g);
}
#[test]
fn shaman_doomhammer_two_hero_attacks_break_and_replacement_keep_counter() {
    for replace in [false, true] {
        let mut g = prepared(12);
        play(&mut g, "EX1_567", None);
        attack(&mut g, None, InternalTarget::Hero(TWO));
        if replace {
            play(&mut g, "EX1_247", None);
            assert!(!g.legal_actions(ONE).iter().any(|a| matches!(
                a.action,
                Action::Attack {
                    attacker: Target::Hero(ONE),
                    ..
                }
            )));
        } else {
            g.pm(ONE).weapon.as_mut().unwrap().durability = 1;
            attack(&mut g, None, InternalTarget::Hero(TWO));
            assert!(g.p(ONE).weapon.is_none());
            assert_eq!(g.p(ONE).hero_attacks, 2);
            roundtrip(&g);
        }
    }
}
#[test]
fn shaman_alakir_four_keywords_charge_and_dust_devil_sickness() {
    let mut g = prepared(13);
    let id = play(&mut g, "NEW1_010", None);
    let m = &g.p(ONE).board[g.locate(id).unwrap().1];
    assert!(m.divine_shield && g.minion_taunt(m) && g.minion_windfury(m));
    attack(&mut g, Some(id), InternalTarget::Hero(TWO));
    attack(&mut g, Some(id), InternalTarget::Hero(TWO));
    assert_eq!(g.p(TWO).health, 24);
    refresh_mana(&mut g);
    let dust = play(&mut g, "EX1_243", None);
    assert!(!g.legal_actions(ONE).iter().any(|a|matches!(a.action,Action::Attack{attacker:Target::Minion(h),..} if h==g.handle(ONE,dust))));
}
#[test]
fn shaman_far_sight_instance_reduction_floor_burn_fatigue_and_privacy() {
    let mut g = prepared(14);
    deck(&mut g, ONE, &["CS2_182"]);
    play(&mut g, "CS2_053", None);
    let c = g.p(ONE).hand.last().unwrap();
    assert_eq!(c.cost_reduction, 3);
    assert_eq!(g.instance_cost(ONE, c), 1);
    let own = serde_json::to_string(&g.observe(ONE)).unwrap();
    let other = serde_json::to_string(&g.observe(TWO)).unwrap();
    assert!(own.contains("cost_reduction"));
    assert!(!other.contains("cost_reduction"));
    roundtrip(&g);
    let c = c.id;
    play_id(&mut g, ONE, c, None);
    assert_eq!(g.p(ONE).board[0].card.cost_reduction, 3);
    roundtrip(&g);
    refresh_mana(&mut g);
    play(&mut g, "CS2_053", None);
    assert_eq!(g.p(ONE).fatigue, 1);
    let mut b = prepared(15);
    deck(&mut b, ONE, &["CS2_120"]);
    for _ in 0..9 {
        give(&mut b, ONE, "CS2_120");
    }
    let c = give(&mut b, ONE, "CS2_053");
    play_id(&mut b, ONE, c, None);
    assert_eq!(b.p(ONE).hand.last().unwrap().cost_reduction, 3);
}
#[test]
fn shaman_ancestral_multiple_rebirths_base_stats_and_current_controller() {
    let mut g = prepared(16);
    let id = body(&mut g, ONE, "CS2_182");
    play(&mut g, "CS2_038", Some(InternalTarget::Minion(id)));
    play(&mut g, "CS2_038", Some(InternalTarget::Minion(id)));
    g.priest_transfer(id, TWO, true, false, &mut vec![]);
    g.pm(TWO).board[0].attack_bonus = 6;
    roundtrip(&g);
    g.checkpoint_with_destroyed(&mut vec![], &[id]);
    assert!(g.p(ONE).board.is_empty());
    assert_eq!(g.p(TWO).board.len(), 2);
    for m in &g.p(TWO).board {
        assert_eq!(
            (
                g.minion_attack(m),
                g.minion_max_health(m),
                m.damage,
                m.ancestral_spirits
            ),
            (4, 5, 0, 0)
        );
    }
}
#[test]
fn shaman_ancestral_silence_clears_transform_clears_but_new_enchant_on_silenced_works() {
    let mut g = prepared(17);
    let id = body(&mut g, ONE, "CS2_182");
    play(&mut g, "CS2_038", Some(InternalTarget::Minion(id)));
    g.priest_silence(id, &mut vec![]);
    assert_eq!(g.p(ONE).board[0].ancestral_spirits, 0);
    play(&mut g, "CS2_038", Some(InternalTarget::Minion(id)));
    g.checkpoint_with_destroyed(&mut vec![], &[id]);
    assert_eq!(g.p(ONE).board.len(), 1);
    let id = g.p(ONE).board[0].card.id;
    refresh_mana(&mut g);
    play(&mut g, "CS2_038", Some(InternalTarget::Minion(id)));
    play(&mut g, "EX1_246", Some(InternalTarget::Minion(id)));
    assert_eq!(g.p(ONE).board[0].ancestral_spirits, 0);
    assert_eq!(g.p(ONE).board[0].card.card.0, "hexfrog");
    assert_eq!(g.def(&"hexfrog".into()).race, Some(Race::Beast));
    assert_eq!(g.def(&"EX1_tk11".into()).race, None);
}
#[test]
fn shaman_ancestral_intrinsic_rattle_order_and_full_board_no_battlecry() {
    let mut g = prepared(18);
    let id = body(&mut g, ONE, "EX1_556");
    play(&mut g, "CS2_038", Some(InternalTarget::Minion(id)));
    for _ in 0..6 {
        body(&mut g, ONE, "CS2_182");
    }
    g.checkpoint_with_destroyed(&mut vec![], &[id]);
    assert_eq!(g.p(ONE).board.len(), 7);
    assert!(g.p(ONE).board.iter().any(|m| m.card.card.0 == "skele21"));
    assert!(!g.p(ONE).board.iter().any(|m| m.card.card.0 == "EX1_556"));
}
#[test]
fn shaman_earth_shock_silences_shield_before_damage_and_ancestral_heals_then_taunt() {
    let mut g = prepared(19);
    let id = body(&mut g, TWO, "EX1_008");
    play(&mut g, "EX1_245", Some(InternalTarget::Minion(id)));
    assert!(g.locate(id).is_none());
    let id = body(&mut g, ONE, "CS2_182");
    g.pm(ONE).board[0].damage = 4;
    play(&mut g, "CS2_041", Some(InternalTarget::Minion(id)));
    assert_eq!(stats(&g, id), (4, 5));
    assert!(g.minion_taunt(&g.p(ONE).board[0]));
}
#[test]
fn shaman_totemic_might_printed_tribe_after_silence_and_flametongue_live_aura() {
    let mut g = prepared(20);
    let a = body(&mut g, ONE, "CS2_050");
    let t = body(&mut g, ONE, "EX1_565");
    let b = body(&mut g, ONE, "CS2_182");
    assert_eq!((stats(&g, a).0, stats(&g, b).0), (3, 6));
    g.priest_silence(a, &mut vec![]);
    play(&mut g, "EX1_244", None);
    assert_eq!((stats(&g, a).1, stats(&g, t).1, stats(&g, b).1), (3, 5, 5));
    g.priest_silence(t, &mut vec![]);
    g.recompute_auras();
    assert_eq!((stats(&g, a).0, stats(&g, b).0), (1, 4));
    roundtrip(&g);
}
#[test]
fn shaman_mana_tide_only_owner_end_draw_and_silence_stops_trigger() {
    let mut g = prepared(21);
    let id = body(&mut g, ONE, "EX1_575");
    let n = g.p(ONE).hand.len();
    end(&mut g);
    assert_eq!(g.p(ONE).hand.len(), n + 1);
    end(&mut g);
    assert_eq!(g.p(ONE).hand.len(), n + 2);
    g.priest_silence(id, &mut vec![]);
    let n = g.p(ONE).hand.len();
    end(&mut g);
    assert_eq!(g.p(ONE).hand.len(), n);
}
#[test]
fn shaman_new_public_fields_reject_pre118_and_source_less_candidates() {
    let mut g = prepared(22);
    let id = body(&mut g, ONE, "CS2_182");
    play(&mut g, "CS2_039", Some(InternalTarget::Minion(id)));
    play(&mut g, "CS2_038", Some(InternalTarget::Minion(id)));
    roundtrip(&g);
    let mut v = g.observe(ONE);
    v.players[0].board[0].ancestral_spirits = 255;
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
        simulation_seed: 0,
    };
    assert!(Game::from_hypothesis(g.content.clone(), &v, hidden).is_err());
}

#[test]
fn shaman_catalog_and_profile_are_registered() {
    let c = game_content::classic_classes_v47().expect("v47 catalog");
    assert_eq!(
        rules_profile(&c.identity().ruleset_id),
        Some((118, "engine-slice-v109"))
    );
}
