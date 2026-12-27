use super::*;
use game_engine::GameConfig;

const RELEASE: &str = "classic-4944-classes-v44";
fn apply(game: &mut Game, action: Action) {
    game.apply(
        game.active_player(),
        ActionRequest {
            expected_revision: game.revision(),
            action,
        },
    )
    .unwrap();
}
fn pass(game: &mut Game) {
    apply(game, Action::EndTurn);
}
fn cycle(game: &mut Game) {
    pass(game);
    pass(game);
}
fn holds(game: &Game, p: PlayerId, ids: &[&str]) -> bool {
    let v = game.observe(p);
    ids.iter().all(|id| {
        v.hand.iter().filter(|c| c.card_id.0 == *id).count()
            >= ids.iter().filter(|other| *other == id).count()
    })
}
fn ready(own: &[&str], enemy: &[&str]) -> (Arc<ContentCatalog>, Game) {
    ready_classes([Class::Paladin; 2], own, enemy)
}
fn ready_classes(classes: [Class; 2], own: &[&str], enemy: &[&str]) -> (Arc<ContentCatalog>, Game) {
    let catalog = Arc::new(game_content::classic_classes_v44().unwrap());
    assert_eq!(catalog.identity().release_id, RELEASE);
    let deck = |class: Class, wanted: &[&str]| {
        let mut result: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
        for choice in game_engine::deck_rules(&catalog, class).unwrap().choices {
            let def = catalog.card(&choice.card_id).unwrap();
            if def.kind != CardKind::Minion
                || def.cost > 3
                || !def.effects.is_empty()
                || !def.deathrattle.is_empty()
            {
                continue;
            }
            while result.len() < 30
                && result.iter().filter(|id| **id == choice.card_id).count()
                    < usize::from(choice.max_copies)
            {
                result.push(choice.card_id.clone());
            }
        }
        result
    };
    for seed in 0..128 {
        let mut game = Game::new(
            catalog.clone(),
            GameConfig {
                seed,
                classes,
                decks: [deck(classes[0], own), deck(classes[1], enemy)],
            },
        )
        .unwrap();
        for p in PlayerId::ALL {
            game.apply(
                p,
                ActionRequest {
                    expected_revision: game.revision(),
                    action: Action::Mulligan { cards: vec![] },
                },
            )
            .unwrap();
        }
        for _ in 0..40 {
            if game.active_player() == PlayerId::One
                && game.observe(PlayerId::One).players[0].mana == 10
                && holds(&game, PlayerId::One, own)
                && holds(&game, PlayerId::Two, enemy)
            {
                return (catalog, game);
            }
            if game.outcome().is_some() {
                break;
            }
            pass(&mut game);
        }
    }
    panic!("no deterministic ready sample for {own:?}/{enemy:?}");
}
fn play(game: &mut Game, id: &str, target: Option<Target>) {
    let view = game.observe(game.active_player());
    let card = view.hand.iter().find(|c| c.card_id.0 == id).unwrap().handle;
    let action = view
        .legal_actions
        .iter()
        .find(
            |a| matches!(&a.action,Action::PlayCard {card:c,target:t,..} if *c==card && *t==target),
        )
        .unwrap_or_else(|| panic!("no legal play {id} {target:?}"))
        .action
        .clone();
    apply(game, action);
}
fn choose(game: &Game, catalog: &ContentCatalog, searching: bool) -> Action {
    let view = game.observe(game.active_player());
    let cancelled = AtomicBool::new(false);
    let budget = SearchBudget {
        max_candidates: 1024,
        cancelled: &cancelled,
    };
    let mut search = SearchAgent::new(SearchConfig {
        depth: 3,
        beam: 6,
        samples: 2,
    });
    let id = if searching {
        search.choose(&view, catalog, &budget)
    } else {
        HeuristicAgent.choose(&view, catalog, &budget)
    };
    if searching {
        assert!(
            !search.last_report().used_fallback,
            "{:?}",
            search.last_report()
        );
        assert!(search.last_report().fallback_reason.is_none());
    }
    view.legal_actions
        .iter()
        .find(|a| Some(a.action_id) == id)
        .expect("listed legal action")
        .action
        .clone()
}
fn face_ready(health: i32) -> (Arc<ContentCatalog>, Game) {
    let (catalog, mut game) = ready(&["CS2_120", "CS2_091", "CS2_087", "CS2_094"], &[]);
    play(&mut game, "CS2_120", None);
    play(&mut game, "CS2_091", None);
    apply(
        &mut game,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender: Target::Hero(PlayerId::Two),
        },
    );
    cycle(&mut game);
    while game.observe(PlayerId::One).players[1].health > health {
        let m = game.observe(PlayerId::One).players[0].board[0].handle;
        apply(
            &mut game,
            Action::Attack {
                attacker: Target::Minion(m),
                defender: Target::Hero(PlayerId::Two),
            },
        );
        cycle(&mut game);
    }
    assert_eq!(game.observe(PlayerId::One).players[1].health, health);
    (catalog, game)
}

