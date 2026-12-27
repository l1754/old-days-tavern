use super::*;
use game_engine::GameConfig;

fn submit(g: &mut Game, p: PlayerId, action: Action) {
    g.apply(
        p,
        ActionRequest {
            expected_revision: g.revision(),
            action,
        },
    )
    .unwrap();
}

// Build a real public position through legal turns. Each mage can target the
// same hero with Fireblast, so both hands and the shuffle remain engine-owned.
fn duel() -> (Arc<ContentCatalog>, Game, PlayerId) {
    setup_duel(false)
}

fn setup_duel(long: bool) -> (Arc<ContentCatalog>, Game, PlayerId) {
    let content = Arc::new(game_content::classic_classes_v48().unwrap());
    let deck: Vec<CardId> = [
        "CS2_024", "CS2_031", "CS2_118", "CS2_119", "CS2_120", "CS2_142", "CS2_168", "CS2_172",
        "CS2_182", "CS2_197", "CS2_231", "EX1_004", "EX1_007", "EX1_009", "EX1_044",
    ]
    .into_iter()
    .flat_map(|id| [CardId::from(id), CardId::from(id)])
    .collect();
    for seed in 0..(if long { 2048 } else { 64 }) {
        let mut g = Game::new(
            content.clone(),
            GameConfig {
                seed,
                classes: [Class::Mage; 2],
                decks: [deck.clone(), deck.clone()],
            },
        )
        .unwrap();
        for p in PlayerId::ALL {
            submit(&mut g, p, Action::Mulligan { cards: vec![] });
        }
        let me = g.active_player();
        for _ in 0..28 {
            let p = g.active_player();
            let v = g.observe(p);
            if long && v.players[me.other().index()].health == 14 && p == me {
                if ["CS2_024", "CS2_031"]
                    .iter()
                    .all(|&id| v.hand.iter().filter(|c| c.card_id.0 == id).count() == 2)
                {
                    return (content, g, me);
                }
                break;
            }
            if v.players[me.other().index()].health == 7 && p == me {
                if ["CS2_024", "CS2_031", "CS2_118", "CS2_172"]
                    .iter()
                    .all(|&id| v.hand.iter().any(|c| c.card_id.0 == id))
                    && g.observe(p.other())
                        .hand
                        .iter()
                        .any(|c| c.card_id.0 == "CS2_024")
                {
                    return (content, g, me);
                }
                break;
            }
            if v.players[me.other().index()].health > 7 && v.players[p.index()].mana >= 2 {
                submit(
                    &mut g,
                    p,
                    Action::UseHeroPower {
                        target: Some(Target::Hero(me.other())),
                    },
                );
            }
            submit(&mut g, p, Action::EndTurn);
        }
    }
    panic!("no combo fixture");
}

#[test]
fn narrow_beam_finds_freeze_before_payoff_and_ends_game() {
    let (catalog, mut g, p) = duel();
    let mut agent = SearchAgent::new(SearchConfig {
        depth: 2,
        beam: 1,
        samples: 2,
    });
    for id in ["CS2_024", "CS2_031"] {
        let view = g.observe(p);
        let chosen = agent
            .choose(
                &view,
                &catalog,
                &SearchBudget {
                    max_candidates: 64,
                    cancelled: &AtomicBool::new(false),
                },
            )
            .unwrap();
        assert!(
            !agent.last_report().used_fallback,
            "{:?}",
            agent.last_report()
        );
        assert!(agent.alternatives().is_empty());
        let action = view
            .legal_actions
            .iter()
            .find(|a| a.action_id == chosen)
            .unwrap()
            .action
            .clone();
        assert!(
            matches!(action,Action::PlayCard{card,target:Some(Target::Hero(h)),..} if h==p.other() && view.hand.iter().any(|c|c.handle==card && c.card_id.0==id)),
            "{action:?}"
        );
        submit(&mut g, p, action);
    }
    assert_eq!(g.outcome(), Some(Outcome::Winner(p)));
}

