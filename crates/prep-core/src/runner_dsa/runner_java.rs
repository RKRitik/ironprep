use crate::model::{DsaTestCase, ProblemBundle, ProblemContent};
use crate::runner_dsa::types::{DsaCaseResult, DsaLanguage, DsaRunReport};
use serde_json::Value;
use std::fs;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tempfile::TempDir;

pub fn java_available() -> bool {
    Command::new("javac")
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
        && Command::new("java")
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
}

/// Generates a single-JVM batch `Harness.java` source for a DSA problem.
pub fn generate_java_harness(bundle: &ProblemBundle) -> Result<String, String> {
    let dsa_cfg = bundle
        .meta
        .dsa_config
        .as_ref()
        .ok_or_else(|| "missing [dsa_config] in meta.toml".to_string())?;

    let ProblemContent::Dsa { tests, .. } = &bundle.content else {
        return Err("problem is not a DSA problem".to_string());
    };

    let param_types = parse_java_param_types(&dsa_cfg.java_method_signature);
    let entry_fn = &dsa_cfg.entry_function;
    let uses_tree_node = dsa_cfg.java_method_signature.contains("TreeNode");

    let mut case_blocks = String::new();
    for (idx, tc) in tests.iter().enumerate() {
        let args_exprs: Vec<String> = tc
            .args
            .iter()
            .enumerate()
            .map(|(i, val)| {
                let ty = param_types.get(i).map(String::as_str).unwrap_or("Object");
                json_to_java_literal(val, ty)
            })
            .collect();
        let args_joined = args_exprs.join(", ");
        let case_name = escape_java_str(&tc.name);

        case_blocks.push_str(&format!(
            r#"        {{
            ByteArrayOutputStream baos = new ByteArrayOutputStream();
            PrintStream ps = new PrintStream(baos);
            System.setOut(ps);
            long t0 = System.nanoTime();
            try {{
                Solution sol = new Solution();
                Object res = sol.{entry_fn}({args_joined});
                long ms = (System.nanoTime() - t0) / 1_000_000L;
                System.out.flush();
                results.append(formatCase({idx}, "{case_name}", true, toJson(res), baos.toString(), null, ms));
            }} catch (Throwable t) {{
                long ms = (System.nanoTime() - t0) / 1_000_000L;
                System.out.flush();
                results.append(formatCase({idx}, "{case_name}", false, "null", baos.toString(), t.toString(), ms));
            }}
        }}
"#
        ));
    }

    let tree_node_to_json = if uses_tree_node {
        r#"        if (val instanceof TreeNode) {
            TreeNode tn = (TreeNode) val;
            return "{\"val\":" + tn.val + ",\"left\":" + toJson(tn.left) + ",\"right\":" + toJson(tn.right) + "}";
        }
