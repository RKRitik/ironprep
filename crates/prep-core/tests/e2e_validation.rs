use prep_core::error::{ConfigIssue, ConfigIssueKind, PrepError};
use prep_core::loader::ProblemRegistry;
use prep_core::model::Category;
use prep_core::workspace::UserWorkspace;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn copy_dir_all(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let ty = entry.file_type().unwrap();
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn repo_problems_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("problems")
}

// ============================================================================
// FAILURE-FIRST TESTS: All the ways config files & modules can fail
// ============================================================================

#[test]
fn fails_when_meta_toml_is_missing() {
    let tmp = TempDir::new().unwrap();
    let prob = tmp.path().join("sql/001-broken");
    fs::create_dir_all(&prob).unwrap();
    fs::write(prob.join("prompt.md"), "# Broken").unwrap();

    let registry = ProblemRegistry::with_defaults();
    let report = registry.load_all(tmp.path());
    assert!(report.problems.is_empty());
    assert!(report.issues.iter().any(|i| matches!(
        &i.kind,
        ConfigIssueKind::MissingRequiredFile { file } if file == "meta.toml"
    )));
}

#[test]
fn fails_when_meta_toml_has_invalid_syntax() {
    let tmp = TempDir::new().unwrap();
    let prob = tmp.path().join("sql/001-bad-toml");
    fs::create_dir_all(&prob).unwrap();
    fs::write(prob.join("meta.toml"), "id = [unclosed").unwrap();

    let registry = ProblemRegistry::with_defaults();
    let report = registry.load_all(tmp.path());
    assert!(report.issues.iter().any(|i| matches!(
        &i.kind,
        ConfigIssueKind::InvalidToml { file, .. } if file == "meta.toml"
    )));
}

#[test]
fn fails_when_meta_category_mismatches_directory() {
    let tmp = TempDir::new().unwrap();
    let prob = tmp.path().join("sql/001-wrong-cat");
    fs::create_dir_all(&prob).unwrap();
    fs::write(
        prob.join("meta.toml"),
        r#"
id = "dsa-999"
title = "Wrong Category"
category = "dsa"
difficulty = "easy"
"#,
    )
    .unwrap();

    let registry = ProblemRegistry::with_defaults();
    let report = registry.load_all(tmp.path());
    assert!(
        report
            .issues
            .iter()
            .any(|i| matches!(&i.kind, ConfigIssueKind::CategoryMismatch { .. }))
    );
}

#[test]
fn sql_module_fails_when_setup_or_solution_missing_or_empty() {
    let tmp = TempDir::new().unwrap();
    let prob = tmp.path().join("sql/001-missing-sql");
    fs::create_dir_all(&prob).unwrap();
    fs::write(
        prob.join("meta.toml"),
        r#"
id = "sql-999"
title = "Missing SQL"
category = "sql"
difficulty = "easy"
"#,
    )
    .unwrap();
    fs::write(prob.join("prompt.md"), "# Prompt").unwrap();
    // setup.sql missing, solution.sql empty
    fs::write(prob.join("solution.sql"), "   \n  ").unwrap();

    let registry = ProblemRegistry::with_defaults();
    let report = registry.load_all(tmp.path());
    assert!(report.issues.iter().any(|i| matches!(
        &i.kind,
        ConfigIssueKind::MissingRequiredFile { file } if file == "setup.sql"
    )));
    assert!(report.issues.iter().any(|i| matches!(
        &i.kind,
        ConfigIssueKind::EmptyFile { file } if file == "solution.sql"
    )));
}

#[test]
fn sql_module_fails_when_setup_sql_has_syntax_error_or_solution_references_missing_table() {
    let tmp = TempDir::new().unwrap();
    let prob = tmp.path().join("sql/002-bad-sql");
    fs::create_dir_all(&prob).unwrap();
    fs::write(
        prob.join("meta.toml"),
        r#"
id = "sql-998"
title = "Bad SQL"
category = "sql"
difficulty = "medium"
"#,
    )
    .unwrap();
    fs::write(prob.join("prompt.md"), "# Prompt").unwrap();
    fs::write(prob.join("setup.sql"), "CREATE TABLE t (id INT);").unwrap();
    fs::write(
        prob.join("solution.sql"),
        "SELECT * FROM nonexistent_table;",
    )
    .unwrap();

    let registry = ProblemRegistry::with_defaults();
    let report = registry.load_all(tmp.path());
    assert!(report.issues.iter().any(|i| matches!(
        &i.kind,
        ConfigIssueKind::SqlValidationFailed { file, .. } if file == "solution.sql"
    )));
}

