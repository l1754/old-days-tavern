use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup(classes: [Class; 2]) -> Game {
    let content = Arc::new(game_content::brm_slice().unwrap());
    let neutral = [
        "CS2_231", "CS2_171", "EX1_008", "EX1_020", "CS2_142", "CS2_203", "NEW1_041", "BRM_025",
        "FP1_008", "NEW1_023", "GVG_044", "GVG_070", "EX1_015",
    ];
    let decks = classes.map(|class| {
        let extra = if class == Class::Mage {
            ["BRM_003", "CS2_032"]
        } else {
            ["EX1_400", "CS2_106"]
        };
        neutral
            .into_iter()
            .chain(extra)
            .flat_map(|id| [CardId::from(id), CardId::from(id)])
            .collect()
    });
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 8416,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

fn play(g: &mut Game, p: PlayerId, id: &str, target: Option<Target>) -> Transition {
    let card = hand(g, p, id);
    let position = (g.def(&id.into()).kind == CardKind::Minion).then_some(g.p(p).board.len() as u8);
    apply(
        g,
        p,
        Action::PlayCard {
            card,
            target,
            position,
            choice: None,
        },
    )
}

fn cost(g: &Game, p: PlayerId, id: &str) -> u8 {
    g.observe(p)
        .hand
        .iter()
        .find(|c| c.card_id.0 == id)
        .unwrap()
        .cost
}

#[test]
fn batch_counts_both_sides_not_shields_and_affordability_payment_and_turn_reset_agree() {
    let mut g = setup([Class::Warrior, Class::Mage]);
    let p = PlayerId::One;
    let drake = hand(&mut g, p, "BRM_025");
    hand(&mut g, p.other(), "BRM_025");
    hand(&mut g, p.other(), "BRM_003");
    for owner in PlayerId::ALL {
        minion(&mut g, owner, "CS2_231");
        minion(&mut g, owner, "CS2_231");
        minion(&mut g, owner, "EX1_008");
    }
    let result = play(&mut g, p, "EX1_400", None);
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Died { .. }))
            .count(),
        4
    );
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::ShieldLost { .. }))
            .count(),
        2
    );
    assert_eq!(g.observe(p).minions_died_this_turn, 4);
    assert_eq!(
        (
            cost(&g, p, "BRM_025"),
            cost(&g, p.other(), "BRM_025"),
            cost(&g, p.other(), "BRM_003")
        ),
        (2, 2, 1)
    );
    g.pm(p).mana = 1;
    let action = Action::PlayCard {
        card: drake,
        target: None,
        position: Some(0),
        choice: None,
    };
    assert!(!g.legal_actions(p).iter().any(|a| a.action == action));
    let before = g.full_information_digest();
    let rng = g.state.rng.clone();
    assert!(g
        .apply(
            p,
            ActionRequest {
                expected_revision: g.revision(),
                action: action.clone()
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    assert_eq!(g.state.rng, rng);
    g.pm(p).mana = 2;
    apply(&mut g, p, action);
    assert_eq!(g.p(p).mana, 0);
    assert_eq!(g.observe(p).minions_died_this_turn, 4);
    apply(&mut g, p, Action::EndTurn);
    assert_eq!(g.observe(p.other()).minions_died_this_turn, 0);
    assert_eq!(
        (
            cost(&g, p.other(), "BRM_025"),
            cost(&g, p.other(), "BRM_003")
        ),
        (6, 5)
    );
}

#[test]
fn dragons_breath_pays_before_its_kill_without_refund_and_uses_spell_damage() {
    let mut g = setup([Class::Mage, Class::Mage]);
    let p = PlayerId::One;
    hand(&mut g, p, "BRM_025");
    minion(&mut g, p, "CS2_142");
    let entity = minion(&mut g, p.other(), "GVG_044");
    let target = Target::Minion(g.handle(p, entity));
    g.pm(p).mana = 5;
    let result = play(&mut g, p, "BRM_003", Some(target));
    assert!(result
        .events
        .iter()
        .any(|e| matches!(e,PlayerEvent::Damaged { target:t,amount:5, .. } if *t==target)));
    assert_eq!(g.p(p).mana, 0);
    assert_eq!(g.observe(p).minions_died_this_turn, 1); // Spell entering graveyard is not a minion death.
    assert_eq!(cost(&g, p, "BRM_025"), 5);
}

#[test]
fn random_destruction_counts_once_even_through_shield() {
    let mut g = setup([Class::Mage, Class::Mage]);
    let p = PlayerId::One;
    hand(&mut g, p, "BRM_025");
    minion(&mut g, p.other(), "EX1_008");
    minion(&mut g, p.other(), "FP1_008");
    let calls = g.state.rng.calls;
    let result = play(&mut g, p, "NEW1_041", None);
    assert_eq!(g.state.rng.calls, calls + 1);
    assert_eq!(g.observe(p).minions_died_this_turn, 1);
    assert_eq!(cost(&g, p, "BRM_025"), 5);
    assert!(!result.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Damaged { .. } | PlayerEvent::ShieldLost { .. }
    )));
    let mut events = vec![];
    g.checkpoint(&mut events);
    assert!(events.is_empty());
    assert_eq!(g.observe(p).minions_died_this_turn, 1);
}

