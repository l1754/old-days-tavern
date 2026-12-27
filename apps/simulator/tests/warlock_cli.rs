use std::process::Command;

#[test]
fn warlock_cli_dispatches_fixed_budget_parser_without_starting_long_run() {
    for args in [
        vec!["matrix-warlock", "128", "classic-4944-classes-v45"],
        vec!["matrix-warlock", "127"],
        vec!["matrix-warlock", "129"],
        vec![
            "matrix-warlock",
            "128",
            "classic-4944-classes-v46",
            "0",
            "0",
        ],
        vec![
            "matrix-warlock",
            "128",
            "classic-4944-classes-v46",
            "18446744073709551615",
            "1",
        ],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_simulator"))
            .current_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .env(
                "SIMULATOR_EVIDENCE_ROOT",
                ".tools/warlock-next/simulator/cli-v1",
            )
            .args(&args)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{args:?}");
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("Warlock matrix requires exact v46, fixed 128 nodes"),
            "{error}"
        );
        assert!(
            !error.contains("FAILURE_EVIDENCE"),
            "invalid CLI must not start a match: {error}"
        );
    }
}
