use game_ai::{Agent, HeuristicAgent, SearchAgent, SearchBudget, SearchConfig};
use game_engine::{Game, GameConfig};
use game_model::*;
use std::{
    sync::{atomic::AtomicBool, Arc},
    time::Instant,
};

pub fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() > 3 {
        return Err(
            "Usage: simulator bench [games: 1..10000] [nodes: 0..20000] [release_id]".into(),
        );
    }
    let games: usize = args.first().map(|s| s.parse()).transpose()?.unwrap_or(100);
    let nodes: usize = args.get(1).map(|s| s.parse()).transpose()?.unwrap_or(512);
    if !(1..=10_000).contains(&games) || nodes > 20_000 {
        return Err("Invalid games/node budget".into());
    }
    let release = args.get(2).map_or("classic-4944-slice-v1", String::as_str);
    let catalog = Arc::new(
        game_content::available_catalogs()?
            .into_iter()
            .find(|c| c.identity().release_id == release)
            .ok_or("Unknown release")?,
    );
    let cancelled = AtomicBool::new(false);
    let mut wins = 0;
    let mut losses = 0;
    let mut draws = 0;
    let mut max_decision_us = 0;
    let mut total_us = 0;
    let mut decisions = 0;
    let mut fallback = 0;
    let mut expanded = 0;
    let mut max_nodes = 0;
    let mut total_actions = 0;
    let started = Instant::now();
    for seed in 0..games {
        let search_player = PlayerId::ALL[seed % 2];
        let classes = if release == super::matrix_shaman::RELEASE {
            let roster = super::matrix_shaman::CLASSES;
            [
                roster[(seed / 2) % roster.len()],
                roster[(seed / 2 + 1) % roster.len()],
            ]
        } else if (seed / 2) % 2 == 0 {
            [Class::Mage, Class::Warrior]
        } else {
            [Class::Warrior, Class::Mage]
        };
        let mut game = Game::new(
            catalog.clone(),
            GameConfig {
                seed: seed as u64,
                classes,
                decks: [
                    if release == super::matrix_shaman::RELEASE {
                        super::matrix_shaman::deck_for(&catalog, classes[0])?
                    } else {
                        game_content::fixed_deck_for(release, classes[0])?
                    },
                    if release == super::matrix_shaman::RELEASE {
                        super::matrix_shaman::deck_for(&catalog, classes[1])?
                    } else {
                        game_content::fixed_deck_for(release, classes[1])?
                    },
                ],
            },
        )?;
        let mut search = SearchAgent::new(SearchConfig::default());
        let mut baseline = HeuristicAgent;
        let mut actions = 0;
        while game.phase() != Phase::Finished && actions < 3000 {
            let actor = if game.phase() == Phase::Mulligan {
                PlayerId::ALL
                    .into_iter()
                    .find(|p| {
                        game.legal_actions(*p)
                            .iter()
                            .any(|a| matches!(a.action, Action::Mulligan { .. }))
                    })
                    .ok_or("Mulligan stalled")?
            } else {
                game.active_player()
            };
            let view = game.observe(actor);
            let budget = SearchBudget {
                max_candidates: nodes,
                cancelled: &cancelled,
            };
            let id = if actor == search_player {
                let before = Instant::now();
                let chosen = search.choose(&view, &catalog, &budget);
                let micros = before.elapsed().as_micros();
                total_us += micros;
                max_decision_us = max_decision_us.max(micros);
                decisions += 1;
                let report = search.last_report();
                expanded += report.nodes;
                max_nodes = max_nodes.max(report.nodes);
                fallback += usize::from(report.used_fallback);
                chosen
            } else {
                baseline.choose(
                    &view,
                    &catalog,
                    &SearchBudget {
                        max_candidates: 20_000,
                        cancelled: &cancelled,
                    },
                )
            }
            .ok_or("Agent supplied no legal choice")?;
            let action = view
                .legal_actions
                .iter()
                .find(|a| a.action_id == id)
                .ok_or("Agent supplied an unlisted choice")?
                .action
                .clone();
            game.apply(
                actor,
                ActionRequest {
                    expected_revision: view.revision,
                    action,
                },
            )?;
            actions += 1;
        }
        total_actions += actions;
        match game.outcome().ok_or("Match action budget exceeded")? {
            Outcome::Draw => draws += 1,
            Outcome::Winner(p) if p == search_player => wins += 1,
            _ => losses += 1,
        };
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "release":catalog.identity(),"games":games,"seed_start":0,"search_config":{"depth":3,"beam":6,"samples":3,"node_budget":nodes},
            "search_wins":wins,"baseline_wins":losses,"draws":draws,"total_actions":total_actions,
            "search_decisions":decisions,"fallback_decisions":fallback,"expanded_nodes":expanded,"max_nodes_per_decision":max_nodes,
            "decision_mean_us":if decisions>0{total_us/decisions as u128}else{0},"decision_max_us":max_decision_us,"elapsed_ms":started.elapsed().as_millis(),
            "method":"alternating seats and classes; observation-only guesses; heuristic baseline; timing excludes IPC/display delay"
        }))?
    );
    Ok(())
}
