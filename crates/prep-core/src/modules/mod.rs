pub mod dsa;
pub mod sql;
pub mod sysdesign;

use crate::error::{ConfigIssue, ConfigIssueKind};
use crate::model::{Category, ProblemContent, ProblemMeta};
use std::fs;
use std::path::Path;

/// Independent, swappable lesson module contract.
///
/// Each category (`dsa`, `sql`, `system-design`, or future extensions) implements
/// this trait so validation and loading logic remain decoupled and testable.
pub trait ProblemModule: Send + Sync {
    fn category(&self) -> Category;

    fn validate_and_load(
        &self,
        slug: &str,
        dir: &Path,
        meta: &ProblemMeta,
    ) -> Result<ProblemContent, Vec<ConfigIssue>>;
}

/// Shared helper to read a required non-empty UTF-8 file from a problem directory.
pub(crate) fn read_required_file(
    slug: &str,
    category: Category,
    dir: &Path,
    filename: &str,
    issues: &mut Vec<ConfigIssue>,
) -> Option<String> {
    let path = dir.join(filename);
    if !path.exists() {
        issues.push(ConfigIssue {
            problem_slug: slug.to_string(),
            category: category.as_str().to_string(),
            path,
            kind: ConfigIssueKind::MissingRequiredFile {
                file: filename.to_string(),
            },
        });
        return None;
    }

    match fs::read_to_string(&path) {
        Ok(content) if content.trim().is_empty() => {
            issues.push(ConfigIssue {
                problem_slug: slug.to_string(),
                category: category.as_str().to_string(),
                path,
                kind: ConfigIssueKind::EmptyFile {
                    file: filename.to_string(),
                },
            });
            None
        }
        Ok(content) => Some(content),
        Err(err) => {
            issues.push(ConfigIssue {
                problem_slug: slug.to_string(),
                category: category.as_str().to_string(),
                path,
                kind: ConfigIssueKind::SchemaMismatch {
                    detail: format!("failed to read '{filename}': {err}"),
                },
            });
            None
        }
    }
}
