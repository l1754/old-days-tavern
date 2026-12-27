//! Independent v46 high-risk boundary tests; register as a root test module.
//! Except the named FullReplay test, these are prepared rule-unit fixtures:
//! not legal prefixes, not AI evidence, and not disk/storage evidence.
//! Source tiers: history A=fixed4944, B=dated simulator, C=frozen engineering assumption.
use super::tests::{begin, set_active};
use super::warlock_test_support::{catalog, game};
use super::*;
use std::collections::BTreeSet;

const WB_ONE: PlayerId = PlayerId::One;
const WB_TWO: PlayerId = PlayerId::Two;
const WB_BANE_POOL: [&str; 6] = [
    "EX1_306", "CS2_065", "EX1_319", "EX1_301", "CS2_059", "CS2_064",
];

fn wb_game(seed: u64) -> Game {
    wb_prepared_game(seed, [Class::Warlock; 2])
}

fn wb_prepared_game(seed: u64, classes: [Class; 2]) -> Game {
    let mut g = game(seed, classes);
    begin(&mut g);
    set_active(&mut g, WB_ONE);
    for p in PlayerId::ALL {
        let s = g.pm(p);
        s.hand.clear();
        s.deck.clear();
        s.board.clear();
        s.graveyard.clear();
        s.health = 30;
        s.fatigue = 0;
        s.mana = 10;
        s.max_mana = 10;
    }
    g.refresh_handles();
    g
}

fn wb_instance(g: &mut Game, id: &str) -> CardInstance {
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    CardInstance {
        id: entity,
        card: id.into(),
        cost_reduction: 0,
        cost_increase: 0,
    }
}

fn wb_give(g: &mut Game, p: PlayerId, id: &str) -> EntityId {
    assert!(g.p(p).hand.len() < 10, "fixture must have a hand slot");
    g.create_hand_card(p, id.into(), &mut vec![]);
    let entity = g.p(p).hand.last().unwrap().id;
    g.refresh_handles();
    entity
}

fn wb_deck(g: &mut Game, p: PlayerId, ids: &[&str]) {
    let cards = ids.iter().map(|id| wb_instance(g, id)).collect();
    g.pm(p).deck = cards;
    g.refresh_handles();
}

fn wb_body(g: &mut Game, p: PlayerId, id: &str) -> EntityId {
    let position = g.p(p).board.len();
    let entity = g
        .summon_token(p, &id.into(), position, &mut vec![])
        .unwrap();
    g.refresh_handles();
    entity
}

fn wb_apply(g: &mut Game, p: PlayerId, action: Action) -> [Transition; 2] {
    g.apply_for_both(
        p,
        ActionRequest {
            expected_revision: g.revision(),
            action,
        },
    )
    .unwrap()
}

fn wb_play_entity(
    g: &mut Game,
    p: PlayerId,
    entity: EntityId,
    target: Option<InternalTarget>,
    position: Option<usize>,
) -> [Transition; 2] {
    g.refresh_handles();
    let card_id = g
        .p(p)
        .hand
        .iter()
        .find(|c| c.id == entity)
        .unwrap()
        .card
        .clone();
    let is_minion = g.def(&card_id).kind == CardKind::Minion;
    let target = target.map(|t| match t {
        InternalTarget::Hero(owner) => Target::Hero(owner),
        InternalTarget::Minion(id) => Target::Minion(g.handle(p, id)),
    });
    let action = Action::PlayCard {
        card: g.handle(p, entity),
        target,
        position: is_minion.then(|| position.unwrap_or(g.p(p).board.len()) as u8),
        choice: None,
    };
    assert!(
        g.legal_actions(p).iter().any(|a| a.action == action),
        "{card_id:?}"
    );
    wb_apply(g, p, action)
}

fn wb_play(g: &mut Game, p: PlayerId, id: &str, target: Option<InternalTarget>) -> [Transition; 2] {
    let entity = wb_give(g, p, id);
    wb_play_entity(g, p, entity, target, None)
}

fn wb_refill(g: &mut Game, p: PlayerId) {
    g.pm(p).mana = 10;
    g.refresh_handles();
}

fn wb_cards(cards: &[CardInstance]) -> Vec<String> {
    cards.iter().map(|c| c.card.0.clone()).collect()
}

fn wb_rng(g: &Game) -> Vec<u8> {
    serde_json::to_vec(&g.state.rng).unwrap()
}

fn wb_stats(g: &Game, id: EntityId) -> (u32, u32) {
    let (p, i) = g.locate(id).unwrap();
    let m = &g.p(p).board[i];
    (
        g.minion_attack(m),
        g.minion_max_health(m).saturating_sub(m.damage),
    )
}

fn wb_cost(g: &Game, p: PlayerId, id: &str) -> u8 {
    g.observe(p)
        .hand
        .iter()
        .find(|c| c.card_id.0 == id)
        .unwrap()
        .cost
}

fn wb_discards(t: &Transition) -> Vec<CardId> {
    t.events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Discarded { card, .. } => Some(card.clone()),
            _ => None,
        })
        .collect()
}

fn wb_no_private_keys(v: &serde_json::Value) {
    match v {
        serde_json::Value::Object(m) => {
            for (key, child) in m {
                assert!(
                    !["seed", "rng", "rng_state", "deck_order", "opponent_hand"]
                        .contains(&key.as_str()),
                    "private key {key}"
                );
                wb_no_private_keys(child);
            }
        }
        serde_json::Value::Array(items) => {
            for child in items {
                wb_no_private_keys(child);
            }
        }
        _ => {}
    }
}

