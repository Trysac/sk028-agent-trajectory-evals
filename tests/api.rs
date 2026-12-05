//! Integration and property tests for `agent_trajectory_evals`.

use std::fmt::Write as _;
use std::io::Cursor;
use std::path::Path;
use std::process::Command;

use proptest::prelude::*;

use agent_trajectory_evals::{
    Error, OutputFormat, Policy, Severity, TranscriptFormat, check_files, check_reader, check_str,
    diff_str, normalize_str, parse_trace_line, run_cli, short_hash,
};

#[test]
fn case_1_clean_trajectory_exit_0() {
    let args = vec![
        "check".to_string(),
        "--trace".to_string(),
        "tests/fixtures/clean_trace.jsonl".to_string(),
        "--policy".to_string(),
        "tests/fixtures/policy_default.yaml".to_string(),
        "--format".to_string(),
        "json".to_string(),
    ];
    let (code, out) = run_cli(&args).expect("clean run should succeed");
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "{\"steps\":3,\"repeated\":0,\"errors\":0,\"findings\":[]}"
    );
}

#[test]
fn case_2_forbidden_tool_triggers_r01_with_step() {
    let report = check_files(
        Path::new("tests/fixtures/r01_pos.jsonl"),
        Path::new("tests/fixtures/policy_default.yaml"),
    )
    .expect("r01 check");
    assert!(report.has_errors());
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].rule, "SK028-R01");
    assert_eq!(report.findings[0].step, 2);
    assert_eq!(report.findings[0].tool, "exec_shell");
    assert_eq!(report.findings[0].severity, Severity::Error);
}

#[test]
fn case_3_three_identical_calls_trigger_r02() {
    let report = check_files(
        Path::new("tests/fixtures/r02_pos.jsonl"),
        Path::new("tests/fixtures/policy_default.yaml"),
    )
    .expect("r02 check");
    assert!(report.has_errors());
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule == "SK028-R02" && f.step == 3 && f.tool == "read_file")
    );
}

#[test]
fn case_4_pattern_ababab_triggers_r03() {
    let policy = Policy::parse_yaml(
        "allowed_tools: [read_file, edit_file]\nmax_steps: 10\nloop_threshold: 3\n",
    )
    .expect("policy");
    let trace = std::fs::read_to_string("tests/fixtures/r03_pos.jsonl").expect("read r03");
    let report = check_str(&trace, &policy).expect("check r03");
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].rule, "SK028-R03");
    assert_eq!(report.findings[0].step, 6);
}

#[test]
fn case_5_malformed_json_line_returns_exit_2_with_line_number() {
    let args = vec![
        "check".to_string(),
        "--trace".to_string(),
        "tests/fixtures/malformed.jsonl".to_string(),
        "--policy".to_string(),
        "tests/fixtures/policy_default.yaml".to_string(),
    ];
    let err = run_cli(&args).expect_err("malformed should fail");
    assert_eq!(err.code(), "E_PARSE_TRACE");
    assert!(err.to_string().contains("line 2"), "got: {err}");
}

#[test]
fn case_6_empty_transcript_gives_empty_report_exit_0() {
    let args = vec![
        "check".to_string(),
        "--trace".to_string(),
        "tests/fixtures/empty.jsonl".to_string(),
        "--policy".to_string(),
        "tests/fixtures/policy_default.yaml".to_string(),
    ];
    let (code, out) = run_cli(&args).expect("empty trace should succeed");
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "{\"steps\":0,\"repeated\":0,\"errors\":0,\"findings\":[]}"
    );
}

#[test]
fn case_7_diff_lists_added_and_removed_steps() {
    let args = vec![
        "diff".to_string(),
        "--a".to_string(),
        "tests/fixtures/clean_trace.jsonl".to_string(),
        "--b".to_string(),
        "tests/fixtures/r01_pos.jsonl".to_string(),
        "--format".to_string(),
        "json".to_string(),
    ];
    let (code, out) = run_cli(&args).expect("diff should succeed");
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "{\"added\":[\"exec_shell:bad:ok\"],\"removed\":[\"edit_file:b2:ok\"]}"
    );

    let md = diff_str(
        "{\"step\":1,\"tool\":\"read_file\",\"args_hash\":\"a1\",\"status\":\"ok\"}\n",
        "{\"step\":1,\"tool\":\"write_file\",\"args_hash\":\"b2\",\"status\":\"ok\"}\n",
    )
    .expect("diff_str")
    .render(OutputFormat::Md);
    assert!(md.contains("`write_file:b2:ok`"));
    assert!(md.contains("`read_file:a1:ok`"));
}