#[test]
fn paladin_might_opens_a_proven_legal_lethal_for_both_agents() {
    let (catalog, game) = face_ready(5);
    for searching in [false, true] {
        let mut g = game.clone();
        let action = choose(&g, &catalog, searching);
        apply(&mut g, action);
        let view = g.observe(PlayerId::One);
        let lethal = view
            .legal_actions
            .iter()
            .find_map(|candidate| {
                let mut next = g.clone();
                next.apply(
                    PlayerId::One,
                    ActionRequest {
                        expected_revision: next.revision(),
                        action: candidate.action.clone(),
                    },
                )
                .ok()?;
                (next.outcome() == Some(Outcome::Winner(PlayerId::One)))
                    .then_some(candidate.action.clone())
            })
            .expect("chosen action opens a proven one-action lethal");
        apply(&mut g, lethal);
        assert_eq!(g.outcome(), Some(Outcome::Winner(PlayerId::One)));
    }
}
#[test]
fn paladin_hammer_takes_immediate_lethal_without_drawing_first() {
    let (catalog, game) = face_ready(3);
    for searching in [false, true] {
        let mut g = game.clone();
        let action = choose(&g, &catalog, searching);
        apply(&mut g, action);
        assert_eq!(g.outcome(), Some(Outcome::Winner(PlayerId::One)));
    }
}
#[test]
fn paladin_humility_or_healing_prevents_visible_ogre_lethal() {
    let (catalog, mut game) = ready(&["CS2_089", "EX1_360"], &["CS2_200"]);
    pass(&mut game);
    play(&mut game, "CS2_200", None);
    pass(&mut game);
    for _ in 0..4 {
        pass(&mut game);
        let m = game.observe(PlayerId::Two).players[1].board[0].handle;
        apply(
            &mut game,
            Action::Attack {
                attacker: Target::Minion(m),
                defender: Target::Hero(PlayerId::One),
            },
        );
        pass(&mut game);
    }
    assert_eq!(game.observe(PlayerId::One).players[0].health, 6);
    // Boulderfist is 6/7: one more unmitigated hit is fatal.
    for searching in [false, true] {
        let mut g = game.clone();
        let action = choose(&g, &catalog, searching);
        apply(&mut g, action);
        let v = g.observe(PlayerId::One);
        let incoming: u32 = v.players[1].board.iter().map(|m| m.attack).sum();
        assert!(
            i64::from(v.players[0].health) + i64::from(v.players[0].armor) > i64::from(incoming)
                || v.players[0].board.iter().any(|m| m.taunt),
            "{v:?}"
        );
    }
}
#[test]
fn paladin_equality_then_consecration_clears_large_board_for_both_agents() {
    let (catalog, mut game) = ready(&["EX1_619", "CS2_093"], &["CS2_200", "CS2_201"]);
    pass(&mut game);
    play(&mut game, "CS2_200", None);
    pass(&mut game);
    pass(&mut game);
    play(&mut game, "CS2_201", None);
    pass(&mut game);
    for searching in [false, true] {
        let mut g = game.clone();
        let action = choose(&g, &catalog, searching);
        let v = g.observe(PlayerId::One);
        assert!(
            matches!(&action,Action::PlayCard {card,..} if v.hand.iter().any(|c| c.handle==*card && c.card_id.0=="EX1_619")),
            "{action:?}"
        );
        apply(&mut g, action);
        let mut trace = Vec::new();
        for _ in 0..8 {
            if g.observe(PlayerId::One).players[1].board.is_empty() {
                break;
            }
            let next = choose(&g, &catalog, searching);
            assert!(
                !matches!(next, Action::EndTurn | Action::Concede),
                "clear must finish this turn: searching={searching} trace={trace:?}"
            );
            trace.push(next.clone());
            apply(&mut g, next);
        }
        assert!(
            g.observe(PlayerId::One).players[1].board.is_empty(),
            "searching={searching} trace={trace:?}"
        );
    }
}
#[test]
fn paladin_public_shield_and_wisdom_checkpoints_rebuild_without_fallback() {
    let (catalog, mut game) = ready(&["CS2_120", "EX1_371", "EX1_363"], &[]);
    play(&mut game, "CS2_120", None);
    let h = game.observe(PlayerId::One).players[0].board[0].handle;
    for id in ["EX1_371", "EX1_363"] {
        play(&mut game, id, Some(Target::Minion(h)));
        let view = game.observe(PlayerId::One);
        let rebuilt = Game::from_hypothesis(
            catalog.clone(),
            &view,
            hypothesis(&view, &catalog, 0).unwrap(),
        )
        .unwrap();
        assert_eq!(rebuilt.observe(PlayerId::One), view);
        choose(&game, &catalog, true);
    }
    let v = game.observe(PlayerId::One);
    assert!(v.players[0].board[0].divine_shield && v.players[0].board[0].granted_divine_shield);
    assert_eq!(v.players[0].board[0].wisdom_casters, vec![PlayerId::One]);
    assert_eq!(paladin::shield_value(&v, Some(Target::Minion(h))), 0.);
}

