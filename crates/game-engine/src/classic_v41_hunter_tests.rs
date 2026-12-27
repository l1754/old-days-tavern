use super::tests::{apply, begin, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::classic_classes_v41().unwrap());
    let classes = [Class::Hunter; 2];
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 41,
            classes,
            decks: classes
                .map(|c| game_content::fixed_deck_for("classic-4944-classes-v41", c).unwrap()),
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::Two);
    g.pm(PlayerId::One).hand.clear();
    g.pm(PlayerId::Two).hand.clear();
    g
}
fn body(g: &mut Game, p: PlayerId, id: &str) -> EntityId {
    let id = g
        .summon_token(p, &id.into(), g.p(p).board.len(), &mut vec![])
        .unwrap();
    let i = g.locate(id).unwrap().1;
    g.pm(p).board[i].summoned_turn = 0;
    g.refresh_handles();
    id
}
fn secret(g: &mut Game, id: &str) {
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.state.next_play_order += 1;
    let order = g.state.next_play_order;
    g.pm(PlayerId::One).secrets.push(Secret {
        card: CardInstance {
            id: entity,
            card: id.into(),
            cost_reduction: 0,
            cost_increase: 0,
        },
        play_order: order,
    });
    g.refresh_handles();
}
fn attack(g: &mut Game, id: EntityId, target: InternalTarget) {
    set_active(g, PlayerId::Two);
    let attacker = Target::Minion(g.handle(PlayerId::Two, id));
    let defender = match target {
        InternalTarget::Hero(p) => Target::Hero(p),
        InternalTarget::Minion(id) => Target::Minion(g.handle(PlayerId::Two, id)),
    };
    apply(g, PlayerId::Two, Action::Attack { attacker, defender });
}
#[test]
fn snake_zero_to_three_slots_and_only_minion_declaration() {
    for slots in 0..=3 {
        let mut g = setup();
        let defender = body(&mut g, PlayerId::One, "CS2_182");
        for _ in 0..6 - slots {
            body(&mut g, PlayerId::One, "CS2_231");
        }
        let a = body(&mut g, PlayerId::Two, "CS2_182");
        secret(&mut g, "EX1_554");
        attack(&mut g, a, InternalTarget::Minion(defender));
        assert_eq!(
            g.p(PlayerId::One)
                .board
                .iter()
                .filter(|m| m.card.card.0 == "EX1_554t")
                .count(),
            slots
        );
        assert_eq!(g.p(PlayerId::One).secrets.len(), usize::from(slots == 0));
    }
    let mut g = setup();
    let a = body(&mut g, PlayerId::Two, "CS2_182");
    secret(&mut g, "EX1_554");
    attack(&mut g, a, InternalTarget::Hero(PlayerId::One));
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
}
#[test]
fn snake_buzzard_rhino_hyena_use_real_summon_and_death_hooks() {
    let mut g = setup();
    let d = body(&mut g, PlayerId::One, "CS2_237");
    body(&mut g, PlayerId::One, "DS1_178");
    let hyena = body(&mut g, PlayerId::One, "EX1_531");
    let deck = g.p(PlayerId::One).deck.len();
    let a = body(&mut g, PlayerId::Two, "CS2_182");
    secret(&mut g, "EX1_554");
    attack(&mut g, a, InternalTarget::Minion(d));
    assert_eq!(g.p(PlayerId::One).deck.len(), deck - 3);
    let snakes: Vec<_> = g
        .p(PlayerId::One)
        .board
        .iter()
        .filter(|m| m.card.card.0 == "EX1_554t")
        .map(|m| m.card.id)
        .collect();
    assert_eq!(snakes.len(), 3);
    set_active(&mut g, PlayerId::One);
    assert!(snakes.iter().all(|id|g.observe(PlayerId::One).legal_actions.iter().any(|l|matches!(l.action,Action::Attack{attacker:Target::Minion(h),..}if h==g.handle(PlayerId::One,*id)))));
    g.checkpoint_with_destroyed(&mut vec![], &snakes);
    let i = g.locate(hyena).unwrap().1;
    assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[i]), 10);
}
#[test]
fn freezing_cancels_minion_combat_and_stacks_instance_payment() {
    let mut g = setup();
    let d = body(&mut g, PlayerId::One, "CS2_182");
    let a = body(&mut g, PlayerId::Two, "CS2_171");
    for increase in [2, 4] {
        secret(&mut g, "EX1_611");
        attack(&mut g, a, InternalTarget::Minion(d));
        assert!(g.locate(a).is_none());
        assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
        let v = g.observe(PlayerId::Two);
        let card = v.hand.iter().find(|c| c.card_id.0 == "CS2_171").unwrap();
        assert_eq!(card.cost_increase, increase);
        let cost = g.def(&"CS2_171".into()).cost + increase;
        assert_eq!(card.cost, cost);
        let handle = card.handle;
        g.pm(PlayerId::Two).mana = cost - 1;
        assert!(!g
            .observe(PlayerId::Two)
            .legal_actions
            .iter()
            .any(|l| matches!(l.action,Action::PlayCard{card,..}if card==handle)));
        g.pm(PlayerId::Two).mana = 10;
        apply(
            &mut g,
            PlayerId::Two,
            Action::PlayCard {
                card: handle,
                target: None,
                position: Some(0),
                choice: None,
            },
        );
        assert_eq!(g.p(PlayerId::Two).mana, 10 - cost);
        let i = g.locate(a).unwrap().1;
        g.pm(PlayerId::Two).board[i].summoned_turn = 0;
    }
    assert_eq!(g.def(&"CS2_171".into()).cost, 1);
}
#[test]
fn freezing_full_hand_burns_without_deathrattle_and_owner_survives_control() {
    let mut g = setup();
    let a = body(&mut g, PlayerId::One, "EX1_534");
    g.take_control(PlayerId::Two, &mut vec![]);
    g.refresh_handles();
    assert_eq!(g.locate(a).unwrap().0, PlayerId::Two);
    assert_eq!(
        g.p(PlayerId::Two).board[0].original_owner,
        Some(PlayerId::One)
    );
    g.pm(PlayerId::Two).board[0].summoned_turn = 0;
    g.pm(PlayerId::Two).board[0].control_changed_this_turn = false;
    secret(&mut g, "EX1_611");
    attack(&mut g, a, InternalTarget::Hero(PlayerId::One));
    assert_eq!(g.p(PlayerId::One).hand[0].card.0, "EX1_534");
    assert_eq!(g.p(PlayerId::One).hand[0].cost_increase, 2);
    assert!(g.p(PlayerId::Two).hand.is_empty());
    let mut g = setup();
    let a = body(&mut g, PlayerId::Two, "EX1_534");
    for _ in 0..10 {
        g.create_hand_card(PlayerId::Two, "CS2_231".into(), &mut vec![]);
    }
    secret(&mut g, "EX1_611");
    attack(&mut g, a, InternalTarget::Hero(PlayerId::One));
    assert!(g.p(PlayerId::Two).board.is_empty());
    assert_eq!(g.p(PlayerId::Two).hand.len(), 10);
    assert!(g.state.death_log.is_empty());
    assert_eq!(g.p(PlayerId::One).health, 30);
}
#[test]
fn freezing_snake_order_revalidates_and_does_not_consume_later_secret() {
    for first in ["EX1_554", "EX1_611"] {
        let mut g = setup();
        let d = body(&mut g, PlayerId::One, "CS2_182");
        let a = body(&mut g, PlayerId::Two, "CS2_171");
        secret(&mut g, first);
        secret(
            &mut g,
            if first == "EX1_554" {
                "EX1_611"
            } else {
                "EX1_554"
            },
        );
        attack(&mut g, a, InternalTarget::Minion(d));
        assert_eq!(
            g.p(PlayerId::One).board.len(),
            if first == "EX1_554" { 4 } else { 1 }
        );
        assert_eq!(
            g.p(PlayerId::One).secrets.len(),
            usize::from(first == "EX1_611")
        );
    }
}
#[test]
fn freezing_explosive_vaporize_barrier_follow_play_order() {
    for other in ["EX1_610", "EX1_594", "EX1_289"] {
        for freeze_first in [false, true] {
            let mut g = setup();
            let a = body(&mut g, PlayerId::Two, "CS2_171");
            for id in if freeze_first {
                ["EX1_611", other]
            } else {
                [other, "EX1_611"]
            } {
                secret(&mut g, id);
            }
            attack(&mut g, a, InternalTarget::Hero(PlayerId::One));
            if freeze_first {
                assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
                assert_eq!(g.p(PlayerId::Two).hand.len(), 1);
                assert_eq!(g.p(PlayerId::One).armor, 0);
            } else if other == "EX1_289" {
                assert_eq!(g.p(PlayerId::One).armor, 8);
                assert!(g.p(PlayerId::One).secrets.is_empty());
            } else {
                assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
                assert!(g.p(PlayerId::Two).hand.is_empty());
            }
        }
    }
}
#[test]
fn freezing_hypothesis_and_default_serde_match_public_cost() {
    let mut g = setup();
    let a = body(&mut g, PlayerId::Two, "CS2_171");
    secret(&mut g, "EX1_611");
    attack(&mut g, a, InternalTarget::Hero(PlayerId::One));
    let v = g.observe(PlayerId::Two);
    let hidden = HiddenHypothesis {
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); v.players[i].deck_count]),
        opponent_hand: vec![],
        opponent_secrets: vec![],
        simulation_seed: 7,
    };
    let simulated = Game::from_hypothesis(g.content.clone(), &v, hidden).unwrap();
    assert_eq!(simulated.observe(PlayerId::Two), v);
    let old = CardInstance {
        id: EntityId(99),
        card: "CS2_171".into(),
        cost_reduction: 0,
        cost_increase: 0,
    };
    let blob = serde_json::to_string(&old).unwrap();
    assert!(!blob.contains("cost_increase"));
    assert_eq!(serde_json::from_str::<CardInstance>(&blob).unwrap(), old);
}
#[test]
fn freezing_copy_transform_and_original_owner_lifecycle() {
    let mut g = setup();
    let a = body(&mut g, PlayerId::Two, "CS2_171");
    secret(&mut g, "EX1_611");
    attack(&mut g, a, InternalTarget::Hero(PlayerId::One));
    let h = g.observe(PlayerId::Two).hand[0].handle;
    apply(
        &mut g,
        PlayerId::Two,
        Action::PlayCard {
            card: h,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::Two).board[0].card.cost_increase, 2);
    let copy = body(&mut g, PlayerId::One, "EX1_564");
    g.copy_minion_state(copy, a, &mut vec![]);
    assert_eq!(g.p(PlayerId::One).board[0].original_owner, None);
    assert_eq!(g.p(PlayerId::One).board[0].card.cost_increase, 2);
    g.take_control(PlayerId::Two, &mut vec![]);
    let i = g.locate(copy).unwrap().1;
    assert_eq!(
        g.p(PlayerId::Two).board[i].original_owner,
        Some(PlayerId::One)
    );
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(copy)),
        false,
        None,
        &mut vec![],
    );
    assert!(g.p(PlayerId::Two).board[i].silenced);
    assert_eq!(g.p(PlayerId::Two).board[i].card.cost_increase, 2);
    assert_eq!(
        g.p(PlayerId::Two).board[i].original_owner,
        Some(PlayerId::One)
    );
    g.return_minion_to_owner_hand(copy, 2, &mut vec![]);
    assert_eq!(g.p(PlayerId::One).hand[0].cost_increase, 4);
    g.transform_minion(InternalTarget::Minion(a), &"CS2_tk1".into(), &mut vec![]);
    assert_eq!(g.p(PlayerId::Two).board[0].card.cost_increase, 0);
    let id = g.p(PlayerId::Two).board[0].card.id;
    g.return_minion_to_owner_hand(id, 2, &mut vec![]);
    assert_eq!(g.p(PlayerId::Two).hand[0].cost_increase, 2);
}
#[test]
fn freezing_increment_precedes_conditional_discounts_and_live_taxes() {
    let mut g = setup();
    g.pm(PlayerId::Two).health = 1;
    let giant = CardInstance {
        id: EntityId(900),
        card: "EX1_620".into(),
        cost_reduction: 0,
        cost_increase: 2,
    };
    assert_eq!(g.instance_cost(PlayerId::Two, &giant), 0);
    let boar = CardInstance {
        id: EntityId(901),
        card: "CS2_171".into(),
        cost_reduction: 0,
        cost_increase: 2,
    };
    body(&mut g, PlayerId::Two, "EX1_076");
    assert_eq!(g.instance_cost(PlayerId::Two, &boar), 2);
    body(&mut g, PlayerId::One, "EX1_616");
    assert_eq!(g.instance_cost(PlayerId::Two, &boar), 3);
    assert_eq!(g.def(&"CS2_171".into()).cost, 1);
}
#[test]
fn hero_attack_and_own_turn_cannot_consume_freezing() {
    let mut g = setup();
    secret(&mut g, "EX1_611");
    g.pm(PlayerId::Two).hero_attack_bonus = 3;
    g.refresh_handles();
    apply(
        &mut g,
        PlayerId::Two,
        Action::Attack {
            attacker: Target::Hero(PlayerId::Two),
            defender: Target::Hero(PlayerId::One),
        },
    );
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
    let a = body(&mut g, PlayerId::Two, "CS2_171");
    set_active(&mut g, PlayerId::One);
    g.activate_attack_secrets_with_attacker(
        PlayerId::Two,
        PlayerId::One,
        Some(InternalTarget::Minion(a)),
        InternalTarget::Hero(PlayerId::One),
        &mut vec![],
    );
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
}

