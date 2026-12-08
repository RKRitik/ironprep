use serde::{Deserialize, Serialize};

const REAL_SCALE: f64 = 10_000.0;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum SqlCell {
    Null,
    Integer(i64),
    /// Fixed-point value scaled by 10_000 (4 decimal places) for deterministic comparison.
    Real(i64),
    Text(String),
    Blob(Vec<u8>),
}

impl SqlCell {
    pub fn from_real(value: f64) -> Self {
        if !value.is_finite() {
            return Self::Text(value.to_string());
        }
        let mut scaled = (value * REAL_SCALE).round() as i64;
        if scaled == 0 {
            scaled = 0;
        }
        Self::Real(scaled)
    }

    pub fn display_string(&self) -> String {
        match self {
            Self::Null => "NULL".to_string(),
            Self::Integer(v) => v.to_string(),
            Self::Real(scaled) => {
                let raw = format!("{:.4}", (*scaled as f64) / REAL_SCALE);
                let trimmed = raw.trim_end_matches('0').trim_end_matches('.');
                if trimmed.is_empty() || trimmed == "-0" {
                    "0".to_string()
                } else {
                    trimmed.to_string()
                }
            }
            Self::Text(s) => s.clone(),
            Self::Blob(bytes) => format!("<{} bytes>", bytes.len()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableColumnSchema {
    pub name: String,
    pub col_type: String,
    pub not_null: bool,
    pub primary_key: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableSchema {
    pub name: String,
    pub columns: Vec<TableColumnSchema>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryPlanNode {
    pub id: i64,
    pub parent: i64,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanAssertionKind {
    RequireSubstring,
    ForbidSubstring,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanAssertion {
    pub kind: PlanAssertionKind,
    pub pattern: String,
    pub passed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SqlDiff {
    pub columns_match: bool,
    pub row_order_matches: bool,
    pub missing_rows: Vec<Vec<SqlCell>>,
    pub extra_rows: Vec<Vec<SqlCell>>,
    pub matched_row_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SqlRunReport {
    pub passed: bool,
    pub user_columns: Vec<String>,
    pub user_rows: Vec<Vec<SqlCell>>,
    pub expected_columns: Vec<String>,
    pub expected_rows: Vec<Vec<SqlCell>>,
    pub diff: SqlDiff,
    pub plan_nodes: Vec<QueryPlanNode>,
    pub plan_assertions: Vec<PlanAssertion>,
    pub execution_ms: u64,
    pub execution_us: u64,
    pub max_execution_ms: Option<u64>,
    pub timing_passed: bool,
    pub error: Option<String>,
}

impl SqlRunReport {
    pub(super) fn failure(error: impl Into<String>, max_execution_ms: Option<u64>) -> Self {
        Self {
            passed: false,
            user_columns: Vec::new(),
            user_rows: Vec::new(),
            expected_columns: Vec::new(),
            expected_rows: Vec::new(),
            diff: SqlDiff::default(),
            plan_nodes: Vec::new(),
            plan_assertions: Vec::new(),
            execution_ms: 0,
            execution_us: 0,
            max_execution_ms,
            timing_passed: true,
            error: Some(error.into()),
        }
    }
}