#[test]
fn advisory_options_do_not_survive_cancellation() {
    let (catalog, g, p) = duel();
    let mut agent = SearchAgent::default();
    agent.alternatives.push(1);
    assert_eq!(
        agent.choose(
            &g.observe(p),
            &catalog,
            &SearchBudget {
                max_candidates: 64,
                cancelled: &AtomicBool::new(true)
            }
        ),
        None
    );
    assert!(agent.alternatives().is_empty());
}

#[test]
fn defense_blocks_visible_fatal_attacks_before_developing() {
    let (catalog, mut g, enemy) = duel();
    for id in ["CS2_118", "CS2_172"] {
        let view = g.observe(enemy);
        let slot = view.hand.iter().find(|c| c.card_id.0 == id).unwrap();
        let play = view
            .legal_actions
            .iter()
            .find(|a| matches!(a.action,Action::PlayCard{card,..}if card==slot.handle))
            .unwrap()
            .action
            .clone();
        submit(&mut g, enemy, play);
    }
    submit(&mut g, enemy, Action::EndTurn);
    let me = enemy.other();
    let view = g.observe(me);
    assert!(exposed(&view, &catalog, me));
    let mut protected = view.clone();
    protected.players[me.index()].armor = 2;
    assert!(!exposed(&protected, &catalog, me));
    let mut agent = SearchAgent::new(SearchConfig {
        depth: 1,
        beam: 6,
        samples: 2,
    });
    let picked = agent
        .choose(
            &view,
            &catalog,
            &SearchBudget {
                max_candidates: 128,
                cancelled: &AtomicBool::new(false),
            },
        )
        .unwrap();
    assert!(!agent.last_report().used_fallback);
    assert!(agent.alternatives().is_empty());
    let a = view
        .legal_actions
        .iter()
        .find(|a| a.action_id == picked)
        .unwrap();
    submit(&mut g, me, a.action.clone());
    assert!(!exposed(&g.observe(me), &catalog, me), "{a:?}");
}

#[test]
fn positions_do_not_crowd_out_a_distinct_followup() {
    let (catalog, g, p) = duel();
    let mut v = g.observe(p);
    let body = v
        .hand
        .iter()
        .find(|c| c.card_id.0 == "CS2_118")
        .unwrap()
        .handle;
    let power = v
        .legal_actions
        .iter()
        .find(|a| matches!(a.action,Action::UseHeroPower{target:Some(Target::Hero(h))} if h!=p))
        .unwrap()
        .clone();
    // Synthetic ranking-only fixture: seven possible positions for one body.
    v.legal_actions = (0..7u8)
        .map(|position| LegalAction {
            action_id: 100 + u32::from(position),
            action: Action::PlayCard {
                card: body,
                target: None,
                position: Some(position),
                choice: None,
            },
        })
        .collect();
    v.legal_actions.push(power.clone());
    let shortlist = ranked(&v, &catalog, 2);
    assert_eq!(shortlist.len(), 2);
    assert!(shortlist.contains(&power));
    assert_eq!(ranked(&v, &catalog, 8).len(), 8);
}

#[test]
fn desktop_uses_the_curve_and_rejects_redundant_openers() {
    let (catalog, g, p) = duel();
    let mut view = g.observe(p);
    view.phase = Phase::Mulligan;
    view.hand.truncate(3);
    for (c, (name, cost)) in
        view.hand
            .iter_mut()
            .zip([("CS2_024", 2), ("CS2_024", 2), ("CS2_172", 2)])
    {
        c.card_id = name.into();
        c.cost = cost;
    }
    view.legal_actions = (0..8u32)
        .map(|mask| LegalAction {
            action_id: mask,
            action: Action::Mulligan {
                cards: view
                    .hand
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| mask & (1 << i) != 0)
                    .map(|(_, c)| c.handle)
                    .collect(),
            },
        })
        .collect();
    let mut agent = SearchAgent::default();
    assert!(matches!(
        agent.desktop_choice(&view, &catalog, &AtomicBool::new(false)),
        Some(1 | 2)
    ));
    assert_eq!(
        agent.desktop_choice(&view, &catalog, &AtomicBool::new(true)),
        None
    );
}
#[test]
fn desktop_protects_lethal_and_resets_between_choices() {
    let (catalog, g, p) = duel();
    let view = g.observe(p);
    let mut agent = SearchAgent::default();
    let id = agent
        .desktop_choice(&view, &catalog, &AtomicBool::new(false))
        .unwrap();
    assert!(agent.winning_line());
    assert_eq!(agent.last_report().samples, 3);
    assert!(agent.last_report().nodes <= 2600);
    assert!(!matches!(
        view.legal_actions
            .iter()
            .find(|a| a.action_id == id)
            .unwrap()
            .action,
        Action::EndTurn
    ));
    agent.desktop_choice(&view, &catalog, &AtomicBool::new(true));
    assert!(!agent.winning_line());
}

