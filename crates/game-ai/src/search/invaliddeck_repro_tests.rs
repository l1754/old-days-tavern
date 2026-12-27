//! Legal-policy reproductions of frozen matrix-warlock cases with fixed class seats.
//! Capture inputs are only the actor observation and this call's guessed hypothesis.
use super::*;
use game_engine::{GameConfig, RuleError};
use serde_json::{json, Value};
use std::{cell::RefCell, marker::PhantomData, path::PathBuf, rc::Rc};

const RELEASE: &str = "classic-4944-classes-v46";
const CONTENT_DIGEST: &str =
    "sha256:bc31542b91e4e7f7548a34656e28f8e38dd70c2f3416fdc8299aa0d94e4e7240";

struct RejectedCandidate {
    view: PlayerObservation,
    hidden: HiddenHypothesis,
    decision_index: usize,
    sample: usize,
    error: RuleError,
}

#[derive(Default)]
struct CaptureState {
    decision_index: usize,
    attempts: usize,
    captured: bool,
    first: Option<RejectedCandidate>,
}

thread_local! {
    // None means disabled, including every unrelated test on this thread.
    static CAPTURE: RefCell<Option<CaptureState>> = const { RefCell::new(None) };
}

struct CaptureGuard {
    // The guard must be dropped on the same thread whose capture it enabled.
    _thread_bound: PhantomData<Rc<()>>,
}

impl CaptureGuard {
    fn start() -> Self {
        CAPTURE.with(|slot| {
            let mut slot = slot.borrow_mut();
            assert!(slot.is_none(), "nested public-candidate capture");
            *slot = Some(CaptureState::default());
        });
        Self {
            _thread_bound: PhantomData,
        }
    }

    fn decision(&self, index: usize) {
        CAPTURE.with(|slot| {
            slot.borrow_mut()
                .as_mut()
                .expect("capture enabled")
                .decision_index = index;
        });
    }

    fn take_first(&self) -> Option<RejectedCandidate> {
        CAPTURE.with(|slot| {
            slot.borrow_mut()
                .as_mut()
                .expect("capture enabled")
                .first
                .take()
        })
    }

    fn attempts(&self) -> usize {
        CAPTURE.with(|slot| slot.borrow().as_ref().expect("capture enabled").attempts)
    }
}

impl Drop for CaptureGuard {
    fn drop(&mut self) {
        CAPTURE.with(|slot| *slot.borrow_mut() = None);
    }
}

fn copy_hypothesis(hidden: &HiddenHypothesis) -> HiddenHypothesis {
    // HiddenHypothesis intentionally has neither Clone nor Serialize. These are
    // guesses from reconstruct's argument, never zones from an authoritative Game.
    HiddenHypothesis {
        decks: hidden.decks.clone(),
        opponent_hand: hidden.opponent_hand.clone(),
        opponent_secrets: hidden.opponent_secrets.clone(),
        simulation_seed: hidden.simulation_seed,
    }
}

pub(super) fn clone_if_enabled(hidden: &HiddenHypothesis) -> Option<HiddenHypothesis> {
    CAPTURE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let state = slot.as_mut()?;
        state.attempts += 1;
        (!state.captured).then(|| copy_hypothesis(hidden))
    })
}

pub(super) fn record_failure(
    view: &PlayerObservation,
    hidden: Option<HiddenHypothesis>,
    sample: usize,
    error: &RuleError,
) {
    let Some(hidden) = hidden else {
        return;
    };
    CAPTURE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(state) = slot.as_mut() {
            if !state.captured {
                state.captured = true;
                state.first = Some(RejectedCandidate {
                    view: view.clone(),
                    hidden,
                    decision_index: state.decision_index,
                    sample,
                    error: error.clone(),
                });
            }
        }
    });
}

fn paladin_coverage_deck(
    catalog: &ContentCatalog,
) -> Result<Vec<CardId>, Box<dyn std::error::Error>> {
    coverage_deck(
        catalog,
        Class::Paladin,
        &["CS2_087", "CS2_093", "EX1_363", "EX1_619", "EX1_366"],
    )
}

// Mirror matrix_warlock.rs:66-104, including its ordered coverage duplicates.
fn coverage_deck(
    catalog: &ContentCatalog,
    class: Class,
    duplicates: &[&str],
) -> Result<Vec<CardId>, Box<dyn std::error::Error>> {
    let mut deck: Vec<_> = catalog
        .cards()
        .values()
        .filter(|c| {
            c.collectible
                && c.class == class
                && matches!(
                    c.kind,
                    CardKind::Minion | CardKind::Spell | CardKind::Weapon
                )
        })
        .map(|c| c.id.clone())
        .collect();
    if deck.len() != 25 {
        return Err(format!("{class:?} requires exactly 25 collectible definitions").into());
    }
    let originals = deck.clone();
    for id in duplicates {
        let def = catalog
            .card(&CardId::from(*id))
            .ok_or("Missing coverage duplicate")?;
        if !originals.contains(&def.id)
            || def.rarity == Some(Rarity::Legendary)
            || deck.iter().filter(|c| **c == def.id).count() != 1
        {
            return Err("Illegal coverage duplicate".into());
        }
        deck.push(def.id.clone());
    }
    // Only the complete starting deck is inspected, never a remaining guessed deck.
    if deck.len() != 30 || !game_engine::inspect_deck(catalog, class, &deck).is_empty() {
        return Err("Coverage deck violates engine construction rules".into());
    }
    Ok(deck)
}

