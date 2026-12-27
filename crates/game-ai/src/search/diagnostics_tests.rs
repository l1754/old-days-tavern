//! Counter-hook probes, not additional claims of legal AI scenario coverage.
use super::*;
use game_engine::GameConfig;

#[test]
fn unobserved_default_and_observed_zero_budget_are_distinct() {
    assert!(!SearchReport::default().diagnostics.observed);
    let (catalog, game) = playing_game();
    let view = game.observe(game.active_player());
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let mut agent = SearchAgent::default();
    let choice = agent.choose(
        &view,
        &catalog,
        &SearchBudget {
            max_candidates: 0,
            cancelled: &cancelled,
        },
    );
    assert!(view
        .legal_actions
        .iter()
        .any(|a| Some(a.action_id) == choice));
    let report = agent.last_report();
    assert!(report.diagnostics.observed);
    assert_eq!(
        report.fallback_reason,
        Some(SearchFallbackReason::ZeroBudget)
    );
    assert!(report.used_fallback);
    assert_eq!(report.diagnostics.hypothesis_attempts, 0);
    assert_eq!(report.diagnostics.reconstruction_attempts, 0);
    assert_eq!(report.diagnostics.root_attempts, 0);
    assert_eq!(report.diagnostics.descendant_attempts, 0);
    assert!(report.diagnostics.reason_counts.is_empty());
    assert!(report.diagnostics.witnesses.is_empty());
}

#[test]
fn descendant_and_root_rejections_accumulate_across_samples() {
    let (catalog, mut game) = playing_game();
    let actor = game.active_player();
    let view = game.observe(actor);
    let before = game.full_information_digest();
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let budget = SearchBudget {
        max_candidates: 8,
        cancelled: &cancelled,
    };
    let mut diagnostics = SearchDiagnostics::default();
    let illegal = Action::Attack {
        attacker: Target::Hero(actor),
        defender: Target::Hero(actor.other()),
    };
    for sample in 0..2 {
        let mut local = Search {
            catalog: &catalog,
            config: SearchConfig::default(),
            budget: &budget,
            nodes: 0,
            me: actor,
            diagnostics: &mut diagnostics,
            sample,
        };
        assert!(local
            .apply_counted(&mut game, actor, &view, illegal.clone(), Some(2))
            .is_err());
        assert_eq!(game.full_information_digest(), before);
        if sample == 1 {
            assert!(local
                .apply_counted(&mut game, actor, &view, illegal.clone(), None)
                .is_err());
            local
                .apply_counted(&mut game, actor, &view, Action::EndTurn, None)
                .unwrap();
        }
        assert_eq!(
            local.nodes, 0,
            "the diagnostic hook must not spend node budget"
        );
    }
    assert_eq!(diagnostics.descendant_attempts, 2);
    assert_eq!(diagnostics.descendant_rejections, 2);
    assert_eq!(diagnostics.root_attempts, 2);
    assert_eq!(diagnostics.root_rejections, 1);
    assert_eq!(
        diagnostics.reason_counts["descendant_action_rejected:InvalidAction"],
        2
    );
    assert_eq!(
        diagnostics.reason_counts["root_action_rejected:InvalidAction"],
        1
    );
    assert_eq!(diagnostics.witnesses.len(), 3);
    assert_eq!(diagnostics.witnesses[0].sample, 0);
    assert_eq!(diagnostics.witnesses[1].sample, 1);
    assert_eq!(diagnostics.witnesses[0].revision, view.revision);
    assert_eq!(diagnostics.witnesses[0].actor, actor);
    assert_eq!(diagnostics.witnesses[0].depth, Some(2));
    assert_eq!(diagnostics.witnesses[2].depth, None);
}