// Both players actually draw their opening hands. A 1/1 is played before
// the second mage has to decide whether to spend the Coin.
fn opening_against_boar(two_drop: bool) -> (Arc<ContentCatalog>, Game, PlayerId) {
    let content = Arc::new(game_content::classic_classes_v48().unwrap());
    let deck: Vec<_> = ["CS2_171", "CS2_172", "CS2_029"]
        .map(CardId::from)
        .into_iter()
        .chain(
            content
                .cards()
                .values()
                .filter(|d| {
                    d.collectible
                        && d.class == Class::Neutral
                        && d.cost >= 4
                        && d.rarity != Some(Rarity::Legendary)
                })
                .take(12)
                .map(|d| d.id.clone()),
        )
        .flat_map(|id| [id.clone(), id])
        .collect();
    for seed in 0..512 {
        let mut g = Game::new(
            content.clone(),
            GameConfig {
                seed,
                classes: [Class::Mage; 2],
                decks: [deck.clone(), deck.clone()],
            },
        )
        .unwrap();
        for p in PlayerId::ALL {
            submit(&mut g, p, Action::Mulligan { cards: vec![] })
        }
        let first = g.active_player();
        let enemy = g.observe(first);
        let Some(boar) = enemy.hand.iter().find(|c| c.card_id.0 == "CS2_171") else {
            continue;
        };
        let play = enemy
            .legal_actions
            .iter()
            .find(|a| matches!(a.action,Action::PlayCard{card,..}if card==boar.handle))
            .unwrap();
        submit(&mut g, first, play.action.clone());
        submit(&mut g, first, Action::EndTurn);
        let p = first.other();
        let v = g.observe(p);
        if v.hand.iter().any(|c| {
            c.card_id.0 != "GAME_005" && c.cost <= 2 && !(two_drop && c.card_id.0 == "CS2_172")
        }) {
            continue;
        }
        if !two_drop || v.hand.iter().any(|c| c.card_id.0 == "CS2_172") {
            return (content, g, p);
        }
    }
    panic!("no opening")
}
#[test]
fn conserve_coin_instead_of_pinging_a_lone_boar() {
    let (cat, g, p) = opening_against_boar(false);
    let v = g.observe(p);
    let mut agent = SearchAgent::default();
    let coin = v
        .legal_actions
        .iter()
        .find(|a| matches!(a.action, Action::PlayCard { .. }))
        .unwrap();
    let end = v
        .legal_actions
        .iter()
        .find(|a| a.action == Action::EndTurn)
        .unwrap();
    let best = agent.desktop_choice(&v, &cat, &AtomicBool::new(false));
    assert_eq!(best, Some(end.action_id));
    let mut with_burn = v.clone();
    let other = with_burn
        .hand
        .iter_mut()
        .find(|c| c.card_id.0 != "GAME_005")
        .unwrap();
    other.card_id = "CS2_024".into();
    other.cost = 2;
    assert!(tempo::cost(&with_burn, &cat, &coin.action) >= 3.);
    let enemy = &mut with_burn.players[p.other().index()].board[0];
    enemy.attack = 5;
    enemy.health = 3;
    assert_eq!(tempo::cost(&with_burn, &cat, &coin.action), 0.);
    assert_eq!(
        SearchAgent::guard_suggestion(&v, &cat, coin.action_id, best),
        end.action_id
    );
}
#[test]
fn coin_into_a_two_drop_still_develops() {
    let (cat, mut g, p) = opening_against_boar(true);
    let mut agent = SearchAgent::default();
    for expected in ["GAME_005", "CS2_172"] {
        let v = g.observe(p);
        let id = agent
            .desktop_choice(&v, &cat, &AtomicBool::new(false))
            .unwrap();
        let chosen = &v
            .legal_actions
            .iter()
            .find(|a| a.action_id == id)
            .unwrap()
            .action;
        assert!(
            matches!(chosen,Action::PlayCard{card,..} if v.hand.iter().any(|c|c.handle==*card&&c.card_id.0==expected)),
            "{chosen:?}, expected {expected}"
        );
        submit(&mut g, p, chosen.clone());
    }
}
#[test]
fn keep_burn_for_better_targets_but_protect_the_hero() {
    let (cat, g, p) = opening_against_boar(false);
    let mut v = g.observe(p);
    let foe = p.other().index();
    v.hand[0].card_id = "CS2_029".into();
    let shot = Action::PlayCard {
        card: v.hand[0].handle,
        target: Some(Target::Minion(v.players[foe].board[0].handle)),
        position: None,
        choice: None,
    };
    assert!(tempo::cost(&v, &cat, &shot) > 0.);
    v.players[foe].board[0].taunt = true;
    assert_eq!(tempo::cost(&v, &cat, &shot), 0.);
    v.players[foe].board[0].taunt = false;
    v.players[foe].board[0].card_id = "EX1_608".into();
    assert_eq!(tempo::cost(&v, &cat, &shot), 0.);
    v.players[foe].board[0].card_id = "CS2_171".into();
    v.players[p.index()].health = 1;
    assert_eq!(tempo::cost(&v, &cat, &shot), 0.);
}