#[test]
fn search_fallback_report_distinguishes_phase_budget_and_bad_observation() {
    let (catalog, game) = ready(&[], &[]);
    let view = game.observe(PlayerId::One);
    let cancel = AtomicBool::new(false);
    let mut agent = SearchAgent::default();
    agent.choose(
        &view,
        &catalog,
        &SearchBudget {
            max_candidates: 0,
            cancelled: &cancel,
        },
    );
    assert_eq!(
        agent.last_report().fallback_reason,
        Some(SearchFallbackReason::ZeroBudget)
    );
    let mut bad = view.clone();
    bad.players[0].hand_count += 1;
    agent.choose(
        &bad,
        &catalog,
        &SearchBudget {
            max_candidates: 128,
            cancelled: &cancel,
        },
    );
    assert_eq!(
        agent.last_report().fallback_reason,
        Some(SearchFallbackReason::HypothesisUnavailable)
    );
    let mut bad = view.clone();
    bad.players[0].health = 100;
    agent.choose(
        &bad,
        &catalog,
        &SearchBudget {
            max_candidates: 128,
            cancelled: &cancel,
        },
    );
    assert!(matches!(
        agent.last_report().fallback_reason,
        Some(SearchFallbackReason::ReconstructionFailed(_))
    ));
    let mut other = view;
    other.active_player = PlayerId::Two;
    agent.choose(
        &other,
        &catalog,
        &SearchBudget {
            max_candidates: 128,
            cancelled: &cancel,
        },
    );
    assert_eq!(
        agent.last_report().fallback_reason,
        Some(SearchFallbackReason::NonSearchPhase)
    );
}