// A: fixed Demon metadata and Pact requirements; silence does not erase race.
#[test]
fn wb46_demon_metadata_and_pact_reject_normal_heroes() {
    let mut g = wb_game(1);
    for id in [
        "CS2_065", "EX1_319", "EX1_306", "EX1_301", "CS2_059", "CS2_064", "EX1_310", "EX1_304",
        "EX1_313", "EX1_323", "EX1_598", "EX1_614",
    ] {
        assert_eq!(g.def(&id.into()).race, Some(Race::Demon), "{id}");
    }
    assert_eq!(g.def(&"EX1_315".into()).race, None);
    let own = wb_body(&mut g, WB_ONE, "CS2_065");
    let enemy = wb_body(&mut g, WB_TWO, "EX1_614");
    let normal = wb_body(&mut g, WB_TWO, "CS2_182");
    wb_play(
        &mut g,
        WB_ONE,
        "EX1_332",
        Some(InternalTarget::Minion(enemy)),
    );
    let pact = wb_give(&mut g, WB_ONE, "NEW1_003");
    let handle = g.handle(WB_ONE, pact);
    let targets: Vec<_> = g
        .legal_actions(WB_ONE)
        .iter()
        .filter_map(|a| match a.action {
            Action::PlayCard { card, target, .. } if card == handle => target,
            _ => None,
        })
        .collect();
    assert!(targets.contains(&Target::Minion(g.handle(WB_ONE, own))));
    assert!(targets.contains(&Target::Minion(g.handle(WB_ONE, enemy))));
    assert!(!targets.contains(&Target::Minion(g.handle(WB_ONE, normal))));
    for p in PlayerId::ALL {
        assert!(!targets.contains(&Target::Hero(p)));
    }
}

// A targeting, C terminal destruction: both Demon heroes, never armor damage.
#[test]
fn wb46_pact_both_jaraxxus_heroes_are_targets_and_armor_does_not_save() {
    let mut g = wb_game(2);
    wb_play(&mut g, WB_ONE, "EX1_323", None);
    set_active(&mut g, WB_TWO);
    wb_play(&mut g, WB_TWO, "EX1_323", None);
    set_active(&mut g, WB_ONE);
    g.pm(WB_TWO).armor = 99;
    let pact = wb_give(&mut g, WB_ONE, "NEW1_003");
    let hand = g.handle(WB_ONE, pact);
    for p in PlayerId::ALL {
        assert!(g.legal_actions(WB_ONE).iter().any(|a| matches!(
            a.action,
            Action::PlayCard { card, target: Some(Target::Hero(owner)), .. }
                if card == hand && owner == p
        )));
    }
    let t = wb_play_entity(
        &mut g,
        WB_ONE,
        pact,
        Some(InternalTarget::Hero(WB_TWO)),
        None,
    );
    assert_eq!(g.observe(WB_ONE).outcome, Some(Outcome::Winner(WB_ONE)));
    for view in &t {
        assert!(view
            .events
            .iter()
            .any(|e| matches!(e, PlayerEvent::HeroDestroyed { .. })));
        assert!(!view
            .events
            .iter()
            .any(|e| matches!(e, PlayerEvent::Damaged { .. })));
    }
}

#[test]
fn wb46_pact_self_jaraxxus_is_not_rescued_by_healing() {
    let mut g = wb_game(3);
    wb_play(&mut g, WB_ONE, "EX1_323", None);
    wb_refill(&mut g, WB_ONE);
    g.pm(WB_ONE).armor = 40;
    wb_play(
        &mut g,
        WB_ONE,
        "NEW1_003",
        Some(InternalTarget::Hero(WB_ONE)),
    );
    assert_eq!(g.observe(WB_ONE).outcome, Some(Outcome::Winner(WB_TWO)));
}

// C: exactly below(current_hand_len), no replacement, source already left hand.
#[test]
fn wb46_discard_zero_one_two_cards_rng_and_public_identity() {
    for (source, count) in [("EX1_306", 1), ("EX1_310", 2)] {
        for available in 0..=3 {
            let mut g = wb_game(100 + available as u64);
            let fillers = ["CS2_231", "CS2_182", "CS2_120"];
            for id in fillers.iter().take(available) {
                wb_give(&mut g, WB_ONE, id);
            }
            let entity = wb_give(&mut g, WB_ONE, source);
            let mut expected = wb_cards(&g.p(WB_ONE).hand[..available]);
            let mut rng = g.state.rng.clone();
            let mut discarded = vec![];
            for _ in 0..count {
                if expected.is_empty() {
                    break;
                }
                let index = rng.below(expected.len());
                discarded.push(CardId(expected.remove(index)));
            }
            let t = wb_play_entity(&mut g, WB_ONE, entity, None, None);
            assert_eq!(wb_cards(&g.p(WB_ONE).hand), expected);
            assert_eq!(wb_rng(&g), serde_json::to_vec(&rng).unwrap());
            assert!(g.locate(entity).is_some());
            assert!(!g.p(WB_ONE).graveyard.iter().any(|c| c.id == entity));
            for view in &t {
                assert_eq!(wb_discards(view), discarded);
                assert!(!wb_discards(view).iter().any(|c| c.0 == source));
            }
            let opponent_wire = serde_json::to_string(&t[WB_TWO.index()]).unwrap();
            for survivor in expected {
                assert!(
                    !opponent_wire.contains(&survivor),
                    "unplayed hand leaked {survivor}"
                );
            }
        }
    }
}