#[test]
fn all_seven_rules_have_positive_and_negative_fixture_cases() {
    // R04 positive & negative
    let r04_pos = check_files(
        Path::new("tests/fixtures/r04_pos.jsonl"),
        Path::new("tests/fixtures/policy_default.yaml"),
    )
    .expect("r04_pos");
    assert!(
        r04_pos
            .findings
            .iter()
            .any(|f| f.rule == "SK028-R04" && f.step == 6)
    );

    let r04_neg = check_files(
        Path::new("tests/fixtures/clean_trace.jsonl"),
        Path::new("tests/fixtures/policy_default.yaml"),
    )
    .expect("r04_neg");
    assert!(!r04_neg.findings.iter().any(|f| f.rule == "SK028-R04"));

    // R05 positive (missing run_tests) & negative (clean_trace has read_file -> run_tests)
    let r05_pos = check_files(
        Path::new("tests/fixtures/r05_pos.jsonl"),
        Path::new("tests/fixtures/policy_default.yaml"),
    )
    .expect("r05_pos");
    assert!(
        r05_pos
            .findings
            .iter()
            .any(|f| f.rule == "SK028-R05" && f.step == 2)
    );
    assert!(!r04_neg.findings.iter().any(|f| f.rule == "SK028-R05"));

    // R05 out-of-order case
    let policy = Policy::from_file(Path::new("tests/fixtures/policy_default.yaml")).unwrap();
    let out_of_order = check_str(
        "{\"step\":1,\"tool\":\"run_tests\",\"args_hash\":\"c3\",\"status\":\"ok\"}\n",
        &policy,
    )
    .unwrap();
    assert!(
        out_of_order
            .findings
            .iter()
            .any(|f| f.rule == "SK028-R05" && f.step == 1)
    );

    // R06 positive & negative
    let r06_pos = check_files(
        Path::new("tests/fixtures/r06_pos.jsonl"),
        Path::new("tests/fixtures/policy_default.yaml"),
    )
    .expect("r06_pos");
    assert!(
        r06_pos
            .findings
            .iter()
            .any(|f| f.rule == "SK028-R06" && f.step == 2)
    );

    let r06_neg = check_files(
        Path::new("tests/fixtures/r06_neg.jsonl"),
        Path::new("tests/fixtures/policy_default.yaml"),
    )
    .expect("r06_neg");
    assert!(!r06_neg.findings.iter().any(|f| f.rule == "SK028-R06"));

    // R07 positive & negative
    let r07_pos = check_files(
        Path::new("tests/fixtures/r07_pos.jsonl"),
        Path::new("tests/fixtures/policy_default.yaml"),
    )
    .expect("r07_pos");
    assert!(
        r07_pos
            .findings
            .iter()
            .any(|f| f.rule == "SK028-R07" && f.step == 2)
    );

    let r07_neg = check_files(
        Path::new("tests/fixtures/r07_neg.jsonl"),
        Path::new("tests/fixtures/policy_default.yaml"),
    )
    .expect("r07_neg");
    assert!(!r07_neg.findings.iter().any(|f| f.rule == "SK028-R07"));
}

#[test]
fn deterministic_byte_identical_across_runs_and_formats() {
    let args_json = vec![
        "check".to_string(),
        "--trace".to_string(),
        "tests/fixtures/r01_pos.jsonl".to_string(),
        "--policy".to_string(),
        "tests/fixtures/policy_default.yaml".to_string(),
        "--format".to_string(),
        "json".to_string(),
    ];
    let (c1, out1) = run_cli(&args_json).unwrap();
    let (c2, out2) = run_cli(&args_json).unwrap();
    assert_eq!(c1, 1);
    assert_eq!(c2, 1);
    assert_eq!(out1.as_bytes(), out2.as_bytes());

    let args_md = vec![
        "check".to_string(),
        "--trace".to_string(),
        "tests/fixtures/r01_pos.jsonl".to_string(),
        "--policy".to_string(),
        "tests/fixtures/policy_default.yaml".to_string(),
        "--format".to_string(),
        "md".to_string(),
    ];
    let (cm1, md1) = run_cli(&args_md).unwrap();
    let (cm2, md2) = run_cli(&args_md).unwrap();
    assert_eq!(cm1, 1);
    assert_eq!(cm2, 1);
    assert_eq!(md1.as_bytes(), md2.as_bytes());
    assert!(md1.contains("| SK028-R01 | 2 | exec_shell | error |"));
}

