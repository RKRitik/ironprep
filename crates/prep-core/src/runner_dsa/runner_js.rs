use crate::model::{DsaTestCase, ProblemBundle, ProblemContent};
use crate::runner_dsa::types::{DsaCaseResult, DsaLanguage, DsaRunReport, JsBackend};
use boa_engine::{Context, Source};
use std::fs;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tempfile::TempDir;

pub fn node_available() -> bool {
    Command::new("node")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn run_js_problem(bundle: &ProblemBundle, user_code: &str, backend: JsBackend) -> DsaRunReport {
    let Some(dsa_cfg) = &bundle.meta.dsa_config else {
        return DsaRunReport::compile_failure(
            DsaLanguage::JavaScript,
            backend_name(backend),
            0,
            "missing [dsa_config] in meta.toml",
        );
    };

    let ProblemContent::Dsa { tests, .. } = &bundle.content else {
        return DsaRunReport::compile_failure(
            DsaLanguage::JavaScript,
            backend_name(backend),
            0,
            "problem is not a DSA problem",
        );
    };

    match backend {
        JsBackend::Boa => run_with_boa(&dsa_cfg.entry_function, user_code, tests),
        JsBackend::Node => run_with_node(
            &dsa_cfg.entry_function,
            dsa_cfg.timeout_ms,
            user_code,
            tests,
        ),
    }
}

fn backend_name(backend: JsBackend) -> &'static str {
    match backend {
        JsBackend::Boa => "boa_engine (embedded)",
        JsBackend::Node => "node (subprocess)",
    }
}

fn run_with_boa(entry_fn: &str, user_code: &str, tests: &[DsaTestCase]) -> DsaRunReport {
    let total_start = Instant::now();
    let mut ctx = Context::default();

    let preamble = r#"
var __ironprep_logs = [];
var console = {
  log: function() {
    var parts = [];
    for (var i = 0; i < arguments.length; i++) {
      var v = arguments[i];
      parts.push(typeof v === "object" && v !== null ? JSON.stringify(v) : String(v));
    }
    __ironprep_logs.push(parts.join(" "));
  },
  warn: function() { console.log.apply(null, arguments); },
  error: function() { console.log.apply(null, arguments); }
};
"#;
    if let Err(err) = ctx.eval(Source::from_bytes(preamble)) {
        return DsaRunReport::compile_failure(
            DsaLanguage::JavaScript,
            backend_name(JsBackend::Boa),
            tests.len(),
            format!("JS runtime init error: {err}"),
        );
    }

    if let Err(err) = ctx.eval(Source::from_bytes(user_code)) {
        return DsaRunReport::compile_failure(
            DsaLanguage::JavaScript,
            backend_name(JsBackend::Boa),
            tests.len(),
            format!("JavaScript syntax/load error: {err}"),
        );
    }

    let check_fn = format!("typeof {entry_fn} === 'function'");
    match ctx.eval(Source::from_bytes(&check_fn)) {
        Ok(val) if val.as_boolean() == Some(true) => {}
        _ => {
            return DsaRunReport::compile_failure(
                DsaLanguage::JavaScript,
                backend_name(JsBackend::Boa),
                tests.len(),
                format!("Entry function '{entry_fn}' not found or not a function"),
            );
        }
    }

    let mut cases = Vec::with_capacity(tests.len());
    let mut passed_count = 0usize;

    for tc in tests {
        let input_json = serde_json::to_string(&tc.args).unwrap_or_else(|_| "[]".to_string());
        let expected_json =
            serde_json::to_string(&tc.expected).unwrap_or_else(|_| "null".to_string());

        let case_start = Instant::now();
        let invoke_script = format!(
            r#"
(function() {{
  __ironprep_logs = [];
  try {{
    var __args = {input_json};
    var __res = {entry_fn}.apply(null, __args);
    return JSON.stringify({{ ok: true, actual: __res === undefined ? null : __res, stdout: __ironprep_logs.join("\n") }});
  }} catch (e) {{
    return JSON.stringify({{ ok: false, error: (e && e.message) ? String(e.message) : String(e), stdout: __ironprep_logs.join("\n") }});
  }}
}})()
"#
        );

        let elapsed_ms;
        let case_res = match ctx.eval(Source::from_bytes(&invoke_script)) {
            Ok(val) => {
                elapsed_ms = case_start.elapsed().as_millis() as u64;
                let json_str = val
                    .as_string()
                    .map(|s| s.to_std_string_escaped())
                    .unwrap_or_default();
                let parsed: serde_json::Value = serde_json::from_str(&json_str)
                    .unwrap_or_else(|_| serde_json::json!({ "ok": false, "error": "Failed to serialize JS output" }));

                let stdout = parsed
                    .get("stdout")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                if parsed.get("ok").and_then(|v| v.as_bool()) == Some(true) {
                    let actual_val = parsed
                        .get("actual")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null);
                    let passed = actual_val == tc.expected;
                    if passed {
                        passed_count += 1;
                    }
                    DsaCaseResult {
                        name: tc.name.clone(),
                        passed,
                        input_json,
                        expected_json,
                        actual_json: Some(
                            serde_json::to_string(&actual_val)
                                .unwrap_or_else(|_| "null".to_string()),
                        ),
                        stdout,
                        error: None,
                        elapsed_ms,
                    }
                } else {
                    let err_msg = parsed
                        .get("error")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Runtime error")
                        .to_string();
                    DsaCaseResult {
                        name: tc.name.clone(),
                        passed: false,
                        input_json,
                        expected_json,
                        actual_json: None,
                        stdout,
                        error: Some(err_msg),
                        elapsed_ms,
                    }
                }
            }
            Err(err) => {
                elapsed_ms = case_start.elapsed().as_millis() as u64;
                DsaCaseResult {
                    name: tc.name.clone(),
                    passed: false,
                    input_json,
                    expected_json,
                    actual_json: None,
                    stdout: String::new(),
                    error: Some(err.to_string()),
                    elapsed_ms,
                }
            }
        };

        cases.push(case_res);
    }

    DsaRunReport {
        language: DsaLanguage::JavaScript,
        backend_label: backend_name(JsBackend::Boa).to_string(),
        passed_count,
        total_count: tests.len(),
        all_passed: passed_count == tests.len(),
        total_elapsed_ms: total_start.elapsed().as_millis() as u64,
        compile_error: None,
        cases,
    }
}

