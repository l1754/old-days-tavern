//! Current four-class integration matrix; not a playing-strength certification.
use game_ai::{
    Agent, HeuristicAgent, SearchAgent, SearchBudget, SearchConfig, SearchFallbackReason,
};
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::{atomic::AtomicBool, Arc},
    time::Instant,
};

const RELEASE: &str = "classic-4944-classes-v43";
const CLASSES: [Class; 4] = [Class::Mage, Class::Warrior, Class::Druid, Class::Hunter];

fn schedule(seed_start: u64) -> Vec<([Class; 2], u64, PlayerId)> {
    let mut result = vec![];
    for (i, first) in CLASSES.iter().enumerate() {
        for second in &CLASSES[i..] {
            for seed in seed_start..seed_start + 5 {
                // Search retains the first class; swap both class and strategy seats.
                result.push(([*first, *second], seed, PlayerId::One));
                result.push(([*second, *first], seed, PlayerId::Two));
            }
        }
    }
    result
}

type FallbackClassification<'a> = Option<(&'static str, Option<&'a str>)>;

fn fallback_reason(
    report: &game_ai::SearchReport,
) -> Result<FallbackClassification<'_>, Box<dyn std::error::Error>> {
    if report.used_fallback != report.fallback_reason.is_some() {
        return Err("SearchReport fallback flag/reason mismatch".into());
    }
    Ok(report.fallback_reason.as_ref().map(|reason| match reason {
        SearchFallbackReason::TrackingChoice => ("tracking_choice", None),
        SearchFallbackReason::NonSearchPhase => ("non_search_phase", None),
        SearchFallbackReason::ZeroBudget => ("zero_budget", None),
        SearchFallbackReason::NoRankedActions => ("no_ranked_actions", None),
        SearchFallbackReason::HypothesisUnavailable => ("hypothesis_unavailable", None),
        SearchFallbackReason::ReconstructionFailed(error) => {
            ("reconstruction_failed", Some(error.as_str()))
        }
        SearchFallbackReason::RootActionRejected(error) => {
            ("root_action_rejected", Some(error.as_str()))
        }
        SearchFallbackReason::BudgetExhausted => ("budget_exhausted", None),
        SearchFallbackReason::Cancelled => ("cancelled", None),
    }))
}

#[derive(Default)]
struct MatchSearchDiagnostics {
    observed_decisions: usize,
    counts: BTreeMap<&'static str, u128>,
    reason_counts: BTreeMap<String, u128>,
    witnesses: Vec<Value>,
    decisions: Vec<Value>,
}

impl MatchSearchDiagnostics {
    fn record(
        &mut self,
        report: &game_ai::SearchReport,
        decision_index: usize,
        decision_revision: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let diagnostics = &report.diagnostics;
        self.decisions.push(json!({
            "index": decision_index, "revision": decision_revision,
            "observed": diagnostics.observed
        }));
        if !diagnostics.observed {
            return Ok(());
        }
        self.observed_decisions = self
            .observed_decisions
            .checked_add(1)
            .ok_or("Matrix diagnostic decision count overflow")?;
        for (name, count) in [
            ("hypothesis_attempts", diagnostics.hypothesis_attempts),
            ("hypothesis_unavailable", diagnostics.hypothesis_unavailable),
            (
                "reconstruction_attempts",
                diagnostics.reconstruction_attempts,
            ),
            (
                "reconstruction_failures",
                diagnostics.reconstruction_failures,
            ),
            ("root_attempts", diagnostics.root_attempts),
            ("root_rejections", diagnostics.root_rejections),
            ("descendant_attempts", diagnostics.descendant_attempts),
            ("descendant_rejections", diagnostics.descendant_rejections),
        ] {
            let total = self.counts.entry(name).or_default();
            *total = total
                .checked_add(count as u128)
                .ok_or("Matrix diagnostic counter overflow")?;
        }
        for (reason, count) in &diagnostics.reason_counts {
            let total = self.reason_counts.entry(reason.clone()).or_default();
            *total = total
                .checked_add(*count as u128)
                .ok_or("Matrix diagnostic reason counter overflow")?;
        }
        for witness in &diagnostics.witnesses {
            self.witnesses.push(json!({
                "decision_index": decision_index, "decision_revision": decision_revision,
                "reason": witness.reason, "rule_error": &witness.rule_error,
                "sample": witness.sample, "revision": &witness.revision,
                "actor": witness.actor, "action": &witness.action, "depth": witness.depth
            }));
        }
        Ok(())
    }