"#
    } else {
        ""
    };

    Ok(format!(
        r#"import java.io.*;
import java.util.*;

public class Harness {{
    public static void main(String[] args) {{
        PrintStream origOut = System.out;
        StringBuilder results = new StringBuilder("[");
{case_blocks}        results.append("]");
        System.setOut(origOut);
        origOut.print(results.toString());
    }}

    private static String formatCase(int idx, String name, boolean ok, String actualJson, String stdout, String error, long ms) {{
        StringBuilder sb = new StringBuilder();
        if (idx > 0) sb.append(",");
        sb.append("{{\"ok\":").append(ok)
          .append(",\"actual\":").append(actualJson)
          .append(",\"stdout\":").append(quote(stdout))
          .append(",\"error\":").append(error == null ? "null" : quote(error))
          .append(",\"elapsed_ms\":").append(ms)
          .append("}}");
        return sb.toString();
    }}

    private static String quote(String s) {{
        if (s == null) return "null";
        StringBuilder sb = new StringBuilder("\"");
        for (int i = 0; i < s.length(); i++) {{
            char c = s.charAt(i);
            if (c == '"') sb.append("\\\"");
            else if (c == '\\') sb.append("\\\\");
            else if (c == '\n') sb.append("\\n");
            else if (c == '\r') sb.append("\\r");
            else if (c == '\t') sb.append("\\t");
            else sb.append(c);
        }}
        sb.append("\"");
        return sb.toString();
    }}

    private static String toJson(Object val) {{
        if (val == null) return "null";
        if (val instanceof Number || val instanceof Boolean) return val.toString();
        if (val instanceof String) return quote((String) val);
        if (val instanceof int[]) {{
            int[] a = (int[]) val;
            StringBuilder sb = new StringBuilder("[");
            for (int i = 0; i < a.length; i++) {{
                if (i > 0) sb.append(",");
                sb.append(a[i]);
            }}
            return sb.append("]").toString();
        }}
        if (val instanceof int[][]) {{
            int[][] m = (int[][]) val;
            StringBuilder sb = new StringBuilder("[");
            for (int i = 0; i < m.length; i++) {{
                if (i > 0) sb.append(",");
                sb.append(toJson(m[i]));
            }}
            return sb.append("]").toString();
        }}
        if (val instanceof String[]) {{
            String[] a = (String[]) val;
            StringBuilder sb = new StringBuilder("[");
            for (int i = 0; i < a.length; i++) {{
                if (i > 0) sb.append(",");
                sb.append(quote(a[i]));
            }}
            return sb.append("]").toString();
        }}
        if (val instanceof List<?>) {{
            List<?> list = (List<?>) val;
            StringBuilder sb = new StringBuilder("[");
            for (int i = 0; i < list.size(); i++) {{
                if (i > 0) sb.append(",");
                sb.append(toJson(list.get(i)));
            }}
            return sb.append("]").toString();
        }}
{tree_node_to_json}        return quote(val.toString());
    }}
}}
"#
    ))
}

pub fn run_java_problem(bundle: &ProblemBundle, user_code: &str) -> DsaRunReport {
    let Some(dsa_cfg) = &bundle.meta.dsa_config else {
        return DsaRunReport::compile_failure(
            DsaLanguage::Java,
            "javac + single-JVM",
            0,
            "missing [dsa_config] in meta.toml",
        );
    };

    let ProblemContent::Dsa { tests, .. } = &bundle.content else {
        return DsaRunReport::compile_failure(
            DsaLanguage::Java,
            "javac + single-JVM",
            0,
            "problem is not a DSA problem",
        );
    };

    if !java_available() {
        return DsaRunReport::compile_failure(
            DsaLanguage::Java,
            "javac + single-JVM",
            tests.len(),
            "Java toolchain ('javac' and 'java') not found on PATH",
        );
    }

    let harness_src = match generate_java_harness(bundle) {
        Ok(src) => src,
        Err(err) => {
            return DsaRunReport::compile_failure(
                DsaLanguage::Java,
                "javac + single-JVM",
                tests.len(),
                err,
            );
        }
    };

    let Ok(dir) = TempDir::new() else {
        return DsaRunReport::compile_failure(
            DsaLanguage::Java,
            "javac + single-JVM",
            tests.len(),
            "failed to create temp directory for Java runner",
        );
    };

    let sol_path = dir.path().join("Solution.java");
    let harness_path = dir.path().join("Harness.java");
    if fs::write(&sol_path, user_code).is_err() || fs::write(&harness_path, harness_src).is_err() {
        return DsaRunReport::compile_failure(
            DsaLanguage::Java,
            "javac + single-JVM",
            tests.len(),
            "failed to write Java source files",
        );
    }

    let total_start = Instant::now();
    let Ok(compile_out) = Command::new("javac")
        .arg(&sol_path)
        .arg(&harness_path)
        .output()
    else {
        return DsaRunReport::compile_failure(
            DsaLanguage::Java,
            "javac + single-JVM",
            tests.len(),
            "failed to invoke javac",
        );
    };

    if !compile_out.status.success() {
        let stderr = String::from_utf8_lossy(&compile_out.stderr).to_string();
        return DsaRunReport::compile_failure(
            DsaLanguage::Java,
            "javac + single-JVM",
            tests.len(),
            stderr,
        );
    }

    let Ok(mut child) = Command::new("java")
        .arg("-Xmx256m")
        .arg("-cp")
        .arg(dir.path())
        .arg("Harness")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    else {
        return DsaRunReport::compile_failure(
            DsaLanguage::Java,
            "javac + single-JVM",
            tests.len(),
            "failed to spawn java process",
        );
    };

    let timeout_ms = dsa_cfg.timeout_ms.max(200);
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return DsaRunReport::compile_failure(
                        DsaLanguage::Java,
                        "javac + single-JVM",
                        tests.len(),
                        format!("Java execution timed out after {timeout_ms}ms"),
                    );
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(err) => {
                return DsaRunReport::compile_failure(
                    DsaLanguage::Java,
                    "javac + single-JVM",
                    tests.len(),
                    format!("error waiting on java: {err}"),
                );
            }
        }
    }

    let Ok(output) = child.wait_with_output() else {
        return DsaRunReport::compile_failure(
            DsaLanguage::Java,
            "javac + single-JVM",
            tests.len(),
            "failed to read java output",
        );
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        return DsaRunReport::compile_failure(
            DsaLanguage::Java,
            "javac + single-JVM",
            tests.len(),
            stderr,
        );
    }

    parse_java_results(
        tests,
        &String::from_utf8_lossy(&output.stdout),
        total_start.elapsed().as_millis() as u64,
    )
}