fn warlock_token_slots(candidate: &RejectedCandidate) -> Vec<Value> {
    let mut slots = Vec::new();
    let mut add = |source: &str, zone: &str, owner: PlayerId, ids: &[CardId]| {
        for (slot, id) in ids.iter().enumerate() {
            if matches!(id.0.as_str(), "EX1_317t" | "EX1_tk34") {
                slots.push(json!({
                    "source": source, "zone": zone, "owner": owner,
                    "slot": slot, "card_id": id
                }));
            }
        }
    };
    for owner in PlayerId::ALL {
        add(
            "guessed-only",
            "deck",
            owner,
            &candidate.hidden.decks[owner.index()],
        );
    }
    let opponent = candidate.view.viewer.other();
    add(
        "guessed-only",
        "opponent_hand",
        opponent,
        &candidate.hidden.opponent_hand,
    );
    add(
        "guessed-only",
        "opponent_secrets",
        opponent,
        &candidate.hidden.opponent_secrets,
    );
    let observed_hand: Vec<_> = candidate
        .view
        .hand
        .iter()
        .map(|c| c.card_id.clone())
        .collect();
    add(
        "actor-observation",
        "hand",
        candidate.view.viewer,
        &observed_hand,
    );
    slots
}

struct PublicReproCase {
    matrix_match_index: usize,
    qa_seed_label: &'static str,
    expected_decision: usize,
    expected_revision: &'static str,
    expected_actor: PlayerId,
    expected_sample: usize,
}

const MATCH9_REPRO_CASE: PublicReproCase = PublicReproCase {
    matrix_match_index: 9,
    qa_seed_label: "seed0",
    expected_decision: 36,
    expected_revision: "52",
    expected_actor: PlayerId::Two,
    expected_sample: 0,
};
const SEED1_MATCH46_REPRO_CASE: PublicReproCase = PublicReproCase {
    matrix_match_index: 46,
    qa_seed_label: "seed1",
    expected_decision: 57,
    expected_revision: "91",
    expected_actor: PlayerId::One,
    expected_sample: 0,
};

fn persist_failure(value: &Value, case: &PublicReproCase) -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("WARLOCK_PUBLIC_REPRO_DIR")?);
    assert!(
        !root.as_os_str().is_empty(),
        "WARLOCK_PUBLIC_REPRO_DIR must not be empty"
    );
    std::fs::create_dir_all(&root).expect("create parent-selected repro root");
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock after epoch")
        .as_nanos();
    let directory = root.join(format!(
        "invaliddeck-match{}-{}-{stamp}",
        case.matrix_match_index,
        std::process::id()
    ));
    // Fresh directory + create_new: no previous diagnostics or artifacts are overwritten.
    std::fs::create_dir(&directory).expect("create new repro directory");
    let path = directory.join("candidate.json");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .expect("create new candidate artifact");
    serde_json::to_writer_pretty(file, value)
        .expect("write public observation and guessed candidate");
    Some(path)
}

