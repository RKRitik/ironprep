use prep_core::loader::ProblemRegistry;
use prep_core::model::{Category, ProblemBundle, ProblemContent};
use prep_core::runner_dsa::{
    DsaLanguage, JsBackend, generate_java_harness, run_java_problem, run_js_problem,
};
use prep_core::workspace::{UserWorkspace, WorkspaceWatcher};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use tempfile::TempDir;

fn repo_problems_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("problems")
}

fn load_dsa_problem(slug: &str) -> ProblemBundle {
    let registry = ProblemRegistry::with_defaults();
    let problems = registry
        .load_all(&repo_problems_dir())
        .into_result()
        .unwrap();
    problems
        .into_iter()
        .find(|p| p.meta.category == Category::Dsa && p.slug == slug)
        .unwrap_or_else(|| panic!("missing DSA problem {slug}"))
}

// ============================================================================
// FAILURE-FIRST TESTS: JS & Java execution failure modes
// ============================================================================

#[test]
fn js_runner_reports_syntax_error_cleanly() {
    let bundle = load_dsa_problem("001-two-sum");
    let broken = "function twoSum(nums, target) { return [; }";
    let report = run_js_problem(&bundle, broken, JsBackend::Boa);
    assert!(!report.all_passed);
    assert!(
        report.compile_error.is_some(),
        "expected compile/syntax error, got: {report:?}"
    );
}

#[test]
fn js_runner_reports_missing_entry_function() {
    let bundle = load_dsa_problem("001-two-sum");
    let missing_fn = "function wrongName(nums, target) { return [0, 1]; }";
    let report = run_js_problem(&bundle, missing_fn, JsBackend::Boa);
    assert!(!report.all_passed);
    assert!(
        report
            .compile_error
            .as_deref()
            .unwrap_or("")
            .contains("twoSum"),
        "expected missing entry function error mentioning twoSum, got: {report:?}"
    );
}

#[test]
fn js_runner_reports_wrong_answer_and_captures_stdout() {
    let bundle = load_dsa_problem("001-two-sum");
    let wrong_impl = r#"
function twoSum(nums, target) {
    console.log("checking", target);
    return [99, 99];
}
"#;
    let expected_count = match &bundle.content {
        ProblemContent::Dsa { tests, .. } => tests.len(),
        _ => panic!("expected DSA problem"),
    };
    let report = run_js_problem(&bundle, wrong_impl, JsBackend::Boa);
    assert!(!report.all_passed);
    assert_eq!(report.passed_count, 0);
    assert_eq!(report.total_count, expected_count);
    assert!(report.cases[0].stdout.contains("checking 9"));
    assert_eq!(report.cases[0].actual_json.as_deref(), Some("[99,99]"));
}

#[test]
fn js_runner_catches_runtime_throw_per_case() {
    let bundle = load_dsa_problem("001-two-sum");
    let throwing = r#"
function twoSum(nums, target) {
    throw new Error("boom in test");
}
"#;
    let report = run_js_problem(&bundle, throwing, JsBackend::Boa);
    assert!(!report.all_passed);
    assert!(
        report.cases[0]
            .error
            .as_deref()
            .unwrap_or("")
            .contains("boom in test")
    );
}

#[test]
fn java_harness_generation_handles_array_and_matrix_signatures() {
    let two_sum = load_dsa_problem("001-two-sum");
    let harness = generate_java_harness(&two_sum).unwrap();
    assert!(harness.contains("class Harness"));
    assert!(harness.contains("sol.twoSum"));
    assert!(harness.contains("System.nanoTime()"));

    let merge = load_dsa_problem("003-merge-intervals");
    let harness_merge = generate_java_harness(&merge).unwrap();
    assert!(harness_merge.contains("sol.merge"));
}

#[test]
fn java_runner_handles_missing_toolchain_or_compile_error_gracefully() {
    let bundle = load_dsa_problem("001-two-sum");
    let broken_java = "class Solution { public int[] twoSum(int[] nums, int target) { broken } }";
    let report = run_java_problem(&bundle, broken_java);
    assert!(!report.all_passed);
    assert!(
        report.compile_error.is_some(),
        "expected either missing toolchain or javac compile error, got: {report:?}"
    );
}

