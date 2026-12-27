//! Synthetic offline evidence only: real Save/Replay files, both viewer projections,
//! and legal continuation. Never reads a user save or modifies an old fixture.
#[path = "../../game-session/src/priest_test_scenarios.rs"]
mod scenarios;

use game_engine::Game;
use game_model::*;
use game_storage::{load, save, FileKind};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn actor(game: &Game) -> PlayerId {
    if game.phase() == Phase::Mulligan {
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
    }
}
fn continuation(game: &Game, p: PlayerId) -> Action {
    let actions = game.legal_actions(p);
    actions
        .iter()
        .find(|a| matches!(&a.action, Action::Mulligan { cards } if cards.is_empty()))
        .or_else(|| actions.iter().find(|a| matches!(a.action, Action::EndTurn)))
        .expect("nonterminal legal continuation")
        .action
        .clone()
}

#[test]
fn priest_real_disk_checkpoints_resume_both_views_and_events() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tools/priest-next/storage")
        .join(format!(
            "run-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&root).unwrap();
    let mut rows = vec![];
    for name in scenarios::CASES {
        let rig = scenarios::scenario(name);
        assert!(!rig.checkpoints.is_empty());
        for (index, checkpoint) in rig.checkpoints.iter().enumerate() {
            let dir = root
                .join(name)
                .join(format!("{index:03}-{}", checkpoint.name));
            fs::create_dir_all(&dir).unwrap();
            let original = checkpoint.replay.replay(rig.content.clone()).unwrap();
            let before_views = PlayerId::ALL.map(|p| original.observe(p));
            let mut file_rows = vec![];
            for (kind, filename) in [
                (FileKind::Save, "checkpoint.save.json"),
                (FileKind::Replay, "checkpoint.replay.json"),
            ] {
                let path = dir.join(filename);
                save(&path, &checkpoint.replay, kind, rig.content.clone()).unwrap();
                let bytes = fs::read(&path).unwrap();
                assert!(!bytes.is_empty());
                let loaded = load(&path, kind, rig.content.clone()).unwrap();
                assert_eq!(loaded, checkpoint.replay);
                let mut restored = loaded.replay(rig.content.clone()).unwrap();
                let mut baseline = original.clone();
                assert_eq!(
                    baseline.full_information_digest(),
                    restored.full_information_digest()
                );
                for p in PlayerId::ALL {
                    assert_eq!(baseline.observe(p), restored.observe(p));
                    assert_eq!(baseline.legal_actions(p), restored.legal_actions(p));
                }
                let mut continued = vec![];
                for offset in 0..3 {
                    let next = rig.replay.steps.get(checkpoint.replay.steps.len() + offset);
                    let p = next.map_or_else(|| actor(&baseline), |step| step.actor);
                    let action = next.map_or_else(
                        || continuation(&baseline, p),
                        |step| step.request.action.clone(),
                    );
                    let request = ActionRequest {
                        expected_revision: baseline.revision(),
                        action,
                    };
                    let a = baseline.apply_for_both(p, request.clone()).unwrap();
                    let b = restored.apply_for_both(p, request.clone()).unwrap();
                    assert_eq!(a, b, "{name}/{} continuation events", checkpoint.name);
                    assert_eq!(
                        baseline.full_information_digest(),
                        restored.full_information_digest()
                    );
                    for viewer in PlayerId::ALL {
                        assert_eq!(baseline.observe(viewer), restored.observe(viewer));
                        assert_eq!(
                            baseline.legal_actions(viewer),
                            restored.legal_actions(viewer)
                        );
                    }
                    continued.push(json!({"actor": p, "request": request, "events": a.map(|t| t.events), "digest": baseline.full_information_digest()}));
                }
                assert!(!continued.is_empty());
                file_rows.push(json!({"kind": kind, "path": path, "bytes": bytes.len(), "sha256": format!("{:x}", Sha256::digest(&bytes)), "continued_legal_actions": continued.len(), "continuation": continued}));
            }
            let evidence = json!({"scope": "synthetic-offline-only", "scenario": name, "checkpoint": checkpoint.name, "seed": checkpoint.replay.config.seed, "revision": original.revision(), "digest": original.full_information_digest(), "both_observations": before_views, "mechanism_events": checkpoint.witness, "files": file_rows});
            fs::write(
                dir.join("witness.json"),
                serde_json::to_vec_pretty(&evidence).unwrap(),
            )
            .unwrap();
            rows.push(json!({"scenario": name, "checkpoint": checkpoint.name, "witness": dir.join("witness.json")}));
        }
    }
    assert!(rows.len() >= scenarios::CASES.len());
    fs::write(root.join("manifest.json"), serde_json::to_vec_pretty(&json!({"schema": 1, "scope": "synthetic-offline-only", "cases": scenarios::CASES, "checkpoints": rows})).unwrap()).unwrap();
    eprintln!("priest disk evidence: {}", root.display());
}

// Frozen legal 29-Spirit fixture: never load ignored .tools as a test input.
#[test]
fn priest_cho_spirit_29_saturated_disk_save_replay_continue_damage_and_heal() {
    let fixture_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/priest-cho-spirit-29.json");
    let fixture_bytes =
        fs::read(&fixture_path).expect("frozen checked-in synthetic replay fixture");
    let fixture_sha256 = format!("{:x}", Sha256::digest(&fixture_bytes));
    assert_eq!(
        fixture_sha256,
        "e14af079d2bff311d7b2efde139460351bf2eb60228071d93cfd55636da3fdda"
    );
    let replay: game_engine::FullReplay = serde_json::from_slice(&fixture_bytes).unwrap();
    let content = std::sync::Arc::new(game_content::classic_classes_v45().unwrap());
    assert_eq!(replay.release, *content.identity());
    assert_eq!(replay.release.release_id, "classic-4944-classes-v45");
    assert_eq!(replay.release.ruleset_id, "classic-slice-rules-v107");
    assert_eq!(replay.semantics_version, "engine-slice-v107");
    assert_eq!(replay.config.seed, 473);
    // Count actual legal Spirit casts at their original hand handles, not card names
    // guessed from a terminal snapshot. Also verify every recorded digest.
    let mut original = Game::new(content.clone(), replay.config.clone()).unwrap();
    assert_eq!(original.full_information_digest(), replay.initial_digest);
    let mut spirit_casts = 0;
    for step in &replay.steps {
        let view = original.observe(step.actor);
        if matches!(&step.request.action, Action::PlayCard { card, .. } if view.hand.iter().any(|c| c.handle == *card && c.card_id.0 == "CS2_236"))
        {
            spirit_casts += 1;
        }
        original
            .apply_for_both(step.actor, step.request.clone())
            .unwrap();
        assert_eq!(original.full_information_digest(), step.digest);
    }
    assert_eq!(spirit_casts, 29);
    assert_eq!(original.phase(), Phase::Playing);
    let active = original.active_player();
    assert_eq!(active, PlayerId::Two);
    let initial_views = PlayerId::ALL.map(|p| original.observe(p));
    assert_eq!(
        initial_views[active.index()].players[active.index()].hero_power_card_id,
        Some("CS1h_001".into())
    );
    assert!(initial_views[active.index()]
        .players
        .iter()
        .flat_map(|p| &p.board)
        .all(|m| !["EX1_350", "EX1_591"].contains(&m.card_id.0.as_str())));
    let saturated = initial_views[active.index()]
        .players
        .iter()
        .enumerate()
        .find_map(|(index, player)| {
            player
                .board
                .iter()
                .find(|m| {
                    m.card_id.0 == "CS2_182"
                        && m.health == i32::MAX
                        && i64::from(m.max_health) == i64::from(i32::MAX)
                })
                .map(|m| (PlayerId::ALL[index], m.card_id.clone(), m.play_order))
        })
        .expect("actual 29-Spirit body must reach the health ceiling");
    let (owner, card_id, play_order) = saturated;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tools/priest-next/storage")
        .join(format!(
            "cho-spirit-29-run-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&root).unwrap();
    let mut files = vec![];
    for (kind, filename) in [
        (FileKind::Save, "saturated.save.json"),
        (FileKind::Replay, "saturated.replay.json"),
    ] {
        let path = root.join(filename);
        save(&path, &replay, kind, content.clone()).unwrap();
        let disk_bytes = fs::read(&path).unwrap();
        let loaded_replay = load(&path, kind, content.clone()).unwrap();
        assert_eq!(loaded_replay, replay);
        let mut restored = loaded_replay.replay(content.clone()).unwrap();
        let mut baseline = original.clone();
        let mut continued_replay = loaded_replay.clone();
        let mut continuations = vec![];
        let mut post_damage_files = vec![];
        assert_eq!(
            restored.full_information_digest(),
            baseline.full_information_digest()
        );
        for viewer in PlayerId::ALL {
            assert_eq!(restored.observe(viewer), baseline.observe(viewer));
            assert_eq!(
                restored.legal_actions(viewer),
                baseline.legal_actions(viewer)
            );
        }
        for stage in 0..2 {
            let before_both = PlayerId::ALL.map(|p| baseline.observe(p));
            let before = before_both[active.index()].clone();
            let target = before.players[owner.index()]
                .board
                .iter()
                .find(|m| m.card_id == card_id && m.play_order == play_order)
                .unwrap();
            let target_handle = target.handle;
            let old_health = target.health;
            let action = if stage == 0 {
                before.legal_actions.iter().find(|l| matches!(&l.action, Action::Attack { attacker: Target::Minion(attacker), defender: Target::Minion(defender) } if *defender == target_handle && before.players[active.index()].board.iter().any(|m| m.handle == *attacker && m.attack > 0))).expect("actual legal attack on saturated body").action.clone()
            } else {
                let action = Action::UseHeroPower {
                    target: Some(Target::Minion(target_handle)),
                };
                assert!(
                    before.legal_actions.iter().any(|l| l.action == action),
                    "actual legal healing of wounded saturated body"
                );
                action
            };
            let attack_amount = match &action {
                Action::Attack {
                    attacker: Target::Minion(handle),
                    ..
                } => {
                    before.players[active.index()]
                        .board
                        .iter()
                        .find(|m| m.handle == *handle)
                        .unwrap()
                        .attack
                }
                _ => 0,
            };
            let request = ActionRequest {
                expected_revision: baseline.revision(),
                action,
            };
            let reference = baseline.apply_for_both(active, request.clone()).unwrap();
            let result = restored.apply_for_both(active, request.clone()).unwrap();
            assert_eq!(result, reference);
            assert_eq!(
                restored.full_information_digest(),
                baseline.full_information_digest()
            );
            for viewer in PlayerId::ALL {
                assert_eq!(restored.observe(viewer), baseline.observe(viewer));
                assert_eq!(
                    restored.legal_actions(viewer),
                    baseline.legal_actions(viewer)
                );
            }
            let after = PlayerId::ALL.map(|p| restored.observe(p));
            let body = after[active.index()].players[owner.index()]
                .board
                .iter()
                .find(|m| m.card_id == card_id && m.play_order == play_order)
                .unwrap();
            assert_eq!(i64::from(body.max_health), i64::from(i32::MAX));
            if stage == 0 {
                let actual_delta = i64::from(old_health) - i64::from(body.health);
                assert!(
                    actual_delta > 0 && body.health > 0,
                    "real damage below ceiling must persist"
                );
                assert_eq!(actual_delta, i64::from(attack_amount));
                let events: Vec<_> = result[active.index()]
                    .events
                    .iter()
                    .filter_map(|e| match e {
                        PlayerEvent::Damaged {
                            target_card: Some(id),
                            amount,
                            life_before,
                            life_after,
                            ..
                        } if *id == card_id => Some((*amount, *life_before, *life_after)),
                        _ => None,
                    })
                    .collect();
                assert_eq!(
                    events,
                    vec![(
                        u32::try_from(actual_delta).unwrap(),
                        Some(old_health),
                        Some(body.health)
                    )]
                );
            } else {
                let actual_delta = i64::from(body.health) - i64::from(old_health);
                let expected = (i64::from(i32::MAX) - i64::from(old_health)).min(2);
                assert!(
                    actual_delta > 0,
                    "real healing after ceiling damage must persist"
                );
                assert_eq!(actual_delta, expected);
                let events: Vec<_> = result[active.index()]
                    .events
                    .iter()
                    .filter_map(|e| match e {
                        PlayerEvent::Healed {
                            target_card: Some(id),
                            amount,
                            life_before,
                            life_after,
                            ..
                        } if *id == card_id => Some((*amount, *life_before, *life_after)),
                        _ => None,
                    })
                    .collect();
                assert_eq!(
                    events,
                    vec![(
                        u32::try_from(actual_delta).unwrap(),
                        Some(old_health),
                        Some(body.health)
                    )]
                );
            }
            continued_replay.steps.push(game_engine::ReplayStep {
                actor: active,
                request: request.clone(),
                digest: restored.full_information_digest(),
            });
            continuations.push(json!({"stage": if stage == 0 { "damage" } else { "healing" }, "actor": active, "request": request, "before_both_observations": before_both, "after_both_observations": after, "both_events": result.map(|t| t.events), "digest": restored.full_information_digest()}));
            if stage == 0 {
                let damaged_path = root.join(match kind {
                    FileKind::Save => "post-damage.save.json",
                    FileKind::Replay => "post-damage.replay.json",
                });
                save(&damaged_path, &continued_replay, kind, content.clone()).unwrap();
                let damaged_bytes = fs::read(&damaged_path).unwrap();
                let damaged_replay = load(&damaged_path, kind, content.clone()).unwrap();
                assert_eq!(damaged_replay, continued_replay);
                restored = damaged_replay.replay(content.clone()).unwrap();
                assert_eq!(
                    restored.full_information_digest(),
                    baseline.full_information_digest()
                );
                for viewer in PlayerId::ALL {
                    assert_eq!(restored.observe(viewer), baseline.observe(viewer));
                    assert_eq!(
                        restored.legal_actions(viewer),
                        baseline.legal_actions(viewer)
                    );
                }
                post_damage_files.push(json!({"kind": kind, "path": damaged_path, "bytes": damaged_bytes.len(), "sha256": format!("{:x}", Sha256::digest(&damaged_bytes)), "digest": restored.full_information_digest(), "both_observations": PlayerId::ALL.map(|p| restored.observe(p))}));
            }
        }
        assert!(!continuations.is_empty());
        assert_eq!(
            continued_replay
                .replay(content.clone())
                .unwrap()
                .full_information_digest(),
            restored.full_information_digest()
        );
        files.push(json!({"kind": kind, "path": path, "bytes": disk_bytes.len(), "sha256": format!("{:x}", Sha256::digest(&disk_bytes)), "initial_digest": original.full_information_digest(), "continued_legal_actions": continuations.len(), "continuation": continuations, "post_damage_checkpoints": post_damage_files}));
    }
    let manifest = json!({"schema": "priest-cho-spirit-29-disk-v1", "scope": "synthetic-offline-only", "fixture": {"path": fixture_path, "sha256": fixture_sha256, "bytes": fixture_bytes.len()}, "identity": replay.release, "semantics_version": replay.semantics_version, "seed": replay.config.seed, "source_action_count": replay.steps.len(), "spirit_casts": spirit_casts, "initial_both_observations": initial_views, "saturated_body": {"owner": owner, "card_id": card_id, "play_order": play_order}, "files": files, "hypothesis_contract": {"not_used_for_storage_restore": true, "from_hypothesis_requires_viewer_equal_active_player": true, "inactive_view_still_compared_for_storage": true}});
    fs::write(
        root.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    eprintln!("29-Spirit disk evidence: {}", root.display());
}