fn fail_with_capture(
    catalog: &Arc<ContentCatalog>,
    candidate: RejectedCandidate,
    case: &PublicReproCase,
) -> ! {
    let rechecked_error = Game::from_hypothesis(
        catalog.clone(),
        &candidate.view,
        copy_hypothesis(&candidate.hidden),
    )
    .err();
    let frozen_witness_matches = candidate.decision_index == case.expected_decision
        && candidate.view.revision == case.expected_revision
        && candidate.view.viewer == case.expected_actor
        && candidate.sample == case.expected_sample
        && candidate.error == RuleError::InvalidDeck;
    let public_players: Vec<_> = PlayerId::ALL
        .into_iter()
        .map(|owner| {
            let player = &candidate.view.players[owner.index()];
            json!({"owner": owner, "class": player.class, "hero_card_id": player.hero_card_id})
        })
        .collect();
    let summary = json!({
        "matrix_match_index": case.matrix_match_index, "decision_index": candidate.decision_index,
        "qa_case_seed_label": case.qa_seed_label,
        "public_revision": candidate.view.revision, "actor": candidate.view.viewer,
        "sample": candidate.sample, "rule_error": format!("{:?}", candidate.error),
        "rechecked_rule_error": rechecked_error.as_ref().map(|error| format!("{error:?}")),
        "content": candidate.view.release, "public_players": public_players,
        "matches_frozen_witness": frozen_witness_matches,
        "warlock_token_slots": warlock_token_slots(&candidate)
    });
    let artifact = json!({
        "schema": "test-public-invaliddeck-candidate-v1",
        "capture_sources": ["reconstruct actor PlayerObservation", "reconstruct guessed HiddenHypothesis"],
        "summary": summary,
        "actor_observation": candidate.view,
        "guessed_only": {
            "decks": candidate.hidden.decks,
            "opponent_hand": candidate.hidden.opponent_hand,
            "opponent_secrets": candidate.hidden.opponent_secrets,
            "simulation_seed": candidate.hidden.simulation_seed.to_string()
        },
        "privacy": "Actor-visible hand/secrets are part of its normal observation. All hidden zones and simulation_seed above are guesses, not authoritative state. No authoritative seed/RNG, private zones, full-game Debug or FullReplay was read.",
        "guard_note": "Token slots plus public classes/heroes are evidence only; presence alone is not a claim that this token caused the rejection."
    });
    eprintln!("INVALIDDECK_PUBLIC_REPRO {summary}");
    let path = persist_failure(&artifact, case);
    match path {
        Some(path) => eprintln!("INVALIDDECK_PUBLIC_REPRO_ARTIFACT {}", path.display()),
        None => eprintln!("No artifact written: WARLOCK_PUBLIC_REPRO_DIR is unset"),
    }
    assert_eq!(
        rechecked_error.as_ref(),
        Some(&candidate.error),
        "captured inputs must repeat the same reconstruction error"
    );
    // A real reconstruction Err stays a test failure; do not bless it with should_panic.
    panic!("public candidate did not rebuild: {summary}");
}

#[test]
fn v46_matrix_match9_public_candidates_rebuild() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Arc::new(
        game_content::available_catalogs()?
            .into_iter()
            .find(|c| c.identity().release_id == RELEASE)
            .ok_or("Unknown release")?,
    );
    assert_eq!(catalog.identity().content_digest, CONTENT_DIGEST);
    assert_eq!(catalog.identity().ruleset_id, "classic-slice-rules-v108");
    assert_eq!(catalog.identity().rng_version, "splitmix64-v1");
    // Mirror matrix_warlock::deck_for:108-123: Mage fixed deck, Paladin coverage deck.
    let decks = [
        game_content::fixed_deck_for(RELEASE, Class::Mage)?,
        paladin_coverage_deck(&catalog)?,
    ];
    // Exact ordered starting deck inputs in raw-report.json matches[9], not sampled zones.
    let expected = [
        [
            "EX1_612", "EX1_294", "EX1_289", "EX1_295", "EX1_594", "tt_010", "CS2_022", "CS2_032",
            "NEW1_020", "NEW1_026", "EX1_055", "EX1_298", "EX1_102", "EX1_557", "NEW1_021",
            "EX1_616", "CS2_227", "EX1_590", "EX1_023", "EX1_001", "EX1_080", "EX1_100",
            "NEW1_029", "EX1_572", "EX1_083", "PRO_001", "NEW1_030", "EX1_014", "EX1_006",
            "tt_004",
        ],
        [
            "CS2_087", "CS2_088", "CS2_089", "CS2_091", "CS2_092", "CS2_093", "CS2_094", "CS2_097",
            "EX1_130", "EX1_132", "EX1_136", "EX1_349", "EX1_354", "EX1_355", "EX1_360", "EX1_362",
            "EX1_363", "EX1_365", "EX1_366", "EX1_371", "EX1_379", "EX1_382", "EX1_383", "EX1_384",
            "EX1_619", "CS2_087", "CS2_093", "EX1_363", "EX1_619", "EX1_366",
        ],
    ];
    let classes = [Class::Mage, Class::Paladin];
    for (index, deck) in decks.iter().enumerate() {
        assert_eq!(*deck, expected[index].map(CardId::from).to_vec());
        assert!(game_engine::inspect_deck(&catalog, classes[index], deck).is_empty());
    }
    // Fixed seed is test setup only. Never serialize GameConfig into a capture.
    let mut game = Game::new(
        catalog.clone(),
        GameConfig {
            seed: 0,
            classes,
            decks,
        },
    )?;
    // Keep the exact matrix initialization and both policies, including Mulligan.
    let mut search = SearchAgent::new(SearchConfig::default());
    assert_eq!(
        (
            search.config.depth,
            search.config.beam,
            search.config.samples
        ),
        (3, 6, 3)
    );
    let mut heuristic = HeuristicAgent;
    let cancelled = AtomicBool::new(false);
    let search_player = PlayerId::Two;
    let capture = CaptureGuard::start();
    let mut search_decisions = 0;
    let mut reconstruction_attempts = 0;
    // Mirror matrix.rs:239-301; no state edits, manual mulligan or injected history.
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
        assert_eq!(view.viewer, actor);
        assert_eq!(&view.release, catalog.identity());
        assert!(view.players[actor.other().index()]
            .secrets
            .iter()
            .all(|secret| secret.card_id.is_none()));
        let choice = if actor == search_player {
            capture.decision(search_decisions);
            let chosen = search.choose(
                &view,
                &catalog,
                &SearchBudget {
                    max_candidates: 128,
                    cancelled: &cancelled,
                },
            );
            let report = search.last_report();
            assert!(report.diagnostics.observed);
            assert!(report.nodes <= 128, "Search exceeded matrix budget");
            reconstruction_attempts += report.diagnostics.reconstruction_attempts;
            assert_eq!(capture.attempts(), reconstruction_attempts);
            if let Some(candidate) = capture.take_first() {
                assert_eq!(
                    candidate.view, view,
                    "capture is the actor's exact reconstruct argument"
                );
                fail_with_capture(&catalog, candidate, &MATCH9_REPRO_CASE);
            }
            assert_eq!(
                report.diagnostics.reconstruction_failures, 0,
                "every public candidate must rebuild"
            );
            assert_eq!(report.diagnostics.hypothesis_unavailable, 0);
            assert_eq!(report.diagnostics.root_rejections, 0);
            assert_eq!(report.diagnostics.descendant_rejections, 0);
            search_decisions += 1;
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
        // Same authoritative request as replay.apply_and_record, without creating
        // a FullReplay, full-information digest or any hidden-state diagnostics.
        game.apply(
            actor,
            ActionRequest {
                expected_revision: view.revision,
                action,
            },
        )?;
    }
    if game.outcome().is_none() {
        return Err("match9 did not finish within the matrix 3000-action bound".into());
    }
    assert_eq!(capture.attempts(), reconstruction_attempts);
    eprintln!("INVALIDDECK_PUBLIC_REPRO_NO_REJECTION match=9 search_decisions={search_decisions} reconstruction_attempts={reconstruction_attempts}; no candidate captured");
    Ok(())
}