#[test]
fn paladin_unknown_secret_identity_cannot_change_either_agents_action() {
    let secrets = ["EX1_130", "EX1_132", "EX1_136", "EX1_379"];
    let (catalog, mut game) = ready(&["CS2_120"], &secrets);
    play(&mut game, "CS2_120", None);
    pass(&mut game);
    let mut reference = None;
    let mut choices = None;
    let mut digests = std::collections::BTreeSet::new();
    for secret in secrets {
        let mut g = game.clone();
        play(&mut g, secret, None);
        pass(&mut g);
        let view = g.observe(PlayerId::One);
        assert_eq!(view.players[1].secrets.len(), 1);
        assert!(view.players[1].secrets[0].card_id.is_none());
        if let Some(prior) = &reference {
            assert_eq!(prior, &view);
        } else {
            reference = Some(view);
        }
        let pair = [choose(&g, &catalog, false), choose(&g, &catalog, true)];
        if let Some(prior) = &choices {
            assert_eq!(prior, &pair);
        } else {
            choices = Some(pair);
        }
        digests.insert(g.full_information_digest());
    }
    assert_eq!(
        digests.len(),
        4,
        "authoritative hidden worlds really differ"
    );
}

#[test]
fn paladin_weapons_keep_search_live_before_and_after_public_triggers() {
    for weapon in ["CS2_097", "EX1_366"] {
        let (catalog, mut game) = ready(&[weapon, "CS2_120"], &[]);
        play(&mut game, weapon, None);
        choose(&game, &catalog, true);
        if weapon == "EX1_366" {
            play(&mut game, "CS2_120", None);
            let v = game.observe(PlayerId::One);
            assert_eq!(
                (
                    v.players[0].board[0].attack,
                    v.players[0].board[0].max_health
                ),
                (3, 4)
            );
            assert_eq!(v.players[0].weapon.as_ref().unwrap().durability, 4);
        } else {
            apply(
                &mut game,
                Action::Attack {
                    attacker: Target::Hero(PlayerId::One),
                    defender: Target::Hero(PlayerId::Two),
                },
            );
            assert_eq!(game.observe(PlayerId::One).players[1].health, 26);
        }
        choose(&game, &catalog, true);
    }
}

#[test]
fn tracking_chooses_only_a_visible_candidate_and_reports_known_private_choice() {
    let catalog = Arc::new(game_content::classic_classes_v43().unwrap());
    let classes = [Class::Hunter; 2];
    for seed in 0..64 {
        let mut game = Game::new(
            catalog.clone(),
            GameConfig {
                seed,
                classes,
                decks: classes
                    .map(|c| game_content::fixed_deck_for("classic-4944-classes-v43", c).unwrap()),
            },
        )
        .unwrap();
        for p in PlayerId::ALL {
            game.apply(
                p,
                ActionRequest {
                    expected_revision: game.revision(),
                    action: Action::Mulligan { cards: vec![] },
                },
            )
            .unwrap();
        }
        for _ in 0..40 {
            let v = game.observe(game.active_player());
            if v.active_player == PlayerId::One
                && v.players[0].mana > 0
                && v.hand.iter().any(|c| c.card_id.0 == "DS1_184")
            {
                play(&mut game, "DS1_184", None);
                let v = game.observe(PlayerId::One);
                assert!(!v.tracking_candidates.is_empty());
                let cancelled = AtomicBool::new(false);
                let budget = SearchBudget {
                    max_candidates: 128,
                    cancelled: &cancelled,
                };
                let heuristic = HeuristicAgent.choose(&v, &catalog, &budget);
                let mut search = SearchAgent::default();
                let result = search.choose(&v, &catalog, &budget);
                assert_eq!(result, heuristic);
                assert_eq!(
                    search.last_report().fallback_reason,
                    Some(SearchFallbackReason::TrackingChoice)
                );
                let chosen = v
                    .legal_actions
                    .iter()
                    .find(|a| Some(a.action_id) == result)
                    .unwrap();
                assert!(
                    matches!(chosen.action,Action::ChooseTracking {card} if v.tracking_candidates.iter().any(|c| c.handle==card))
                );
                let value = score(&v, &catalog, &chosen.action);
                assert!(v
                    .legal_actions
                    .iter()
                    .filter(|a| matches!(a.action, Action::ChooseTracking { .. }))
                    .all(|a| score(&v, &catalog, &a.action) <= value));
                apply(&mut game, chosen.action.clone());
                return;
            }
            if game.outcome().is_some() {
                break;
            }
            pass(&mut game);
        }
    }
    panic!("fixed hunter deck did not expose Tracking");
}