#[test]
fn desktop_finds_four_card_finish_and_plays_it_out() {
    let (cat, mut g, p) = setup_duel(true);
    let mut agent = SearchAgent::default();
    for _ in 0..4 {
        let v = g.observe(p);
        let id = agent
            .desktop_choice(&v, &cat, &AtomicBool::new(false))
            .unwrap();
        assert!(agent.winning_line(), "{:?}", agent.last_report());
        assert!(agent.last_report().nodes <= 2600);
        assert!(agent.alternatives().is_empty());
        let action = v
            .legal_actions
            .iter()
            .find(|a| a.action_id == id)
            .unwrap()
            .action
            .clone();
        submit(&mut g, p, action);
    }
    assert_eq!(g.outcome(), Some(Outcome::Winner(p)));
}

#[test]
fn no_free_coin_for_idle_spell_engine_or_unusable_combo() {
    let (cat, g, p) = opening_against_boar(false);
    let mut v = g.observe(p);
    let coin = v
        .legal_actions
        .iter()
        .find(|a| matches!(a.action, Action::PlayCard { .. }))
        .unwrap()
        .action
        .clone();
    let mut engine = v.players[p.other().index()].board[0].clone();
    engine.card_id = "NEW1_012".into();
    engine.summoning_sick = true;
    v.players[p.index()].board.push(engine);
    assert!(tempo::cost(&v, &cat, &coin) >= 3.);
    v.players[p.index()].board.clear();
    let slot = v
        .hand
        .iter_mut()
        .find(|c| c.card_id.0 != "GAME_005")
        .unwrap();
    slot.card_id = "EX1_124".into();
    slot.cost = 2;
    assert!(tempo::cost(&v, &cat, &coin) >= 3.);
}

