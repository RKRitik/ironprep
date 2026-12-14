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

// ============================================================================
// E2E TEST: Tree problems pass canonical solutions on both JS and Java runners
// ============================================================================

#[test]
fn e2e_tree_problems_pass_reference_solutions() {
    let tree_class = r#"
class TreeNode {
    int val;
    TreeNode left;
    TreeNode right;
    TreeNode() {}
    TreeNode(int val) { this.val = val; }
    TreeNode(int val, TreeNode left, TreeNode right) {
        this.val = val;
        this.left = left;
        this.right = right;
    }
}
"#;

    let cases: Vec<(&str, &str, String)> = vec![
        (
            "006-invert-binary-tree",
            r#"
function invertTree(root) {
    if (!root) return null;
    const t = root.left;
    root.left = root.right;
    root.right = t;
    invertTree(root.left);
    invertTree(root.right);
    return root;
}
"#,
            format!(
                "{tree_class}
class Solution {{
    public TreeNode invertTree(TreeNode root) {{
        if (root == null) return null;
        TreeNode t = root.left;
        root.left = root.right;
        root.right = t;
        invertTree(root.left);
        invertTree(root.right);
        return root;
    }}
}}
"
            ),
        ),
        (
            "007-maximum-depth-of-binary-tree",
            r#"
function maxDepth(root) {
    if (!root) return 0;
    return 1 + Math.max(maxDepth(root.left), maxDepth(root.right));
}
"#,
            format!(
                "{tree_class}
class Solution {{
    public int maxDepth(TreeNode root) {{
        if (root == null) return 0;
        return 1 + Math.max(maxDepth(root.left), maxDepth(root.right));
    }}
}}
"
            ),
        ),
        (
            "008-validate-binary-search-tree",
            r#"
function isValidBST(root) {
    function check(node, low, high) {
        if (!node) return true;
        if (node.val <= low || node.val >= high) return false;
        return check(node.left, low, node.val) && check(node.right, node.val, high);
    }
    return check(root, -Infinity, Infinity);
}
"#,
            format!(
                "{tree_class}
class Solution {{
    public boolean isValidBST(TreeNode root) {{
        return check(root, Long.MIN_VALUE, Long.MAX_VALUE);
    }}
    private boolean check(TreeNode node, long low, long high) {{
        if (node == null) return true;
        if (node.val <= low || node.val >= high) return false;
        return check(node.left, low, node.val) && check(node.right, node.val, high);
    }}
}}
"
            ),
        ),
        (
            "009-binary-tree-level-order-traversal",
            r#"
function levelOrder(root) {
    if (!root) return [];
    const res = [];
    const q = [root];
    while (q.length) {
        const sz = q.length;
        const level = [];
        for (let i = 0; i < sz; i++) {
            const n = q.shift();
            level.push(n.val);
            if (n.left) q.push(n.left);
            if (n.right) q.push(n.right);
        }
        res.push(level);
    }
    return res;
}
"#,
            format!(
                "import java.util.*;{tree_class}
class Solution {{
    public int[][] levelOrder(TreeNode root) {{
        if (root == null) return new int[0][0];
        java.util.List<java.util.List<Integer>> res = new java.util.ArrayList<>();
        java.util.Queue<TreeNode> q = new java.util.ArrayDeque<>();
        q.offer(root);
        while (!q.isEmpty()) {{
            int sz = q.size();
            java.util.List<Integer> level = new java.util.ArrayList<>();
            for (int i = 0; i < sz; i++) {{
                TreeNode n = q.poll();
                level.add(n.val);
                if (n.left != null) q.offer(n.left);
                if (n.right != null) q.offer(n.right);
            }}
            res.add(level);
        }}
        int[][] out = new int[res.size()][];
        for (int i = 0; i < res.size(); i++) {{
            out[i] = new int[res.get(i).size()];
            for (int j = 0; j < res.get(i).size(); j++) out[i][j] = res.get(i).get(j);
        }}
        return out;
    }}
}}
"
            ),
        ),
        (
            "010-kth-smallest-in-bst",
            r#"
function kthSmallest(root, k) {
    let count = 0, result = -1;
    function inorder(node) {
        if (!node || result !== -1) return;
        inorder(node.left);
        count++;
        if (count === k) { result = node.val; return; }
        inorder(node.right);
    }
    inorder(root);
    return result;
}
"#,
            format!(
                "{tree_class}
class Solution {{
    private int count = 0;
    private int result = -1;
    public int kthSmallest(TreeNode root, int k) {{
        count = 0; result = -1;
        inorder(root, k);
        return result;
    }}
    private void inorder(TreeNode node, int k) {{
        if (node == null || result != -1) return;
        inorder(node.left, k);
        count++;
        if (count == k) {{ result = node.val; return; }}
        inorder(node.right, k);
    }}
}}
"
            ),
        ),
        (
            "011-lowest-common-ancestor",
            r#"
function lowestCommonAncestor(root, p, q) {
    if (!root) return null;
    if (root.val === p.val || root.val === q.val) return root;
    const left = lowestCommonAncestor(root.left, p, q);
    const right = lowestCommonAncestor(root.right, p, q);
    if (left && right) return root;
    return left || right;
}
"#,
            format!(
                "{tree_class}
class Solution {{
    public TreeNode lowestCommonAncestor(TreeNode root, TreeNode p, TreeNode q) {{
        if (root == null) return null;
        if (root.val == p.val || root.val == q.val) return root;
        TreeNode left = lowestCommonAncestor(root.left, p, q);
        TreeNode right = lowestCommonAncestor(root.right, p, q);
        if (left != null && right != null) return root;
        return left != null ? left : right;
    }}
}}
"
            ),
        ),
        (
            "012-diameter-of-binary-tree",
            r#"
function diameterOfBinaryTree(root) {
    let diameter = 0;
    function height(node) {
        if (!node) return 0;
        const lh = height(node.left);
        const rh = height(node.right);
        diameter = Math.max(diameter, lh + rh);
        return 1 + Math.max(lh, rh);
    }
    height(root);
    return diameter;
}
"#,
            format!(
                "{tree_class}
class Solution {{
    private int diameter = 0;
    public int diameterOfBinaryTree(TreeNode root) {{
        diameter = 0;
        height(root);
        return diameter;
    }}
    private int height(TreeNode node) {{
        if (node == null) return 0;
        int lh = height(node.left);
        int rh = height(node.right);
        diameter = Math.max(diameter, lh + rh);
        return 1 + Math.max(lh, rh);
    }}
}}
"
            ),
        ),
    ];

    let mut java_available = true;
    let mut results = serde_json::Map::new();

    for (slug, js_solution, java_solution) in &cases {
        let bundle = load_dsa_problem(slug);

        let js_report = run_js_problem(&bundle, js_solution, JsBackend::Boa);
        assert!(
            js_report.all_passed,
            "expected JS (Boa) reference solution for {slug} to pass all cases, got: {js_report:#?}"
        );

        let java_report = run_java_problem(&bundle, java_solution);
        let java_ok = if let Some(err) = &java_report.compile_error {
            if err.contains("not found on PATH") {
                java_available = false;
                true // toolchain missing: skip assertion
            } else {
                panic!(
                    "Java reference solution for {slug} failed to compile/run: {err}\n{java_report:#?}"
                );
            }
        } else {
            assert!(
                java_report.all_passed,
                "expected Java reference solution for {slug} to pass all cases, got: {java_report:#?}"
            );
            true
        };
        let _ = java_ok;

        results.insert(
            slug.to_string(),
            serde_json::json!({
                "js_boa_all_passed": js_report.all_passed,
                "js_cases": js_report.total_count,
                "java_all_passed": java_report.compile_error.is_none() && java_report.all_passed,
                "java_cases": java_report.total_count,
            }),
        );
    }

    // Emit verifiable, repeatable artifact
    let artifact_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/e2e_tree_problems_report.json");
    if let Some(parent) = artifact_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let summary = serde_json::json!({
        "status": "PASS",
        "java_available": java_available,
        "problems": results,
    });
    fs::write(
        &artifact_path,
        serde_json::to_string_pretty(&summary).unwrap(),
    )
    .unwrap();
    assert!(artifact_path.exists());
}