#[test]
fn wb46_soulfire_discards_remaining_card_not_itself_and_stops_on_hero_lethal() {
    for lethal in [false, true] {
        let mut g = wb_game(4);
        wb_give(&mut g, WB_ONE, "CS2_182");
        let soul = wb_give(&mut g, WB_ONE, "EX1_308");
        g.pm(WB_TWO).health = if lethal { 4 } else { 30 };
        let rng = wb_rng(&g);
        let t = wb_play_entity(
            &mut g,
            WB_ONE,
            soul,
            Some(InternalTarget::Hero(WB_TWO)),
            None,
        );
        assert_eq!(wb_discards(&t[0]).len(), usize::from(!lethal));
        assert!(g.p(WB_ONE).graveyard.iter().any(|c| c.id == soul));
        if lethal {
            assert_eq!(g.observe(WB_ONE).outcome, Some(Outcome::Winner(WB_ONE)));
            assert_eq!(wb_cards(&g.p(WB_ONE).hand), ["CS2_182"]);
            assert_eq!(wb_rng(&g), rng);
        } else {
            assert!(g.p(WB_ONE).hand.is_empty());
            assert_eq!(wb_discards(&t[0]), vec![CardId::from("CS2_182")]);
        }
    }
}

// B missing-demon fallback; C no fatigue, exact slots and privacy.
#[test]
fn wb46_sense_zero_demons_two_private_imps_no_fatigue_or_rng() {
    let mut g = wb_game(5);
    g.pm(WB_ONE).fatigue = 6;
    let rng = wb_rng(&g);
    let t = wb_play(&mut g, WB_ONE, "EX1_317", None);
    assert_eq!(wb_cards(&g.p(WB_ONE).hand), ["EX1_317t", "EX1_317t"]);
    assert_eq!(g.p(WB_ONE).fatigue, 6);
    assert_eq!(g.p(WB_ONE).health, 30);
    assert_eq!(wb_rng(&g), rng);
    for e in &t[WB_TWO.index()].events {
        if let PlayerEvent::Created { card, .. } = e {
            assert_eq!(card, &None);
        }
    }
    assert_eq!(
        t[WB_ONE.index()]
            .events
            .iter()
            .filter(|e| matches!(
                e, PlayerEvent::Created { card: Some(c), .. } if c.0 == "EX1_317t"
            ))
            .count(),
        2
    );
    wb_no_private_keys(&serde_json::to_value(g.observe(WB_TWO)).unwrap());
}

#[test]
fn wb46_sense_one_demon_removes_instance_then_fills_one_imp() {
    let mut g = wb_game(6);
    wb_deck(&mut g, WB_ONE, &["CS2_231", "CS2_065", "CS2_182"]);
    let demon = g.p(WB_ONE).deck[1].id;
    let mut rng = g.state.rng.clone();
    assert_eq!(rng.below(1), 0);
    let t = wb_play(&mut g, WB_ONE, "EX1_317", None);
    assert_eq!(wb_cards(&g.p(WB_ONE).deck), ["CS2_231", "CS2_182"]);
    assert_eq!(wb_cards(&g.p(WB_ONE).hand), ["CS2_065", "EX1_317t"]);
    assert_eq!(g.p(WB_ONE).hand[0].id, demon);
    assert_eq!(wb_rng(&g), serde_json::to_vec(&rng).unwrap());
    assert!(t[WB_TWO.index()].events.iter().all(|e| !matches!(
        e,
        PlayerEvent::Drawn { card: Some(_), .. } | PlayerEvent::Created { card: Some(_), .. }
    )));
}

#[test]
fn wb46_sense_multiple_demons_exact_indices_and_nonselected_deck_order() {
    let mut g = wb_game(7);
    wb_deck(
        &mut g,
        WB_ONE,
        &["CS2_231", "EX1_614", "CS2_182", "EX1_598", "EX1_319"],
    );
    let mut remaining = wb_cards(&g.p(WB_ONE).deck);
    let mut rng = g.state.rng.clone();
    let mut picked = vec![];
    for _ in 0..2 {
        let eligible: Vec<_> = remaining
            .iter()
            .enumerate()
            .filter_map(|(i, id)| {
                (g.def(&id.as_str().into()).race == Some(Race::Demon)).then_some(i)
            })
            .collect();
        let index = eligible[rng.below(eligible.len())];
        picked.push(remaining.remove(index));
    }
    wb_play(&mut g, WB_ONE, "EX1_317", None);
    assert_eq!(wb_cards(&g.p(WB_ONE).hand), picked);
    assert_eq!(wb_cards(&g.p(WB_ONE).deck), remaining);
    assert_eq!(wb_rng(&g), serde_json::to_vec(&rng).unwrap());
    assert_eq!(g.p(WB_ONE).fatigue, 0);
}

#[test]
fn wb46_sense_full_hand_real_demon_burn_is_public_not_imp_fallback() {
    let mut g = wb_game(8);
    wb_deck(&mut g, WB_ONE, &["CS2_065", "EX1_319"]);
    let sense = wb_give(&mut g, WB_ONE, "EX1_317");
    for _ in 0..9 {
        wb_give(&mut g, WB_ONE, "CS2_231");
    }
    let t = wb_play_entity(&mut g, WB_ONE, sense, None, None);
    assert!(g.p(WB_ONE).deck.is_empty());
    assert_eq!(g.p(WB_ONE).hand.len(), 10);
    assert!(!g.p(WB_ONE).hand.iter().any(|c| c.card.0 == "EX1_317t"));
    for view in &t {
        assert_eq!(
            view.events
                .iter()
                .filter(|e| matches!(e, PlayerEvent::Burned { .. }))
                .count(),
            1
        );
        assert!(!view
            .events
            .iter()
            .any(|e| matches!(e, PlayerEvent::CreationFailed { .. })));
    }
}