#[test]
fn suggestions_offer_different_lines_before_duplicate_placements() {
    let (cat, g, p) = duel();
    let v = g.observe(p);
    let a = v
        .legal_actions
        .iter()
        .find(|a| matches!(line(&v, &cat, &a.action), Line::Develop))
        .unwrap()
        .clone();
    let b = v
        .legal_actions
        .iter()
        .find(|a| matches!(line(&v, &cat, &a.action), Line::Pressure))
        .unwrap()
        .clone();
    let mut placement = a.clone();
    if let Action::PlayCard { position, .. } = &mut placement.action {
        *position = Some(1)
    }
    let ordered = diverse(&v, &cat, [a.clone(), placement, b.clone()]);
    assert_eq!(ordered[0], a);
    assert_eq!(ordered[1], b);
}

#[test]
fn inventory_and_public_spells_change_plans_without_assuming_hidden_cards() {
    let (cat, g, p) = opening_against_boar(true);
    let mut v = g.observe(p);
    let inventory = [
        (CardId::from("EX1_295"), [2, 0]),
        (CardId::from("CS2_026"), [2, 1]),
    ]
    .into_iter()
    .collect();
    let seen = std::collections::BTreeMap::new();
    let plan = strategy::Outlook::read(&v, &cat, &inventory, &seen);
    assert_eq!(plan.style, Some(strategy::Style::Freeze));
    assert!(plan.keep("CS2_023") > plan.keep("CS2_031"));
    assert!(!plan.clear_risk);
    let enemy = p.other().index();
    let mut body = v.players[enemy].board[0].clone();
    let me = &mut v.players[p.index()];
    for i in 0..3 {
        body.handle = EntityHandle(40 + i);
        me.board.push(body.clone());
    }
    v.players[enemy].max_mana = 5;
    let risk = strategy::Outlook::read(&v, &cat, &inventory, &seen);
    assert!(risk.clear_risk);
    let play = Action::PlayCard {
        card: v
            .hand
            .iter()
            .find(|c| c.card_id.0 == "CS2_172")
            .unwrap()
            .handle,
        target: None,
        position: Some(0),
        choice: None,
    };
    assert!(risk.preference(&v, &cat, &play) < 0.);
    let seen = [(CardId::from("CS2_028"), 2)].into_iter().collect();
    assert!(!strategy::Outlook::read(&v, &cat, &inventory, &seen).clear_risk);
    v.players[enemy].max_mana = 6;
    assert!(strategy::Outlook::read(&v, &cat, &inventory, &seen).clear_risk);
    v.players[enemy].overload_pending = 1;
    assert!(!strategy::Outlook::read(&v, &cat, &inventory, &seen).clear_risk);
}

#[test]
fn reserve_preparation_only_when_auctioneer_becomes_available_next_turn() {
    let (cat, g, p) = duel();
    let mut v = g.observe(p);
    let own = &mut v.players[p.index()];
    own.class = Class::Rogue;
    own.max_mana = cat.card(&CardId::from("EX1_095")).unwrap().cost - 1;
    own.mana = own.max_mana;
    v.hand[0].card_id = "EX1_145".into();
    v.hand[0].cost = 0;
    v.hand[1].card_id = "EX1_095".into();
    v.hand[1].cost = own.max_mana + 1;
    let action = Action::PlayCard {
        card: v.hand[0].handle,
        target: None,
        position: None,
        choice: None,
    };
    let plan = strategy::Outlook {
        style: Some(strategy::Style::Miracle),
        ..Default::default()
    };
    assert!(plan.preference(&v, &cat, &action) < 0.);
    v.players[p.index()].mana += 1;
    assert_eq!(plan.preference(&v, &cat, &action), 0.);
}