// ============================================================================
// E2E TEST: Greedy problems pass canonical solutions on both JS and Java runners
// ============================================================================

#[test]
fn e2e_greedy_problems_pass_reference_solutions() {
    let cases: Vec<(&str, &str, &str)> = vec![
        (
            "013-minimum-arrows-to-burst-balloons",
            r#"
function findMinArrowShots(points) {
    const sorted = [...points].sort((a, b) => a[1] - b[1]);
    let arrows = 0;
    let arrowX = -Infinity;
    for (const [start, end] of sorted) {
        if (arrowX < start) {
            arrows++;
            arrowX = end;
        }
    }
    return arrows;
}
"#,
            r#"
import java.util.*;

class Solution {
    public int findMinArrowShots(int[][] points) {
        Arrays.sort(points, (a, b) -> Integer.compare(a[1], b[1]));
        int arrows = 0;
        int arrowX = Integer.MIN_VALUE;
        for (int[] p : points) {
            if (arrowX < p[0]) {
                arrows++;
                arrowX = p[1];
            }
        }
        return arrows;
    }
}
"#,
        ),
        (
            "014-jump-game-ii",
            r#"
function jump(nums) {
    let jumps = 0;
    let rangeEnd = 0;
    let farthest = 0;
    for (let i = 0; i < nums.length - 1; i++) {
        farthest = Math.max(farthest, i + nums[i]);
        if (i === rangeEnd) {
            jumps++;
            rangeEnd = farthest;
        }
    }
    return jumps;
}
"#,
            r#"
class Solution {
    public int jump(int[] nums) {
        int jumps = 0;
        int rangeEnd = 0;
        int farthest = 0;
        for (int i = 0; i < nums.length - 1; i++) {
            farthest = Math.max(farthest, i + nums[i]);
            if (i == rangeEnd) {
                jumps++;
                rangeEnd = farthest;
            }
        }
        return jumps;
    }
}
"#,
        ),
        (
            "015-gas-station",
            r#"
function canCompleteCircuit(gas, cost) {
    let total = 0;
    let tank = 0;
    let start = 0;
    for (let i = 0; i < gas.length; i++) {
        total += gas[i] - cost[i];
        tank += gas[i] - cost[i];
        if (tank < 0) {
            start = i + 1;
            tank = 0;
        }
    }
    return total >= 0 ? start : -1;
}
"#,
            r#"
class Solution {
    public int canCompleteCircuit(int[] gas, int[] cost) {
        int total = 0;
        int tank = 0;
        int start = 0;
        for (int i = 0; i < gas.length; i++) {
            total += gas[i] - cost[i];
            tank += gas[i] - cost[i];
            if (tank < 0) {
                start = i + 1;
                tank = 0;
            }
        }
        return total >= 0 ? start : -1;
    }
}
"#,
        ),
        (
            "016-partition-labels",
            r#"
function partitionLabels(s) {
    const last = {};
    for (let i = 0; i < s.length; i++) last[s[i]] = i;
    const res = [];
    let start = 0;
    let end = 0;
    for (let i = 0; i < s.length; i++) {
        end = Math.max(end, last[s[i]]);
        if (i === end) {
            res.push(end - start + 1);
            start = i + 1;
        }
    }
    return res;
}
"#,
            r#"
import java.util.*;

class Solution {
    public int[] partitionLabels(String s) {
        int[] last = new int[26];
        for (int i = 0; i < s.length(); i++) last[s.charAt(i) - 'a'] = i;
        List<Integer> res = new ArrayList<>();
        int start = 0;
        int end = 0;
        for (int i = 0; i < s.length(); i++) {
            end = Math.max(end, last[s.charAt(i) - 'a']);
            if (i == end) {
                res.add(end - start + 1);
                start = i + 1;
            }
        }
        int[] out = new int[res.size()];
        for (int i = 0; i < res.size(); i++) out[i] = res.get(i);
        return out;
    }
}
"#,
        ),
        (
            "017-minimum-coins-greedy",
            r#"
function minCoins(coins, amount) {
    const desc = [...coins].sort((a, b) => b - a);
    let count = 0;
    let remaining = amount;
    for (const coin of desc) {
        count += Math.floor(remaining / coin);
        remaining %= coin;
    }
    return count;
}
"#,
            r#"
import java.util.*;

class Solution {
    public int minCoins(int[] coins, int amount) {
        Integer[] boxed = new Integer[coins.length];
        for (int i = 0; i < coins.length; i++) boxed[i] = coins[i];
        Arrays.sort(boxed, Collections.reverseOrder());
        int count = 0;
        int remaining = amount;
        for (int coin : boxed) {
            count += remaining / coin;
            remaining %= coin;
        }
        return count;
    }
}
"#,
        ),
    ];

    let mut java_available = true;
    let mut results = serde_json::Map::new();

    for (slug, js_solution, java_solution) in &cases {
        let bundle = load_dsa_problem(slug);

        let js_report = run_js_problem(&bundle, js_solution, JsBackend::Boa);
        assert!(
            js_report.all_passed,
            "expected JS (Boa) reference solution for {slug} to pass all cases, got: {js_report:#?}"
        );

        let java_report = run_java_problem(&bundle, java_solution);
        if let Some(err) = &java_report.compile_error {
            if err.contains("not found on PATH") {
                java_available = false;
            } else {
                panic!(
                    "Java reference solution for {slug} failed to compile/run: {err}\n{java_report:#?}"
                );
            }
        } else {
            assert!(
                java_report.all_passed,
                "expected Java reference solution for {slug} to pass all cases, got: {java_report:#?}"
            );
        }

        results.insert(
            slug.to_string(),
            serde_json::json!({
                "js_boa_all_passed": js_report.all_passed,
                "js_cases": js_report.total_count,
                "java_all_passed": java_report.compile_error.is_none() && java_report.all_passed,
                "java_cases": java_report.total_count,
            }),
        );
    }

    // Emit verifiable, repeatable artifact
    let artifact_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/e2e_greedy_problems_report.json");
    if let Some(parent) = artifact_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let summary = serde_json::json!({
        "status": "PASS",
        "java_available": java_available,
        "problems": results,
    });
    fs::write(
        &artifact_path,
        serde_json::to_string_pretty(&summary).unwrap(),
    )
    .unwrap();
    assert!(artifact_path.exists());
}