// Exact public artifact from acceptance/invaliddeck-public-repro-1794735411595,
// invaliddeck-match9-42868-1794735431454547200/candidate.json. Byte-for-byte copy;
// the SHA256 below is a static provenance pin, independently checked before commit.
const MATRIX9_PUBLIC_FIXTURE_SHA256: &str =
    "289919ce7e68a9f08323f9e4eb30fe900cc845a0311a747d344fba58c01d3cbf";
const MATRIX9_PUBLIC_FIXTURE: &str =
    include_str!("../../tests/fixtures/v46-matrix9-public-invaliddeck.json");

fn frozen_matrix9_candidate(
) -> Result<(Arc<ContentCatalog>, RejectedCandidate), Box<dyn std::error::Error>> {
    let fixture: Value = serde_json::from_str(MATRIX9_PUBLIC_FIXTURE)?;
    assert_eq!(fixture["schema"], "test-public-invaliddeck-candidate-v1");
    assert_eq!(
        fixture["capture_sources"],
        json!([
            "reconstruct actor PlayerObservation",
            "reconstruct guessed HiddenHypothesis"
        ])
    );
    let summary = &fixture["summary"];
    assert_eq!(summary["matrix_match_index"], 9);
    assert_eq!(summary["decision_index"], 36);
    assert_eq!(summary["public_revision"], "52");
    assert_eq!(summary["actor"], "Two");
    assert_eq!(summary["sample"], 0);
    assert_eq!(summary["matches_frozen_witness"], true);
    assert_eq!(summary["rule_error"], "InvalidDeck");
    assert_eq!(summary["rechecked_rule_error"], "InvalidDeck");
    assert_eq!(
        summary["warlock_token_slots"],
        json!([{
            "card_id": "EX1_tk34", "owner": "One", "slot": 6,
            "source": "guessed-only", "zone": "opponent_hand"
        }])
    );
    let view: PlayerObservation = serde_json::from_value(fixture["actor_observation"].clone())?;
    assert_eq!(view.viewer, PlayerId::Two);
    assert_eq!(view.active_player, PlayerId::Two);
    assert_eq!(view.phase, Phase::Playing);
    assert_eq!(view.revision, "52");
    assert_eq!(view.players[0].class, Class::Mage);
    assert_eq!(view.players[1].class, Class::Paladin);
    assert!(view
        .players
        .iter()
        .all(|player| player.hero_card_id.is_none()));
    assert!(view.players[view.viewer.other().index()]
        .secrets
        .iter()
        .all(|s| s.card_id.is_none()));
    let guessed = &fixture["guessed_only"];
    let hidden = HiddenHypothesis {
        decks: serde_json::from_value(guessed["decks"].clone())?,
        opponent_hand: serde_json::from_value(guessed["opponent_hand"].clone())?,
        opponent_secrets: serde_json::from_value(guessed["opponent_secrets"].clone())?,
        simulation_seed: guessed["simulation_seed"]
            .as_str()
            .ok_or("fixture simulation_seed must be a guessed decimal string")?
            .parse()?,
    };
    assert_eq!(hidden.opponent_hand.len(), 7);
    assert_eq!(hidden.opponent_hand[6], CardId::from("EX1_tk34"));
    for owner in PlayerId::ALL {
        // These are remaining guessed decks, not complete construction decks.
        assert_eq!(
            hidden.decks[owner.index()].len(),
            view.players[owner.index()].deck_count
        );
    }
    let catalog = Arc::new(
        game_content::available_catalogs()?
            .into_iter()
            .find(|c| c.identity().release_id == RELEASE)
            .ok_or("Unknown release")?,
    );
    assert_eq!(catalog.identity().content_digest, CONTENT_DIGEST);
    assert_eq!(&view.release, catalog.identity());
    eprintln!("MATRIX9_PUBLIC_FIXTURE static_sha256={MATRIX9_PUBLIC_FIXTURE_SHA256}");
    Ok((
        catalog,
        RejectedCandidate {
            view,
            hidden,
            decision_index: 36,
            sample: 0,
            error: RuleError::InvalidDeck,
        },
    ))
}