#[test]
fn panic_does_not_excuse_coin_at_mana_cap_or_premium_removal_on_harmless_body() {
    let (cat, g, p) = opening_against_boar(false);
    let mut v = g.observe(p);
    let coin = v
        .legal_actions
        .iter()
        .find(|a| matches!(a.action, Action::PlayCard { .. }))
        .unwrap()
        .action
        .clone();
    let me = &mut v.players[p.index()];
    me.health = 4;
    me.mana = 10;
    assert!(tempo::cost(&v, &cat, &coin) >= 3.);
    v.players[p.index()].health = 30;
    let foe = &mut v.players[p.other().index()].board[0];
    foe.health = 4;
    let slot = v
        .hand
        .iter_mut()
        .find(|s| s.card_id.0 != "GAME_005")
        .unwrap();
    slot.card_id = "CS2_022".into();
    let sheep = Action::PlayCard {
        card: slot.handle,
        target: Some(Target::Minion(foe.handle)),
        position: None,
        choice: None,
    };
    assert!(tempo::cost(&v, &cat, &sheep) >= 3.);
    v.players[p.other().index()].board[0].taunt = true;
    assert_eq!(tempo::cost(&v, &cat, &sheep), 0.);
}

#[test]
fn discount_needs_a_payoff_not_just_an_equipped_dagger() {
    let (cat, g, p) = opening_against_boar(false);
    let mut v = g.observe(p);
    v.players[p.index()].class = Class::Rogue;
    v.players[p.index()].mana = 2;
    v.hand.truncate(2);
    v.hand[0].card_id = "EX1_145".into();
    v.hand[0].cost = 0;
    let prep = Action::PlayCard {
        card: v.hand[0].handle,
        target: None,
        position: None,
        choice: None,
    };
    for (id, cost) in [("CS2_072", 0), ("CS2_074", 1), ("CS2_077", 7)] {
        v.hand[1].card_id = id.into();
        v.hand[1].cost = cost;
        assert!(tempo::cost(&v, &cat, &prep) >= 3.);
    }
    v.players[p.index()].mana = 4;
    assert_eq!(tempo::cost(&v, &cat, &prep), 0.);
}

#[test]
fn lone_enemy_does_not_justify_ramping_into_a_random_sweep() {
    let (cat, g, p) = opening_against_boar(false);
    let mut v = g.observe(p);
    let coin = v
        .legal_actions
        .iter()
        .find(|a| matches!(a.action, Action::PlayCard { .. }))
        .unwrap()
        .action
        .clone();
    v.players[p.index()].mana = 4;
    v.players[p.index()].class = Class::Warrior;
    let mut slots = v.hand.iter_mut().filter(|c| c.card_id.0 != "GAME_005");
    for (id, cost) in [
        ("EX1_407", 5),
        ("CS2_106", 2),
        ("EX1_411", 7),
        ("EX1_411", 7),
    ] {
        let s = slots.next().unwrap();
        s.card_id = id.into();
        s.cost = cost;
    }
    assert!(tempo::cost(&v, &cat, &coin) >= 3.);
    let mut second = v.players[p.other().index()].board[0].clone();
    second.handle = EntityHandle(82);
    v.players[p.other().index()].board.push(second);
    assert!(tempo::cost(&v, &cat, &coin) < 3.);
}

#[test]
fn only_an_actual_combo_followup_justifies_early_coin() {
    let (cat, g, p) = opening_against_boar(false);
    let mut v = g.observe(p);
    let mut next = v
        .legal_actions
        .iter()
        .find(|a| matches!(a.action, Action::PlayCard { .. }))
        .unwrap()
        .clone();
    let coin = next.action.clone();
    v.players[p.index()].mana = 2;
    let slot = v
        .hand
        .iter_mut()
        .find(|c| c.card_id.0 != "GAME_005")
        .unwrap();
    slot.card_id = "EX1_124".into();
    slot.cost = 2;
    next.action = Action::PlayCard {
        card: slot.handle,
        target: Some(Target::Hero(p.other())),
        position: None,
        choice: None,
    };
    v.legal_actions.push(next.clone());
    let mana = tempo::Investment::for_play(&v, &cat, &coin);
    assert!(mana.defer(&v, &cat, Some(&Action::EndTurn)));
    assert!(!mana.defer(&v, &cat, Some(&next.action)));
    v.players[p.index()].cards_played_this_turn = 1;
    assert!(mana.defer(&v, &cat, Some(&next.action)));
}