    fn value(&self) -> Value {
        let available = self.observed_decisions > 0;
        let counts = available.then(|| {
            self.counts
                .iter()
                .map(|(name, count)| (*name, count.to_string()))
                .collect::<BTreeMap<_, _>>()
        });
        let reasons = available.then(|| {
            self.reason_counts
                .iter()
                .map(|(reason, count)| (reason.as_str(), count.to_string()))
                .collect::<BTreeMap<_, _>>()
        });
        json!({
            "schema": "matrix-search-diagnostics-v1",
            "observation_status": if !available { "unavailable" }
                else if self.observed_decisions == self.decisions.len() { "complete" }
                else { "partial" },
            "count_encoding": "decimal strings; checked u128 sums of observed decisions only",
            "observed_decisions": self.observed_decisions,
            "unavailable_decisions": self.decisions.len() - self.observed_decisions,
            "counts": counts, "reason_counts": reasons,
            "witnesses": available.then_some(&self.witnesses),
            "decisions": &self.decisions
        })
    }
}

pub fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() > 3 {
        return Err("Usage: simulator matrix [nodes: 1..20000] [classic-4944-classes-v43] [seed_start: u64]".into());
    }
    let nodes: usize = args.first().map(|s| s.parse()).transpose()?.unwrap_or(128);
    let release = args.get(1).map_or(RELEASE, String::as_str);
    let seed_start: u64 = args.get(2).map(|s| s.parse()).transpose()?.unwrap_or(0);
    if !(1..=20_000).contains(&nodes)
        || !matches!(release, RELEASE | "classic-4944-classes-v44")
        || seed_start.checked_add(5).is_none()
    {
        return Err(
            "Matrix requires current v43, 1..20000 nodes and five representable seeds".into(),
        );
    }
    execute(nodes, release, schedule(seed_start), "matrix")
}

pub(super) fn execute(
    nodes: usize,
    release: &str,
    cases: Vec<([Class; 2], u64, PlayerId)>,
    mode: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    execute_with_plan(nodes, release, cases, mode, None)
}

