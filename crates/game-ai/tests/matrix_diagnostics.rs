//! Deterministic replay of the readiness matrix, with exact SearchReport causes.
use game_ai::{Agent, HeuristicAgent, SearchAgent, SearchBudget, SearchFallbackReason};
use game_engine::{Game, GameConfig};
use game_model::*;
use std::{
    collections::BTreeMap,
    sync::{atomic::AtomicBool, Arc},
};

#[test]
#[ignore = "100-match diagnostic; run explicitly after core is ready"]
fn v43_matrix_fallback_diagnostics() {
    let catalog = Arc::new(game_content::classic_classes_v43().unwrap());
    if let Ok(path) = std::env::var("AI_DIAGNOSTIC_WITNESSES") {
        recheck_public_witnesses(&catalog, &path);
        return;
    }
    let selected_cases = std::env::var("AI_DIAGNOSTIC_MATCHES").ok().map(|s| {
        s.split(',')
            .map(|v| v.parse::<usize>().unwrap())
            .collect::<std::collections::BTreeSet<_>>()
    });
    let classes = [Class::Mage, Class::Warrior, Class::Druid, Class::Hunter];
    let cancelled = AtomicBool::new(false);
    let mut counts = BTreeMap::<String, usize>::new();
    let mut witnesses = Vec::new();
    let mut finished = 0;
    let mut index = 0;
    for (i, first) in classes.iter().enumerate() {
        for second in &classes[i..] {
            for seed in 0..5 {
                for (seats, search_player) in [
                    ([*first, *second], PlayerId::One),
                    ([*second, *first], PlayerId::Two),
                ] {
                    if selected_cases
                        .as_ref()
                        .is_some_and(|cases| !cases.contains(&index))
                    {
                        index += 1;
                        continue;
                    }
                    let config = GameConfig {
                        seed,
                        classes: seats,
                        decks: seats.map(|c| {
                            game_content::fixed_deck_for("classic-4944-classes-v43", c).unwrap()
                        }),
                    };
                    let mut game = Game::new(catalog.clone(), config.clone()).unwrap();
                    let mut action_prefix = Vec::<serde_json::Value>::new();
                    let mut search = SearchAgent::default();
                    let mut heuristic = HeuristicAgent;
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
                        let choice = if actor == search_player {
                            let choice = search.choose(
                                &view,
                                &catalog,
                                &SearchBudget {
                                    max_candidates: 128,
                                    cancelled: &cancelled,
                                },
                            );
                            let report = search.last_report();
                            assert!(report.nodes <= 128);
                            if report.used_fallback {
                                let reason = report
                                    .fallback_reason
                                    .as_ref()
                                    .expect("every fallback has an exact branch cause");
                                *counts.entry(format!("{reason:?}")).or_default() += 1;
                                if !matches!(
                                    reason,
                                    SearchFallbackReason::NonSearchPhase
                                        | SearchFallbackReason::TrackingChoice
                                ) {
                                    if counts[&format!("{reason:?}")] == 1 {
                                        println!(
                                            "FIRST_INTERNAL_WITNESS {}",
                                            serde_json::json!({"index":index,"revision":view.revision,"reason":format!("{reason:?}"),"observation":view})
                                        );
                                    }
                                    witnesses.push(serde_json::json!({"index":index,"seed":seed,"classes":seats,"search_player":search_player,"revision":view.revision,"reason":format!("{reason:?}"),"nodes":report.nodes,"samples":report.samples,"observation":view,"config":config,"action_prefix":action_prefix}));
                                }
                            } else {
                                assert!(report.fallback_reason.is_none());
                            }
                            choice
                        } else {
                            heuristic.choose(
                                &view,
                                &catalog,
                                &SearchBudget {
                                    max_candidates: 20_000,
                                    cancelled: &cancelled,
                                },
                            )
                        };
                        let action = view
                            .legal_actions
                            .iter()
                            .find(|a| Some(a.action_id) == choice)
                            .expect("legal agent action")
                            .action
                            .clone();
                        assert!(!matches!(action, Action::Concede));
                        action_prefix.push(serde_json::json!({"actor":actor,"action":action}));
                        game.apply(
                            actor,
                            ActionRequest {
                                expected_revision: view.revision,
                                action,
                            },
                        )
                        .unwrap();
                    }
                    assert!(game.outcome().is_some(), "unfinished matrix match {index}");
                    finished += 1;
                    index += 1;
                }
            }
        }
    }
    println!(
        "SUMMARY {}",
        serde_json::json!({"finished":finished,"counts":counts})
    );
    let result = serde_json::json!({"finished":finished,"counts":counts,"witnesses":witnesses});
    if let Ok(path) = std::env::var("AI_DIAGNOSTIC_OUTPUT") {
        std::fs::write(path, serde_json::to_vec_pretty(&result).unwrap()).unwrap();
    }
    println!(
        "{}",
        serde_json::json!({"finished":finished,"counts":counts})
    );
    assert_eq!(
        finished,
        selected_cases.as_ref().map_or(100, |cases| cases.len())
    );
}

fn recheck_public_witnesses(catalog: &Arc<game_model::ContentCatalog>, path: &str) {
    let old: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let witnesses = old["witnesses"].as_array().unwrap();
    let cancelled = AtomicBool::new(false);
    let mut failures = Vec::new();
    for w in witnesses {
        let view: game_model::PlayerObservation =
            serde_json::from_value(w["observation"].clone()).unwrap();
        let mut agent = SearchAgent::default();
        let chosen = agent.choose(
            &view,
            catalog,
            &SearchBudget {
                max_candidates: 128,
                cancelled: &cancelled,
            },
        );
        let r = agent.last_report();
        assert!(r.nodes <= 128);
        if r.used_fallback
            || !view
                .legal_actions
                .iter()
                .any(|a| Some(a.action_id) == chosen)
        {
            failures.push(serde_json::json!({"index":w["index"],"revision":w["revision"],"prior_reason":w["reason"],"reason":format!("{:?}",r.fallback_reason),"nodes":r.nodes,"samples":r.samples}));
        }
    }
    let result = serde_json::json!({"mode":"public_witness_recheck","checked":witnesses.len(),"failures":failures});
    println!("{result}");
    if let Ok(path) = std::env::var("AI_DIAGNOSTIC_OUTPUT") {
        std::fs::write(path, serde_json::to_vec_pretty(&result).unwrap()).unwrap();
    }
    assert!(failures.is_empty(), "public witness failures: {failures:?}");
}
