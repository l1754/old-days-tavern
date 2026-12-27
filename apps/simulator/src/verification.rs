//! Local QA evidence only: full information must never be sent to gameplay agents.
use game_engine::{FullReplay, Game};
use game_model::*;
use std::{path::PathBuf, sync::Arc};

pub fn verify_replay(
    game: &Game,
    replay: &FullReplay,
    catalog: Arc<ContentCatalog>,
) -> Result<(), Box<dyn std::error::Error>> {
    let restored = replay.replay(catalog)?;
    if restored.full_information_digest() != game.full_information_digest() {
        return Err("Replay digest mismatch".into());
    }
    for player in PlayerId::ALL {
        if restored.observe(player) != game.observe(player) {
            return Err("Replay observation mismatch".into());
        }
    }
    Ok(())
}

pub fn require_finished(
    requested: usize,
    finished: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    if requested == 0 || requested != finished {
        return Err(
            format!("Strict completion failed: requested={requested} finished={finished}").into(),
        );
    }
    Ok(())
}

fn failure_root(release: &str, configured: Option<std::ffi::OsString>) -> PathBuf {
    configured
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(if release == "classic-4944-classes-v47" {
                ".tools/shaman-next/ai/simulator"
            } else if release == "classic-4944-classes-v46" {
                ".tools/warlock-next/simulator/matrix-warlock-v1"
            } else if release == "classic-4944-classes-v45" {
                ".tools/priest-next/simulator"
            } else {
                ".tools/paladin-next"
            })
        })
        .join("failures")
}

pub fn failure(
    kind: &str,
    index: usize,
    replay: &FullReplay,
    attempted: &Option<(PlayerId, Action)>,
    reason: &str,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let root = failure_root(
        &replay.release.release_id,
        std::env::var_os("SIMULATOR_EVIDENCE_ROOT")
            .or_else(|| kind.ends_with("-batch").then(|| ".tools/batch-runs".into())),
    );
    std::fs::create_dir_all(&root)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let path = root.join(format!(
        "{kind}-{}-{stamp}-{index}.json",
        std::process::id()
    ));
    let value = serde_json::json!({
        "kind":kind,"index":index,"reason":reason, "release":replay.release,
        "config":replay.config,"replay":replay,"attempted":attempted,
        "reproduction":"Load exact release, replay all recorded steps, then apply attempted action if present; unfinished means the recorded action limit was exhausted, not proven infinite loop."
    });
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    file.write_all(&serde_json::to_vec_pretty(&value)?)?;
    eprintln!("FAILURE_EVIDENCE {}", path.display());
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn evidence_roots_preserve_legacy_and_isolate_priest_without_env_mutation() {
        assert_eq!(
            failure_root("classic-4944-classes-v44", None),
            PathBuf::from(".tools/paladin-next/failures")
        );
        assert_eq!(
            failure_root("classic-4944-classes-v43", None),
            PathBuf::from(".tools/paladin-next/failures")
        );
        assert_eq!(
            failure_root("classic-4944-classes-v45", None),
            PathBuf::from(".tools/priest-next/simulator/failures")
        );
        assert_eq!(
            failure_root("classic-4944-classes-v45", Some("custom-evidence".into())),
            PathBuf::from("custom-evidence/failures")
        );
    }
    #[test]
    fn warlock_failure_root_is_new_and_explicit_override_is_preserved() {
        assert_eq!(
            failure_root("classic-4944-classes-v46", None),
            PathBuf::from(".tools/warlock-next/simulator/matrix-warlock-v1/failures")
        );
        assert_eq!(
            failure_root(
                "classic-4944-classes-v46",
                Some(".tools/warlock-next/run-01".into())
            ),
            PathBuf::from(".tools/warlock-next/run-01/failures")
        );
    }
    #[test]
    fn shaman_failure_root_is_isolated_and_override_is_preserved() {
        assert_eq!(
            failure_root("classic-4944-classes-v47", None),
            PathBuf::from(".tools/shaman-next/ai/simulator/failures")
        );
        assert_eq!(
            failure_root(
                "classic-4944-classes-v47",
                Some(".tools/shaman-next/ai/run-01".into())
            ),
            PathBuf::from(".tools/shaman-next/ai/run-01/failures")
        );
    }
    #[test]
    fn completion_rejects_unfinished_zero_and_overcount() {
        assert!(require_finished(1, 0).is_err());
        assert!(require_finished(0, 0).is_err());
        assert!(require_finished(1, 2).is_err());
        assert!(require_finished(1000, 1000).is_ok());
    }
}