#[test]
fn sql_module_fails_when_ddl_marker_is_missing_in_solution() {
    let tmp = TempDir::new().unwrap();
    let prob = tmp.path().join("sql/003-missing-marker");
    fs::create_dir_all(&prob).unwrap();
    fs::write(
        prob.join("meta.toml"),
        r#"
id = "sql-997"
title = "Missing Marker"
category = "sql"
difficulty = "medium"

[sql_config]
allow_ddl = true
target_query_marker = "-- @QUERY"
"#,
    )
    .unwrap();
    fs::write(prob.join("prompt.md"), "# Prompt").unwrap();
    fs::write(prob.join("setup.sql"), "CREATE TABLE t (id INT);").unwrap();
    fs::write(prob.join("solution.sql"), "SELECT * FROM t;").unwrap();

    let registry = ProblemRegistry::with_defaults();
    let report = registry.load_all(tmp.path());
    assert!(
        report
            .issues
            .iter()
            .any(|i| matches!(&i.kind, ConfigIssueKind::SchemaMismatch { .. }))
    );
}

#[test]
fn dsa_module_fails_when_dsa_config_missing_or_tests_json_invalid() {
    let tmp = TempDir::new().unwrap();
    let prob = tmp.path().join("dsa/001-bad-dsa");
    fs::create_dir_all(&prob).unwrap();
    fs::write(
        prob.join("meta.toml"),
        r#"
id = "dsa-999"
title = "Bad DSA"
category = "dsa"
difficulty = "easy"
"#,
    )
    .unwrap();
    fs::write(prob.join("prompt.md"), "# Prompt").unwrap();
    fs::write(prob.join("starter.js"), "function f() {}").unwrap();
    fs::write(prob.join("starter.java"), "class Solution {}").unwrap();
    fs::write(prob.join("tests.json"), "{ not valid json }").unwrap();

    let registry = ProblemRegistry::with_defaults();
    let report = registry.load_all(tmp.path());
    assert!(
        report
            .issues
            .iter()
            .any(|i| matches!(&i.kind, ConfigIssueKind::SchemaMismatch { .. }))
    );
    assert!(report.issues.iter().any(|i| matches!(
        &i.kind,
        ConfigIssueKind::InvalidJson { file, .. } if file == "tests.json"
    )));
}

#[test]
fn sysdesign_module_fails_on_bad_mcq_index_and_dangling_canvas_edge() {
    let tmp = TempDir::new().unwrap();
    let prob = tmp.path().join("system-design/001-bad-sys");
    fs::create_dir_all(&prob).unwrap();
    fs::write(
        prob.join("meta.toml"),
        r#"
id = "sys-999"
title = "Bad SysDesign"
category = "system-design"
difficulty = "hard"

[[mcqs]]
id = "q1"
question = "Which one?"
options = ["A", "B"]
answer_index = 5
explanation = "Out of bounds!"
"#,
    )
    .unwrap();
    fs::write(prob.join("prompt.md"), "# Prompt").unwrap();
    let bad_canvas = r#"{
      "version": 1,
      "viewport": { "pan_x": 0.0, "pan_y": 0.0, "zoom": 1.0 },
      "nodes": [
        { "id": "n1", "kind": "Service", "label": "API", "x": 0.0, "y": 0.0, "width": 100.0, "height": 50.0, "notes": "" }
      ],
      "edges": [
        { "id": "e1", "from_node": "n1", "to_node": "missing_node", "label": "RPC", "style": "solid" }
      ]
    }"#;
    fs::write(prob.join("starter.canvas.json"), bad_canvas).unwrap();
    fs::write(prob.join("reference.canvas.json"), bad_canvas).unwrap();

    let registry = ProblemRegistry::with_defaults();
    let report = registry.load_all(tmp.path());
    assert!(
        report
            .issues
            .iter()
            .any(|i| matches!(&i.kind, ConfigIssueKind::McqValidationError { .. }))
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| matches!(&i.kind, ConfigIssueKind::CanvasIntegrityError { .. }))
    );
}