#[test]
fn v46_matrix9_captured_public_hypothesis_stays_invalid_deck(
) -> Result<(), Box<dyn std::error::Error>> {
    let (catalog, candidate) = frozen_matrix9_candidate()?;
    match Game::from_hypothesis(catalog, &candidate.view, candidate.hidden) {
        Err(RuleError::InvalidDeck) => {}
        Err(error) => panic!("bad public fixture changed rejection: {error:?}"),
        Ok(_) => panic!("bad public fixture must not bypass the source guard"),
    }
    Ok(())
}

#[test]
fn v46_matrix9_public_view_sampler_rebuilds_without_unreachable_tokens(
) -> Result<(), Box<dyn std::error::Error>> {
    let (catalog, candidate) = frozen_matrix9_candidate()?;
    let view = &candidate.view;
    let opponent = view.viewer.other();
    let class = view.players[opponent.index()].class;
    let upper = game_engine::generated_hand_choices(&catalog, class)?;
    let allowed = game_engine::generated_hand_choices_for_view(&catalog, class, view)?;
    // The old immutable upper bound remains available; it is not a per-view promise.
    assert!(upper.contains(&CardId::from("EX1_tk34")));
    for owner in PlayerId::ALL {
        let choices = game_engine::generated_hand_choices_for_view(
            &catalog,
            view.players[owner.index()].class,
            view,
        )?;
        assert!(!choices.contains(&CardId::from("EX1_tk34")));
        assert!(!choices.contains(&CardId::from("EX1_317t")));
    }
    for sample in 0..SearchConfig::default().samples {
        // Call the actual production sampler, not a hand-built repaired hypothesis.
        let sampled =
            hypothesis(view, &catalog, sample).ok_or("public fixture sampling unavailable")?;
        assert!(!sampled
            .opponent_hand
            .iter()
            .any(|id| matches!(id.0.as_str(), "EX1_tk34" | "EX1_317t")));
        for id in sampled.opponent_hand.iter().filter(|id| upper.contains(id)) {
            assert!(
                allowed.contains(id),
                "sampler selected a per-view excluded generated card: {}",
                id.0
            );
        }
        match Game::from_hypothesis(catalog.clone(), view, sampled) {
            Ok(_) => {}
            Err(error) => panic!("actual sampler failed public fixture sample {sample}: {error:?}"),
        }
    }
    Ok(())
}

