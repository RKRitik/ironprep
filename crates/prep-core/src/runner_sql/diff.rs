use crate::model::SqlConfig;
use std::collections::BTreeMap;

use super::types::{PlanAssertion, PlanAssertionKind, QueryPlanNode, SqlCell, SqlDiff};

pub(super) fn evaluate_plan_assertions(
    nodes: &[QueryPlanNode],
    cfg: &SqlConfig,
) -> Vec<PlanAssertion> {
    let mut assertions = Vec::new();

    for pattern in &cfg.require_plan_substrings {
        let matched = nodes.iter().any(|n| n.detail.contains(pattern.as_str()));
        assertions.push(PlanAssertion {
            kind: PlanAssertionKind::RequireSubstring,
            pattern: pattern.clone(),
            passed: matched,
        });
    }

    for pattern in &cfg.forbid_plan_substrings {
        let forbidden_found = nodes.iter().any(|n| n.detail.contains(pattern.as_str()));
        assertions.push(PlanAssertion {
            kind: PlanAssertionKind::ForbidSubstring,
            pattern: pattern.clone(),
            passed: !forbidden_found,
        });
    }

    assertions
}

pub(super) fn compute_diff(
    user_cols: &[String],
    user_rows: &[Vec<SqlCell>],
    expected_cols: &[String],
    expected_rows: &[Vec<SqlCell>],
    cfg: &SqlConfig,
) -> SqlDiff {
    let columns_match = if cfg.check_column_names {
        user_cols == expected_cols
    } else {
        user_cols.len() == expected_cols.len()
    };

    let mut user_counts: BTreeMap<&[SqlCell], usize> = BTreeMap::new();
    for row in user_rows {
        *user_counts.entry(row.as_slice()).or_insert(0) += 1;
    }

    let mut expected_counts: BTreeMap<&[SqlCell], usize> = BTreeMap::new();
    for row in expected_rows {
        *expected_counts.entry(row.as_slice()).or_insert(0) += 1;
    }

    let mut missing_rows = Vec::new();
    let mut extra_rows = Vec::new();
    let mut matched_row_count = 0usize;

    for (row, &exp_n) in &expected_counts {
        let usr_n = user_counts.get(row).copied().unwrap_or(0);
        matched_row_count += exp_n.min(usr_n);
        if exp_n > usr_n {
            for _ in 0..(exp_n - usr_n) {
                missing_rows.push((*row).to_vec());
            }
        }
    }

    for (row, &usr_n) in &user_counts {
        let exp_n = expected_counts.get(row).copied().unwrap_or(0);
        if usr_n > exp_n {
            for _ in 0..(usr_n - exp_n) {
                extra_rows.push((*row).to_vec());
            }
        }
    }

    let row_order_matches = if cfg.check_row_order {
        user_rows == expected_rows
    } else {
        missing_rows.is_empty() && extra_rows.is_empty()
    };

    SqlDiff {
        columns_match,
        row_order_matches,
        missing_rows,
        extra_rows,
        matched_row_count,
    }
}
