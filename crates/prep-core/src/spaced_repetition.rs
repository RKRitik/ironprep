use crate::model::{Category, ProblemBundle};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

const DAY_SECS: u64 = 86_400;

/// Fibonacci spaced-repetition intervals in days.
pub const FIBONACCI_DAYS: &[u64] = &[1, 2, 3, 5, 8, 13, 21, 34, 55, 89];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SolvedRecord {
    pub solved_at_epoch_secs: u64,
    #[serde(default)]
    pub review_count: u32,
    #[serde(default)]
    pub last_reviewed_at_epoch_secs: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DueReview {
    pub problem_id: String,
    pub title: String,
    pub slug: String,
    pub category: Category,
    pub review_count: u32,
    pub next_review_epoch_secs: u64,
    pub overdue_secs: u64,
}

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn fibonacci_interval_days(review_count: u32) -> u64 {
    let idx = (review_count as usize).min(FIBONACCI_DAYS.len() - 1);
    FIBONACCI_DAYS[idx]
}

pub fn next_review_epoch_secs(record: &SolvedRecord) -> u64 {
    let anchor = record
        .last_reviewed_at_epoch_secs
        .unwrap_or(record.solved_at_epoch_secs);
    let interval_secs = fibonacci_interval_days(record.review_count).saturating_mul(DAY_SECS);
    anchor.saturating_add(interval_secs)
}

pub fn is_due_for_review(record: &SolvedRecord, now_secs: u64) -> bool {
    now_secs >= next_review_epoch_secs(record)
}

pub fn collect_due_reviews(
    problems: &[ProblemBundle],
    records: &std::collections::HashMap<String, SolvedRecord>,
    now_secs: u64,
) -> Vec<DueReview> {
    let mut due: Vec<DueReview> = problems
        .iter()
        .filter_map(|p| {
            let rec = records.get(&p.meta.id)?;
            let next_ts = next_review_epoch_secs(rec);
            if now_secs >= next_ts {
                Some(DueReview {
                    problem_id: p.meta.id.clone(),
                    title: p.meta.title.clone(),
                    slug: p.slug.clone(),
                    category: p.meta.category,
                    review_count: rec.review_count,
                    next_review_epoch_secs: next_ts,
                    overdue_secs: now_secs - next_ts,
                })
            } else {
                None
            }
        })
        .collect();

    due.sort_by_key(|a| std::cmp::Reverse(a.overdue_secs));
    due
}

/// Formats a UTC Unix timestamp (seconds) as `YYYY-MM-DD` using Howard Hinnant's civil-from-days algorithm.
pub fn format_epoch_date(epoch_secs: u64) -> String {
    let z = (epoch_secs / DAY_SECS) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!("{year:04}-{m:02}-{d:02}")
}