#[test]
fn v46_matrix9_single_generated_slot_counterfactual_rebuilds(
) -> Result<(), Box<dyn std::error::Error>> {
    let (catalog, candidate) = frozen_matrix9_candidate()?;
    let view = &candidate.view;
    match Game::from_hypothesis(catalog.clone(), view, copy_hypothesis(&candidate.hidden)) {
        Err(RuleError::InvalidDeck) => {}
        Err(error) => panic!("counterfactual baseline changed rejection: {error:?}"),
        Ok(_) => panic!("counterfactual baseline must remain invalid"),
    }
    let class = view.players[view.viewer.other().index()].class;
    let allowed = game_engine::generated_hand_choices_for_view(&catalog, class, view)?;
    let bad_slot = 6;
    let mut rejected_replacements = Vec::new();
    let mut successful_replacement = None;
    for replacement in allowed {
        if replacement == candidate.hidden.opponent_hand[bad_slot]
            || !catalog.card(&replacement).is_some_and(|def| {
                !def.collectible
                    && matches!(
                        def.kind,
                        CardKind::Minion | CardKind::Spell | CardKind::Weapon
                    )
            })
        {
            continue;
        }
        let mut repaired = copy_hypothesis(&candidate.hidden);
        repaired.opponent_hand[bad_slot] = replacement.clone();
        // The public view is never changed; every other guessed field stays exact.
        assert_eq!(repaired.decks, candidate.hidden.decks);
        assert_eq!(repaired.opponent_secrets, candidate.hidden.opponent_secrets);
        assert_eq!(repaired.simulation_seed, candidate.hidden.simulation_seed);
        assert_eq!(
            repaired.opponent_hand.len(),
            candidate.hidden.opponent_hand.len()
        );
        let changed_slots: Vec<_> = repaired
            .opponent_hand
            .iter()
            .zip(&candidate.hidden.opponent_hand)
            .enumerate()
            .filter_map(|(slot, (after, before))| (after != before).then_some(slot))
            .collect();
        assert_eq!(changed_slots, vec![bad_slot]);
        match Game::from_hypothesis(catalog.clone(), view, repaired) {
            Ok(_) => {
                successful_replacement = Some(replacement);
                break;
            }
            Err(error) => rejected_replacements.push(format!("{}:{error:?}", replacement.0)),
        }
    }
    match successful_replacement {
        Some(replacement) => eprintln!(
            "MATRIX9_PUBLIC_COUNTERFACTUAL slot={bad_slot} replacement={} rejected_before={rejected_replacements:?}",
            replacement.0,
        ),
        None => panic!("no allowed generated token repaired the one-slot counterfactual: {rejected_replacements:?}"),
    }
    Ok(())
}

// Canonical byte-for-byte copy owned by the engine regression, not a .tools dependency.
// This is the complete frozen artifact, including the original guessed-only fields.
const MATRIX46_PUBLIC_FIXTURE_SHA256: &str =
    "98f85247c125477f67e29df4de485757ba2776db4613a5bdc84284ac8dcb86cd";
const MATRIX46_PUBLIC_FIXTURE: &str =
    include_str!("../../../game-engine/tests/fixtures/v46-matrix46-public-invaliddeck.json");

fn assert_seed1_match46_public_weapon_state(view: &PlayerObservation) {
    assert_eq!(view.viewer, PlayerId::One);
    assert_eq!(view.active_player, PlayerId::One);
    assert_eq!(view.phase, Phase::Playing);
    assert_eq!(view.revision, SEED1_MATCH46_REPRO_CASE.expected_revision);
    assert_eq!(view.turn, 22);
    assert_eq!(view.players[PlayerId::One.index()].class, Class::Paladin);
    assert_eq!(view.players[PlayerId::Two.index()].class, Class::Priest);
    assert!(view.hand.iter().any(|card| card.card_id.0 == "EX1_383"));
    assert!(view.death_log.iter().any(|record| {
        record.card.0 == "EX1_383" && record.owner == PlayerId::Two && record.turn == 22
    }));
    let priest_weapon = view.players[PlayerId::Two.index()]
        .weapon
        .as_ref()
        .expect("Priest must publicly hold the copied Tirion deathrattle weapon");
    assert_eq!(priest_weapon.card_id.0, "EX1_383t");
    assert_eq!((priest_weapon.attack, priest_weapon.durability), (5, 3));
    assert_eq!(priest_weapon.play_order, 22);
    let paladin_weapon = view.players[PlayerId::One.index()]
        .weapon
        .as_ref()
        .expect("Priest deathrattle must not replace Paladin Sword of Justice");
    assert_eq!(paladin_weapon.card_id.0, "EX1_366");
    assert_eq!((paladin_weapon.attack, paladin_weapon.durability), (1, 1));
    assert_eq!(paladin_weapon.play_order, 17);
}