// Replay the exact opening, independent of changes in earlier AI decisions.
fn verify_coin_turn(
    catalog: ContentCatalog,
    seed: u64,
    classes: [Class; 2],
    lists: [&str; 2],
    prefix: &[u32],
    turn: u32,
) {
    let cat = Arc::new(catalog);
    let decks: [Vec<CardId>; 2] = lists.map(|s| s.split_whitespace().map(CardId::from).collect());
    let mut g = Game::new(
        cat.clone(),
        GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        },
    )
    .unwrap();
    let mut seen = [
        std::collections::BTreeMap::new(),
        std::collections::BTreeMap::new(),
    ];
    for (step, id) in prefix.iter().enumerate() {
        let p = if step < 2 {
            PlayerId::ALL[step]
        } else {
            g.active_player()
        };
        let v = g.observe(p);
        let action = v
            .legal_actions
            .iter()
            .find(|a| a.action_id == *id)
            .unwrap()
            .action
            .clone();
        if let Action::PlayCard { card, .. } = action {
            let def = &v.hand.iter().find(|s| s.handle == card).unwrap().card_id;
            if cat.card(def).unwrap().secret.is_none() {
                *seen[p.index()].entry(def.clone()).or_default() += 1;
            }
        }
        submit(&mut g, p, action);
    }
    let p = g.active_player();
    let mut inv = std::collections::BTreeMap::new();
    for id in &decks[p.index()] {
        inv.entry(id.clone()).or_insert([0, 0])[0] += 1;
    }
    let mut agent = SearchAgent::default();
    assert_eq!(g.observe(p).turn, turn);
    assert!(g.observe(p).hand.iter().any(|s| s.card_id.0 == "GAME_005"));
    let mut saved: Option<Game> = None;
    for _ in 0..24 {
        let v = g.observe(p);
        for counts in inv.values_mut() {
            counts[1] = 0;
        }
        for (id, n) in g.deck_counts(p) {
            inv.entry(id).or_insert([0, 0])[1] = n;
        }
        let plan = strategy::Outlook::read(&v, &cat, &inv, &seen[p.other().index()]);
        let id = agent
            .desktop_with_outlook(&v, &cat, &AtomicBool::new(false), plan)
            .unwrap();
        assert!(!agent.last_report().used_fallback && agent.last_report().nodes <= 2600);
        let action = v
            .legal_actions
            .iter()
            .find(|a| a.action_id == id)
            .unwrap()
            .action
            .clone();
        let end = action == Action::EndTurn;
        if matches!(&action,Action::PlayCard{card,..} if v.hand.iter().any(|s|s.handle==*card && s.card_id.0=="GAME_005"))
        {
            saved = Some(g.clone());
        } else if let Some(other) = saved.as_mut() {
            if other
                .apply(
                    p,
                    ActionRequest {
                        expected_revision: other.revision(),
                        action: action.clone(),
                    },
                )
                .is_err()
            {
                saved = None; // The extra mana unlocked a play.
            }
        }
        submit(&mut g, p, action);
        if end {
            if let Some(other) = saved {
                let actual = g.observe(p);
                let mut retained = other.observe(p);
                retained.hand.retain(|c| c.card_id.0 != "GAME_005");
                retained.players[p.index()].hand_count -= 1;
                assert!(
                    actual.players != retained.players || actual.hand != retained.hand,
                    "seed {seed}: same outcome after skipping the Coin"
                );
            }
            return;
        }
    }
    panic!("turn did not finish");
}