fn run_with_node(
    entry_fn: &str,
    timeout_ms: u64,
    user_code: &str,
    tests: &[DsaTestCase],
) -> DsaRunReport {
    if !node_available() {
        return DsaRunReport::compile_failure(
            DsaLanguage::JavaScript,
            backend_name(JsBackend::Node),
            tests.len(),
            "Node.js binary ('node') not found on PATH",
        );
    }

    let Ok(dir) = TempDir::new() else {
        return DsaRunReport::compile_failure(
            DsaLanguage::JavaScript,
            backend_name(JsBackend::Node),
            tests.len(),
            "failed to create temp directory for Node runner",
        );
    };

    let tests_json = serde_json::to_string(tests).unwrap_or_else(|_| "[]".to_string());
    let wrapper = format!(
        r#"
{user_code}

const __fs = require('fs');
const __tests = JSON.parse(__fs.readFileSync(process.argv[2], 'utf8'));
if (typeof {entry_fn} !== 'function') {{
  console.log(JSON.stringify({{ compile_error: "Entry function '{entry_fn}' not found" }}));
  process.exit(0);
}}
const __origLog = console.log;
const __results = [];
for (const tc of __tests) {{
  const logs = [];
  console.log = (...a) => logs.push(a.map(x => typeof x === 'object' && x !== null ? JSON.stringify(x) : String(x)).join(' '));
  const t0 = performance.now();
  try {{
    const res = {entry_fn}(...tc.args);
    const ms = Math.round(performance.now() - t0);
    __results.push({{ ok: true, actual: res === undefined ? null : res, stdout: logs.join('\n'), elapsed_ms: ms }});
  }} catch (e) {{
    const ms = Math.round(performance.now() - t0);
    __results.push({{ ok: false, error: e && e.message ? String(e.message) : String(e), stdout: logs.join('\n'), elapsed_ms: ms }});
  }}
}}
console.log = __origLog;
process.stdout.write(JSON.stringify({{ cases: __results }}));
"#
    );

    let script_path = dir.path().join("harness.cjs");
    let tests_path = dir.path().join("tests.json");
    if fs::write(&script_path, wrapper).is_err() || fs::write(&tests_path, tests_json).is_err() {
        return DsaRunReport::compile_failure(
            DsaLanguage::JavaScript,
            backend_name(JsBackend::Node),
            tests.len(),
            "failed to write Node harness files",
        );
    }

    let total_start = Instant::now();
    let Ok(mut child) = Command::new("node")
        .arg(&script_path)
        .arg(&tests_path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    else {
        return DsaRunReport::compile_failure(
            DsaLanguage::JavaScript,
            backend_name(JsBackend::Node),
            tests.len(),
            "failed to spawn node process",
        );
    };

    let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(100));
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return DsaRunReport::compile_failure(
                        DsaLanguage::JavaScript,
                        backend_name(JsBackend::Node),
                        tests.len(),
                        format!("Node.js execution timed out after {timeout_ms}ms"),
                    );
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(err) => {
                return DsaRunReport::compile_failure(
                    DsaLanguage::JavaScript,
                    backend_name(JsBackend::Node),
                    tests.len(),
                    format!("error waiting on node: {err}"),
                );
            }
        }
    }

    let Ok(output) = child.wait_with_output() else {
        return DsaRunReport::compile_failure(
            DsaLanguage::JavaScript,
            backend_name(JsBackend::Node),
            tests.len(),
            "failed to read node output",
        );
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        return DsaRunReport::compile_failure(
            DsaLanguage::JavaScript,
            backend_name(JsBackend::Node),
            tests.len(),
            stderr,
        );
    }

    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let Ok(payload) = serde_json::from_str::<serde_json::Value>(&stdout_str) else {
        return DsaRunReport::compile_failure(
            DsaLanguage::JavaScript,
            backend_name(JsBackend::Node),
            tests.len(),
            format!("invalid JSON from Node harness: {stdout_str}"),
        );
    };

    if let Some(err) = payload.get("compile_error").and_then(|v| v.as_str()) {
        return DsaRunReport::compile_failure(
            DsaLanguage::JavaScript,
            backend_name(JsBackend::Node),
            tests.len(),
            err,
        );
    }

    let raw_cases = payload
        .get("cases")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut cases = Vec::with_capacity(tests.len());
    let mut passed_count = 0usize;

    for (idx, tc) in tests.iter().enumerate() {
        let raw = raw_cases.get(idx);
        let input_json = serde_json::to_string(&tc.args).unwrap_or_else(|_| "[]".to_string());
        let expected_json =
            serde_json::to_string(&tc.expected).unwrap_or_else(|_| "null".to_string());

        let stdout = raw
            .and_then(|r| r.get("stdout"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let elapsed_ms = raw
            .and_then(|r| r.get("elapsed_ms"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);

        if raw.and_then(|r| r.get("ok")).and_then(|v| v.as_bool()) == Some(true) {
            let actual_val = raw
                .and_then(|r| r.get("actual"))
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            let passed = actual_val == tc.expected;
            if passed {
                passed_count += 1;
            }
            cases.push(DsaCaseResult {
                name: tc.name.clone(),
                passed,
                input_json,
                expected_json,
                actual_json: Some(
                    serde_json::to_string(&actual_val).unwrap_or_else(|_| "null".to_string()),
                ),
                stdout,
                error: None,
                elapsed_ms,
            });
        } else {
            let err_msg = raw
                .and_then(|r| r.get("error"))
                .and_then(|v| v.as_str())
                .unwrap_or("Runtime error")
                .to_string();
            cases.push(DsaCaseResult {
                name: tc.name.clone(),
                passed: false,
                input_json,
                expected_json,
                actual_json: None,
                stdout,
                error: Some(err_msg),
                elapsed_ms,
            });
        }
    }

    DsaRunReport {
        language: DsaLanguage::JavaScript,
        backend_label: backend_name(JsBackend::Node).to_string(),
        passed_count,
        total_count: tests.len(),
        all_passed: passed_count == tests.len(),
        total_elapsed_ms: total_start.elapsed().as_millis() as u64,
        compile_error: None,
        cases,
    }
}
