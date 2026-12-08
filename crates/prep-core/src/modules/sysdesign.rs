use crate::error::{ConfigIssue, ConfigIssueKind};
use crate::model::{CanvasDocument, Category, ProblemContent, ProblemMeta};
use crate::modules::{ProblemModule, read_required_file};
use std::collections::HashSet;
use std::path::Path;

/// Independent validator and loader for System Design lessons (`problems/system-design/<slug>`).
pub struct SysDesignModule;

impl ProblemModule for SysDesignModule {
    fn category(&self) -> Category {
        Category::SystemDesign
    }

    fn validate_and_load(
        &self,
        slug: &str,
        dir: &Path,
        meta: &ProblemMeta,
    ) -> Result<ProblemContent, Vec<ConfigIssue>> {
        let mut issues = Vec::new();
        let cat = Category::SystemDesign;

        for (idx, mcq) in meta.mcqs.iter().enumerate() {
            if mcq.id.trim().is_empty() || mcq.question.trim().is_empty() {
                issues.push(ConfigIssue {
                    problem_slug: slug.to_string(),
                    category: cat.as_str().to_string(),
                    path: dir.join("meta.toml"),
                    kind: ConfigIssueKind::McqValidationError {
                        detail: format!("mcqs[{idx}] id and question must not be empty"),
                    },
                });
            }
            if mcq.options.len() < 2 {
                issues.push(ConfigIssue {
                    problem_slug: slug.to_string(),
                    category: cat.as_str().to_string(),
                    path: dir.join("meta.toml"),
                    kind: ConfigIssueKind::McqValidationError {
                        detail: format!("mcqs[{idx}] must have at least 2 options"),
                    },
                });
            }
            if mcq.answer_index >= mcq.options.len() {
                issues.push(ConfigIssue {
                    problem_slug: slug.to_string(),
                    category: cat.as_str().to_string(),
                    path: dir.join("meta.toml"),
                    kind: ConfigIssueKind::McqValidationError {
                        detail: format!(
                            "mcqs[{idx}].answer_index ({}) is out of bounds for {} options",
                            mcq.answer_index,
                            mcq.options.len()
                        ),
                    },
                });
            }
        }

        let starter_canvas =
            load_and_validate_canvas(slug, dir, "starter.canvas.json", &mut issues);
        let reference_canvas =
            load_and_validate_canvas(slug, dir, "reference.canvas.json", &mut issues);

        if issues.is_empty() {
            Ok(ProblemContent::SystemDesign {
                starter_canvas: starter_canvas.unwrap(),
                reference_canvas: reference_canvas.unwrap(),
            })
        } else {
            Err(issues)
        }
    }
}

fn load_and_validate_canvas(
    slug: &str,
    dir: &Path,
    filename: &str,
    issues: &mut Vec<ConfigIssue>,
) -> Option<CanvasDocument> {
    let cat = Category::SystemDesign;
    let raw = read_required_file(slug, cat, dir, filename, issues)?;
    let doc: CanvasDocument = match serde_json::from_str(&raw) {
        Ok(d) => d,
        Err(err) => {
            issues.push(ConfigIssue {
                problem_slug: slug.to_string(),
                category: cat.as_str().to_string(),
                path: dir.join(filename),
                kind: ConfigIssueKind::InvalidJson {
                    file: filename.to_string(),
                    detail: err.to_string(),
                },
            });
            return None;
        }
    };

    if doc.version != 1 {
        issues.push(ConfigIssue {
            problem_slug: slug.to_string(),
            category: cat.as_str().to_string(),
            path: dir.join(filename),
            kind: ConfigIssueKind::CanvasIntegrityError {
                detail: format!(
                    "{filename} has unsupported version {}, expected 1",
                    doc.version
                ),
            },
        });
    }

    let mut node_ids = HashSet::new();
    for node in &doc.nodes {
        if !node_ids.insert(node.id.as_str()) {
            issues.push(ConfigIssue {
                problem_slug: slug.to_string(),
                category: cat.as_str().to_string(),
                path: dir.join(filename),
                kind: ConfigIssueKind::CanvasIntegrityError {
                    detail: format!("{filename} has duplicate node id '{}'", node.id),
                },
            });
        }
    }

    for edge in &doc.edges {
        if !node_ids.contains(edge.from_node.as_str()) || !node_ids.contains(edge.to_node.as_str())
        {
            issues.push(ConfigIssue {
                problem_slug: slug.to_string(),
                category: cat.as_str().to_string(),
                path: dir.join(filename),
                kind: ConfigIssueKind::CanvasIntegrityError {
                    detail: format!(
                        "{filename} edge '{}' references missing node ('{}' -> '{}')",
                        edge.id, edge.from_node, edge.to_node
                    ),
                },
            });
        }
    }

    Some(doc)
}
