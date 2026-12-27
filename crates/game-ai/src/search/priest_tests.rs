use super::*;
use game_engine::GameConfig;

const RELEASE: &str = "classic-4944-classes-v45";
thread_local! {
    static DIAGNOSTIC_PREFIX: std::cell::RefCell<Vec<serde_json::Value>> = const { std::cell::RefCell::new(Vec::new()) };
}
fn apply(game: &mut Game, action: Action) {
    let diagnostic = serde_json::json!({"actor":game.active_player(),"revision":game.revision().to_string(),"action":&action});
    game.apply(
        game.active_player(),
        ActionRequest {
            expected_revision: game.revision(),
            action,
        },
    )
    .unwrap_or_else(|error| {
        panic!(
            "OFFLINE_SYNTHETIC_APPLY {error:?} action={diagnostic} view={}",
            serde_json::to_string(&game.observe(game.active_player())).unwrap()
        )
    });
    DIAGNOSTIC_PREFIX.with(|prefix| prefix.borrow_mut().push(diagnostic));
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
    ready_classes([Class::Priest; 2], own, enemy)
}
fn ready_classes(classes: [Class; 2], own: &[&str], enemy: &[&str]) -> (Arc<ContentCatalog>, Game) {
    ready_at(classes, own, enemy, 0)
}
fn ready_at(
    classes: [Class; 2],
    own: &[&str],
    enemy: &[&str],
    start: u64,
) -> (Arc<ContentCatalog>, Game) {
    let catalog = Arc::new(
        game_content::available_catalogs()
            .unwrap()
            .into_iter()
            .find(|c| c.identity().release_id == RELEASE)
            .expect("integrate v45 content first"),
    );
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
    for seed in start..start + 1024 {
        let config = GameConfig {
            seed,
            classes,
            decks: [deck(classes[0], own), deck(classes[1], enemy)],
        };
        DIAGNOSTIC_PREFIX.with(|prefix| *prefix.borrow_mut() = vec![serde_json::json!({"kind":"GameConfig","seed":seed.to_string(),"classes":classes,"decks":&config.decks})]);
        let mut game = Game::new(catalog.clone(), config).unwrap();
        for p in PlayerId::ALL {
            let diagnostic = serde_json::json!({"actor":p,"revision":game.revision().to_string(),"action":Action::Mulligan{cards:vec![]}});
            game.apply(
                p,
                ActionRequest {
                    expected_revision: game.revision(),
                    action: Action::Mulligan { cards: vec![] },
                },
            )
            .unwrap();
            DIAGNOSTIC_PREFIX.with(|prefix| prefix.borrow_mut().push(diagnostic));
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
        eprintln!(
            "OFFLINE_SYNTHETIC_SEARCH_REPORT {:?} {:?}",
            std::thread::current().name(),
            search.last_report()
        );
        assert!(
            !search.last_report().used_fallback,
            "{:?}",
            search.last_report()
        );
        assert!(search.last_report().fallback_reason.is_none());
        assert!(search.last_report().samples > 0);
        assert!(search.last_report().nodes > 0);
    }
    view.legal_actions
        .iter()
        .find(|a| Some(a.action_id) == id)
        .expect("listed legal action")
        .action
        .clone()
}

fn actor_minion(game: &Game, owner: PlayerId, id: &str) -> Target {
    Target::Minion(
        game.observe(game.active_player()).players[owner.index()]
            .board
            .iter()
            .find(|m| m.card_id.0 == id)
            .unwrap()
            .handle,
    )
}
fn attack_face(game: &mut Game, id: &str) {
    let actor = game.active_player();
    let attacker = actor_minion(game, actor, id);
    apply(
        game,
        Action::Attack {
            attacker,
            defender: Target::Hero(actor.other()),
        },
    );
}
fn attacks(game: &mut Game, count: usize) {
    for index in 0..count {
        attack_face(game, "CS2_120");
        if index + 1 < count {
            cycle(game);
        }
    }
}
fn assert_play(game: &Game, action: &Action, id: &str) {
    let Action::PlayCard { card, .. } = action else {
        panic!("expected play {id}, got {action:?}")
    };
    assert_eq!(
        game.observe(game.active_player())
            .hand
            .iter()
            .find(|c| c.handle == *card)
            .unwrap()
            .card_id
            .0,
        id
    );
}
fn reconstruct_active(game: &Game, catalog: &ContentCatalog) {
    let p = game.active_player();
    {
        let view = game.observe(p);
        for sample in 0..3 {
            let hidden =
                hypothesis(&view, catalog, sample).expect("public inventory must stay explainable");
            let diagnostic = serde_json::json!({
                "classification":"offline synthetic only; never normal IPC",
                "identity":catalog.identity(),"viewer":p,"sample":sample,
                "observation":&view,
                "hypothesis":{"decks":&hidden.decks,"opponent_hand":&hidden.opponent_hand,"opponent_secrets":&hidden.opponent_secrets,"simulation_seed":hidden.simulation_seed.to_string()},
                "legal_synthetic_prefix":DIAGNOSTIC_PREFIX.with(|prefix|prefix.borrow().clone()),
            });
            let copy = Game::from_hypothesis(Arc::new(catalog.clone()), &view, hidden)
                .unwrap_or_else(|error| {
                    use std::io::Write;
                    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../../.tools/priest-next/simulator/ai/reconstruction-diagnostic");
                    std::fs::create_dir_all(&root).unwrap();
                    let nonce = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_nanos();
                    let path = root.join(format!(
                        "reconstruction-{}-{nonce}-{sample}.json",
                        std::process::id()
                    ));
                    let mut file = std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&path)
                        .unwrap();
                    file.write_all(&serde_json::to_vec_pretty(&diagnostic).unwrap())
                        .unwrap();
                    panic!(
                        "from_hypothesis {error:?}; OFFLINE_SYNTHETIC_DIAGNOSTIC={}",
                        path.display()
                    );
                });
            assert_eq!(copy.observe(p), view);
            assert_eq!(copy.legal_actions(p), view.legal_actions);
        }
    }
    // Real choose, not a static score assertion; require a completed engine-search sample.
    let action = choose(game, catalog, true);
    assert!(game
        .observe(game.active_player())
        .legal_actions
        .iter()
        .any(|a| a.action == action));
}
// This API reconstructs active decisions, not both private views at one instant.
fn check_current_and_next_actor(game: &Game, catalog: &ContentCatalog) {
    let inactive = game.observe(game.active_player().other());
    for sample in 0..3 {
        let hidden = hypothesis(&inactive, catalog, sample)
            .expect("inactive inventory still has an explanation");
        assert!(
            Game::from_hypothesis(Arc::new(catalog.clone()), &inactive, hidden).is_err(),
            "inactive decision views must be rejected by the API"
        );
    }
    reconstruct_active(game, catalog);
    let original_prefix = DIAGNOSTIC_PREFIX.with(|prefix| prefix.borrow().clone());
    let mut next = game.clone();
    let actor = next.active_player();
    let end_turn = next
        .observe(actor)
        .legal_actions
        .iter()
        .find(|a| matches!(a.action, Action::EndTurn))
        .expect("legal EndTurn for next active checkpoint")
        .action
        .clone();
    apply(&mut next, end_turn);
    assert_eq!(next.active_player(), actor.other());
    assert!(
        next.outcome().is_none(),
        "next-active decision checkpoint must remain Playing"
    );
    reconstruct_active(&next, catalog);
    DIAGNOSTIC_PREFIX.with(|prefix| *prefix.borrow_mut() = original_prefix);
}
#[test]
fn priest_full_health_heal_and_empty_circle_are_not_real_choices() {
    let (catalog, game) = ready(&["EX1_621"], &[]);
    for searching in [false, true] {
        let action = choose(&game, &catalog, searching);
        assert!(!matches!(action, Action::UseHeroPower { .. }));
        if let Action::PlayCard { card, .. } = action {
            assert_ne!(
                game.observe(PlayerId::One)
                    .hand
                    .iter()
                    .find(|c| c.handle == card)
                    .unwrap()
                    .card_id
                    .0,
                "EX1_621"
            );
        }
    }
}
#[test]
fn priest_shadowform_power_is_a_real_lethal_choose() {
    let (catalog, mut game) = ready(&["CS2_120", "EX1_625"], &[]);
    play(&mut game, "CS2_120", None);
    play(&mut game, "EX1_625", None);
    cycle(&mut game);
    attacks(&mut game, 14);
    let view = game.observe(PlayerId::One);
    assert_eq!(view.players[1].health, 2);
    assert_eq!(view.players[0].hero_power_card_id, Some("EX1_625t".into()));
    for searching in [false, true] {
        assert_eq!(
            choose(&game, &catalog, searching),
            Action::UseHeroPower {
                target: Some(Target::Hero(PlayerId::Two))
            }
        );
    }
    check_current_and_next_actor(&game, &catalog);
}
#[test]
fn priest_auchenai_power_values_full_health_damage_not_missing_health() {
    let (catalog, mut game) = ready(&["CS2_120", "EX1_591"], &[]);
    play(&mut game, "CS2_120", None);
    cycle(&mut game);
    attacks(&mut game, 14);
    play(&mut game, "EX1_591", None);
    assert_eq!(game.observe(PlayerId::One).players[1].health, 2);
    for searching in [false, true] {
        assert_eq!(
            choose(&game, &catalog, searching),
            Action::UseHeroPower {
                target: Some(Target::Hero(PlayerId::Two))
            }
        );
    }
    check_current_and_next_actor(&game, &catalog);
}
#[test]
fn priest_velen_holy_fire_is_a_real_doubled_lethal_choose() {
    let (catalog, mut game) = ready(&["CS2_120", "EX1_350", "EX1_624"], &[]);
    play(&mut game, "CS2_120", None);
    cycle(&mut game);
    attacks(&mut game, 10);
    play(&mut game, "EX1_350", None);
    cycle(&mut game);
    assert_eq!(game.observe(PlayerId::One).players[1].health, 10);
    for searching in [false, true] {
        let action = choose(&game, &catalog, searching);
        assert_play(&game, &action, "EX1_624");
        assert!(matches!(
            action,
            Action::PlayCard {
                target: Some(Target::Hero(PlayerId::Two)),
                ..
            }
        ));
    }
    check_current_and_next_actor(&game, &catalog);
}
#[test]
fn priest_permanent_control_or_bounded_taunt_defense_answers_large_enemy() {
    let (catalog, mut game) = ready(&["CS1_113"], &["CS2_200"]);
    pass(&mut game);
    play(&mut game, "CS2_200", None);
    pass(&mut game);
    for searching in [false, true] {
        let view = game.observe(game.active_player());
        let mut ranking: Vec<_> = view
            .legal_actions
            .iter()
            .map(|a| (score(&view, &catalog, &a.action), &a.action))
            .collect();
        ranking.sort_by(|a, b| b.0.total_cmp(&a.0));
        eprintln!(
            "OFFLINE_SYNTHETIC_MC_ROOT searching={searching} view={} ranking={ranking:?}",
            serde_json::to_string(&view).unwrap()
        );
        let action = choose(&game, &catalog, searching);
        eprintln!("OFFLINE_SYNTHETIC_MC_CHOICE searching={searching} action={action:?}");
        let target = actor_minion(&game, PlayerId::Two, "CS2_200");
        let mc = matches!(action, Action::PlayCard{card,target:Some(t),..} if t==target && view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="CS1_113"));
        let taunt = matches!(action, Action::PlayCard{card,..} if view.hand.iter().find(|c|c.handle==card).and_then(|c|catalog.card(&c.card_id)).is_some_and(|d|d.kind==CardKind::Minion&&d.keywords.contains(&Keyword::Taunt)));
        assert!(
            mc || (searching && taunt),
            "only specified Ogre MC or engine-proven Taunt defense accepted"
        );
        let prefix = DIAGNOSTIC_PREFIX.with(|p| p.borrow().clone());
        let mut defended = game.clone();
        apply(&mut defended, action.clone());
        pass(&mut defended);
        assert_eq!(defended.active_player(), PlayerId::Two);
        let enemy_view = defended.observe(PlayerId::Two);
        if mc {
            assert!(enemy_view.players[1]
                .board
                .iter()
                .all(|m| m.card_id.0 != "CS2_200"));
            assert!(enemy_view.players[0]
                .board
                .iter()
                .any(|m| m.card_id.0 == "CS2_200"));
        } else {
            let ogre = enemy_view.players[1]
                .board
                .iter()
                .find(|m| m.card_id.0 == "CS2_200")
                .unwrap();
            assert!(ogre.can_attack);
            assert!(enemy_view.players[0].board.iter().any(|m| m.taunt));
            assert!(!enemy_view.legal_actions.iter().any(|a| matches!(a.action,Action::Attack{attacker:Target::Minion(h),defender:Target::Hero(PlayerId::One)} if h==ogre.handle)));
            assert!(enemy_view.legal_actions.iter().any(|a| matches!(a.action,Action::Attack{attacker:Target::Minion(h),defender:Target::Minion(_)} if h==ogre.handle)));
        }
        // Proves only this public Ogre direct attack, not safety from unknown removal.
        DIAGNOSTIC_PREFIX.with(|p| *p.borrow_mut() = prefix);
    }
    let target = actor_minion(&game, PlayerId::Two, "CS2_200");
    play(&mut game, "CS1_113", Some(target));
    check_current_and_next_actor(&game, &catalog);
}
#[test]
fn priest_permanent_control_of_a_charge_taunt_is_real_lethal_choose() {
    let (catalog, mut game) = ready(&["CS2_120", "EX1_001", "CS1_113"], &["CS2_124", "EX1_058"]);
    play(&mut game, "CS2_120", None);
    play(&mut game, "EX1_001", None);
    cycle(&mut game);
    attacks(&mut game, 12);
    cycle(&mut game);
    attack_face(&mut game, "CS2_120");
    attack_face(&mut game, "EX1_001");
    assert_eq!(game.observe(PlayerId::One).players[1].health, 3);
    pass(&mut game);
    play(&mut game, "CS2_124", None);
    play(&mut game, "EX1_058", None);
    pass(&mut game);
    let view = game.observe(PlayerId::One);
    let wolf = view.players[1]
        .board
        .iter()
        .find(|m| m.card_id.0 == "CS2_124")
        .unwrap();
    assert_eq!(wolf.attack, 3);
    assert!(wolf.taunt);
    assert!(!wolf.silenced);
    assert!(catalog
        .card(&wolf.card_id)
        .unwrap()
        .keywords
        .contains(&Keyword::Charge));
    let target = Target::Minion(wolf.handle);
    for searching in [false, true] {
        let action = choose(&game, &catalog, searching);
        assert_play(&game, &action, "CS1_113");
        assert!(matches!(action,Action::PlayCard{target:Some(t),..} if t==target));
        let prefix = DIAGNOSTIC_PREFIX.with(|p| p.borrow().clone());
        let mut won = game.clone();
        apply(&mut won, action);
        let controlled = won.observe(PlayerId::One).players[0]
            .board
            .iter()
            .find(|m| m.card_id.0 == "CS2_124")
            .unwrap()
            .clone();
        assert!(controlled.can_attack);
        assert!(controlled.temporary_control.is_empty());
        attack_face(&mut won, "CS2_124");
        assert_eq!(won.outcome(), Some(Outcome::Winner(PlayerId::One)));
        DIAGNOSTIC_PREFIX.with(|p| *p.borrow_mut() = prefix);
    }
}
#[test]
fn priest_madness_real_choose_can_borrow_for_lethal_and_return_searchably() {
    let (catalog, mut game) = ready(&["CS2_120", "EX1_001", "EX1_334"], &["CS2_124"]);
    play(&mut game, "CS2_120", None);
    play(&mut game, "EX1_001", None);
    cycle(&mut game);
    attacks(&mut game, 12);
    pass(&mut game);
    play(&mut game, "CS2_124", None);
    pass(&mut game);
    attack_face(&mut game, "CS2_120");
    attack_face(&mut game, "EX1_001");
    assert_eq!(game.observe(PlayerId::One).players[1].health, 3);
    // Both owned attackers are now exhausted; Madness alone enables a lethal 3-hit line.
    for searching in [false, true] {
        let action = choose(&game, &catalog, searching);
        assert_play(&game, &action, "EX1_334");
    }
    let target = actor_minion(&game, PlayerId::Two, "CS2_124");
    play(&mut game, "EX1_334", Some(target));
    assert!(!game.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "CS2_124")
        .unwrap()
        .temporary_control
        .is_empty());
    check_current_and_next_actor(&game, &catalog);
    pass(&mut game);
    assert!(game.observe(PlayerId::Two).players[1]
        .board
        .iter()
        .any(|m| m.card_id.0 == "CS2_124" && m.temporary_control.is_empty()));
    check_current_and_next_actor(&game, &catalog);
}
#[test]
fn priest_copy_third_same_name_stays_finite_and_searchable() {
    let mut start = 0;
    for _trial in 0..128 {
        let (catalog, mut game) = ready_at(
            [Class::Priest; 2],
            &["CS2_003", "CS2_120", "CS2_120"],
            &["CS2_120"],
            start,
        );
        // ready_at may advance across many rejected seeds; never retry that same sample.
        start = DIAGNOSTIC_PREFIX.with(|prefix| {
            prefix.borrow()[0]["seed"]
                .as_str()
                .unwrap()
                .parse::<u64>()
                .unwrap()
                + 1
        });
        assert_eq!(
            game.observe(PlayerId::One)
                .hand
                .iter()
                .filter(|c| c.card_id.0 == "CS2_120")
                .count(),
            2
        );
        play(&mut game, "CS2_003", None);
        eprintln!(
            "OFFLINE_SYNTHETIC_COPY_TRIAL next_seed={start} crocolisks={}",
            game.observe(PlayerId::One)
                .hand
                .iter()
                .filter(|c| c.card_id.0 == "CS2_120")
                .count()
        );
        if game
            .observe(PlayerId::One)
            .hand
            .iter()
            .filter(|c| c.card_id.0 == "CS2_120")
            .count()
            < 3
        {
            continue;
        }
        check_current_and_next_actor(&game, &catalog);
        pass(&mut game);
        check_current_and_next_actor(&game, &catalog);
        return;
    }
    panic!("no bounded legal third-copy Mind Vision checkpoint");
}
#[test]
fn priest_cross_class_copied_minion_searches_from_both_views() {
    for start in 0..128 {
        let (catalog, mut game) = ready_at(
            [Class::Priest, Class::Mage],
            &["CS2_003"],
            &["EX1_608"],
            start,
        );
        play(&mut game, "CS2_003", None);
        if !game
            .observe(PlayerId::One)
            .hand
            .iter()
            .any(|c| c.card_id.0 == "EX1_608")
        {
            continue;
        }
        check_current_and_next_actor(&game, &catalog);
        play(&mut game, "EX1_608", None);
        check_current_and_next_actor(&game, &catalog);
        pass(&mut game);
        check_current_and_next_actor(&game, &catalog);
        return;
    }
    panic!("no bounded legal cross-class Mind Vision checkpoint");
}
#[test]
fn copied_shadowform_changes_a_mage_power_without_changing_class() {
    let (catalog, mut game) =
        ready_classes([Class::Mage, Class::Priest], &["EX1_100"], &["EX1_625"]);
    play(&mut game, "EX1_100", None);
    pass(&mut game);
    play(&mut game, "EX1_625", None);
    pass(&mut game);
    assert!(holds(&game, PlayerId::One, &["EX1_625"]));
    play(&mut game, "EX1_625", None);
    let view = game.observe(PlayerId::One);
    assert_eq!(view.players[0].class, Class::Mage);
    assert_eq!(view.players[0].hero_power_card_id, Some("EX1_625t".into()));
    let power = Action::UseHeroPower {
        target: Some(Target::Hero(PlayerId::Two)),
    };
    assert!(view.legal_actions.iter().any(|a| a.action == power));
    assert!((score(&view, &catalog, &power) - 2.3).abs() < 1e-9);
    for searching in [false, true] {
        let _ = choose(&game, &catalog, searching);
    }
    check_current_and_next_actor(&game, &catalog);
}
#[test]
fn priest_private_hypothesis_changes_do_not_change_real_choose() {
    let (catalog, game) = ready(&["CS2_003"], &[]);
    let view = game.observe(PlayerId::One);
    let first = hypothesis(&view, &catalog, 0).unwrap();
    let second = hypothesis(&view, &catalog, 1).unwrap();
    assert_ne!(first.simulation_seed, second.simulation_seed);
    let a = Game::from_hypothesis(catalog.clone(), &view, first).unwrap();
    let b = Game::from_hypothesis(catalog.clone(), &view, second).unwrap();
    assert_eq!(a.observe(PlayerId::One), b.observe(PlayerId::One));
    for searching in [false, true] {
        assert_eq!(
            choose(&a, &catalog, searching),
            choose(&b, &catalog, searching)
        );
    }
    let json = serde_json::to_value(&view).unwrap();
    let text = json.to_string();
    for key in [
        "simulation_seed",
        "rng_state",
        "opponent_hand",
        "deck_ids",
        "seed",
    ] {
        assert!(!text.contains(&format!("{key:?}:")));
    }
}
#[test]
fn priest_copy_slack_does_not_allow_no_source_inventory_or_legacy_new_fields() {
    let old = Arc::new(game_content::classic_classes_v44().unwrap());
    let classes = [Class::Priest; 2];
    let mut game = Game::new(
        old.clone(),
        GameConfig {
            seed: 45,
            classes,
            decks: classes
                .map(|c| game_content::fixed_deck_for("classic-4944-classes-v44", c).unwrap()),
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
    let mut view = game.observe(game.active_player());
    for card in view.hand.iter_mut().take(3) {
        card.card_id = "CS2_120".into();
        card.cost = 2;
    }
    assert!(view.hand.len() >= 3);
    assert!(hypothesis(&view, &old, 0).is_none());
    let mut manifest = old.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v107".into();
    manifest.release_id = "ai-no-priest-copy-source".into();
    let no_source = ContentCatalog::checked_parts(
        manifest,
        old.cards().clone(),
        "no-priest-copy-source".into(),
    )
    .unwrap();
    assert!(hypothesis(&view, &no_source, 0).is_none());
    let mut forged = game.observe(game.active_player());
    let hidden = hypothesis(&forged, &old, 0).unwrap();
    forged.players[forged.viewer.index()].hero_power_card_id = Some("EX1_625t".into());
    assert!(Game::from_hypothesis(old, &forged, hidden).is_err());
}
#[test]
fn priest_copy_does_not_widen_starting_deck_inventory() {
    let (catalog, game) = ready(&["CS2_003"], &[]);
    let view = game.observe(PlayerId::One);
    let mut hidden = hypothesis(&view, &catalog, 0).unwrap();
    hidden.decks[0][0] = "EX1_608".into();
    assert!(Game::from_hypothesis(catalog, &view, hidden).is_err());
}
#[test]
fn priest_northshire_actual_minion_heal_is_preferred_and_searchable() {
    let (catalog, mut game) = ready(&["CS2_235", "CS2_120", "CS1_130"], &[]);
    play(&mut game, "CS2_235", None);
    play(&mut game, "CS2_120", None);
    let target = actor_minion(&game, PlayerId::One, "CS2_120");
    play(&mut game, "CS1_130", Some(target));
    // River Crocolisk survives Smite at one health; actual minion healing can draw.
    cycle(&mut game);
    let view = game.observe(PlayerId::One);
    let heal = Action::UseHeroPower {
        target: Some(target),
    };
    let full_hero = Action::UseHeroPower {
        target: Some(Target::Hero(PlayerId::One)),
    };
    assert!(score(&view, &catalog, &heal) > score(&view, &catalog, &full_hero));
    for searching in [false, true] {
        let action = choose(&game, &catalog, searching);
        assert!(view.legal_actions.iter().any(|a| a.action == action));
    }
    apply(&mut game, heal);
    check_current_and_next_actor(&game, &catalog);
}
#[test]
fn priest_inner_fire_and_divine_spirit_improve_real_public_bodies() {
    let (catalog, mut game) = ready(&["EX1_341", "CS1_129", "CS2_236"], &[]);
    play(&mut game, "EX1_341", None);
    cycle(&mut game);
    let target = actor_minion(&game, PlayerId::One, "EX1_341");
    play(&mut game, "CS2_236", Some(target));
    play(&mut game, "CS1_129", Some(target));
    let v = game.observe(PlayerId::One);
    let m = v.players[0]
        .board
        .iter()
        .find(|m| Some(Target::Minion(m.handle)) == Some(target))
        .unwrap();
    assert_eq!((m.attack, m.health), (10, 10));
    for searching in [false, true] {
        let _ = choose(&game, &catalog, searching);
    }
    check_current_and_next_actor(&game, &catalog);
}
#[test]
fn priest_remaining_new_spells_have_real_apply_and_choose_checkpoints() {
    for id in ["EX1_339", "EX1_345", "EX1_626"] {
        let enemy = if id == "EX1_626" {
            vec!["CS2_120"]
        } else {
            vec![]
        };
        let (catalog, mut game) = ready(&[id], &enemy);
        if id == "EX1_626" {
            pass(&mut game);
            play(&mut game, "CS2_120", None);
            pass(&mut game);
        }
        let before = game.observe(PlayerId::One);
        for searching in [false, true] {
            let _ = choose(&game, &catalog, searching);
        }
        play(&mut game, id, None);
        let after = game.observe(PlayerId::One);
        match id {
            "EX1_339" => assert_eq!(before.players[1].deck_count, after.players[1].deck_count),
            "EX1_345" => assert_eq!(after.players[0].board.len(), 1),
            "EX1_626" => assert!(after.players[1].board.iter().all(|m| m.silenced)),
            _ => unreachable!(),
        }
        check_current_and_next_actor(&game, &catalog);
        pass(&mut game);
        check_current_and_next_actor(&game, &catalog);
    }
}
#[test]
fn priest_pain_and_cabal_legal_thresholds_are_public_and_choose_is_legal() {
    for id in ["CS2_234", "EX1_091"] {
        let (catalog, mut game) = ready(&[id], &["CS2_120", "CS2_200"]);
        pass(&mut game);
        play(&mut game, "CS2_120", None);
        play(&mut game, "CS2_200", None);
        pass(&mut game);
        let view = game.observe(PlayerId::One);
        let handle = view.hand.iter().find(|c| c.card_id.0 == id).unwrap().handle;
        let small = actor_minion(&game, PlayerId::Two, "CS2_120");
        let large = actor_minion(&game, PlayerId::Two, "CS2_200");
        assert!(view.legal_actions.iter().any(
            |a| matches!(a.action,Action::PlayCard{card,target:Some(t),..}if card==handle&&t==small)
        ));
        assert!(!view.legal_actions.iter().any(
            |a| matches!(a.action,Action::PlayCard{card,target:Some(t),..}if card==handle&&t==large)
        ));
        for searching in [false, true] {
            let _ = choose(&game, &catalog, searching);
        }
        play(&mut game, id, Some(small));
        check_current_and_next_actor(&game, &catalog);
    }
}
#[test]
fn priest_shadowform_upgrade_refreshes_the_public_rank_two_power() {
    let (catalog, mut game) = ready(&["EX1_625", "EX1_625"], &[]);
    play(&mut game, "EX1_625", None);
    apply(
        &mut game,
        Action::UseHeroPower {
            target: Some(Target::Hero(PlayerId::Two)),
        },
    );
    play(&mut game, "EX1_625", None);
    let view = game.observe(PlayerId::One);
    let power = Action::UseHeroPower {
        target: Some(Target::Hero(PlayerId::Two)),
    };
    assert_eq!(view.players[0].hero_power_card_id, Some("EX1_625t2".into()));
    assert!(view.legal_actions.iter().any(|a| a.action == power));
    for searching in [false, true] {
        let _ = choose(&game, &catalog, searching);
    }
    apply(&mut game, power);
    assert_eq!(game.observe(PlayerId::One).players[1].health, 25);
    check_current_and_next_actor(&game, &catalog);
}
#[test]
fn priest_velen_converted_healing_is_valued_once_without_spell_damage() {
    let (catalog, mut game) = ready(&["EX1_591", "EX1_350"], &[]);
    play(&mut game, "EX1_591", None);
    cycle(&mut game);
    play(&mut game, "EX1_350", None);
    let view = game.observe(PlayerId::One);
    let power = Action::UseHeroPower {
        target: Some(Target::Hero(PlayerId::One)),
    };
    // Base 2 healing x Velen 2 -> 4 damage, not 8 and not zero at full health.
    assert!((score(&view, &catalog, &power) + 5.5).abs() < 1e-9);
    for searching in [false, true] {
        let action = choose(&game, &catalog, searching);
        assert_ne!(action, power);
    }
    check_current_and_next_actor(&game, &catalog);
}

// Offline deterministic matrix reconstruction regression. Never used in normal IPC.
thread_local! {
    static MATRIX_CANDIDATES: std::cell::RefCell<Option<Vec<serde_json::Value>>> = const { std::cell::RefCell::new(None) };
}
pub(super) fn matrix_candidate_started(
    sample: usize,
    view: &PlayerObservation,
    hidden: &HiddenHypothesis,
) {
    MATRIX_CANDIDATES.with(|state| {
        if let Some(entries)=state.borrow_mut().as_mut() {
            entries.push(serde_json::json!({"sample":sample,"actually_attempted_by_search":true,"viewer":view.viewer,"active_player":view.active_player,"revision":view.revision,"rule_error":null,"hypothesis":{"decks":hidden.decks,"opponent_hand":hidden.opponent_hand,"opponent_secrets":hidden.opponent_secrets,"simulation_seed":hidden.simulation_seed.to_string()}}));
        }
    });
}
pub(super) fn matrix_candidate_rejected(error: &str) {
    MATRIX_CANDIDATES.with(|state| {
        if let Some(last) = state
            .borrow_mut()
            .as_mut()
            .and_then(|entries| entries.last_mut())
        {
            last["rule_error"] = serde_json::json!(error);
        }
    });
}
fn matrix_exact_single_pair(seed: u64) {
    let catalog = Arc::new(
        game_content::available_catalogs()
            .unwrap()
            .into_iter()
            .find(|c| c.identity().release_id == RELEASE)
            .unwrap(),
    );
    let mut priest: Vec<CardId> = catalog
        .cards()
        .values()
        .filter(|c| {
            c.collectible
                && c.class == Class::Priest
                && matches!(
                    c.kind,
                    CardKind::Minion | CardKind::Spell | CardKind::Weapon
                )
        })
        .map(|c| c.id.clone())
        .collect();
    assert_eq!(priest.len(), 25);
    for id in ["CS2_004", "CS2_234", "EX1_622", "EX1_339", "CS1_112"] {
        priest.push(id.into());
    }
    let config = GameConfig {
        seed,
        classes: [Class::Druid, Class::Priest],
        decks: [
            game_content::fixed_deck_for(RELEASE, Class::Druid).unwrap(),
            priest,
        ],
    };
    for (p, deck) in config.decks.iter().enumerate() {
        assert!(game_engine::inspect_deck(&catalog, config.classes[p], deck).is_empty());
    }
    let mut game = Game::new(catalog.clone(), config.clone()).unwrap();
    let mut replay = game_engine::FullReplay::new(&game, config.clone()).unwrap();
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let mut search = SearchAgent::new(SearchConfig::default());
    let mut heuristic = HeuristicAgent;
    let mut trace = Vec::new();
    let mut failures = Vec::new();
    let mut all_fallbacks = Vec::new();
    for _ in 0..3000 {
        if game.outcome().is_some() {
            break;
        }
        let actor = if game.phase() == Phase::Mulligan {
            PlayerId::ALL
                .into_iter()
                .find(|p| {
                    game.legal_actions(*p)
                        .iter()
                        .any(|a| matches!(a.action, Action::Mulligan { .. }))
                })
                .unwrap()
        } else {
            game.active_player()
        };
        let view = game.observe(actor);
        MATRIX_CANDIDATES.with(|state| *state.borrow_mut() = Some(Vec::new()));
        let chosen = if actor == PlayerId::One {
            search.choose(
                &view,
                &catalog,
                &SearchBudget {
                    max_candidates: 128,
                    cancelled: &cancelled,
                },
            )
        } else {
            heuristic.choose(
                &view,
                &catalog,
                &SearchBudget {
                    max_candidates: 20_000,
                    cancelled: &cancelled,
                },
            )
        }
        .unwrap();
        let actual_trials = MATRIX_CANDIDATES.with(|state| state.borrow_mut().take().unwrap());
        if actor == PlayerId::One {
            let report = search.last_report();
            assert_eq!(
                report.used_fallback,
                report.fallback_reason.is_some(),
                "SearchReport fallback flag/reason mismatch"
            );
            assert!(report.nodes <= 128);
            if let Some(reason) = &report.fallback_reason {
                all_fallbacks.push(serde_json::json!({"revision":view.revision,"reason":format!("{reason:?}"),"nodes":report.nodes,"samples":report.samples}));
            }
            if matches!(
                report.fallback_reason,
                Some(
                    SearchFallbackReason::ReconstructionFailed(_)
                        | SearchFallbackReason::HypothesisUnavailable
                        | SearchFallbackReason::RootActionRejected(_)
                        | SearchFallbackReason::ZeroBudget
                        | SearchFallbackReason::NoRankedActions
                        | SearchFallbackReason::Cancelled
                )
            ) {
                assert_eq!(view.viewer, view.active_player);
                assert_eq!(view.active_player, PlayerId::One);
                assert_eq!(view.phase, Phase::Playing);
                let mut extra = Vec::new();
                for sample in 0..3 {
                    let hidden = hypothesis(&view, &catalog, sample);
                    if let Some(hidden) = hidden {
                        let hidden_diagnostic = serde_json::json!({"decks":hidden.decks,"opponent_hand":hidden.opponent_hand,"opponent_secrets":hidden.opponent_secrets,"simulation_seed":hidden.simulation_seed.to_string()});
                        let result = Game::from_hypothesis(catalog.clone(), &view, hidden);
                        let (error, exact) = match result {
                            Ok(copy) => (None, Some(copy.observe(view.viewer) == view)),
                            Err(error) => (Some(format!("{error:?}")), None),
                        };
                        extra.push(serde_json::json!({"sample":sample,"purpose":"additional diagnostic only; not an assertion that Search attempted later samples","rule_error":error,"exact_observation_if_ok":exact,"hypothesis":hidden_diagnostic}));
                    } else {
                        extra.push(
                            serde_json::json!({"sample":sample,"hypothesis_unavailable":true}),
                        );
                    }
                }
                failures.push(serde_json::json!({"revision":view.revision,"actual_actor":actor,"viewer_equals_active":view.viewer==view.active_player,"public_observation":view,"actual_search_candidates":actual_trials,"additional_diagnostic_candidates":extra,"search_report":format!("{report:?}"),"accepted_legal_prefix_before_failure":trace}));
            }
        }
        let action = view
            .legal_actions
            .iter()
            .find(|a| a.action_id == chosen)
            .expect("listed real action")
            .action
            .clone();
        assert!(!matches!(action, Action::Concede));
        let record = serde_json::json!({"actor":actor,"revision":view.revision,"action_id":chosen,"action":action});
        replay.apply_and_record(&mut game, actor, action).unwrap();
        trace.push(record);
    }
    assert!(game.outcome().is_some(), "single-pair 3000-step fatal");
    let restored = replay.replay(catalog.clone()).unwrap();
    assert_eq!(
        restored.full_information_digest(),
        game.full_information_digest()
    );
    for p in PlayerId::ALL {
        assert_eq!(restored.observe(p), game.observe(p));
    }
    let expected = match seed {
        0 => (
            110,
            "sha256:f0dd91fac32414fd50d555296bc4bf9ba507230e6eabe12a674d34d89a43d0c2",
        ),
        1 => (
            42,
            "sha256:929d767328d7e9054733b512682077c708f7c779c070ad45788a8070cc8b1c89",
        ),
        3 => (
            129,
            "sha256:5cfc8b7f0dad880c7921a69f73191cd21bbda1974d78c68e01c5be605480f44a",
        ),
        _ => unreachable!(),
    };
    let root = std::env::var_os("PRIEST_RECONSTRUCTION_EVIDENCE_ROOT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../.tools/priest-next/simulator/reconstruction-diagnostic-01")
        });
    std::fs::create_dir_all(&root).unwrap();
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = root.join(format!("seed-{seed}-{}-{nonce}.json", std::process::id()));
    let evidence = serde_json::json!({"classification":"offline synthetic only; no hidden state or seed added to normal observation or IPC","identity":catalog.identity(),"config":config,"search_player":PlayerId::One,"search_config":{"depth":3,"beam":6,"samples":3,"node_budget":128},"heuristic_budget":20000,"failures":failures,"fallbacks":all_fallbacks,"accepted_legal_trace":trace,"full_replay":replay,"finished":true,"final_digest":game.full_information_digest(),"replay_and_both_observations_verified":true,"original_frozen_actions":expected.0,"original_frozen_final_digest":expected.1,"matches_frozen_trajectory":trace.len()==expected.0&&game.full_information_digest()==expected.1});
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    file.write_all(&serde_json::to_vec_pretty(&evidence).unwrap())
        .unwrap();
    file.sync_all().unwrap();
    eprintln!(
        "OFFLINE_MATRIX_EXACT seed={seed} failures={} actions={} matches_frozen={} artifact={}",
        failures.len(),
        trace.len(),
        trace.len() == expected.0 && game.full_information_digest() == expected.1,
        path.display()
    );
    assert!(
        failures.is_empty(),
        "internal reconstruction failure; offline artifact {}",
        path.display()
    );
}
#[test]
fn priest_matrix_exact_druid_priest_search_one_seed0() {
    matrix_exact_single_pair(0);
}
#[test]
fn priest_matrix_exact_druid_priest_search_one_seed3() {
    matrix_exact_single_pair(3);
}
#[test]
fn priest_matrix_exact_druid_priest_search_one_seed1_control() {
    matrix_exact_single_pair(1);
}