#[test]
fn wb46_sense_full_hand_fallback_fails_without_allocating_second_entity() {
    let mut g = wb_game(9);
    let sense = wb_give(&mut g, WB_ONE, "EX1_317");
    for _ in 0..9 {
        wb_give(&mut g, WB_ONE, "CS2_231");
    }
    let next = g.state.next_entity;
    let rng = wb_rng(&g);
    let t = wb_play_entity(&mut g, WB_ONE, sense, None, None);
    assert_eq!(g.state.next_entity, next + 1);
    assert_eq!(g.p(WB_ONE).hand.len(), 10);
    assert_eq!(
        g.p(WB_ONE)
            .hand
            .iter()
            .filter(|c| c.card.0 == "EX1_317t")
            .count(),
        1
    );
    assert_eq!(g.p(WB_ONE).fatigue, 0);
    assert_eq!(wb_rng(&g), rng);
    for view in &t {
        assert_eq!(
            view.events
                .iter()
                .filter(|e| matches!(e, PlayerEvent::CreationFailed { .. }))
                .count(),
            1
        );
        assert!(!view
            .events
            .iter()
            .any(|e| matches!(e, PlayerEvent::Burned { .. })));
    }
}

#[test]
fn wb46_hidden_hand_deck_order_and_rng_are_observation_indistinguishable() {
    let mut g = wb_game(10);
    wb_give(&mut g, WB_ONE, "CS2_065");
    wb_give(&mut g, WB_ONE, "EX1_319");
    wb_deck(&mut g, WB_ONE, &["EX1_614", "CS2_182", "EX1_598"]);
    let mut alternate = g.clone();
    alternate.pm(WB_ONE).hand.reverse();
    alternate.pm(WB_ONE).deck.reverse();
    let _ = alternate.state.rng.below(97);
    alternate.refresh_handles();
    assert_ne!(
        g.full_information_digest(),
        alternate.full_information_digest()
    );
    assert_ne!(g.observe(WB_ONE).hand, alternate.observe(WB_ONE).hand);
    assert_eq!(g.observe(WB_TWO), alternate.observe(WB_TWO));
    for viewer in PlayerId::ALL {
        wb_no_private_keys(&serde_json::to_value(g.observe(viewer)).unwrap());
    }
}

// A corruption caster anchor, C silence/control/bounce lifecycle.
#[test]
fn wb46_corruption_control_change_does_not_change_original_turn_anchor() {
    let mut g = wb_game(11);
    let target = wb_body(&mut g, WB_TWO, "CS2_182");
    wb_play(
        &mut g,
        WB_ONE,
        "CS2_063",
        Some(InternalTarget::Minion(target)),
    );
    wb_refill(&mut g, WB_ONE);
    wb_play(
        &mut g,
        WB_ONE,
        "CS1_113",
        Some(InternalTarget::Minion(target)),
    );
    assert_eq!(g.locate(target).unwrap().0, WB_ONE);
    wb_apply(&mut g, WB_ONE, Action::EndTurn);
    assert!(
        g.locate(target).is_some(),
        "not current owner's/opponent's start"
    );
    wb_apply(&mut g, WB_TWO, Action::EndTurn);
    assert!(
        g.locate(target).is_none(),
        "original caster's next start destroys"
    );
}

#[test]
fn wb46_corruption_silence_and_bounce_replay_clear_marker() {
    for bounce in [false, true] {
        let mut g = wb_game(12);
        let target = wb_body(&mut g, WB_TWO, "CS2_182");
        wb_play(
            &mut g,
            WB_ONE,
            "CS2_063",
            Some(InternalTarget::Minion(target)),
        );
        let survivor = if bounce {
            wb_apply(&mut g, WB_ONE, Action::EndTurn);
            wb_play(
                &mut g,
                WB_TWO,
                "EX1_049",
                Some(InternalTarget::Minion(target)),
            );
            assert!(g.locate(target).is_none());
            let returned = g
                .p(WB_TWO)
                .hand
                .iter()
                .find(|c| c.card.0 == "CS2_182")
                .unwrap()
                .id;
            wb_play_entity(&mut g, WB_TWO, returned, None, None);
            returned
        } else {
            wb_play(
                &mut g,
                WB_ONE,
                "EX1_332",
                Some(InternalTarget::Minion(target)),
            );
            target
        };
        let (p, i) = g.locate(survivor).unwrap();
        assert!(g.p(p).board[i].corruption_casters.is_empty());
        if !bounce {
            wb_apply(&mut g, WB_ONE, Action::EndTurn);
        }
        wb_apply(&mut g, WB_TWO, Action::EndTurn);
        assert!(g.locate(survivor).is_some());
    }
}

#[test]
fn wb46_power_overwhelming_silence_clears_buff_and_expiry() {
    let mut g = wb_game(13);
    let target = wb_body(&mut g, WB_ONE, "CS2_182");
    wb_play(
        &mut g,
        WB_ONE,
        "EX1_316",
        Some(InternalTarget::Minion(target)),
    );
    assert_eq!(wb_stats(&g, target), (8, 9));
    wb_play(
        &mut g,
        WB_ONE,
        "EX1_332",
        Some(InternalTarget::Minion(target)),
    );
    assert_eq!(wb_stats(&g, target), (4, 5));
    let (p, i) = g.locate(target).unwrap();
    assert!(!g.p(p).board[i].expires_this_turn);
    wb_apply(&mut g, WB_ONE, Action::EndTurn);
    assert!(g.locate(target).is_some());
}