#[test]
fn paladin_takes_terminal_lethal_over_setup_against_one_health_hero() {
    let (catalog, game) = face_ready(1);
    for searching in [false, true] {
        let mut g = game.clone();
        let action = choose(&g, &catalog, searching);
        apply(&mut g, action);
        assert_eq!(g.outcome(), Some(Outcome::Winner(PlayerId::One)));
    }
}
fn choose_druid_branch(id: &str) {
    let (catalog, mut game) = ready_classes([Class::Druid, Class::Warrior], &[id, "CS2_171"], &[]);
    play(&mut game, "CS2_171", None);
    apply(&mut game, Action::UseHeroPower { target: None });
    // Leave exactly seven mana: no required unique ordering with zero-cost attacks.
    assert_eq!(game.observe(PlayerId::One).players[0].mana, 7);
    for searching in [false, true] {
        let mut g = game.clone();
        let mut selected = false;
        let mut trace = Vec::new();
        for _ in 0..6 {
            let view = g.observe(PlayerId::One);
            let action = choose(&g, &catalog, searching);
            assert!(
                !matches!(action, Action::EndTurn | Action::Concede),
                "must choose a branch this turn: {id} searching={searching} trace={trace:?}"
            );
            selected = matches!(&action,Action::PlayCard {card,choice:Some(branch),..} if view.hand.iter().any(|c| c.handle==*card && c.card_id.0==id) && catalog.card(&id.into()).unwrap().choices.iter().any(|c| c.id==*branch));
            trace.push(action.clone());
            apply(&mut g, action);
            if selected {
                break;
            }
        }
        assert!(selected, "{id}: searching={searching} trace={trace:?}");
    }
}
#[test]
fn druid_claw_choose_returns_an_archive_form_action_not_a_playable_token() {
    choose_druid_branch("EX1_165");
}
#[test]
fn druid_ancient_choose_returns_a_legal_selected_stat_branch() {
    choose_druid_branch("EX1_178");
}