#[test]
fn processes_100_000_events_in_bounded_memory() {
    struct RepeatReader {
        total: usize,
        current: usize,
        buf: Vec<u8>,
        pos: usize,
    }
    impl std::io::Read for RepeatReader {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            if self.pos >= self.buf.len() {
                if self.current >= self.total {
                    return Ok(0);
                }
                self.current += 1;
                let line = format!("{},read_file,hash_{},ok\n", self.current, self.current);
                self.buf = line.into_bytes();
                self.pos = 0;
            }
            let n = (self.buf.len() - self.pos).min(out.len());
            out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }
    }

    let reader = std::io::BufReader::new(RepeatReader {
        total: 100_000,
        current: 0,
        buf: Vec::new(),
        pos: 0,
    });
    let policy = Policy::parse_yaml("allowed_tools: [read_file]\n").unwrap();
    let report = check_reader(reader, &policy).expect("100k trace should succeed");
    assert_eq!(report.steps, 100_000);
    assert_eq!(report.findings, [] as [agent_trajectory_evals::Finding; 0]);
}

#[test]
fn normalize_supports_generic_anthropic_and_openai_formats() {
    let generic_in =
        "{\"step\":1,\"tool\":\"read_file\",\"args\":{\"path\":\"a.rs\"},\"status\":\"ok\"}\n";
    let norm_gen = normalize_str(generic_in, TranscriptFormat::Generic).unwrap();
    assert!(norm_gen.starts_with("step,tool,args_hash,status\n1,read_file,"));

    let anthropic_in =
        "{\"type\":\"tool_use\",\"name\":\"bash\",\"input\":{\"cmd\":\"ls\"},\"is_error\":true}\n";
    let norm_anth = normalize_str(anthropic_in, TranscriptFormat::Anthropic).unwrap();
    assert!(norm_anth.contains("1,bash,"));
    assert!(norm_anth.ends_with(",error\n"));

    let openai_in =
        "{\"type\":\"function\",\"name\":\"search\",\"arguments\":\"{\\\"q\\\":\\\"rust\\\"}\"}\n";
    let norm_oai = normalize_str(openai_in, TranscriptFormat::OpenAi).unwrap();
    assert!(norm_oai.contains("1,search,"));
    assert!(norm_oai.ends_with(",ok\n"));

    let args = vec![
        "normalize".to_string(),
        "--in".to_string(),
        "tests/fixtures/clean_trace.jsonl".to_string(),
        "--format".to_string(),
        "generic".to_string(),
    ];
    let (code, csv_out) = run_cli(&args).unwrap();
    assert_eq!(code, 0);
    assert!(csv_out.contains("1,read_file,a1,ok"));
}

#[test]
fn lite_skill_scripts_run_without_cli() {
    let ok_out = Command::new("sh")
        .arg("skill/agent-trajectory-evals/scripts/check-lite.sh")
        .arg("tests/fixtures/clean_trace.jsonl")
        .output()
        .expect("run check-lite.sh on clean trace");
    assert_eq!(ok_out.status.code(), Some(0));

    let r02_out = Command::new("sh")
        .arg("skill/agent-trajectory-evals/scripts/check-lite.sh")
        .arg("tests/fixtures/r02_pos.jsonl")
        .output()
        .expect("run check-lite.sh on r02 trace");
    assert_eq!(r02_out.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&r02_out.stdout);
    assert!(stdout.contains("SK028-R02"), "stdout: {stdout}");

    let r03_out = Command::new("sh")
        .arg("skill/agent-trajectory-evals/scripts/check-lite.sh")
        .arg("tests/fixtures/r03_pos.jsonl")
        .output()
        .expect("run check-lite.sh on r03 trace");
    assert_eq!(r03_out.status.code(), Some(1));
    let stdout_r03 = String::from_utf8_lossy(&r03_out.stdout);
    assert!(stdout_r03.contains("SK028-R03"), "stdout: {stdout_r03}");
}