#[test]
fn wb46_power_overwhelming_stolen_by_sylvanas_still_expires_this_turn() {
    let mut g = wb_game(14);
    let target = wb_body(&mut g, WB_ONE, "CS2_182");
    let sylvanas = wb_body(&mut g, WB_TWO, "EX1_016");
    let i = g.locate(sylvanas).unwrap().1;
    g.pm(WB_TWO).board[i].damage = 1;
    wb_play(
        &mut g,
        WB_ONE,
        "EX1_316",
        Some(InternalTarget::Minion(target)),
    );
    wb_play(
        &mut g,
        WB_ONE,
        "CS2_057",
        Some(InternalTarget::Minion(sylvanas)),
    );
    assert_eq!(g.locate(target).unwrap().0, WB_TWO);
    wb_apply(&mut g, WB_ONE, Action::EndTurn);
    assert!(g.locate(target).is_none());
}

// B remaining health; C no inherited expiration or neighbor deathrattle insertion.
#[test]
fn wb46_void_terror_eats_current_health_not_max_and_does_not_copy_expiry() {
    let mut g = wb_game(15);
    let food = wb_body(&mut g, WB_ONE, "CS2_182");
    g.pm(WB_ONE).board[0].damage = 3;
    wb_play(
        &mut g,
        WB_ONE,
        "EX1_316",
        Some(InternalTarget::Minion(food)),
    );
    assert_eq!(wb_stats(&g, food), (8, 6));
    let terror = wb_give(&mut g, WB_ONE, "EX1_304");
    wb_play_entity(&mut g, WB_ONE, terror, None, Some(1));
    assert_eq!(wb_stats(&g, terror), (11, 9));
    assert!(g.locate(food).is_none());
    let i = g.locate(terror).unwrap().1;
    assert!(!g.p(WB_ONE).board[i].expires_this_turn);
    wb_apply(&mut g, WB_ONE, Action::EndTurn);
    assert!(g.locate(terror).is_some());
}

#[test]
fn wb46_void_terror_freezes_two_neighbors_before_deathrattle_tokens() {
    let mut g = wb_game(16);
    let left = wb_body(&mut g, WB_ONE, "EX1_556");
    let right = wb_body(&mut g, WB_ONE, "EX1_556");
    let terror = wb_give(&mut g, WB_ONE, "EX1_304");
    wb_play_entity(&mut g, WB_ONE, terror, None, Some(1));
    assert!(g.locate(left).is_none());
    assert!(g.locate(right).is_none());
    assert_eq!(wb_stats(&g, terror), (7, 9));
    assert_eq!(
        g.p(WB_ONE)
            .board
            .iter()
            .filter(|m| m.card.card.0 == "skele21")
            .count(),
        2
    );
}

// C compound snapshot and one death checkpoint; not asserted as 4944 live evidence.
#[test]
fn wb46_shadowflame_sacrificed_spell_damage_is_snapshotted_once() {
    let mut g = wb_game(17);
    let thalnos = wb_body(&mut g, WB_ONE, "EX1_012");
    let enemy = wb_body(&mut g, WB_TWO, "CS2_182");
    wb_deck(&mut g, WB_ONE, &["CS2_231"]);
    wb_play(
        &mut g,
        WB_ONE,
        "EX1_303",
        Some(InternalTarget::Minion(thalnos)),
    );
    assert!(g.locate(thalnos).is_none());
    assert_eq!(wb_stats(&g, enemy), (4, 3));
    assert_eq!(g.p(WB_ONE).health, 30);
    assert_eq!(g.p(WB_TWO).health, 30);
    assert_eq!(wb_cards(&g.p(WB_ONE).hand), ["CS2_231"]);
}

#[test]
fn wb46_shadowflame_no_enemy_deathrattle_before_sacrifice_deathrattle() {
    let mut g = wb_game(18);
    let abomination = wb_body(&mut g, WB_ONE, "EX1_097");
    let golem = wb_body(&mut g, WB_TWO, "EX1_556");
    wb_play(
        &mut g,
        WB_ONE,
        "EX1_303",
        Some(InternalTarget::Minion(abomination)),
    );
    assert!(g.locate(abomination).is_none());
    assert!(g.locate(golem).is_none());
    // Both original deaths queue together: older Abomination resolves before Golem.
    // If enemy damage flushes Golem first, its 2/1 token dies to the later rattle.
    assert_eq!(g.p(WB_TWO).board.len(), 1);
    assert_eq!(g.p(WB_TWO).board[0].card.card.0, "skele21");
    assert_eq!(g.p(WB_TWO).board[0].damage, 0);
    assert_eq!(g.p(WB_ONE).health, 28);
    assert_eq!(g.p(WB_TWO).health, 28);
}

#[test]
fn wb46_drain_life_shield_still_heals_fixed_two_and_self_lethal_cannot_heal() {
    let mut g = wb_game(19);
    g.pm(WB_ONE).health = 20;
    let shield = wb_body(&mut g, WB_TWO, "EX1_008");
    wb_body(&mut g, WB_ONE, "EX1_012");
    wb_play(
        &mut g,
        WB_ONE,
        "CS2_061",
        Some(InternalTarget::Minion(shield)),
    );
    assert_eq!(g.p(WB_ONE).health, 22);
    assert_eq!(wb_stats(&g, shield), (1, 1));
    let mut lethal = wb_game(20);
    lethal.pm(WB_ONE).health = 2;
    wb_play(
        &mut lethal,
        WB_ONE,
        "CS2_061",
        Some(InternalTarget::Hero(WB_ONE)),
    );
    assert_eq!(
        lethal.observe(WB_ONE).outcome,
        Some(Outcome::Winner(WB_TWO))
    );
}

