mod diff;
pub mod translate;
pub mod types;

use translate::{is_index_list_pragma, strip_leading_explain, translate_show_index};

pub use types::{
    PlanAssertion, PlanAssertionKind, QueryPlanNode, SqlCell, SqlDiff, SqlRunReport,
    TableColumnSchema, TableSchema,
};

use crate::error::PrepError;
use crate::model::{ProblemBundle, ProblemContent, SqlConfig};
use diff::{compute_diff, evaluate_plan_assertions};
use rusqlite::Connection;
use rusqlite::types::ValueRef;
use std::time::Instant;

struct QueryOutput {
    columns: Vec<String>,
    rows: Vec<Vec<SqlCell>>,
    elapsed_us: u64,
}

/// Returns the starter SQL template for a problem (including `-- @QUERY` when `allow_ddl = true`).
pub fn starter_sql_for(bundle: &ProblemBundle) -> String {
    if let Some(cfg) = &bundle.meta.sql_config
        && cfg.allow_ddl
        && let Some(marker) = &cfg.target_query_marker
    {
        return format!(
            "-- Write your CREATE INDEX / DDL statements above\n\n{marker}\n-- Write your SELECT query below\n"
        );
    }
    "-- Write your SQL query here\n".to_string()
}

/// Executes `setup_sql` in an ephemeral SQLite DB and extracts table/column metadata via `PRAGMA table_info`.
pub fn inspect_schema(setup_sql: &str) -> Result<Vec<TableSchema>, PrepError> {
    let conn = open_seeded_memory_db(setup_sql).map_err(PrepError::SqlExecution)?;
    let mut stmt = conn
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .map_err(|e| PrepError::SqlExecution(e.to_string()))?;

    let table_names: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| PrepError::SqlExecution(e.to_string()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| PrepError::SqlExecution(e.to_string()))?;

    let mut tables = Vec::with_capacity(table_names.len());
    for table_name in table_names {
        let escaped = table_name.replace('"', "\"\"");
        let pragma_sql = format!("PRAGMA table_info(\"{escaped}\")");
        let mut pragma = conn
            .prepare(&pragma_sql)
            .map_err(|e| PrepError::SqlExecution(e.to_string()))?;

        let columns = pragma
            .query_map([], |row| {
                let pk_val: i64 = row.get(5)?;
                let notnull_val: i64 = row.get(3)?;
                let col_type: String = row.get(2)?;
                Ok(TableColumnSchema {
                    name: row.get(1)?,
                    col_type: if col_type.is_empty() {
                        "ANY".to_string()
                    } else {
                        col_type
                    },
                    not_null: notnull_val != 0,
                    primary_key: pk_val != 0,
                })
            })
            .map_err(|e| PrepError::SqlExecution(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| PrepError::SqlExecution(e.to_string()))?;

        tables.push(TableSchema {
            name: table_name,
            columns,
        });
    }

    Ok(tables)
}

/// Runs a user's SQL solution against `setup.sql` and `solution.sql` in isolated in-memory SQLite DBs.
pub fn run_sql_problem(bundle: &ProblemBundle, user_sql: &str) -> SqlRunReport {
    let (setup_sql, solution_sql) = match &bundle.content {
        ProblemContent::Sql {
            setup_sql,
            solution_sql,
        } => (setup_sql.as_str(), solution_sql.as_str()),
        _ => {
            return SqlRunReport::failure("Active problem is not a SQL challenge.", None);
        }
    };

    let cfg = bundle.meta.sql_config.clone().unwrap_or(SqlConfig {
        check_column_names: true,
        check_row_order: false,
        allow_ddl: false,
        target_query_marker: None,
        require_plan_substrings: Vec::new(),
        forbid_plan_substrings: Vec::new(),
        max_execution_ms: None,
    });

    let (ref_ddl, ref_query) = match split_sql_parts(solution_sql, &cfg) {
        Ok(parts) => parts,
        Err(err) => {
            return SqlRunReport::failure(
                format!("Reference solution error: {err}"),
                cfg.max_execution_ms,
            );
        }
    };

    let (user_ddl, user_query) = match split_sql_parts(user_sql, &cfg) {
        Ok(parts) => parts,
        Err(err) => return SqlRunReport::failure(err, cfg.max_execution_ms),
    };
    // MySQL habits: `SHOW INDEX FROM t` -> SQLite `PRAGMA index_list(t)`, and
    // a typed leading `EXPLAIN` is stripped because the runner prepends its
    // own `EXPLAIN QUERY PLAN` below. Reference solutions are never rewritten;
    // only the user's query is.
    let user_query = translate_show_index(&strip_leading_explain(&user_query));
    let user_query_is_index_pragma = is_index_list_pragma(&user_query);

    let conn_ref = match open_seeded_memory_db(setup_sql) {
        Ok(c) => c,
        Err(err) => {
            return SqlRunReport::failure(
                format!("Failed to initialize reference DB: {err}"),
                cfg.max_execution_ms,
            );
        }
    };
    let expected = match execute_side(&conn_ref, &ref_ddl, &ref_query, &cfg) {
        Ok(res) => res,
        Err(err) => {
            return SqlRunReport::failure(
                format!("Reference query failed: {err}"),
                cfg.max_execution_ms,
            );
        }
    };

    let conn_user = match open_seeded_memory_db(setup_sql) {
        Ok(c) => c,
        Err(err) => {
            return SqlRunReport::failure(
                format!("Failed to initialize user DB: {err}"),
                cfg.max_execution_ms,
            );
        }
    };

    let user = match execute_side(&conn_user, &user_ddl, &user_query, &cfg) {
        Ok(res) => res,
        Err(err) => {
            let mut report = SqlRunReport::failure(err, cfg.max_execution_ms);
            report.expected_columns = expected.columns;
            report.expected_rows = expected.rows;
            return report;
        }
    };

    let execution_ms = user.elapsed_us / 1_000;
    // A PRAGMA index_list inspection has no query plan to explain; skip it
    // so the pragma's rows reach the user instead of an EXPLAIN failure.
    let plan_nodes = if user_query_is_index_pragma {
        Vec::new()
    } else {
        match explain_query_plan(&conn_user, &user_query) {
            Ok(nodes) => nodes,
            Err(err) => {
                let mut report = SqlRunReport::failure(
                    format!("EXPLAIN QUERY PLAN failed: {err}"),
                    cfg.max_execution_ms,
                );
                report.user_columns = user.columns;
                report.user_rows = user.rows;
                report.expected_columns = expected.columns;
                report.expected_rows = expected.rows;
                report.execution_ms = execution_ms;
                report.execution_us = user.elapsed_us;
                return report;
            }
        }
    };

    let plan_assertions = evaluate_plan_assertions(&plan_nodes, &cfg);
    let diff = compute_diff(
        &user.columns,
        &user.rows,
        &expected.columns,
        &expected.rows,
        &cfg,
    );
    let timing_passed = cfg
        .max_execution_ms
        .is_none_or(|limit| execution_ms <= limit);

    let passed = diff.columns_match
        && diff.missing_rows.is_empty()
        && diff.extra_rows.is_empty()
        && (!cfg.check_row_order || diff.row_order_matches)
        && plan_assertions.iter().all(|a| a.passed)
        && timing_passed;

    SqlRunReport {
        passed,
        user_columns: user.columns,
        user_rows: user.rows,
        expected_columns: expected.columns,
        expected_rows: expected.rows,
        diff,
        plan_nodes,
        plan_assertions,
        execution_ms,
        execution_us: user.elapsed_us,
        max_execution_ms: cfg.max_execution_ms,
        timing_passed,
        error: None,
    }
}

fn open_seeded_memory_db(setup_sql: &str) -> Result<Connection, String> {
    let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
    conn.execute_batch(setup_sql).map_err(|e| e.to_string())?;
    Ok(conn)
}

fn split_sql_parts(sql: &str, cfg: &SqlConfig) -> Result<(String, String), String> {
    if cfg.allow_ddl
        && let Some(marker) = &cfg.target_query_marker
    {
        let Some((ddl_part, query_part)) = sql.split_once(marker.as_str()) else {
            return Err(format!(
                "Missing required query marker '{marker}'. Place DDL/CREATE INDEX statements above '{marker}' and your SELECT query below it."
            ));
        };
        let query = strip_trailing_semicolon(query_part);
        if !has_executable_sql(query) {
            return Err(format!("No SQL query found below '{marker}'."));
        }
        return Ok((ddl_part.trim().to_string(), query.to_string()));
    }

    let query = strip_trailing_semicolon(sql);
    if !has_executable_sql(query) {
        return Err("SQL query is empty.".to_string());
    }
    Ok((String::new(), query.to_string()))
}

fn strip_trailing_semicolon(sql: &str) -> &str {
    sql.trim().trim_end_matches(';').trim()
}

fn has_executable_sql(sql: &str) -> bool {
    sql.lines().any(|line| {
        let trimmed = line.trim();
        !trimmed.is_empty() && !trimmed.starts_with("--")
    })
}

fn execute_side(
    conn: &Connection,
    ddl: &str,
    query: &str,
    cfg: &SqlConfig,
) -> Result<QueryOutput, String> {
    if !ddl.is_empty() {
        conn.execute_batch(ddl).map_err(|e| e.to_string())?;
    }

    let start = Instant::now();
    let mut stmt = conn.prepare(query).map_err(|e| e.to_string())?;
    // PRAGMA index_list (incl. translated SHOW INDEX) is a read-only
    // inspection even where SQLite doesn't flag the statement as readonly.
    if !cfg.allow_ddl && !stmt.readonly() && !is_index_list_pragma(query) {
        return Err(
            "DDL/DML statements are not allowed for this problem; write a read-only SELECT query."
                .to_string(),
        );
    }

    let columns: Vec<String> = stmt.column_names().map(str::to_string).collect();
    let col_count = columns.len();

    let mut rows_out = Vec::new();
    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let mut cells = Vec::with_capacity(col_count);
        for ix in 0..col_count {
            let val = row.get_ref(ix).map_err(|e| e.to_string())?;
            let cell = match val {
                ValueRef::Null => SqlCell::Null,
                ValueRef::Integer(i) => SqlCell::Integer(i),
                ValueRef::Real(r) => SqlCell::from_real(r),
                ValueRef::Text(bytes) => SqlCell::Text(String::from_utf8_lossy(bytes).into_owned()),
                ValueRef::Blob(bytes) => SqlCell::Blob(bytes.to_vec()),
            };
            cells.push(cell);
        }
        rows_out.push(cells);
    }

    let elapsed_us = start.elapsed().as_micros() as u64;
    Ok(QueryOutput {
        columns,
        rows: rows_out,
        elapsed_us,
    })
}

fn explain_query_plan(conn: &Connection, query: &str) -> Result<Vec<QueryPlanNode>, String> {
    let explain_sql = format!("EXPLAIN QUERY PLAN {query}");
    let mut stmt = conn.prepare(&explain_sql).map_err(|e| e.to_string())?;
    let nodes = stmt
        .query_map([], |row| {
            Ok(QueryPlanNode {
                id: row.get(0)?,
                parent: row.get(1)?,
                detail: row.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(nodes)
}