fn play_filler(game: &mut Game, catalog: &ContentCatalog) {
    let view = game.observe(game.active_player());
    let action=view.legal_actions.iter().find(|a| matches!(a.action,Action::PlayCard {card,..} if view.hand.iter().any(|c|c.handle==card && catalog.card(&c.card_id).is_some_and(|d|d.kind==CardKind::Minion && d.cost<=3)))).expect("legal filler").action.clone();
    apply(game, action);
}
fn check_generated_world(game: &Game, catalog: &Arc<ContentCatalog>) {
    let mut checkpoint = game.clone();
    let mut actors = Vec::new();
    for _ in 0..2 {
        let p = checkpoint.active_player();
        actors.push(p);
        let view = checkpoint.observe(p);
        let passive = checkpoint.observe(p.other());
        assert!(passive.players[p.index()]
            .secrets
            .iter()
            .all(|s| s.card_id.is_none()));
        for sample in 0..3 {
            let h = hypothesis(&view, catalog, sample)
                .expect("bounded legal public generation must sample");
            for i in 0..2 {
                let rules = game_engine::deck_rules(catalog, view.players[i].class).unwrap();
                assert!(
                    h.decks[i]
                        .iter()
                        .all(|id| rules.choices.iter().any(|c| c.card_id == *id)),
                    "generation must never widen decks"
                );
            }
            let context = serde_json::json!({"viewer":p,"sample":sample,"observation":view,"hypothesis":{"decks":h.decks,"opponent_hand":h.opponent_hand,"opponent_secrets":h.opponent_secrets,"simulation_seed":h.simulation_seed}});
            let rebuilt = Game::from_hypothesis(catalog.clone(), &view, h).unwrap_or_else(|e| {
                if let Ok(dir) = std::env::var("AI_FIXTURE_FAILURE_DIR") {
                    let name = std::thread::current()
                        .name()
                        .unwrap_or("fixture")
                        .replace("::", "_");
                    let path =
                        std::path::Path::new(&dir).join(format!("{name}-{p:?}-{sample}.json"));
                    std::fs::write(path, serde_json::to_vec_pretty(&context).unwrap()).unwrap();
                }
                panic!("reconstruction {e:?}: {context}");
            });
            assert_eq!(rebuilt.observe(p), view);
        }
        for searching in [false, true] {
            let action = choose(&checkpoint, catalog, searching);
            let mut copy = checkpoint.clone();
            apply(&mut copy, action);
        }
        pass(&mut checkpoint);
    }
    assert_eq!(
        actors[0].other(),
        actors[1],
        "both actual actors must be verified"
    );
}
fn without_copy_source(catalog: &ContentCatalog) -> ContentCatalog {
    let mut manifest = catalog.manifest().clone();
    let cards: std::collections::BTreeMap<_, _> = catalog
        .cards()
        .iter()
        .filter(|(_, c)| c.spell_cast_copy_to_opponent == 0)
        .map(|(id, c)| (id.clone(), c.clone()))
        .collect();
    manifest.card_ids.retain(|id| cards.contains_key(id));
    ContentCatalog::checked_parts(manifest, cards, "test-no-copy-source".into()).unwrap()
}
#[test]
fn legal_mukla_bananas_are_hand_generation_not_constructed_inventory() {
    let (catalog, mut game) = ready_classes([Class::Warrior, Class::Paladin], &[], &["EX1_014"]);
    play_filler(&mut game, &catalog);
    play_filler(&mut game, &catalog);
    pass(&mut game);
    play(&mut game, "EX1_014", None);
    pass(&mut game);
    assert_eq!(
        game.observe(PlayerId::One)
            .hand
            .iter()
            .filter(|c| c.card_id.0 == "EX1_014t")
            .count(),
        2
    );
    check_generated_world(&game, &catalog);
}
#[test]
fn legal_cho_third_flamestrike_consumes_original_copies_before_bounded_copy_credit() {
    let (catalog, mut game) = ready_classes(
        [Class::Mage; 2],
        &["CS2_032"],
        &["EX1_100", "CS2_032", "CS2_032"],
    );
    play_filler(&mut game, &catalog);
    play_filler(&mut game, &catalog);
    pass(&mut game);
    play(&mut game, "EX1_100", None);
    play(&mut game, "CS2_032", None);
    pass(&mut game);
    play_filler(&mut game, &catalog);
    pass(&mut game);
    play(&mut game, "CS2_032", None);
    pass(&mut game);
    let view = game.observe(PlayerId::One);
    assert_eq!(
        view.hand
            .iter()
            .filter(|c| c.card_id.0 == "CS2_032")
            .count(),
        3
    );
    for sample in 0..3 {
        let h = hypothesis(&view, &catalog, sample).unwrap();
        assert!(
            !h.decks[0].iter().any(|id| id.0 == "CS2_032"),
            "both original copies consumed before credit"
        );
    }
    assert!(
        hypothesis(&view, &without_copy_source(&catalog), 0).is_none(),
        "excess spell needs immutable reachable copy source"
    );
    check_generated_world(&game, &catalog);
}
#[test]
fn legal_cho_copied_hunter_secret_is_known_warrior_slot_not_a_warrior_deck_card() {
    let (catalog, mut game) = ready_classes(
        [Class::Warrior, Class::Hunter],
        &[],
        &["EX1_100", "EX1_609"],
    );
    play_filler(&mut game, &catalog);
    play_filler(&mut game, &catalog);
    pass(&mut game);
    play(&mut game, "EX1_100", None);
    play(&mut game, "EX1_609", None);
    pass(&mut game);
    assert!(game
        .observe(PlayerId::One)
        .hand
        .iter()
        .any(|c| c.card_id.0 == "EX1_609"));
    play(&mut game, "EX1_609", None);
    let known = game.observe(PlayerId::One);
    assert_eq!(known.players[0].secrets[0].card_id, Some("EX1_609".into()));
    assert!(
        hypothesis(&known, &without_copy_source(&catalog), 0).is_none(),
        "foreign known secret needs reachable copy source"
    );
    check_generated_world(&game, &catalog);
    pass(&mut game);
    let hidden = game.observe(PlayerId::Two);
    assert!(hidden.players[0]
        .secrets
        .iter()
        .all(|s| s.card_id.is_none()));
    for id in ["EX1_609", "EX1_610", "EX1_533"] {
        let mut illegal = hidden.clone();
        illegal.players[0].secrets[0].card_id = Some(id.into());
        assert!(
            hypothesis(&illegal, &catalog, 0).is_none(),
            "revealed true secret identity must never be accepted"
        );
    }
    check_generated_world(&game, &catalog);
}

