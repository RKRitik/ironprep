use prep_core::error::PrepError;
use prep_core::loader::{ProblemFilter, ProblemRegistry};
use prep_core::model::{Category, Difficulty};
use prep_core::workspace::UserWorkspace;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

fn repo_problems_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("problems")
}

// ============================================================================
// FAILURE-FIRST TESTS: Progress persistence & filtering failure modes
// ============================================================================

#[test]
fn load_progress_fails_cleanly_on_corrupt_json() {
    let tmp = TempDir::new().unwrap();
    let ws = UserWorkspace::new(tmp.path()).unwrap();
    fs::write(tmp.path().join("progress.json"), "{ not valid json").unwrap();

    let err = ws.load_progress().unwrap_err();
    assert!(
        matches!(err, PrepError::Io(_)),
        "expected Io(InvalidData) on corrupt progress.json, got: {err:?}"
    );
}

#[test]
fn filter_returns_empty_when_query_matches_nothing() {
    let registry = ProblemRegistry::with_defaults();
    let problems = registry
        .load_all(&repo_problems_dir())
        .into_result()
        .unwrap();

    let filter = ProblemFilter {
        search_query: "nonexistent-xyz-999".to_string(),
        ..Default::default()
    };
    let matched = filter.apply(&problems);
    assert!(matched.is_empty());
}

// ============================================================================
// E2E TEST: Problem browser filtering, progress persistence & artifact
// ============================================================================

#[test]
fn e2e_problem_browser_filter_and_progress_persistence() {
    let registry = ProblemRegistry::with_defaults();
    let problems = registry
        .load_all(&repo_problems_dir())
        .into_result()
        .unwrap();
    assert!(problems.len() >= 14);

    // 1. Category filter
    let sql_only = ProblemFilter {
        category: Some(Category::Sql),
        ..Default::default()
    }
    .apply(&problems);
    assert!(sql_only.len() >= 8);

    // 2. Search + difficulty filter
    let medium_index = ProblemFilter {
        search_query: "covering".to_string(),
        category: Some(Category::Sql),
        difficulty: Some(Difficulty::Medium),
        ..Default::default()
    }
    .apply(&problems);
    assert_eq!(medium_index.len(), 1);
    assert_eq!(medium_index[0].meta.id, "sql-002");

    // 3. Progress persistence across UserWorkspace reloads
    let tmp = TempDir::new().unwrap();
    let ws = UserWorkspace::new(tmp.path()).unwrap();
    assert!(!ws.is_solved("sql-002").unwrap());

    ws.mark_solved("sql-002", true).unwrap();
    ws.mark_solved("dsa-001", true).unwrap();

    let ws_reloaded = UserWorkspace::new(tmp.path()).unwrap();
    let progress = ws_reloaded.load_progress().unwrap();
    assert_eq!(progress.solved.get("sql-002"), Some(&true));
    assert_eq!(progress.solved.get("dsa-001"), Some(&true));
    assert!(!ws_reloaded.is_solved("sys-001").unwrap());

    // Emit verifiable, repeatable artifact
    let artifact_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/e2e_milestone2_report.json");
    if let Some(parent) = artifact_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let summary = serde_json::json!({
        "status": "PASS",
        "total_problems": problems.len(),
        "sql_filtered_count": sql_only.len(),
        "search_match_id": medium_index[0].meta.id,
        "solved_persisted": progress.solved,
    });
    fs::write(
        &artifact_path,
        serde_json::to_string_pretty(&summary).unwrap(),
    )
    .unwrap();
    assert!(artifact_path.exists());
}