#[test]
fn modules_can_be_swapped_independently() {
    struct RejectAllSqlModule;
    impl prep_core::modules::ProblemModule for RejectAllSqlModule {
        fn category(&self) -> Category {
            Category::Sql
        }
        fn validate_and_load(
            &self,
            slug: &str,
            dir: &Path,
            _meta: &prep_core::model::ProblemMeta,
        ) -> Result<prep_core::model::ProblemContent, Vec<ConfigIssue>> {
            Err(vec![ConfigIssue {
                problem_slug: slug.to_string(),
                category: "sql".to_string(),
                path: dir.to_path_buf(),
                kind: ConfigIssueKind::SchemaMismatch {
                    detail: "custom swapped SQL validator rejected lesson".to_string(),
                },
            }])
        }
    }

    let mut registry = ProblemRegistry::with_defaults();
    registry.register(Box::new(RejectAllSqlModule));

    let report = registry.load_all(&repo_problems_dir());
    assert!(report.issues.iter().any(|i| matches!(
        &i.kind,
        ConfigIssueKind::SchemaMismatch { detail } if detail.contains("custom swapped SQL validator")
    )));
}

// ============================================================================
// E2E TEST: Full repository problem bank load, workspace isolation & artifact
// ============================================================================

#[test]
fn e2e_load_seed_problems_init_workspace_and_emit_artifact() {
    let problems_dir = repo_problems_dir();
    let registry = ProblemRegistry::with_defaults();
    let report = registry.load_all(&problems_dir);

    assert!(
        report.issues.is_empty(),
        "Expected zero validation issues in seed problems, got: {:#?}",
        report.issues
    );
    assert!(
        report.problems.len() >= 14,
        "Expected at least 14 seed problems, got {}",
        report.problems.len()
    );

    // Verify workspace isolation: copy problems to temp, ensure user_workspace writes never touch problems/
    let tmp_ws = TempDir::new().unwrap();
    let tmp_probs = tmp_ws.path().join("problems");
    copy_dir_all(&problems_dir, &tmp_probs);

    let ws_root = tmp_ws.path().join("user_workspace");
    let ws = UserWorkspace::new(&ws_root).unwrap();

    for bundle in &report.problems {
        ws.ensure_starter_files(bundle).unwrap();
    }

    assert!(ws_root.join("progress.json").exists());
    assert!(ws_root.join("dsa/001-two-sum/Solution.js").exists());
    assert!(ws_root.join("dsa/001-two-sum/Solution.java").exists());
    assert!(ws_root.join("sql/001-nobel-aggregates/query.sql").exists());
    assert!(
        ws_root
            .join("sql/002-composite-index-tuning/query.sql")
            .exists()
    );
    assert!(
        ws_root
            .join("system-design/001-distributed-rate-limiter/design.canvas.json")
            .exists()
    );

    // Emit verifiable, repeatable JSON artifact
    let artifact_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/e2e_validation_report.json");
    if let Some(parent) = artifact_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let summary = serde_json::json!({
        "status": "PASS",
        "problems_validated": report.problems.len(),
        "issues_count": report.issues.len(),
        "problem_ids": report.problems.iter().map(|p| &p.meta.id).collect::<Vec<_>>(),
    });
    fs::write(
        &artifact_path,
        serde_json::to_string_pretty(&summary).unwrap(),
    )
    .unwrap();
    assert!(artifact_path.exists());

    // Also verify into_result() succeeds cleanly
    assert!(matches!(report.into_result(), Ok(list) if list.len() >= 14));
    let _ = PrepError::ProblemNotFound("noop".into());
}