#[test]
fn legal_new_trajectory_prefixes_rebuild_all_sampled_worlds() {
    let rows: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/v43-new-trajectory-invalid-deck.json"
    ))
    .unwrap();
    let catalog = Arc::new(game_content::classic_classes_v43().unwrap());
    let mut failures = Vec::new();
    for w in rows.as_array().unwrap() {
        let config: game_engine::GameConfig = serde_json::from_value(w["config"].clone()).unwrap();
        let mut game = Game::new(catalog.clone(), config).unwrap();
        for step in w["action_prefix"].as_array().unwrap() {
            let actor: PlayerId = serde_json::from_value(step["actor"].clone()).unwrap();
            let action: Action = serde_json::from_value(step["action"].clone()).unwrap();
            game.apply(
                actor,
                ActionRequest {
                    expected_revision: game.revision(),
                    action,
                },
            )
            .unwrap();
        }
        let expected: PlayerObservation = serde_json::from_value(w["observation"].clone()).unwrap();
        let view = game.observe(game.active_player());
        assert_eq!(
            view, expected,
            "prefix must reproduce legal public observation"
        );
        for sample in 0..3 {
            let h = hypothesis(&view, &catalog, sample).expect("legal prefix must sample");
            let context = serde_json::json!({"index":w["index"],"revision":w["revision"],"sample":sample,"observation":view,"hypothesis":{"decks":h.decks,"opponent_hand":h.opponent_hand,"opponent_secrets":h.opponent_secrets,"simulation_seed":h.simulation_seed}});
            match Game::from_hypothesis(catalog.clone(), &view, h) {
                Ok(rebuilt) => assert_eq!(rebuilt.observe(view.viewer), view),
                Err(e) => {
                    failures.push(serde_json::json!({"error":format!("{e:?}"),"context":context}));
                }
            }
        }
    }
    if let Ok(dir) = std::env::var("AI_FIXTURE_FAILURE_DIR") {
        std::fs::write(
            std::path::Path::new(&dir).join("new-trajectory-sampled-hypotheses.json"),
            serde_json::to_vec_pretty(&failures).unwrap(),
        )
        .unwrap();
    }
    assert!(
        failures.is_empty(),
        "legal prefix reconstruction failures: {failures:?}"
    );
}