#[test]
fn seven_real_deaths_make_both_cards_free_and_never_underflow() {
    let mut g = setup([Class::Mage, Class::Mage]);
    let p = PlayerId::One;
    hand(&mut g, p, "BRM_025");
    hand(&mut g, p, "BRM_003");
    for id in [
        "CS2_231", "CS2_231", "CS2_171", "CS2_171", "CS2_142", "CS2_142", "CS2_203",
    ] {
        minion(&mut g, p.other(), id);
    }
    g.pm(p).mana = 7;
    play(&mut g, p, "CS2_032", None);
    assert_eq!(g.observe(p).minions_died_this_turn, 7);
    assert_eq!(
        (g.p(p).mana, cost(&g, p, "BRM_025"), cost(&g, p, "BRM_003")),
        (0, 0, 0)
    );
    play(&mut g, p, "BRM_025", None);
    play(&mut g, p, "BRM_003", Some(Target::Hero(p.other())));
    assert_eq!((g.p(p).mana, g.p(p.other()).health), (0, 26));
    assert_eq!(g.observe(p).minions_died_this_turn, 7);
    assert_eq!(
        effective_cost(g.def(&"BRM_003".into()), u32::MAX, 0, 0, 0, 0),
        0
    );
}

#[test]
fn weapon_replacement_empty_board_spell_and_burned_minion_are_not_deaths() {
    let mut g = setup([Class::Warrior, Class::Mage]);
    let p = PlayerId::One;
    play(&mut g, p, "CS2_106", None);
    play(&mut g, p, "CS2_106", None);
    play(&mut g, p, "EX1_400", None);
    while g.p(p).hand.len() < 10 {
        let id = g.p(p).deck.last().unwrap().card.clone();
        hand(&mut g, p, &id.0);
    }
    let index = g
        .p(p)
        .deck
        .iter()
        .position(|c| g.def(&c.card).kind == CardKind::Minion)
        .unwrap();
    let last = g.p(p).deck.len() - 1;
    g.pm(p).deck.swap(index, last);
    let mut events = vec![];
    g.draw(p, &mut events);
    assert!(events.iter().any(|e| matches!(e, Event::Burned(..))));
    assert_eq!(g.observe(p).minions_died_this_turn, 0);
}

#[test]
fn minion_drawn_after_earlier_death_receives_the_same_discount() {
    let mut g = setup([Class::Mage, Class::Mage]);
    let p = PlayerId::One;
    // Move existing instances to prepare a draw; no entity/card is invented.
    while let Some(i) = g.p(p).hand.iter().position(|c| c.card.0 == "BRM_025") {
        let card = g.pm(p).hand.remove(i);
        g.pm(p).deck.push(card);
    }
    let entity = minion(&mut g, p.other(), "CS2_231");
    let target = Target::Minion(g.handle(p, entity));
    apply(
        &mut g,
        p,
        Action::UseHeroPower {
            target: Some(target),
        },
    );
    let index = g
        .p(p)
        .deck
        .iter()
        .position(|c| c.card.0 == "BRM_025")
        .unwrap();
    let last = g.p(p).deck.len() - 1;
    g.pm(p).deck.swap(index, last);
    play(&mut g, p, "EX1_015", None);
    assert_eq!(cost(&g, p, "BRM_025"), 5);
    assert_eq!(g.observe(p).minions_died_this_turn, 1);
}

fn guessed(v: &PlayerObservation) -> HiddenHypothesis {
    HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); v.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); v.players[v.viewer.other().index()].hand_count],

        simulation_seed: 9,
    }
}

#[test]
fn hypotheses_rebuild_discounted_costs_and_reject_forged_counts_or_stale_costs() {
    let mut g = setup([Class::Mage, Class::Mage]);
    let p = PlayerId::One;
    hand(&mut g, p, "BRM_025");
    let entity = minion(&mut g, p.other(), "CS2_231");
    let target = Target::Minion(g.handle(p, entity));
    apply(
        &mut g,
        p,
        Action::UseHeroPower {
            target: Some(target),
        },
    );
    let view = g.observe(p);
    let simulation = Game::from_hypothesis(g.content.clone(), &view, guessed(&view)).unwrap();
    assert_eq!(simulation.observe(p), view);
    for count in [0, 61, u32::MAX] {
        let mut forged = view.clone();
        forged.minions_died_this_turn = count;
        assert!(Game::from_hypothesis(g.content.clone(), &forged, guessed(&forged)).is_err());
    }
    let mut forged = view.clone();
    forged
        .hand
        .iter_mut()
        .find(|c| c.card_id.0 == "BRM_025")
        .unwrap()
        .cost = 6;
    assert!(Game::from_hypothesis(g.content.clone(), &forged, guessed(&forged)).is_err());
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
        NAXX_RULESET,
        "brm-slice-rules-v2",
    ] {
        let mut manifest = g.content.manifest().clone();
        manifest.ruleset_id = rules.into();
        let content =
            ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "test".into())
                .unwrap();
        assert_eq!(semantics_for(&content), None);
    }
}