// A exact entourage; C index/RNG and no battlecry on ordinary summon.
#[test]
fn wb46_bane_six_pool_original_order_and_summon_never_runs_battlecry() {
    let mut seen = BTreeSet::new();
    for seed in 0..96 {
        let mut g = wb_game(seed);
        let pool = match &g.def(&"EX1_320".into()).effects[0] {
            EffectOp::DamageAndSummonDemonIfKilled { demons, .. } => demons,
            other => panic!("wrong Bane op {other:?}"),
        };
        assert_eq!(
            pool.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(),
            WB_BANE_POOL
        );
        let target = wb_body(&mut g, WB_TWO, "CS2_231");
        wb_give(&mut g, WB_ONE, "CS2_182");
        let bane = wb_give(&mut g, WB_ONE, "EX1_320");
        let mut rng = g.state.rng.clone();
        let picked = WB_BANE_POOL[rng.below(6)];
        wb_play_entity(
            &mut g,
            WB_ONE,
            bane,
            Some(InternalTarget::Minion(target)),
            None,
        );
        assert_eq!(g.p(WB_ONE).board.len(), 1);
        assert_eq!(g.p(WB_ONE).board[0].card.card.0, picked);
        assert_eq!(wb_rng(&g), serde_json::to_vec(&rng).unwrap());
        assert_eq!(g.p(WB_ONE).max_mana, 10);
        assert_eq!(g.p(WB_ONE).health, 30);
        assert_eq!(g.p(WB_TWO).health, 30);
        assert_eq!(wb_cards(&g.p(WB_ONE).hand), ["CS2_182"]);
        seen.insert(picked);
    }
    assert_eq!(
        seen.len(),
        6,
        "bounded seed sweep must exercise all six fixed indices"
    );
}

#[test]
fn wb46_bane_full_board_or_divine_shield_consumes_no_candidate_rng() {
    for full in [false, true] {
        let mut g = wb_game(21);
        if full {
            for _ in 0..7 {
                wb_body(&mut g, WB_ONE, "CS2_231");
            }
        }
        let target = wb_body(&mut g, WB_TWO, if full { "CS2_231" } else { "EX1_008" });
        let bane = wb_give(&mut g, WB_ONE, "EX1_320");
        let rng = wb_rng(&g);
        let next = g.state.next_entity;
        wb_play_entity(
            &mut g,
            WB_ONE,
            bane,
            Some(InternalTarget::Minion(target)),
            None,
        );
        assert_eq!(wb_rng(&g), rng);
        assert_eq!(g.state.next_entity, next);
        assert_eq!(g.p(WB_ONE).board.len(), if full { 7 } else { 0 });
        assert_eq!(g.locate(target).is_none(), full);
    }
}

// B portal stages; C positive floor before giant reductions, not after them.
#[test]
fn wb46_double_portal_wisp_zero_and_all_three_giants_can_be_zero() {
    let mut g = wb_game(22);
    wb_body(&mut g, WB_ONE, "EX1_315");
    wb_body(&mut g, WB_ONE, "EX1_315");
    for _ in 0..5 {
        wb_body(&mut g, WB_ONE, "CS2_231");
        wb_body(&mut g, WB_TWO, "CS2_231");
    }
    for id in ["EX1_105", "EX1_586", "EX1_620", "CS2_120"] {
        wb_give(&mut g, WB_ONE, id);
    }
    for _ in 0..6 {
        wb_give(&mut g, WB_ONE, "CS2_231");
    }
    g.pm(WB_ONE).health = 12;
    for id in ["CS2_231", "EX1_105", "EX1_586", "EX1_620"] {
        assert_eq!(wb_cost(&g, WB_ONE, id), 0, "{id}");
    }
    assert_eq!(wb_cost(&g, WB_ONE, "CS2_120"), 1);
}

// B armor/15; C per-field refresh and preservation of Player-scoped state.
#[test]
fn wb46_jaraxxus_resets_hero_local_fields_but_keeps_class_fatigue_and_secret() {
    let mut g = wb_prepared_game(23, [Class::Mage, Class::Warrior]);
    wb_play(&mut g, WB_ONE, "EX1_609", None);
    wb_refill(&mut g, WB_ONE);
    {
        let p = g.pm(WB_ONE);
        p.health = 1;
        p.armor = 2;
        p.frozen = true;
        p.immune = true;
        p.hero_attack_bonus = 7;
        p.hero_attacks = 1;
        p.power_used = true;
        p.fatigue = 4;
    }
    wb_play(&mut g, WB_ONE, "EX1_323", None);
    let p = g.p(WB_ONE);
    assert_eq!(
        p.class,
        Class::Mage,
        "replacement must preserve original class"
    );
    assert_eq!(p.health, 15);
    assert_eq!(p.armor, 0);
    assert!(!p.frozen);
    assert!(!p.immune);
    assert_eq!(p.hero_attack_bonus, 0);
    assert_eq!(p.hero_attacks, 0);
    assert!(!p.power_used);
    assert_eq!(p.fatigue, 4);
    assert_eq!(p.secrets.len(), 1);
    assert_eq!(p.mana, 1);
    let view = g.observe(WB_ONE);
    assert_eq!(view.players[0].hero_max_health, Some(15));
    assert_eq!(view.players[0].hero_race, Some(Race::Demon));
    assert_eq!(view.players[0].hero_card_id, Some("EX1_323h".into()));
    assert_eq!(view.players[0].hero_power_card_id, Some("EX1_tk33".into()));
    assert!(
        g.legal_actions(WB_ONE).iter().any(|a| matches!(
            a.action, Action::Attack { attacker: Target::Hero(owner), .. } if owner == WB_ONE
        )),
        "replacement resets old attack count and freeze"
    );
    wb_refill(&mut g, WB_ONE);
    assert!(g
        .legal_actions(WB_ONE)
        .iter()
        .any(|a| matches!(a.action, Action::UseHeroPower { target: None })));
    wb_apply(&mut g, WB_ONE, Action::UseHeroPower { target: None });
    assert_eq!(g.p(WB_ONE).board.len(), 1);
    assert_eq!(g.p(WB_ONE).board[0].card.card.0, "EX1_tk34");
    assert_eq!(g.p(WB_ONE).health, 15);
}