#[test]
fn legal_v44_1050_prefixes_rebuild_all_sampled_worlds() {
    let rows: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/v44-1050-invalid-deck-prefixes.json"
    ))
    .unwrap();
    let rows = rows.as_array().unwrap();
    assert_eq!(
        rows.len(),
        10,
        "all ten original failure states must remain covered"
    );
    let catalog = Arc::new(game_content::classic_classes_v44().unwrap());
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let mut errors = Vec::new();
    let mut audits = Vec::new();
    for row in rows {
        let config: game_engine::GameConfig =
            serde_json::from_value(row["config"].clone()).unwrap();
        let mut game = Game::new(catalog.clone(), config).unwrap();
        let mut trace = Vec::new();
        for step in row["action_prefix"].as_array().unwrap() {
            let actor: PlayerId = serde_json::from_value(step["actor"].clone()).unwrap();
            let action: Action = serde_json::from_value(step["action"].clone()).unwrap();
            let before = game.observe(actor);
            assert!(
                before.legal_actions.iter().any(|a| a.action == action),
                "recorded action must be listed"
            );
            let played = match &action {
                Action::PlayCard { card, .. } => before
                    .hand
                    .iter()
                    .find(|c| c.handle == *card)
                    .map(|c| c.card_id.clone()),
                _ => None,
            };
            game.apply(
                actor,
                ActionRequest {
                    expected_revision: game.revision(),
                    action: action.clone(),
                },
            )
            .unwrap();
            let after = game.observe(actor);
            trace.push(serde_json::json!({"revision_before":before.revision,"actor":actor,"played_card":played,"action":action,"own_hand_before":before.hand.iter().map(|c|serde_json::json!({"id":c.card_id,"cost":c.cost})).collect::<Vec<_>>(),"own_hand_after":after.hand.iter().map(|c|serde_json::json!({"id":c.card_id,"cost":c.cost})).collect::<Vec<_>>(),"boards_before":before.players.iter().map(|p|&p.board).collect::<Vec<_>>(),"boards_after":after.players.iter().map(|p|&p.board).collect::<Vec<_>>() }));
        }
        let expected: PlayerObservation =
            serde_json::from_value(row["observation"].clone()).unwrap();
        let view = game.observe(game.active_player());
        assert_eq!(
            view, expected,
            "real Game.apply prefix must reproduce exact public observation"
        );
        let mut guesses = Vec::new();
        for sample in 0..3 {
            let h = hypothesis(&view, &catalog, sample).expect("legal public state must sample");
            for i in 0..2 {
                let rules = game_engine::deck_rules(&catalog, view.players[i].class).unwrap();
                assert!(
                    h.decks[i]
                        .iter()
                        .all(|id| rules.choices.iter().any(|c| c.card_id == *id)),
                    "hand-generation/copy must not widen constructed decks"
                );
            }
            let context = serde_json::json!({"index":row["index"],"revision":row["revision"],"sample":sample,"hypothesis":{"decks":h.decks,"opponent_hand":h.opponent_hand,"opponent_secrets":h.opponent_secrets,"simulation_seed":h.simulation_seed}});
            let error = match Game::from_hypothesis(catalog.clone(), &view, h) {
                Ok(rebuilt) => {
                    assert_eq!(rebuilt.observe(view.viewer), view);
                    None
                }
                Err(e) => Some(format!("{e:?}")),
            };
            if let Some(e) = &error {
                errors.push(serde_json::json!({"kind":"hypothesis","index":row["index"],"revision":row["revision"],"sample":sample,"error":e}));
            }
            guesses.push(serde_json::json!({"context":context,"error":error}));
        }
        let mut search = SearchAgent::new(SearchConfig::default());
        let chosen = search.choose(
            &view,
            &catalog,
            &SearchBudget {
                max_candidates: 128,
                cancelled: &cancelled,
            },
        );
        assert!(search.last_report().nodes <= 128);
        if search.last_report().used_fallback {
            errors.push(serde_json::json!({"kind":"agent","index":row["index"],"revision":row["revision"],"error":format!("{:?}",search.last_report().fallback_reason)}));
        }
        let action = view
            .legal_actions
            .iter()
            .find(|a| Some(a.action_id) == chosen)
            .expect("Agent must return a listed action")
            .action
            .clone();
        let mut applied = game.clone();
        applied
            .apply(
                view.viewer,
                ActionRequest {
                    expected_revision: applied.revision(),
                    action,
                },
            )
            .unwrap();
        audits.push(serde_json::json!({"index":row["index"],"revision":row["revision"],"prefix_legal":true,"public_view_equal":true,"trace":trace,"guesses":guesses}));
    }
    if let Ok(dir) = std::env::var("AI_FIXTURE_FAILURE_DIR") {
        std::fs::write(
            std::path::Path::new(&dir).join("v44-1050-prefix-replay-audit.json"),
            serde_json::to_vec_pretty(&serde_json::json!({"audits":audits,"errors":errors}))
                .unwrap(),
        )
        .unwrap();
    }
    assert!(errors.is_empty(), "v44 legal prefix failures: {errors:?}");
}
