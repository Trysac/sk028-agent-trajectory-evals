//! Argument and I/O error paths of each CLI subcommand.

use agent_trajectory_evals::run_cli;

const TRACE: &str = "tests/fixtures/clean_trace.jsonl";
const OTHER_TRACE: &str = "tests/fixtures/r01_pos.jsonl";
const POLICY: &str = "tests/fixtures/policy_default.yaml";
const MISSING: &str = "tests/fixtures/does-not-exist.jsonl";

fn fails(args: &[&str]) -> bool {
    let owned: Vec<String> = args.iter().map(ToString::to_string).collect();
    run_cli(&owned).is_err()
}

#[test]
fn normalize_rejects_bad_arguments() {
    assert!(fails(&["normalize", "--in"]));
    assert!(fails(&["normalize", "--in", TRACE, "--format"]));
    assert!(fails(&["normalize", "--in", TRACE, "--format", "xml"]));
    assert!(fails(&["normalize", "--in", TRACE, "--bogus"]));
    assert!(fails(&["normalize", "--format", "generic"]));
    assert!(fails(&["normalize", "--in", MISSING]));
}

#[test]
fn check_rejects_bad_arguments() {
    assert!(fails(&["check", "--trace"]));
    assert!(fails(&["check", "--trace", TRACE, "--policy"]));
    assert!(fails(&[
        "check", "--trace", TRACE, "--policy", POLICY, "--format"
    ]));
    assert!(fails(&[
        "check", "--trace", TRACE, "--policy", POLICY, "--format", "xml"
    ]));
    assert!(fails(&[
        "check", "--trace", TRACE, "--policy", POLICY, "--bogus"
    ]));
    assert!(fails(&["check", "--policy", POLICY]));
    assert!(fails(&["check", "--trace", TRACE]));
    assert!(fails(&["check", "--trace", TRACE, "--policy", MISSING]));
}

#[test]
fn diff_rejects_bad_arguments_and_unreadable_inputs() {
    assert!(fails(&["diff", "--a"]));
    assert!(fails(&["diff", "--a", TRACE, "--b"]));
    assert!(fails(&[
        "diff",
        "--a",
        TRACE,
        "--b",
        OTHER_TRACE,
        "--format"
    ]));
    assert!(fails(&[
        "diff",
        "--a",
        TRACE,
        "--b",
        OTHER_TRACE,
        "--format",
        "xml"
    ]));
    assert!(fails(&[
        "diff",
        "--a",
        TRACE,
        "--b",
        OTHER_TRACE,
        "--bogus"
    ]));
    assert!(fails(&["diff", "--a", TRACE]));
    assert!(fails(&["diff", "--b", OTHER_TRACE]));
    assert!(fails(&["diff", "--a", MISSING, "--b", OTHER_TRACE]));
    assert!(fails(&["diff", "--a", TRACE, "--b", MISSING]));
}

#[test]
fn unknown_subcommand_is_rejected() {
    assert!(fails(&["bogus-subcommand"]));
}

#[test]
fn diff_renders_markdown_report() {
    let args = ["diff", "--a", TRACE, "--b", OTHER_TRACE, "--format", "md"];
    let owned: Vec<String> = args.iter().map(ToString::to_string).collect();
    let result = run_cli(&owned);
    let (code, out) = result.expect("markdown diff should succeed");
    assert_eq!(code, 0);
    assert_ne!(out, String::new());
}

#[test]
fn check_with_missing_policy_file_reports_io_error() {
    let owned: Vec<String> = ["check", "--trace", TRACE, "--policy", MISSING]
        .iter()
        .map(ToString::to_string)
        .collect();
    let result = run_cli(&owned);
    assert!(result.is_err());
}