#[test]
fn freezing_cost_survives_tracking_pending_serialization_and_choice() {
    let mut g = setup();
    let a = body(&mut g, PlayerId::Two, "CS2_171");
    secret(&mut g, "EX1_611");
    attack(&mut g, a, InternalTarget::Hero(PlayerId::One));
    g.create_hand_card(PlayerId::Two, "DS1_184".into(), &mut vec![]);
    g.refresh_handles();
    let h = g
        .observe(PlayerId::Two)
        .hand
        .iter()
        .find(|c| c.card_id.0 == "DS1_184")
        .unwrap()
        .handle;
    apply(
        &mut g,
        PlayerId::Two,
        Action::PlayCard {
            card: h,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert!(g.state.pending_tracking.is_some());
    let v = g.observe(PlayerId::Two);
    assert_eq!(v.hand[0].cost_increase, 2);
    assert!(!v.tracking_candidates.is_empty());
    let bytes = serde_json::to_vec(&g.state).unwrap();
    let restored = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(g.state, restored);
    g.state = restored;
    assert_eq!(g.observe(PlayerId::Two), v);
    apply(
        &mut g,
        PlayerId::Two,
        Action::ChooseTracking {
            card: v.tracking_candidates[0].handle,
        },
    );
    let v = g.observe(PlayerId::Two);
    assert_eq!(
        v.hand
            .iter()
            .find(|c| c.card_id.0 == "CS2_171")
            .unwrap()
            .cost,
        3
    );
}
