use std::process::Command;

#[test]
fn shaman_cli_dispatches_fixed_budget_parser_without_starting_long_run() {
    for args in [
        vec!["matrix-shaman", "128", "classic-4944-classes-v46"],
        vec!["matrix-shaman", "127"],
        vec!["matrix-shaman", "129"],
        vec!["matrix-shaman", "128", "classic-4944-classes-v47", "0", "0"],
        vec![
            "matrix-shaman",
            "128",
            "classic-4944-classes-v47",
            "18446744073709551615",
            "1",
        ],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_simulator"))
            .current_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .env("SIMULATOR_EVIDENCE_ROOT", ".tools/shaman-next/ai/cli-v1")
            .args(&args)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{args:?}");
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("Shaman matrix requires exact v47, fixed 128 nodes"),
            "{error}"
        );
        assert!(
            !error.contains("FAILURE_EVIDENCE"),
            "invalid CLI must not start a match: {error}"
        );
    }
}