#[test]
fn wb46_jaraxxus_healing_cap_and_molten_use_fifteen_maximum() {
    let mut g = wb_game(24);
    wb_play(&mut g, WB_ONE, "EX1_323", None);
    wb_give(&mut g, WB_ONE, "EX1_620");
    assert_eq!(wb_cost(&g, WB_ONE, "EX1_620"), 20);
    g.pm(WB_ONE).health = 14;
    wb_refill(&mut g, WB_ONE);
    wb_play(
        &mut g,
        WB_ONE,
        "CS2_117",
        Some(InternalTarget::Hero(WB_ONE)),
    );
    assert_eq!(g.p(WB_ONE).health, 15);
    g.pm(WB_ONE).health = 10;
    assert_eq!(wb_cost(&g, WB_ONE, "EX1_620"), 15);
    wb_body(&mut g, WB_ONE, "EX1_315");
    assert_eq!(wb_cost(&g, WB_ONE, "EX1_620"), 13);
}

#[test]
fn wb46_jaraxxus_equip_replaces_weapon_and_enables_southsea_deckhand() {
    for old_weapon in [false, true] {
        let mut g = wb_game(25);
        let deckhand = wb_body(&mut g, WB_ONE, "CS2_146");
        assert!(!g.ready(WB_ONE, &g.p(WB_ONE).board[0]));
        if old_weapon {
            wb_play(&mut g, WB_ONE, "CS2_106", None);
            wb_refill(&mut g, WB_ONE);
        }
        wb_play(&mut g, WB_ONE, "EX1_323", None);
        assert_eq!(g.p(WB_ONE).weapon.as_ref().unwrap().card.card.0, "EX1_323w");
        assert_eq!(g.attack_value(InternalTarget::Hero(WB_ONE)), 3);
        assert_eq!(
            g.observe(WB_ONE).players[0]
                .weapon
                .as_ref()
                .unwrap()
                .durability,
            8
        );
        let i = g.locate(deckhand).unwrap().1;
        assert!(g.ready(WB_ONE, &g.p(WB_ONE).board[i]));
        assert_eq!(
            g.p(WB_ONE).graveyard.iter().any(|c| c.card.0 == "CS2_106"),
            old_weapon
        );
    }
}

