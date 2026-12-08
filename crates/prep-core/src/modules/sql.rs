use crate::error::{ConfigIssue, ConfigIssueKind};
use crate::model::{Category, ProblemContent, ProblemMeta};
use crate::modules::{ProblemModule, read_required_file};
use rusqlite::Connection;
use std::path::Path;

/// Independent validator and loader for SQL lessons (`problems/sql/<slug>`).
pub struct SqlModule {
    /// When true, dry-runs `setup.sql` and `solution.sql` in an ephemeral in-memory SQLite DB.
    pub verify_sql_execution: bool,
}

impl Default for SqlModule {
    fn default() -> Self {
        Self {
            verify_sql_execution: true,
        }
    }
}

impl ProblemModule for SqlModule {
    fn category(&self) -> Category {
        Category::Sql
    }

    fn validate_and_load(
        &self,
        slug: &str,
        dir: &Path,
        meta: &ProblemMeta,
    ) -> Result<ProblemContent, Vec<ConfigIssue>> {
        let mut issues = Vec::new();
        let cat = Category::Sql;

        let setup_sql = read_required_file(slug, cat, dir, "setup.sql", &mut issues);
        let solution_sql = read_required_file(slug, cat, dir, "solution.sql", &mut issues);

        if let Some(cfg) = &meta.sql_config {
            if let Some(ms) = cfg.max_execution_ms
                && ms == 0
            {
                issues.push(ConfigIssue {
                    problem_slug: slug.to_string(),
                    category: cat.as_str().to_string(),
                    path: dir.join("meta.toml"),
                    kind: ConfigIssueKind::SchemaMismatch {
                        detail: "[sql_config].max_execution_ms must be > 0".to_string(),
                    },
                });
            }

            if cfg.allow_ddl
                && let Some(marker) = &cfg.target_query_marker
            {
                if marker.trim().is_empty() {
                    issues.push(ConfigIssue {
                        problem_slug: slug.to_string(),
                        category: cat.as_str().to_string(),
                        path: dir.join("meta.toml"),
                        kind: ConfigIssueKind::SchemaMismatch {
                            detail: "[sql_config].target_query_marker must not be empty"
                                .to_string(),
                        },
                    });
                } else if let Some(sol) = &solution_sql
                    && !sol.contains(marker.as_str())
                {
                    issues.push(ConfigIssue {
                        problem_slug: slug.to_string(),
                        category: cat.as_str().to_string(),
                        path: dir.join("solution.sql"),
                        kind: ConfigIssueKind::SchemaMismatch {
                            detail: format!(
                                "solution.sql must contain target_query_marker '{marker}' when allow_ddl = true"
                            ),
                        },
                    });
                }
            }
        }

        if self.verify_sql_execution
            && let (Some(setup), Some(solution)) = (&setup_sql, &solution_sql)
        {
            validate_sql_dry_run(slug, dir, setup, solution, &mut issues);
        }

        if issues.is_empty() {
            Ok(ProblemContent::Sql {
                setup_sql: setup_sql.unwrap(),
                solution_sql: solution_sql.unwrap(),
            })
        } else {
            Err(issues)
        }
    }
}

fn validate_sql_dry_run(
    slug: &str,
    dir: &Path,
    setup_sql: &str,
    solution_sql: &str,
    issues: &mut Vec<ConfigIssue>,
) {
    let conn = match Connection::open_in_memory() {
        Ok(c) => c,
        Err(err) => {
            issues.push(ConfigIssue {
                problem_slug: slug.to_string(),
                category: Category::Sql.as_str().to_string(),
                path: dir.join("setup.sql"),
                kind: ConfigIssueKind::SqlValidationFailed {
                    file: "setup.sql".to_string(),
                    detail: format!("failed to open in-memory SQLite: {err}"),
                },
            });
            return;
        }
    };

    if let Err(err) = conn.execute_batch(setup_sql) {
        issues.push(ConfigIssue {
            problem_slug: slug.to_string(),
            category: Category::Sql.as_str().to_string(),
            path: dir.join("setup.sql"),
            kind: ConfigIssueKind::SqlValidationFailed {
                file: "setup.sql".to_string(),
                detail: err.to_string(),
            },
        });
        return;
    }

    if let Err(err) = conn.execute_batch(solution_sql) {
        issues.push(ConfigIssue {
            problem_slug: slug.to_string(),
            category: Category::Sql.as_str().to_string(),
            path: dir.join("solution.sql"),
            kind: ConfigIssueKind::SqlValidationFailed {
                file: "solution.sql".to_string(),
                detail: err.to_string(),
            },
        });
    }
}