// ============================================================================
// E2E TEST: Boa + Node parity, workspace watcher & repeatable artifact
// ============================================================================

#[test]
fn e2e_dsa_runner_passes_boa_node_and_watches_workspace() {
    let two_sum = load_dsa_problem("001-two-sum");
    let valid_two_sum = r#"
function twoSum(nums, target) {
    const seen = new Map();
    for (let i = 0; i < nums.length; i++) {
        const need = target - nums[i];
        if (seen.has(need)) return [seen.get(need), i];
        seen.set(nums[i], i);
    }
    return [];
}
"#;

    let boa_report = run_js_problem(&two_sum, valid_two_sum, JsBackend::Boa);
    assert!(
        boa_report.all_passed,
        "expected Boa twoSum to pass, got: {boa_report:#?}"
    );
    assert!(boa_report.total_count >= 7);
    assert_eq!(boa_report.passed_count, boa_report.total_count);

    // Ensure Math.abs complement bug fails edge cases (element > target & negatives)
    let abs_bug_two_sum = r#"
function twoSum(nums, target) {
    const hash = {};
    for (let i = 0; i < nums.length; i++) {
        const rem = Math.abs(target - nums[i]);
        if (hash[rem] != null) return [hash[rem], i];
        hash[nums[i]] = i;
    }
}
"#;
    let abs_bug_report = run_js_problem(&two_sum, abs_bug_two_sum, JsBackend::Boa);
    assert!(
        !abs_bug_report.all_passed,
        "expected Math.abs complement bug to fail edge-case tests"
    );

    // Also test Node.js fallback if `node` is installed on this machine
    let node_report = run_js_problem(&two_sum, valid_two_sum, JsBackend::Node);
    if node_report.compile_error.is_none() {
        assert!(
            node_report.all_passed,
            "expected Node twoSum to pass, got: {node_report:#?}"
        );
    }

    // Test Merge Intervals with Boa
    let merge = load_dsa_problem("003-merge-intervals");
    let valid_merge = r#"
function merge(intervals) {
    if (intervals.length === 0) return [];
    intervals.sort((a, b) => a[0] - b[0]);
    const out = [intervals[0].slice()];
    for (let i = 1; i < intervals.length; i++) {
        const last = out[out.length - 1];
        if (intervals[i][0] <= last[1]) {
            last[1] = Math.max(last[1], intervals[i][1]);
        } else {
            out.push(intervals[i].slice());
        }
    }
    return out;
}
"#;
    let merge_report = run_js_problem(&merge, valid_merge, JsBackend::Boa);
    assert!(
        merge_report.all_passed,
        "expected Boa merge intervals to pass, got: {merge_report:#?}"
    );

    // Verify UserWorkspace DSA file helpers + WorkspaceWatcher
    let tmp = TempDir::new().unwrap();
    let ws = UserWorkspace::new(tmp.path()).unwrap();
    ws.ensure_starter_files(&two_sum).unwrap();
    let js_path = ws.dsa_file_path(&two_sum.slug, DsaLanguage::JavaScript);
    assert!(js_path.exists());

    let watcher = WorkspaceWatcher::watch(ws.root()).unwrap();
    fs::write(&js_path, valid_two_sum).unwrap();
    let changed = watcher.recv_timeout(Duration::from_secs(2));
    assert!(
        changed.is_some(),
        "expected notify watcher to detect Solution.js save"
    );

    // Reset to starter restores original starter.js
    ws.reset_dsa_file(&two_sum, DsaLanguage::JavaScript)
        .unwrap();
    let reset_content = fs::read_to_string(&js_path).unwrap();
    assert!(!reset_content.contains("new Map()"));

    // Emit verifiable, repeatable artifact
    let artifact_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/e2e_dsa_report.json");
    if let Some(parent) = artifact_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let summary = serde_json::json!({
        "status": "PASS",
        "two_sum_boa_passed": boa_report.all_passed,
        "two_sum_node_available": node_report.compile_error.is_none(),
        "merge_intervals_boa_passed": merge_report.all_passed,
        "watcher_detected_save": changed.is_some(),
    });
    fs::write(
        &artifact_path,
        serde_json::to_string_pretty(&summary).unwrap(),
    )
    .unwrap();
    assert!(artifact_path.exists());
}
