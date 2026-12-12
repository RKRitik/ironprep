//! MySQL-compatibility shims for the SQLite-backed SQL runner.
//!
//! IronPrep problems are graded against in-memory SQLite, but users coming
//! from MySQL naturally reach for `SHOW INDEX FROM <table>` (translated to
//! `PRAGMA index_list(<table>)`) or prefix a query with `EXPLAIN` to inspect
//! its plan (stripped: the runner already runs `EXPLAIN QUERY PLAN` itself
//! and would otherwise double it up into a syntax error). Anything else is
//! returned byte-for-byte unchanged.

/// Translates a lone `SHOW INDEX FROM <table>` / `SHOW INDEXES FROM <table>`
/// statement (any casing, optional trailing `;`, quoted or schema-qualified
/// table name) into `PRAGMA index_list("<table>")`. All other SQL — including
/// malformed or compound `SHOW ...` statements — is returned unchanged so the
/// runner surfaces the usual SQLite syntax error instead of guessing.
/// Strips one leading `EXPLAIN` keyword (any casing, after any leading
/// comments), together with an optional following `QUERY PLAN` (SQLite) or
/// `ANALYZE` (MySQL/Postgres). The remainder is the statement the user wants
/// graded; the runner supplies its own `EXPLAIN QUERY PLAN`, so keeping the
/// typed one would produce `EXPLAIN QUERY PLAN EXPLAIN ...` and fail near
/// `EXPLAIN`. Queries without a leading `EXPLAIN` — or with nothing after
/// it — are returned unchanged.
pub fn strip_leading_explain(query: &str) -> String {
    let stmt = strip_leading_comments(query);
    let Some(after_explain) = consume_keyword(stmt, "EXPLAIN") else {
        return query.to_string();
    };
    let after_explain = strip_leading_comments(after_explain);
    let rest = consume_keyword(after_explain, "QUERY")
        .and_then(|after_query| consume_keyword(strip_leading_comments(after_query), "PLAN"))
        .or_else(|| consume_keyword(after_explain, "ANALYZE"))
        .unwrap_or(after_explain);
    if rest.trim().trim_end_matches(';').trim().is_empty() {
        return query.to_string();
    }
    rest.trim().to_string()
}

pub fn translate_show_index(query: &str) -> String {
    let Some(table) = show_index_table(query) else {
        return query.to_string();
    };
    format!("PRAGMA index_list(\"{}\")", table.replace('"', "\"\""))
}

/// True when `query` is the `PRAGMA index_list(...)` statement produced by
/// [`translate_show_index`] (or written directly by the user). Such queries
/// are inspections, not gradable SELECTs: they have no query plan to explain
/// and are read-only even on problems that forbid DDL/DML.
pub fn is_index_list_pragma(query: &str) -> bool {
    let stmt = strip_leading_comments(query);
    let lower = stmt.to_ascii_lowercase();
    lower.starts_with("pragma index_list") || lower.starts_with("pragma main.index_list")
}

/// Extracts the table name from a lone `SHOW [INDEX|INDEXES] FROM <table>`
/// statement, or `None` if `query` is anything else.
fn show_index_table(query: &str) -> Option<String> {
    let stmt = strip_leading_comments(query).trim();
    let tokens: Vec<&str> = stmt.split_whitespace().collect();
    if tokens.len() != 4 {
        return None;
    }
    if !tokens[0].eq_ignore_ascii_case("show")
        || !(tokens[1].eq_ignore_ascii_case("index") || tokens[1].eq_ignore_ascii_case("indexes"))
        || !tokens[2].eq_ignore_ascii_case("from")
    {
        return None;
    }
    clean_identifier(tokens[3])
}

/// Strips one trailing `;`, takes the last dotted segment (dropping any
/// schema prefix such as `main.`), and removes ` "[]` quoting.
fn clean_identifier(token: &str) -> Option<String> {
    let token = token.trim_end_matches(';');
    let segment = token.rsplit('.').next().unwrap_or(token);
    let unquoted = segment
        .strip_prefix('`')
        .and_then(|s| s.strip_suffix('`'))
        .or_else(|| segment.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
        .or_else(|| segment.strip_prefix('[').and_then(|s| s.strip_suffix(']')))
        .unwrap_or(segment);
    let name = unquoted
        .replace("\"\"", "\"")
        .replace("``", "`")
        .trim()
        .to_string();
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '-'))
    {
        return None;
    }
    Some(name)
}

/// Returns what follows `keyword` if `sql` starts with it (case-insensitive,
/// on a word boundary so `EXPLAINS` / `PLANET` don't match), trimming the
/// whitespace after it.
fn consume_keyword<'a>(sql: &'a str, keyword: &str) -> Option<&'a str> {
    let head = sql.get(..keyword.len())?;
    if !head.eq_ignore_ascii_case(keyword) {
        return None;
    }
    let tail = &sql[keyword.len()..];
    match tail.chars().next() {
        None => Some(tail),
        Some(c) if c.is_alphanumeric() || c == '_' => None,
        Some(_) => Some(tail.trim_start()),
    }
}

/// Drops leading `--` line comments and `/* ... */` blocks so the statement
/// keyword is the first thing examined. Unclosed comments swallow the rest.
fn strip_leading_comments(sql: &str) -> &str {
    let mut rest = sql.trim_start();
    loop {
        if let Some(after) = rest.strip_prefix("--") {
            rest = match after.find('\n') {
                Some(idx) => after[idx + 1..].trim_start(),
                None => return "",
            };
        } else if let Some(after) = rest.strip_prefix("/*") {
            rest = match after.find("*/") {
                Some(idx) => after[idx + 2..].trim_start(),
                None => return "",
            };
        } else {
            return rest;
        }
    }
}