fn frozen_seed1_match46_candidate(
) -> Result<(Arc<ContentCatalog>, RejectedCandidate), Box<dyn std::error::Error>> {
    let fixture: Value = serde_json::from_str(MATRIX46_PUBLIC_FIXTURE)?;
    assert_eq!(fixture["schema"], "test-public-invaliddeck-candidate-v1");
    assert_eq!(
        fixture["capture_sources"],
        json!([
            "reconstruct actor PlayerObservation",
            "reconstruct guessed HiddenHypothesis"
        ])
    );
    let summary = &fixture["summary"];
    assert_eq!(summary["matrix_match_index"], 46);
    assert_eq!(summary["decision_index"], 57);
    assert_eq!(summary["public_revision"], "91");
    assert_eq!(summary["actor"], "One");
    assert_eq!(summary["sample"], 0);
    assert_eq!(summary["matches_frozen_witness"], true);
    // The historical red artifact remains unchanged after the production fix.
    assert_eq!(summary["rule_error"], "InvalidDeck");
    assert_eq!(summary["rechecked_rule_error"], "InvalidDeck");
    assert_eq!(summary["warlock_token_slots"], json!([]));
    let view: PlayerObservation = serde_json::from_value(fixture["actor_observation"].clone())?;
    assert_seed1_match46_public_weapon_state(&view);
    assert!(view
        .players
        .iter()
        .all(|player| player.hero_card_id.is_none()));
    assert!(view.players[view.viewer.other().index()]
        .secrets
        .iter()
        .all(|secret| secret.card_id.is_none()));
    let guessed = &fixture["guessed_only"];
    // Never substitute the legal game's actual starting decks or hidden zones here.
    let hidden = HiddenHypothesis {
        decks: serde_json::from_value(guessed["decks"].clone())?,
        opponent_hand: serde_json::from_value(guessed["opponent_hand"].clone())?,
        opponent_secrets: serde_json::from_value(guessed["opponent_secrets"].clone())?,
        simulation_seed: guessed["simulation_seed"]
            .as_str()
            .ok_or("fixture simulation_seed must be a guessed decimal string")?
            .parse::<u64>()?,
    };
    assert_eq!(
        hidden.opponent_hand.len(),
        view.players[view.viewer.other().index()].hand_count
    );
    for owner in PlayerId::ALL {
        assert_eq!(
            hidden.decks[owner.index()].len(),
            view.players[owner.index()].deck_count
        );
    }
    let catalog = Arc::new(
        game_content::available_catalogs()?
            .into_iter()
            .find(|catalog| catalog.identity().release_id == RELEASE)
            .ok_or("Unknown release")?,
    );
    assert_eq!(catalog.identity().content_digest, CONTENT_DIGEST);
    assert_eq!(&view.release, catalog.identity());
    eprintln!("MATRIX46_PUBLIC_FIXTURE static_sha256={MATRIX46_PUBLIC_FIXTURE_SHA256}");
    Ok((
        catalog,
        RejectedCandidate {
            view,
            hidden,
            decision_index: SEED1_MATCH46_REPRO_CASE.expected_decision,
            sample: SEED1_MATCH46_REPRO_CASE.expected_sample,
            error: RuleError::InvalidDeck,
        },
    ))
}

#[test]
fn v46_matrix_seed1_match46_captured_public_hypothesis_rebuilds(
) -> Result<(), Box<dyn std::error::Error>> {
    let (catalog, candidate) = frozen_seed1_match46_candidate()?;
    let rebuilt = Game::from_hypothesis(catalog, &candidate.view, candidate.hidden)?;
    assert_eq!(rebuilt.observe(candidate.view.viewer), candidate.view);
    Ok(())
}

#[test]
fn v46_matrix_seed1_match46_public_view_actual_sampler_rebuilds(
) -> Result<(), Box<dyn std::error::Error>> {
    let (catalog, candidate) = frozen_seed1_match46_candidate()?;
    let view = &candidate.view;
    let samples = SearchConfig::default().samples;
    assert_eq!(samples, 3);
    for sample in 0..samples {
        // Invoke the actual private sampler; do not repair the frozen guess by hand.
        let sampled = hypothesis(view, &catalog, sample)
            .ok_or("seed1 public fixture sampling unavailable")?;
        let rebuilt = Game::from_hypothesis(catalog.clone(), view, sampled)?;
        assert_eq!(
            &rebuilt.observe(view.viewer),
            view,
            "actual sampler sample {sample}"
        );
    }
    Ok(())
}