#[test]
fn rogue_does_not_pay_coin_for_an_already_affordable_body() {
    let lists = [
        concat!(
            "EX1_169 EX1_169 CS2_013 CS2_013 EX1_154 EX1_154 CS2_012 CS2_012 EX1_166 EX1_166 ",
            "EX1_165 EX1_165 NEW1_008 NEW1_008 EX1_178 EX1_178 EX1_058 EX1_058 EX1_045 EX1_045 ",
            "CS2_179 CS2_179 CS2_117 CS2_117 EX1_005 EX1_002 EX1_573 EX1_016 EX1_298 EX1_164"
        ),
        concat!(
            "CS2_072 CS2_072 EX1_145 EX1_145 CS2_073 CS2_073 EX1_144 EX1_144 CS2_074 CS2_074 ",
            "EX1_278 EX1_278 EX1_124 EX1_124 EX1_581 EX1_581 EX1_129 EX1_129 EX1_134 EX1_134 ",
            "EX1_284 EX1_284 EX1_095 EX1_095 CS2_117 CS2_117 EX1_012 EX1_613 EX1_116 EX1_128"
        ),
    ];
    verify_coin_turn(
        game_content::classic_classes_v48().unwrap(),
        49441,
        [Class::Druid, Class::Rogue],
        lists,
        &[5, 1, 1, 2, 2, 1],
        4,
    );
}

#[test]
fn paladin_does_not_pay_coin_for_free_attacks() {
    let lists = [
        concat!(
            "EX1_619 EX1_619 NEW1_020 NEW1_020 EX1_382 EX1_382 CS2_097 CS2_097 CS2_093 CS2_093 ",
            "CS2_094 CS2_094 CS2_088 CS2_088 CS2_117 CS2_117 EX1_007 EX1_007 CS2_179 CS2_179 ",
            "EX1_383 EX1_354 EX1_110 EX1_016 EX1_298 EX1_005 EX1_002 EX1_384 NEW1_041 CS2_089"
        ),
        concat!(
            "EX1_105 EX1_105 EX1_620 EX1_620 EX1_043 EX1_043 EX1_058 EX1_058 EX1_045 EX1_045 ",
            "EX1_303 EX1_303 EX1_309 EX1_309 CS2_062 CS2_062 EX1_302 EX1_302 CS2_117 CS2_117 ",
            "EX1_093 EX1_093 EX1_308 EX1_308 EX1_116 EX1_316 EX1_564 CS2_203 EX1_561 EX1_323"
        ),
    ];
    verify_coin_turn(
        game_content::classic_classes_v48().unwrap(),
        49446,
        [Class::Paladin, Class::Warlock],
        lists,
        &[16, 4, 3, 3, 2, 3, 4, 4, 5, 1, 2, 5, 2, 2, 1, 1, 1, 3],
        8,
    );
}

#[test]
fn zoo_does_not_spend_coin_to_pass() {
    let lists = [
        concat!(
            "EX1_319 EX1_319 CS2_065 CS2_065 EX1_310 EX1_310 CS2_188 CS2_188 EX1_162 EX1_162 ",
            "NEW1_019 NEW1_019 EX1_046 EX1_046 EX1_093 EX1_093 FP1_002 FP1_002 FP1_007 FP1_007 ",
            "EX1_029 EX1_029 GVG_045 GVG_045 GVG_096 GVG_096 EX1_316 EX1_316 EX1_586 EX1_586"
        ),
        concat!(
            "CS2_031 CS2_031 CS2_024 CS2_024 NEW1_021 NEW1_021 EX1_096 EX1_096 CS2_023 CS2_023 ",
            "CS2_026 CS2_026 EX1_289 EX1_289 EX1_295 EX1_295 CS2_029 CS2_029 CS2_028 CS2_028 ",
            "EX1_007 EX1_012 EX1_561 EX1_559 EX1_279 CS2_032 FP1_004 FP1_004 GVG_069 GVG_069"
        ),
    ];
    let mut prefix = vec![
        9, 2, 1, 1, 2, 4, 1, 3, 4, 1, 1, 1, 3, 2, 2, 7, 4, 1, 1, 2, 2, 6, 7, 5, 2, 1, 13, 16, 4,
    ];
    verify_coin_turn(
        game_content::gvg_classes_v1().unwrap(),
        2602,
        [Class::Warlock, Class::Mage],
        lists,
        &prefix,
        10,
    );
    prefix.extend([2, 8, 1]);
    verify_coin_turn(
        game_content::gvg_classes_v1().unwrap(),
        2602,
        [Class::Warlock, Class::Mage],
        lists,
        &prefix,
        12,
    );
}