pub(super) fn execute_with_plan(
    nodes: usize,
    release: &str,
    cases: Vec<([Class; 2], u64, PlayerId)>,
    mode: &str,
    plan: Option<&super::batch::Plan>,
) -> Result<(), Box<dyn std::error::Error>> {
    let requested = cases.len();
    crate::verification::require_finished(requested, requested)?;
    let seed_start = cases.first().map_or(0, |case| case.1);
    let catalog = Arc::new(
        game_content::available_catalogs()?
            .into_iter()
            .find(|c| c.identity().release_id == release)
            .ok_or("Unknown release")?,
    );
    let cancelled = AtomicBool::new(false);
    let started = Instant::now();
    let mut results = vec![];
    let mut wins = 0;
    let mut losses = 0;
    let mut draws = 0;
    let paladin_deck = if mode == "matrix-paladin" {
        Some(super::matrix_paladin::paladin_deck(&catalog)?)
    } else {
        None
    };
    let priest_deck = if mode == "matrix-priest" {
        Some(super::matrix_priest::priest_deck(&catalog)?)
    } else {
        None
    };
    let seed_count = cases
        .iter()
        .map(|case| case.1)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let deck_for = |class| -> Result<Vec<CardId>, Box<dyn std::error::Error>> {
        if let Some(plan) = plan {
            return plan.deck(class);
        }
        if mode == "matrix-shaman" {
            return super::matrix_shaman::deck_for(&catalog, class);
        }
        if mode == "matrix-warlock" {
            return super::matrix_warlock::deck_for(&catalog, class);
        }
        if class == Class::Priest && mode == "matrix-priest" {
            return priest_deck
                .clone()
                .ok_or_else(|| "Priest coverage deck missing".into());
        }
        if class == Class::Paladin && mode != "matrix-priest" {
            return paladin_deck
                .clone()
                .ok_or_else(|| "Paladin coverage deck missing".into());
        }
        Ok(game_content::fixed_deck_for(release, class)?)
    };
    for (index, (classes, seed, search_player)) in cases.into_iter().enumerate() {
        let config = GameConfig {
            seed,
            classes,
            decks: [deck_for(classes[0])?, deck_for(classes[1])?],
        };
        let mut game = Game::new(catalog.clone(), config.clone())?;
        let mut replay = FullReplay::new(&game, config.clone())?;
        let mut attempted = None;
        let mut search = SearchAgent::new(SearchConfig {
            depth: 3,
            beam: 6,
            samples: 3,
        });
        let mut heuristic = HeuristicAgent;
        let mut times = vec![];
        let mut expanded = 0;
        let mut max_nodes = 0;
        let mut fallbacks: BTreeMap<&str, usize> = BTreeMap::new();
        let mut fallback_witnesses = vec![];
        let mut search_diagnostics = MatchSearchDiagnostics::default();
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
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
                        .ok_or("Mulligan stalled")?
                } else {
                    game.active_player()
                };
                let view = game.observe(actor);
                let before = Instant::now();
                let choice = if actor == search_player {
                    let chosen = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: nodes,
                            cancelled: &cancelled,
                        },
                    );
                    times.push(before.elapsed().as_micros());
                    let report = search.last_report();
                    search_diagnostics.record(report, times.len() - 1, &view.revision)?;
                    expanded += report.nodes;
                    max_nodes = max_nodes.max(report.nodes);
                    if report.nodes > nodes {
                        return Err("Search exceeded node budget".into());
                    }
                    if let Some((reason, detail)) = fallback_reason(report)? {
                        *fallbacks.entry(reason).or_default() += 1;
                        fallback_witnesses.push(json!({"revision":view.revision,"reason":reason,"nodes":report.nodes,"samples":report.samples,"detail":detail}));
                    }
                    chosen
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
                let id = choice.ok_or("Agent supplied no legal choice")?;
                let action = view
                    .legal_actions
                    .iter()
                    .find(|a| a.action_id == id)
                    .ok_or("Agent supplied unlisted choice")?
                    .action
                    .clone();
                if matches!(action, Action::Concede) {
                    return Err("AI conceded instead of completing normal play".into());
                }
                attempted = Some((actor, action.clone()));
                replay.apply_and_record(&mut game, actor, action)?;
                attempted = None;
            }
            crate::verification::require_finished(1, usize::from(game.outcome().is_some()))?;
            crate::verification::verify_replay(&game, &replay, catalog.clone())
        })();
        if let Err(error) = result {
            if mode == "matrix-shaman" || plan.is_some() {
                eprintln!(
                    "{} {}",
                    if plan.is_some() {
                        "MATRIX_BATCH_FAILED_MATCH_RAW"
                    } else {
                        "MATRIX_SHAMAN_FAILED_MATCH_RAW"
                    },
                    json!({"index":index,"config":config,"completed":results,"search_diagnostics":search_diagnostics.value(),"fallbacks":fallbacks,"fallback_witnesses":fallback_witnesses,"error":error.to_string()})
                );
            }
            crate::verification::failure(mode, index, &replay, &attempted, &error.to_string())?;
            eprintln!(
                "{mode} requested={requested} completed={} failed_index={index} nodes={nodes}",
                results.len()
            );
            return Err(error);
        }
        match game.outcome().ok_or("Missing outcome")? {
            Outcome::Draw => draws += 1,
            Outcome::Winner(p) if p == search_player => wins += 1,
            _ => losses += 1,
        };
        times.sort_unstable();
        let mut match_report = json!({"index":index,"seed":seed,"classes":classes,"decks":config.decks,"search_player":search_player,"search_config":{"depth":3,"beam":6,"samples":3,"node_budget":nodes},"heuristic_budget":20000,"outcome":game.outcome(),"actions":replay.steps.len(),"final_digest":game.full_information_digest(),"replay_verified":true,"search_decisions":times.len(),"decision_total_us":times.iter().sum::<u128>(),"decision_max_us":times.last(),"decision_p95_us":times.get(times.len().saturating_sub(1)*95/100),"expanded_nodes":expanded,"max_nodes":max_nodes,"fallbacks":fallbacks,"fallback_witnesses":fallback_witnesses});
        match_report["search_diagnostics"] = search_diagnostics.value();
        if mode == "matrix-shaman" || plan.is_some() {
            match_report["semantics_version"] = json!(replay.semantics_version);
        }
        if matches!(
            mode,
            "matrix-priest" | "matrix-warlock" | "matrix-shaman" | "matrix-batch"
        ) {
            match_report["seed"] = json!(seed.to_string());
            match_report["both_observations_verified"] = json!(true);
        }
        if matches!(mode, "matrix-warlock" | "matrix-shaman" | "matrix-batch") {
            let normal: usize = fallbacks
                .iter()
                .filter(|(reason, _)| {
                    matches!(
                        **reason,
                        "tracking_choice"
                            | "non_search_phase"
                            | "zero_budget"
                            | "budget_exhausted"
                            | "cancelled"
                    )
                })
                .map(|(_, count)| *count)
                .sum();
            let abnormal: usize = fallbacks.values().sum::<usize>() - normal;
            match_report["fallback_normal"] = json!(normal);
            match_report["fallback_abnormal"] = json!(abnormal);
            match_report["internal_errors"] = json!(
                fallbacks.get("reconstruction_failed").copied().unwrap_or(0)
                    + fallbacks.get("root_action_rejected").copied().unwrap_or(0)
            );
        }
        results.push(match_report);
        eprintln!(
            "{mode} completed={}/{requested} seed={seed} classes={classes:?} search={search_player:?}",
            results.len()
        );
    }
    crate::verification::require_finished(requested, results.len())?;
    let mut report = json!({"release":catalog.identity(),"mode":mode,"requested":requested,"paladin_coverage_deck":paladin_deck,"finished":results.len(),"unfinished":0,"seed_start":seed_start,"search_config":{"depth":3,"beam":6,"samples":3,"node_budget":nodes},"search_wins":wins,"heuristic_wins":losses,"draws":draws,"elapsed_ms":started.elapsed().as_millis(),"fallback_limit":"Reasons come directly from SearchReport; reconstruction/root errors preserve exact details; flag/reason mismatch fails the run.","method":if mode=="matrix-paladin" {"15 unordered five-class pairs including mirrors x configurable seeds x 2 strategy seats; Paladin 25 unique + 5 fixed legal duplicates; full replay and both observations checked; not proof of strength"} else {"10 unordered pairs including mirrors x 5 seeds x 2 swapped class/strategy seats; full replay and both observations checked; not proof of strength"}, "matches":results});
    if mode == "matrix-priest" {
        report["schema"] = json!("matrix-priest-v1");
        report["seed_start"] = json!(seed_start.to_string());
        report["seed_count"] = json!(seed_count);
        report["classes"] = json!(super::matrix_priest::CLASSES);
        report["pair_count"] = json!(21);
        report["strategy_seats"] = json!([PlayerId::One, PlayerId::Two]);
        report["priest_coverage_deck"] = json!(priest_deck);
        report["priest_duplicates"] = json!(super::matrix_priest::DUPLICATES);
        report["actual_card_play_coverage"] =
            json!("Not measured: deck inclusion does not prove every card was played");
        report["method"] = json!("21 unordered six-class pairs including mirrors x configurable seeds x 2 strategy seats; fixed class seats; Priest 25 unique + 5 legal duplicates; old five classes use fixed_deck_for; full replay and both observations checked; not proof of strength");
    }
    if mode == "matrix-warlock" {
        report["schema"] = json!("matrix-warlock-v1");
        report["seed_start"] = json!(seed_start.to_string());
        report["seed_count"] = json!(seed_count);
        report["classes"] = json!(super::matrix_warlock::CLASSES);
        report["pair_count"] = json!(28);
        report["strategy_seats"] = json!([PlayerId::One, PlayerId::Two]);
        report["warlock_coverage_deck"] =
            json!(super::matrix_warlock::deck_for(&catalog, Class::Warlock)?);
        report["warlock_duplicates"] = json!(super::matrix_warlock::WARLOCK_DUPLICATES);
        let decks: Vec<_> = super::matrix_warlock::CLASSES
            .into_iter()
            .map(|class| {
                Ok(json!({"class":class,"cards":super::matrix_warlock::deck_for(&catalog, class)?}))
            })
            .collect::<Result<_, Box<dyn std::error::Error>>>()?;
        report["decks"] = json!(decks);
        report["actual_card_play_coverage"] =
            json!("Not measured: deck inclusion does not prove every card was played");
        report["method"] = json!("28 unordered seven-class pairs including mirrors x configurable seeds x 2 strategy seats; fixed class seats; Warlock/Paladin/Priest 25 unique + 5 fixed legal duplicates; full replay and both observations checked; not proof of strength");
        super::matrix_warlock::validate(&report)?;
    }
    if mode == "matrix-shaman" {
        super::matrix_shaman::finish_report(&catalog, &mut report, seed_start, seed_count)?;
        super::matrix_shaman::validate(&report)?;
    }
    if let Some(plan) = plan {
        if let Err(error) = plan.finish(&catalog, &mut report, seed_start, seed_count) {
            eprintln!("MATRIX_BATCH_FAILED_REPORT {report}");
            return Err(error);
        }
    }
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matrix_diagnostics_accumulate_success_and_failure_without_erasing_unavailable() {
        // Synthetic public reports test aggregation, not a native search trajectory.
        let mut success = game_ai::SearchReport::default();
        success.diagnostics.observed = true;
        success.diagnostics.hypothesis_attempts = 1;
        success.diagnostics.reconstruction_attempts = 1;
        success.diagnostics.root_attempts = usize::MAX;
        success.diagnostics.descendant_attempts = 4;
        success.diagnostics.descendant_rejections = 1;
        success
            .diagnostics
            .reason_counts
            .insert("descendant_action_rejected:synthetic".into(), 1);
        let mut failure = success.clone();
        failure.used_fallback = true;
        failure.fallback_reason = Some(SearchFallbackReason::HypothesisUnavailable);
        failure.diagnostics.hypothesis_unavailable = 1;
        failure.diagnostics.reconstruction_failures = 1;
        failure.diagnostics.root_rejections = 1;
        failure.diagnostics.descendant_rejections = 2;
        for reason in [
            "hypothesis_unavailable",
            "reconstruction_failed:synthetic",
            "root_action_rejected:synthetic",
        ] {
            failure.diagnostics.reason_counts.insert(reason.into(), 1);
        }
        failure
            .diagnostics
            .reason_counts
            .insert("descendant_action_rejected:synthetic".into(), 2);
        let mut total = MatchSearchDiagnostics::default();
        total.record(&success, 0, "41").unwrap();
        total.record(&failure, 1, "42").unwrap();
        let combined = total.value();
        assert_eq!(combined["observation_status"], "complete");
        for (name, expected) in [
            ("hypothesis_attempts", "2"),
            ("hypothesis_unavailable", "1"),
            ("reconstruction_attempts", "2"),
            ("reconstruction_failures", "1"),
            ("root_rejections", "1"),
            ("descendant_attempts", "8"),
            ("descendant_rejections", "3"),
        ] {
            assert_eq!(combined["counts"][name], expected, "{name}");
        }
        assert_eq!(
            combined["counts"]["root_attempts"],
            json!((2u128 * usize::MAX as u128).to_string())
        );
        assert_eq!(
            combined["reason_counts"]["descendant_action_rejected:synthetic"],
            "3"
        );
        for reason in [
            "hypothesis_unavailable",
            "reconstruction_failed:synthetic",
            "root_action_rejected:synthetic",
        ] {
            assert_eq!(combined["reason_counts"][reason], "1");
        }
        assert_eq!(combined["decisions"][0]["revision"], "41");
        assert_eq!(combined["decisions"][1]["revision"], "42");
        let unavailable = game_ai::SearchReport::default();
        total.record(&unavailable, 2, "43").unwrap();
        let partial = total.value();
        assert_eq!(partial["observation_status"], "partial");
        assert_eq!(partial["counts"], combined["counts"]);
        assert_eq!(partial["unavailable_decisions"], 1);
        assert_eq!(partial["decisions"][2]["observed"], false);
        let mut unknown = MatchSearchDiagnostics::default();
        unknown.record(&unavailable, 0, "44").unwrap();
        assert_eq!(unknown.value()["observation_status"], "unavailable");
        assert!(unknown.value()["counts"].is_null());
        assert!(unknown.value()["reason_counts"].is_null());
        assert!(unknown.value()["witnesses"].is_null());
    }

    #[test]
    fn fallback_contract_preserves_internal_error_and_rejects_missing_reason() {
        let mut report = game_ai::SearchReport {
            used_fallback: true,
            ..Default::default()
        };
        assert!(fallback_reason(&report).is_err());
        report.fallback_reason = Some(SearchFallbackReason::ReconstructionFailed(
            "exact engine error".into(),
        ));
        assert_eq!(
            fallback_reason(&report).unwrap(),
            Some(("reconstruction_failed", Some("exact engine error")))
        );
        report.used_fallback = false;
        assert!(fallback_reason(&report).is_err());
        report.fallback_reason = None;
        assert!(fallback_reason(&report).unwrap().is_none());
    }
    #[test]
    fn matrix_is_ten_pairs_five_seeds_two_swapped_seats() {
        let cases = schedule(10);
        assert_eq!(cases.len(), 100);
        for pair in cases.as_chunks::<2>().0 {
            assert_eq!(pair[0].0, [pair[1].0[1], pair[1].0[0]]);
            assert_eq!(pair[0].1, pair[1].1);
            assert_eq!(pair[0].2, PlayerId::One);
            assert_eq!(pair[1].2, PlayerId::Two);
        }
        let unique: std::collections::BTreeSet<_> = cases
            .iter()
            .map(|(classes, _, _)| format!("{classes:?}"))
            .collect();
        assert_eq!(unique.len(), 16);
    }
}