#[test]
fn wb46_jaraxxus_full_board_play_and_inferno_remain_illegal() {
    let mut g = wb_game(26);
    for _ in 0..7 {
        wb_body(&mut g, WB_ONE, "CS2_231");
    }
    let jaraxxus = wb_give(&mut g, WB_ONE, "EX1_323");
    let action = Action::PlayCard {
        card: g.handle(WB_ONE, jaraxxus),
        target: None,
        position: Some(7),
        choice: None,
    };
    let digest = g.full_information_digest();
    assert!(g
        .apply(
            WB_ONE,
            ActionRequest {
                expected_revision: g.revision(),
                action
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), digest);
    assert_eq!(g.p(WB_ONE).mana, 10);
    // New fixture: valid replacement at six bodies, then fill the freed slot.
    let mut g = wb_game(27);
    for _ in 0..6 {
        wb_body(&mut g, WB_ONE, "CS2_231");
    }
    wb_play(&mut g, WB_ONE, "EX1_323", None);
    assert_eq!(g.p(WB_ONE).board.len(), 6);
    wb_body(&mut g, WB_ONE, "CS2_231");
    wb_refill(&mut g, WB_ONE);
    assert!(!g
        .legal_actions(WB_ONE)
        .iter()
        .any(|a| matches!(a.action, Action::UseHeroPower { .. })));
    let digest = g.full_information_digest();
    assert!(g
        .apply(
            WB_ONE,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::UseHeroPower { target: None },
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), digest);
    assert!(!g.p(WB_ONE).power_used);
}

#[test]
fn wb46_jaraxxus_normal_summon_does_not_replace_and_play_is_not_death_or_juggle() {
    let mut normal = wb_game(28);
    let entity = wb_body(&mut normal, WB_ONE, "EX1_323");
    assert_eq!(wb_stats(&normal, entity), (3, 15));
    assert_eq!(normal.p(WB_ONE).health, 30);
    assert!(normal.p(WB_ONE).weapon.is_none());
    assert_eq!(normal.observe(WB_ONE).players[0].hero_card_id, None);
    let mut g = wb_game(29);
    wb_body(&mut g, WB_ONE, "EX1_595");
    wb_body(&mut g, WB_ONE, "NEW1_019");
    wb_deck(&mut g, WB_ONE, &["CS2_231"]);
    let before_health = g.p(WB_TWO).health;
    let died = g.state.minions_died_this_turn;
    let t = wb_play(&mut g, WB_ONE, "EX1_323", None);
    assert_eq!(g.p(WB_ONE).deck.len(), 1);
    assert!(g.p(WB_ONE).hand.is_empty());
    assert_eq!(g.p(WB_TWO).health, before_health);
    assert_eq!(g.state.minions_died_this_turn, died);
    assert!(!g.p(WB_ONE).graveyard.iter().any(|c| c.card.0 == "EX1_323"));
    for view in &t {
        assert!(view
            .events
            .iter()
            .any(|e| matches!(e, PlayerEvent::HeroReplaced { .. })));
        assert!(!view
            .events
            .iter()
            .any(|e| matches!(e, PlayerEvent::Died { .. } | PlayerEvent::Summoned { .. })));
    }
}

#[test]
fn wb46_old_profile_observations_and_demon_metadata_are_not_backfilled() {
    let classes = [Class::Mage, Class::Warrior];
    let g = Game::new(
        Arc::new(game_content::classic_classes_v45().unwrap()),
        GameConfig {
            seed: 30,
            classes,
            decks: classes
                .map(|c| game_content::fixed_deck_for("classic-4944-classes-v45", c).unwrap()),
        },
    )
    .unwrap();
    assert_eq!(g.def(&"EX1_598".into()).race, None);
    assert_eq!(g.def(&"EX1_614".into()).race, None);
    for viewer in PlayerId::ALL {
        let wire = serde_json::to_string(&g.observe(viewer)).unwrap();
        for key in [
            "hero_card_id",
            "hero_max_health",
            "hero_race",
            "corruption_casters",
        ] {
            assert!(!wire.contains(key), "old profile gained {key}");
        }
    }
}

fn wb_record_dual(
    replay: &mut FullReplay,
    g: &mut Game,
    p: PlayerId,
    action: Action,
) -> [Transition; 2] {
    let mut twin = g.clone();
    let both = wb_apply(&mut twin, p, action.clone());
    let recorded = replay.apply_and_record(g, p, action).unwrap();
    assert_eq!(
        serde_json::to_vec(&recorded).unwrap(),
        serde_json::to_vec(&both[p.index()]).unwrap()
    );
    assert_eq!(g.full_information_digest(), twin.full_information_digest());
    for viewer in PlayerId::ALL {
        assert_eq!(g.observe(viewer), twin.observe(viewer));
        wb_no_private_keys(&serde_json::to_value(g.observe(viewer)).unwrap());
    }
    both
}

// Only this test starts from a legal initial configuration and records every Action.
#[test]
fn wb46_initial_action_full_replay_dual_projection_discard_and_sense_determinism() {
    let content = catalog();
    let deck: Vec<CardId> = [
        "EX1_306", "EX1_317", "EX1_310", "EX1_308", "CS2_065", "EX1_319", "CS2_057", "CS2_063",
        "CS2_059", "EX1_316", "EX1_596", "EX1_302", "CS2_062", "CS2_061", "EX1_315",
    ]
    .iter()
    .flat_map(|id| [CardId::from(*id), CardId::from(*id)])
    .collect();
    for desired in ["EX1_306", "EX1_317"] {
        let (mut g, config) = (0..64)
            .find_map(|seed| {
                let config = GameConfig {
                    seed,
                    classes: [Class::Warlock; 2],
                    decks: [deck.clone(), deck.clone()],
                };
                let g = Game::new(content.clone(), config.clone()).unwrap();
                let mut preview = g.clone();
                begin(&mut preview);
                preview
                    .p(preview.active_player())
                    .hand
                    .iter()
                    .any(|c| c.card.0 == desired)
                    .then_some((g, config))
            })
            .expect("bounded public-config seed search must find the desired opening card");
        let mut replay = FullReplay::new(&g, config).unwrap();
        for p in PlayerId::ALL {
            wb_record_dual(&mut replay, &mut g, p, Action::Mulligan { cards: vec![] });
        }
        let owner = g.active_player();
        let mut witnessed = None;
        for _ in 0..9 {
            let actor = g.active_player();
            let desired_handle = g
                .p(actor)
                .hand
                .iter()
                .find(|c| c.card.0 == desired)
                .map(|c| g.handle(actor, c.id));
            let action = (actor == owner)
                .then(|| {
                    g.legal_actions(actor).into_iter().find(|a| matches!(
                    a.action, Action::PlayCard { card, .. } if Some(card) == desired_handle
                )).map(|a| a.action)
                })
                .flatten();
            if let Some(action) = action {
                witnessed = Some(wb_record_dual(&mut replay, &mut g, actor, action));
                break;
            }
            wb_record_dual(&mut replay, &mut g, actor, Action::EndTurn);
        }
        let both = witnessed.expect("desired new mechanic must be executed, not a zero-hit replay");
        if desired == "EX1_306" {
            assert_eq!(wb_discards(&both[owner.index()]).len(), 1);
            assert_eq!(wb_discards(&both[0]), wb_discards(&both[1]));
        } else {
            assert_eq!(
                both[owner.index()]
                    .events
                    .iter()
                    .filter(|e| matches!(
                        e,
                        PlayerEvent::Drawn { .. } | PlayerEvent::Created { .. }
                    ))
                    .count(),
                2
            );
            assert!(both[owner.other().index()].events.iter().all(|e| !matches!(
                e,
                PlayerEvent::Drawn { card: Some(_), .. }
                    | PlayerEvent::Created { card: Some(_), .. }
            )));
        }
        let serialized = serde_json::to_vec(&replay).unwrap();
        let wire: FullReplay = serde_json::from_slice(&serialized).unwrap();
        assert!(wire.steps.len() > 2);
        let restored = wire.replay(content.clone()).unwrap();
        assert_eq!(
            restored.full_information_digest(),
            g.full_information_digest()
        );
        for viewer in PlayerId::ALL {
            assert_eq!(restored.observe(viewer), g.observe(viewer));
        }
    }
}