#[test]
fn completed_sample_keeps_later_reconstruction_failure_after_success_cleanup() {
    let (catalog, game) = playing_game();
    let actor = game.active_player();
    let view = game.observe(actor);
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let budget = SearchBudget {
        max_candidates: 8,
        cancelled: &cancelled,
    };
    let mut report = SearchReport {
        samples: 1,
        used_fallback: true,
        diagnostics: SearchDiagnostics {
            observed: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let error = {
        let mut search = Search {
            catalog: &catalog,
            config: SearchConfig::default(),
            budget: &budget,
            nodes: 0,
            me: actor,
            diagnostics: &mut report.diagnostics,
            sample: 0,
        };
        search.diagnostics.hypothesis_attempts += 1;
        let hidden = hypothesis(&view, &catalog, 0).expect("valid initial candidate");
        let mut candidate = search.reconstruct(&view, hidden).unwrap();
        search
            .apply_counted(&mut candidate, actor, &view, Action::EndTurn, None)
            .unwrap();
        search.sample = 1;
        search.diagnostics.hypothesis_attempts += 1;
        let mut invalid = hypothesis(&view, &catalog, 1).expect("second initial candidate");
        invalid.opponent_hand.push("UNKNOWN_DIAGNOSTIC_TEST".into());
        match search.reconstruct(&view, invalid) {
            Ok(_) => panic!("invalid candidate must remain rejected"),
            Err(error) => error,
        }
    };
    let detail = format!("{error:?}");
    report.fallback_reason = Some(SearchFallbackReason::ReconstructionFailed(detail.clone()));
    report.mark_search_success();
    assert_eq!(report.samples, 1);
    assert!(!report.used_fallback);
    assert_eq!(report.fallback_reason, None);
    assert_eq!(report.diagnostics.hypothesis_attempts, 2);
    assert_eq!(report.diagnostics.reconstruction_attempts, 2);
    assert_eq!(report.diagnostics.reconstruction_failures, 1);
    assert_eq!(report.diagnostics.root_attempts, 1);
    assert_eq!(report.diagnostics.root_rejections, 0);
    assert_eq!(
        report.diagnostics.reason_counts[&format!("reconstruction_failed:{detail}")],
        1
    );
    assert_eq!(report.diagnostics.witnesses.len(), 1);
    assert_eq!(report.diagnostics.witnesses[0].sample, 1);
    assert_eq!(
        report.diagnostics.witnesses[0].rule_error.as_deref(),
        Some(detail.as_str())
    );
    assert!(report.diagnostics.witnesses[0].action.is_none());
}

#[test]
fn unavailable_candidate_is_not_an_apply_rejection() {
    let (_, game) = playing_game();
    let view = game.observe(game.active_player());
    let mut diagnostics = SearchDiagnostics {
        observed: true,
        hypothesis_attempts: 1,
        ..Default::default()
    };
    diagnostics.rejected(
        DiagnosticStage::HypothesisUnavailable,
        2,
        &view,
        None,
        None,
        None,
    );
    assert_eq!(diagnostics.hypothesis_unavailable, 1);
    assert_eq!(diagnostics.reconstruction_attempts, 0);
    assert_eq!(diagnostics.reconstruction_failures, 0);
    assert_eq!(diagnostics.root_rejections, 0);
    assert_eq!(diagnostics.descendant_rejections, 0);
    assert_eq!(diagnostics.reason_counts["hypothesis_unavailable"], 1);
    assert!(diagnostics.witnesses[0].rule_error.is_none());
    assert!(diagnostics.witnesses[0].action.is_none());
}

fn playing_game() -> (Arc<ContentCatalog>, Game) {
    let catalog = Arc::new(game_content::classic_classes_v46().unwrap());
    let deck = game_content::fixed_deck_for(&catalog.identity().release_id, Class::Mage).unwrap();
    let mut game = Game::new(
        catalog.clone(),
        GameConfig {
            seed: 0,
            classes: [Class::Mage; 2],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    for actor in PlayerId::ALL {
        game.apply(
            actor,
            ActionRequest {
                expected_revision: game.revision(),
                action: Action::Mulligan { cards: vec![] },
            },
        )
        .unwrap();
    }
    (catalog, game)
}
