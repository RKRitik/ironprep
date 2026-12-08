use crate::error::{ConfigIssue, ConfigIssueKind};
use crate::model::{Category, DsaTestCase, ProblemContent, ProblemMeta};
use crate::modules::{ProblemModule, read_required_file};
use std::path::Path;

/// Independent validator and loader for DSA lessons (`problems/dsa/<slug>`).
pub struct DsaModule;

impl ProblemModule for DsaModule {
    fn category(&self) -> Category {
        Category::Dsa
    }

    fn validate_and_load(
        &self,
        slug: &str,
        dir: &Path,
        meta: &ProblemMeta,
    ) -> Result<ProblemContent, Vec<ConfigIssue>> {
        let mut issues = Vec::new();
        let cat = Category::Dsa;

        match &meta.dsa_config {
            None => issues.push(ConfigIssue {
                problem_slug: slug.to_string(),
                category: cat.as_str().to_string(),
                path: dir.join("meta.toml"),
                kind: ConfigIssueKind::SchemaMismatch {
                    detail: "missing required [dsa_config] section in meta.toml".to_string(),
                },
            }),
            Some(cfg) => {
                if cfg.entry_function.trim().is_empty() {
                    issues.push(ConfigIssue {
                        problem_slug: slug.to_string(),
                        category: cat.as_str().to_string(),
                        path: dir.join("meta.toml"),
                        kind: ConfigIssueKind::SchemaMismatch {
                            detail: "[dsa_config].entry_function must not be empty".to_string(),
                        },
                    });
                }
                if cfg.java_method_signature.trim().is_empty() {
                    issues.push(ConfigIssue {
                        problem_slug: slug.to_string(),
                        category: cat.as_str().to_string(),
                        path: dir.join("meta.toml"),
                        kind: ConfigIssueKind::SchemaMismatch {
                            detail: "[dsa_config].java_method_signature must not be empty"
                                .to_string(),
                        },
                    });
                }
                if cfg.timeout_ms == 0 {
                    issues.push(ConfigIssue {
                        problem_slug: slug.to_string(),
                        category: cat.as_str().to_string(),
                        path: dir.join("meta.toml"),
                        kind: ConfigIssueKind::SchemaMismatch {
                            detail: "[dsa_config].timeout_ms must be > 0".to_string(),
                        },
                    });
                }
            }
        }

        let starter_js = read_required_file(slug, cat, dir, "starter.js", &mut issues);
        let starter_java = read_required_file(slug, cat, dir, "starter.java", &mut issues);
        let tests_raw = read_required_file(slug, cat, dir, "tests.json", &mut issues);

        let tests = tests_raw.and_then(|raw| {
            match serde_json::from_str::<Vec<DsaTestCase>>(&raw) {
                Ok(parsed) if parsed.is_empty() => {
                    issues.push(ConfigIssue {
                        problem_slug: slug.to_string(),
                        category: cat.as_str().to_string(),
                        path: dir.join("tests.json"),
                        kind: ConfigIssueKind::SchemaMismatch {
                            detail: "tests.json must contain at least one test case".to_string(),
                        },
                    });
                    None
                }
                Ok(parsed) => {
                    for (idx, tc) in parsed.iter().enumerate() {
                        if tc.name.trim().is_empty() {
                            issues.push(ConfigIssue {
                                problem_slug: slug.to_string(),
                                category: cat.as_str().to_string(),
                                path: dir.join("tests.json"),
                                kind: ConfigIssueKind::SchemaMismatch {
                                    detail: format!("tests.json[{idx}].name must not be empty"),
                                },
                            });
                        }
                    }
                    Some(parsed)
                }
                Err(err) => {
                    issues.push(ConfigIssue {
                        problem_slug: slug.to_string(),
                        category: cat.as_str().to_string(),
                        path: dir.join("tests.json"),
                        kind: ConfigIssueKind::InvalidJson {
                            file: "tests.json".to_string(),
                            detail: err.to_string(),
                        },
                    });
                    None
                }
            }
        });

        if issues.is_empty() {
            Ok(ProblemContent::Dsa {
                starter_js: starter_js.unwrap(),
                starter_java: starter_java.unwrap(),
                tests: tests.unwrap(),
            })
        } else {
            Err(issues)
        }
    }
}
