use prep_core::error::ConfigIssueKind;
use prep_core::loader::{ProblemFilter, ProblemRegistry, collect_available_tags};
use prep_core::model::Category;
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
// FAILURE-FIRST TESTS: Tag validation & filtering edge cases
// ============================================================================

#[test]
fn fails_when_meta_contains_blank_tag() {
    let tmp = TempDir::new().unwrap();
    let prob = tmp.path().join("sql/001-blank-tag");
    fs::create_dir_all(&prob).unwrap();
    fs::write(
        prob.join("meta.toml"),
        r#"
id = "sql-910"
title = "Blank Tag"
category = "sql"
difficulty = "easy"
tags = ["joins", "  "]
"#,
    )
    .unwrap();
    fs::write(prob.join("prompt.md"), "# Prompt").unwrap();
    fs::write(prob.join("setup.sql"), "CREATE TABLE t (id INT);").unwrap();
    fs::write(prob.join("solution.sql"), "SELECT * FROM t;").unwrap();

    let registry = ProblemRegistry::with_defaults();
    let report = registry.load_all(tmp.path());
    assert!(report.issues.iter().any(|i| matches!(
        &i.kind,
        ConfigIssueKind::SchemaMismatch { detail } if detail.contains("tags")
    )));
}

#[test]
fn tag_filter_returns_empty_for_unknown_tag() {
    let registry = ProblemRegistry::with_defaults();
    let problems = registry
        .load_all(&repo_problems_dir())
        .into_result()
        .unwrap();

    let filter = ProblemFilter {
        tag: Some("nonexistent-tag-xyz".to_string()),
        ..Default::default()
    };
    assert!(filter.apply(&problems).is_empty());
}

// ============================================================================
// E2E TEST: Category-scoped tag discovery & filtering + repeatable artifact
// ============================================================================

#[test]
fn e2e_tag_discovery_and_filtering_across_categories() {
    let registry = ProblemRegistry::with_defaults();
    let problems = registry
        .load_all(&repo_problems_dir())
        .into_result()
        .unwrap();

    let dsa_tags = collect_available_tags(&problems, Some(Category::Dsa));
    assert!(dsa_tags.contains(&"sliding-window".to_string()));
    assert!(dsa_tags.contains(&"dfs".to_string()));

    let sql_tags = collect_available_tags(&problems, Some(Category::Sql));
    assert!(sql_tags.contains(&"joins".to_string()));
    assert!(sql_tags.contains(&"indexing".to_string()));

    // Case-insensitive tag filter
    let sw = ProblemFilter {
        category: Some(Category::Dsa),
        tag: Some("SLIDING-WINDOW".to_string()),
        ..Default::default()
    }
    .apply(&problems);
    assert_eq!(sw.len(), 1);
    assert_eq!(sw[0].meta.id, "dsa-004");

    let dfs = ProblemFilter {
        category: Some(Category::Dsa),
        tag: Some("dfs".to_string()),
        ..Default::default()
    }
    .apply(&problems);
    // The problem bank has grown since this test was written; assert that
    // dsa-005 is included and every returned problem carries the dfs tag.
    assert!(!dfs.is_empty());
    assert!(dfs.iter().any(|p| p.meta.id == "dsa-005"));
    assert!(
        dfs.iter()
            .all(|p| p.meta.tags.iter().any(|t| t.eq_ignore_ascii_case("dfs")))
    );

    let joins = ProblemFilter {
        category: Some(Category::Sql),
        tag: Some("joins".to_string()),
        ..Default::default()
    }
    .apply(&problems);
    assert!(joins.len() >= 2);

    // Emit verifiable, repeatable artifact
    let artifact_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/e2e_tags_report.json");
    if let Some(parent) = artifact_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let summary = serde_json::json!({
        "status": "PASS",
        "dsa_tags": dsa_tags,
        "sql_tags": sql_tags,
        "sliding_window_matches": sw.len(),
        "dfs_matches": dfs.len(),
        "joins_matches": joins.len(),
    });
    fs::write(
        &artifact_path,
        serde_json::to_string_pretty(&summary).unwrap(),
    )
    .unwrap();
    assert!(artifact_path.exists());
}