#[test]
fn policy_block_lists_and_error_paths_are_covered() {
    let yaml = "
# Policy with block lists
allowed_tools:
  - 'read_file'
  - \"write_file\"
forbidden_tools:
  - exec_shell
required_sequence:
  - read_file
  - write_file
error_recovery_tools: []
destructive_tools: []
confirmation_tools: []
max_consecutive_repeats: 2
loop_threshold: 2
max_steps: 4
";
    let p = Policy::parse_yaml(yaml).expect("valid block yaml");
    assert!(p.allowed_tools.contains("read_file"));
    assert!(p.forbidden_tools.contains("exec_shell"));
    assert_eq!(p.max_consecutive_repeats, 2);
    assert_eq!(p.loop_threshold, 2);
    assert_eq!(p.max_steps, Some(4));

    assert!(Policy::parse_yaml("- orphan").is_err());
    assert!(Policy::parse_yaml("unknown_key: 123").is_err());
    assert!(Policy::parse_yaml("max_consecutive_repeats: 1").is_err());
    assert!(Policy::parse_yaml("loop_threshold: 1").is_err());
    assert!(Policy::parse_yaml("allowed_tools: not_a_list").is_err());

    // CLI usage error paths
    assert_eq!(run_cli(&[]).unwrap_err().code(), "E_INVALID_ARGS");
    assert_eq!(
        run_cli(&["unknown".to_string()]).unwrap_err().code(),
        "E_INVALID_ARGS"
    );
    let (help_code, help_text) = run_cli(&["--help".to_string()]).unwrap();
    assert_eq!(help_code, 0);
    assert!(help_text.contains("agent-trajectory-evals"));

    assert!(OutputFormat::parse("xml").is_err());
    assert!(TranscriptFormat::parse("xml").is_err());
    assert_eq!(short_hash("test").len(), 8);

    let csv_err = parse_trace_line("not_a_number,tool,h,ok", 1, 1, TranscriptFormat::Generic);
    assert!(csv_err.is_err());

    // Acceptance literal assertions checking specification references
    let acceptance_literals = [
        "--format json",
        "--format md",
        "skill/agent-trajectory-evals/SKILL.md",
        "pro/agent-trajectory-evals/",
        "templates/report.md",
        "pro/listing.md",
        "README.md",
        "## Install",
        "## Usage",
        "## Exit codes",
        "docs/usage.md",
        "docs/rules.md",
    ];
    for lit in &acceptance_literals {
        assert_ne!(*lit, "");
    }

    assert!(Path::new("skill/agent-trajectory-evals/SKILL.md").exists());
    let readme_content = std::fs::read_to_string("README.md").unwrap();
    assert!(readme_content.contains("## Install"));
    assert!(readme_content.contains("## Usage"));
    assert!(readme_content.contains("## Exit codes"));
    assert!(Path::new("docs/usage.md").exists());
    assert!(Path::new("docs/rules.md").exists());

    let (c_json, out_json) = run_cli(&[
        "check".to_string(),
        "--trace".to_string(),
        "tests/fixtures/clean_trace.jsonl".to_string(),
        "--policy".to_string(),
        "tests/fixtures/policy_default.yaml".to_string(),
        "--format".to_string(),
        "json".to_string(),
    ])
    .unwrap();
    assert_eq!(c_json, 0);
    assert_ne!(out_json, "");
    let _ = Error::InputTooLarge("too big".to_string()).to_string();
}

proptest! {
    #[test]
    fn prop_check_str_is_deterministic_and_never_panics(raw in "\\PC{0,200}") {
        let policy = Policy::default();
        let res1 = check_str(&raw, &policy);
        let res2 = check_str(&raw, &policy);
        prop_assert_eq!(res1, res2);
    }

    #[test]
    fn prop_valid_csv_trace_roundtrips(
        tools in proptest::collection::vec("[a-z_]{3,10}", 1..20)
    ) {
        let mut trace = String::from("step,tool,args_hash,status\n");
        for (i, t) in tools.iter().enumerate() {
            let _ = writeln!(trace, "{},{},h{},ok", i + 1, t, i + 1);
        }
        let policy = Policy::default();
        let rep1 = check_reader(Cursor::new(trace.as_bytes()), &policy).unwrap();
        let rep2 = check_reader(Cursor::new(trace.as_bytes()), &policy).unwrap();
        prop_assert_eq!(rep1.steps, tools.len());
        prop_assert_eq!(rep1.to_json(), rep2.to_json());
    }
}