#[test]
fn v46_matrix_seed1_match46_public_candidates_rebuild() -> Result<(), Box<dyn std::error::Error>> {
    let (catalog, frozen) = frozen_seed1_match46_candidate()?;
    let frozen_view = frozen.view;
    assert_eq!(catalog.identity().content_digest, CONTENT_DIGEST);
    assert_eq!(catalog.identity().ruleset_id, "classic-slice-rules-v108");
    assert_eq!(catalog.identity().rng_version, "splitmix64-v1");
    // Actual matrix match46 class seats are Paladin/Priest, never swapped.
    let classes = [Class::Paladin, Class::Priest];
    let decks = [
        paladin_coverage_deck(&catalog)?,
        coverage_deck(
            &catalog,
            Class::Priest,
            &["CS2_004", "CS2_234", "EX1_622", "EX1_339", "CS1_112"],
        )?,
    ];
    // Exact ordered 60 input CardIds from seed01/raw-report.json matches[46].
    let expected = [
        [
            "CS2_087", "CS2_088", "CS2_089", "CS2_091", "CS2_092", "CS2_093", "CS2_094", "CS2_097",
            "EX1_130", "EX1_132", "EX1_136", "EX1_349", "EX1_354", "EX1_355", "EX1_360", "EX1_362",
            "EX1_363", "EX1_365", "EX1_366", "EX1_371", "EX1_379", "EX1_382", "EX1_383", "EX1_384",
            "EX1_619", "CS2_087", "CS2_093", "EX1_363", "EX1_619", "EX1_366",
        ],
        [
            "CS1_112", "CS1_113", "CS1_129", "CS1_130", "CS2_003", "CS2_004", "CS2_234", "CS2_235",
            "CS2_236", "DS1_233", "EX1_091", "EX1_332", "EX1_334", "EX1_335", "EX1_339", "EX1_341",
            "EX1_345", "EX1_350", "EX1_591", "EX1_621", "EX1_622", "EX1_623", "EX1_624", "EX1_625",
            "EX1_626", "CS2_004", "CS2_234", "EX1_622", "EX1_339", "CS1_112",
        ],
    ];
    for (index, deck) in decks.iter().enumerate() {
        assert_eq!(*deck, expected[index].map(CardId::from).to_vec());
        assert!(game_engine::inspect_deck(&catalog, classes[index], deck).is_empty());
    }
    // Seed1 is legal QA setup only; never inject it into an observation/candidate.
    let mut game = Game::new(
        catalog.clone(),
        GameConfig {
            seed: 1,
            classes,
            decks,
        },
    )?;
    let mut search = SearchAgent::new(SearchConfig::default());
    assert_eq!(
        (
            search.config.depth,
            search.config.beam,
            search.config.samples
        ),
        (3, 6, 3)
    );
    let mut heuristic = HeuristicAgent;
    let cancelled = AtomicBool::new(false);
    let search_player = PlayerId::One;
    let capture = CaptureGuard::start();
    let mut search_decisions = 0;
    let mut reconstruction_attempts = 0;
    let mut checked_frozen_prefix = false;
    // reconstruction failures, unavailable hypotheses, root and descendant rejections.
    let mut diagnostic_totals = (0, 0, 0, 0);
    // Mirror matrix.rs:239-301; keep actual Mulligan and all normal observations.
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
        assert_eq!(view.viewer, actor);
        assert_eq!(&view.release, catalog.identity());
        assert!(view.players[actor.other().index()]
            .secrets
            .iter()
            .all(|s| s.card_id.is_none()));
        let choice = if actor == search_player {
            if search_decisions == SEED1_MATCH46_REPRO_CASE.expected_decision {
                assert!(
                    !checked_frozen_prefix,
                    "frozen prefix checked more than once"
                );
                assert_eq!(actor, SEED1_MATCH46_REPRO_CASE.expected_actor);
                assert_eq!(
                    view, frozen_view,
                    "legal prefix must reach the entire frozen actor observation before choose"
                );
                assert_seed1_match46_public_weapon_state(&view);
                checked_frozen_prefix = true;
                eprintln!("MATRIX46_FROZEN_PREFIX_CHECKED decision={search_decisions} revision={} actor={actor:?}", view.revision);
            }
            capture.decision(search_decisions);
            let chosen = search.choose(
                &view,
                &catalog,
                &SearchBudget {
                    max_candidates: 128,
                    cancelled: &cancelled,
                },
            );
            let report = search.last_report();
            assert!(report.diagnostics.observed);
            assert!(report.nodes <= 128, "Search exceeded matrix budget");
            reconstruction_attempts += report.diagnostics.reconstruction_attempts;
            diagnostic_totals.0 += report.diagnostics.reconstruction_failures;
            diagnostic_totals.1 += report.diagnostics.hypothesis_unavailable;
            diagnostic_totals.2 += report.diagnostics.root_rejections;
            diagnostic_totals.3 += report.diagnostics.descendant_rejections;
            assert_eq!(capture.attempts(), reconstruction_attempts);
            if let Some(candidate) = capture.take_first() {
                assert_eq!(
                    candidate.view, view,
                    "capture is the actor's exact reconstruct argument"
                );
                fail_with_capture(&catalog, candidate, &SEED1_MATCH46_REPRO_CASE);
            }
            assert_eq!(
                report.diagnostics.reconstruction_failures, 0,
                "every public candidate must rebuild"
            );
            assert_eq!(report.diagnostics.hypothesis_unavailable, 0);
            assert_eq!(report.diagnostics.root_rejections, 0);
            assert_eq!(report.diagnostics.descendant_rejections, 0);
            search_decisions += 1;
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
        // Same authoritative request; no FullReplay or hidden-state digest.
        game.apply(
            actor,
            ActionRequest {
                expected_revision: view.revision,
                action,
            },
        )?;
    }
    if game.outcome().is_none() {
        return Err("seed1 match46 did not finish within the matrix 3000-action bound".into());
    }
    assert!(
        checked_frozen_prefix,
        "normal play must actually reach and check decision57/revision91 before choose"
    );
    assert_eq!(diagnostic_totals, (0, 0, 0, 0));
    assert_eq!(capture.attempts(), reconstruction_attempts);
    eprintln!("INVALIDDECK_PUBLIC_REPRO_NO_REJECTION match=46 qa_case_seed_label=seed1 search_decisions={search_decisions} reconstruction_attempts={reconstruction_attempts} checked_frozen_prefix={checked_frozen_prefix} diagnostics_reconstruction_unavailable_root_descendant={diagnostic_totals:?}; no candidate captured");
    Ok(())
}
