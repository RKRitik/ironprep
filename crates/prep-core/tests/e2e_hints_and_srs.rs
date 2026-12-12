use prep_core::error::{ConfigIssueKind, PrepError};
use prep_core::loader::ProblemRegistry;
use prep_core::spaced_repetition::{
    SolvedRecord, fibonacci_interval_days, format_epoch_date, is_due_for_review,
    next_review_epoch_secs,
};
use prep_core::workspace::UserWorkspace;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

const DAY_SECS: u64 = 86_400;

fn repo_problems_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("problems")
}

// ============================================================================
// FAILURE-FIRST TESTS: Hints, Pseudocode & Fibonacci SRS failure modes
// ============================================================================

#[test]
fn fails_when_hint_is_blank_or_pseudocode_md_is_empty() {
    let tmp = TempDir::new().unwrap();
    let prob = tmp.path().join("sql/001-bad-hints");
    fs::create_dir_all(&prob).unwrap();
    fs::write(
        prob.join("meta.toml"),
        r#"
id = "sql-901"
title = "Bad Hints"
category = "sql"
difficulty = "easy"
hints = ["Valid hint", "   "]
"#,
    )
    .unwrap();
    fs::write(prob.join("prompt.md"), "# Prompt").unwrap();
    fs::write(prob.join("setup.sql"), "CREATE TABLE t (id INT);").unwrap();
    fs::write(prob.join("solution.sql"), "SELECT * FROM t;").unwrap();
    fs::write(prob.join("pseudocode.md"), "   \n ").unwrap();

    let registry = ProblemRegistry::with_defaults();
    let report = registry.load_all(tmp.path());
    assert!(report.issues.iter().any(|i| matches!(
        &i.kind,
        ConfigIssueKind::SchemaMismatch { detail } if detail.contains("hints")
    )));
    assert!(report.issues.iter().any(|i| matches!(
        &i.kind,
        ConfigIssueKind::EmptyFile { file } if file == "pseudocode.md"
    )));
}

#[test]
fn mark_reviewed_fails_when_problem_is_not_solved() {
    let tmp = TempDir::new().unwrap();
    let ws = UserWorkspace::new(tmp.path()).unwrap();
    let err = ws.mark_reviewed("dsa-001", 1_700_000_000).unwrap_err();
    assert!(
        matches!(err, PrepError::ProblemNotFound(_)),
        "expected ProblemNotFound for unsolved problem, got: {err:?}"
    );
}

#[test]
fn legacy_progress_json_without_records_loads_cleanly() {
    let tmp = TempDir::new().unwrap();
    let ws = UserWorkspace::new(tmp.path()).unwrap();
    fs::write(
        tmp.path().join("progress.json"),
        r#"{ "solved": { "dsa-001": true } }"#,
    )
    .unwrap();

    let state = ws.load_progress().unwrap();
    assert_eq!(state.solved.get("dsa-001"), Some(&true));
    assert!(state.records.is_empty());
}

#[test]
fn fibonacci_intervals_and_due_checks_match_expected_schedule() {
    assert_eq!(fibonacci_interval_days(0), 1);
    assert_eq!(fibonacci_interval_days(1), 2);
    assert_eq!(fibonacci_interval_days(2), 3);
    assert_eq!(fibonacci_interval_days(3), 5);
    assert_eq!(fibonacci_interval_days(4), 8);
    assert_eq!(fibonacci_interval_days(5), 13);
    assert_eq!(fibonacci_interval_days(99), 89);

    let t0 = 1_700_000_000;
    let rec = SolvedRecord {
        solved_at_epoch_secs: t0,
        review_count: 0,
        last_reviewed_at_epoch_secs: None,
    };
    assert_eq!(next_review_epoch_secs(&rec), t0 + DAY_SECS);
    assert!(!is_due_for_review(&rec, t0 + DAY_SECS - 1));
    assert!(is_due_for_review(&rec, t0 + DAY_SECS));

    // Verify civil date formatting (2023-11-14 for 1_700_000_000)
    assert_eq!(format_epoch_date(1_700_000_000), "2023-11-14");
}

// ============================================================================
// E2E TEST: Hints, Pseudocode & Fibonacci Spaced-Repetition Refresher
// ============================================================================

#[test]
fn e2e_hints_pseudocode_and_fibonacci_refresher_flow() {
    let registry = ProblemRegistry::with_defaults();
    let problems = registry
        .load_all(&repo_problems_dir())
        .into_result()
        .unwrap();

    let two_sum = problems.iter().find(|p| p.meta.id == "dsa-001").unwrap();
    assert!(
        !two_sum.meta.hints.is_empty(),
        "expected seeded hints on dsa-001"
    );
    assert!(
        two_sum.pseudocode.is_some(),
        "expected seeded pseudocode on dsa-001"
    );

    let tmp = TempDir::new().unwrap();
    let ws = UserWorkspace::new(tmp.path()).unwrap();

    let t0 = 1_765_500_000;
    ws.mark_solved_at("dsa-001", true, t0).unwrap();

    // Immediately after solving: not due yet (1 day Fibonacci interval)
    let due_now = ws.due_problems(&problems, t0).unwrap();
    assert!(due_now.is_empty());

    // After 1 day: due!
    let t1 = t0 + DAY_SECS;
    let due_day1 = ws.due_problems(&problems, t1).unwrap();
    assert_eq!(due_day1.len(), 1);
    assert_eq!(due_day1[0].problem_id, "dsa-001");
    assert_eq!(due_day1[0].review_count, 0);

    // Mark reviewed -> advances to review_count = 1 (next interval = 2 days)
    let updated = ws.mark_reviewed("dsa-001", t1).unwrap();
    assert_eq!(updated.records["dsa-001"].review_count, 1);
    assert!(
        ws.due_problems(&problems, t1 + DAY_SECS)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        ws.due_problems(&problems, t1 + 2 * DAY_SECS).unwrap().len(),
        1
    );

    // Emit verifiable, repeatable artifact
    let artifact_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/e2e_hints_srs_report.json");
    if let Some(parent) = artifact_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let summary = serde_json::json!({
        "status": "PASS",
        "two_sum_hints_count": two_sum.meta.hints.len(),
        "two_sum_has_pseudocode": two_sum.pseudocode.is_some(),
        "first_due_interval_days": fibonacci_interval_days(0),
        "second_due_interval_days": fibonacci_interval_days(1),
        "reviewed_count": updated.records["dsa-001"].review_count,
    });
    fs::write(
        &artifact_path,
        serde_json::to_string_pretty(&summary).unwrap(),
    )
    .unwrap();
    assert!(artifact_path.exists());
}