fn parse_java_results(tests: &[DsaTestCase], stdout_str: &str, total_ms: u64) -> DsaRunReport {
    let Ok(raw_cases) = serde_json::from_str::<Vec<Value>>(stdout_str) else {
        return DsaRunReport::compile_failure(
            DsaLanguage::Java,
            "javac + single-JVM",
            tests.len(),
            format!("invalid JSON from Java harness: {stdout_str}"),
        );
    };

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
                .unwrap_or(Value::Null);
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
                .unwrap_or("Java runtime error")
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
        language: DsaLanguage::Java,
        backend_label: "javac + single-JVM".to_string(),
        passed_count,
        total_count: tests.len(),
        all_passed: passed_count == tests.len(),
        total_elapsed_ms: total_ms,
        compile_error: None,
        cases,
    }
}

fn parse_java_param_types(signature: &str) -> Vec<String> {
    let Some(start) = signature.find('(') else {
        return Vec::new();
    };
    let Some(end) = signature.rfind(')') else {
        return Vec::new();
    };
    let inner = signature[start + 1..end].trim();
    if inner.is_empty() {
        return Vec::new();
    }
    inner
        .split(',')
        .filter_map(|param| {
            let parts: Vec<&str> = param.split_whitespace().collect();
            if parts.len() >= 2 {
                Some(parts[..parts.len() - 1].join(" "))
            } else {
                parts.first().map(|s| (*s).to_string())
            }
        })
        .collect()
}

fn json_to_java_literal(val: &Value, expected_type: &str) -> String {
    match val {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => {
            if expected_type == "long" {
                format!("{n}L")
            } else {
                n.to_string()
            }
        }
        Value::String(s) => format!("\"{}\"", escape_java_str(s)),
        Value::Array(arr) => {
            if expected_type == "int[][]" {
                let rows: Vec<String> = arr
                    .iter()
                    .map(|row| json_to_java_literal(row, "int[]"))
                    .collect();
                format!("new int[][]{{{}}}", rows.join(", "))
            } else if expected_type == "String[]" {
                let items: Vec<String> = arr
                    .iter()
                    .map(|v| json_to_java_literal(v, "String"))
                    .collect();
                format!("new String[]{{{}}}", items.join(", "))
            } else {
                let items: Vec<String> =
                    arr.iter().map(|v| json_to_java_literal(v, "int")).collect();
                format!("new int[]{{{}}}", items.join(", "))
            }
        }
        Value::Object(obj) => {
            if expected_type == "TreeNode" {
                let val = obj
                    .get("val")
                    .map(|v| json_to_java_literal(v, "int"))
                    .unwrap_or_else(|| "0".to_string());
                let left = obj
                    .get("left")
                    .map(|v| json_to_java_literal(v, "TreeNode"))
                    .unwrap_or_else(|| "null".to_string());
                let right = obj
                    .get("right")
                    .map(|v| json_to_java_literal(v, "TreeNode"))
                    .unwrap_or_else(|| "null".to_string());
                format!("new TreeNode({val}, {left}, {right})")
            } else {
                "null".to_string()
            }
        }
    }
}

fn escape_java_str(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}
