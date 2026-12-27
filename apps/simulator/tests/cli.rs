use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_simulator"))
        .current_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(args)
        .env(
            "SIMULATOR_EVIDENCE_ROOT",
            ".tools/priest-next/simulator/cli",
        )
        .output()
        .unwrap()
}

#[test]
fn unfinished_soak_is_process_failure_and_retains_reproduction() {
    let output = run(&["soak", "1", "10", "classic-4944-classes-v43"]);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("Strict completion failed"), "{error}");
    assert!(error.contains("FAILURE_EVIDENCE"), "{error}");
    assert!(error.contains("unfinished=1"), "{error}");
    let path = error
        .lines()
        .find_map(|line| line.strip_prefix("FAILURE_EVIDENCE "))
        .expect("failure path");
    assert!(path
        .replace(char::from(92), "/")
        .starts_with(".tools/priest-next/simulator/cli/failures/"));
    // The child runs at the workspace root; Cargo runs this integration test
    // at the package directory. Resolve the child-relative evidence path there.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    let evidence: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        evidence["release"]["release_id"],
        "classic-4944-classes-v43"
    );
    assert_eq!(
        evidence["release"]["ruleset_id"],
        "classic-slice-rules-v105"
    );
    // GameConfig uses its stable lossless u64 wire representation; do not
    // assume a JSON numeric seed rather than the engine's string protocol.
    let config: game_engine::GameConfig =
        serde_json::from_value(evidence["config"].clone()).unwrap();
    let expected_seed = 0x5eed_4944_u64
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    assert_eq!(config.seed, expected_seed);
    assert!(config.decks.iter().all(|deck| deck.len() == 30));
    let replay: game_engine::FullReplay =
        serde_json::from_value(evidence["replay"].clone()).unwrap();
    assert_eq!(replay.config, config);
    let restored = replay
        .replay(std::sync::Arc::new(
            game_content::classic_classes_v43().unwrap(),
        ))
        .unwrap();
    assert!(restored.outcome().is_none());
    assert_eq!(replay.steps.len(), 12);
}

#[test]
fn invalid_cli_inputs_never_pass_as_zero_tests() {
    for args in [
        vec!["soak", "0"],
        vec!["soak", "1001"],
        vec!["soak", "1", "9"],
        vec!["soak", "1", "5001"],
        vec!["soak", "not-a-number"],
        vec!["soak", "1", "10", "unknown"],
        vec!["soak", "1", "10", "v43", "extra"],
        vec!["matrix", "0"],
        vec!["matrix", "20001"],
        vec!["matrix", "bad"],
        vec!["matrix", "128", "classic-4944-slice-v1"],
        vec![
            "matrix",
            "128",
            "classic-4944-classes-v43",
            "18446744073709551615",
        ],
        vec!["matrix", "128", "classic-4944-classes-v43", "0", "extra"],
        vec!["matrix-paladin", "0"],
        vec!["matrix-paladin", "20001"],
        vec!["matrix-paladin", "bad"],
        vec!["matrix-paladin", "128", "classic-4944-classes-v43"],
        vec![
            "matrix-paladin",
            "128",
            "classic-4944-classes-v44",
            "0",
            "0",
        ],
        vec![
            "matrix-paladin",
            "128",
            "classic-4944-classes-v44",
            "0",
            "101",
        ],
        vec![
            "matrix-paladin",
            "128",
            "classic-4944-classes-v44",
            "18446744073709551615",
            "1",
        ],
        vec![
            "matrix-paladin",
            "128",
            "classic-4944-classes-v44",
            "0",
            "1",
            "extra",
        ],
        vec!["matrix-priest", "0"],
        vec!["matrix-priest", "20001"],
        vec!["matrix-priest", "bad"],
        vec!["matrix-priest", "128", "classic-4944-classes-v44"],
        vec!["matrix-priest", "128", "classic-4944-classes-v45", "0", "0"],
        vec![
            "matrix-priest",
            "128",
            "classic-4944-classes-v45",
            "0",
            "101",
        ],
        vec![
            "matrix-priest",
            "128",
            "classic-4944-classes-v45",
            "18446744073709551615",
            "1",
        ],
        vec![
            "matrix-priest",
            "128",
            "classic-4944-classes-v45",
            "0",
            "1",
            "extra",
        ],
        vec!["matrix", "128", "classic-4944-classes-v45"],
        vec!["matrix-paladin", "128", "classic-4944-classes-v45"],
        vec!["bench", "0"],
        vec!["unknown"],
    ] {
        assert!(!run(&args).status.success(), "unexpected success: {args:?}");
    }
}

#[test]
fn priest_cli_dispatches_to_exact_release_parser() {
    let output = run(&["matrix-priest", "128", "classic-4944-classes-v44"]);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("Priest matrix requires v45"), "{error}");
}
