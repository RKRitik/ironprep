use crate::error::{ConfigIssue, ConfigIssueKind, PrepError};
use crate::model::{Category, Difficulty, ProblemBundle, ProblemMeta};
use crate::modules::dsa::DsaModule;
use crate::modules::sql::SqlModule;
use crate::modules::sysdesign::SysDesignModule;
use crate::modules::{ProblemModule, read_required_file};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::str::FromStr;

/// Search & category/difficulty filter for the problem browser.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ProblemFilter {
    pub search_query: String,
    pub category: Option<Category>,
    pub difficulty: Option<Difficulty>,
}

impl ProblemFilter {
    pub fn apply<'a>(&self, problems: &'a [ProblemBundle]) -> Vec<&'a ProblemBundle> {
        let q = self.search_query.trim().to_lowercase();
        problems
            .iter()
            .filter(|p| {
                if let Some(cat) = self.category
                    && p.meta.category != cat
                {
                    return false;
                }
                if let Some(diff) = self.difficulty
                    && p.meta.difficulty != diff
                {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                p.meta.title.to_lowercase().contains(&q)
                    || p.meta.id.to_lowercase().contains(&q)
                    || p.slug.to_lowercase().contains(&q)
                    || p.meta.tags.iter().any(|t| t.to_lowercase().contains(&q))
            })
            .collect()
    }
}

#[derive(Debug, Default)]
pub struct LoadReport {
    pub problems: Vec<ProblemBundle>,
    pub issues: Vec<ConfigIssue>,
}

impl LoadReport {
    pub fn into_result(self) -> Result<Vec<ProblemBundle>, PrepError> {
        if self.issues.is_empty() {
            Ok(self.problems)
        } else {
            Err(PrepError::ValidationFailed(self.issues))
        }
    }
}

/// Pluggable registry mapping each `Category` to its independent `ProblemModule`.
pub struct ProblemRegistry {
    modules: HashMap<Category, Box<dyn ProblemModule>>,
}

impl ProblemRegistry {
    pub fn empty() -> Self {
        Self {
            modules: HashMap::new(),
        }
    }

    pub fn with_defaults() -> Self {
        let mut reg = Self::empty();
        reg.register(Box::new(DsaModule));
        reg.register(Box::new(SqlModule::default()));
        reg.register(Box::new(SysDesignModule));
        reg
    }

    /// Registers or replaces the module for `module.category()`.
    pub fn register(&mut self, module: Box<dyn ProblemModule>) {
        self.modules.insert(module.category(), module);
    }

    pub fn load_all(&self, problems_root: &Path) -> LoadReport {
        let mut report = LoadReport::default();
        let Ok(cat_entries) = fs::read_dir(problems_root) else {
            return report;
        };

        let mut cat_dirs: Vec<_> = cat_entries
            .filter_map(Result::ok)
            .filter(|e| e.path().is_dir())
            .collect();
        cat_dirs.sort_by_key(|e| e.file_name());

        for cat_entry in cat_dirs {
            let cat_name = cat_entry.file_name().to_string_lossy().to_string();
            let Ok(prob_entries) = fs::read_dir(cat_entry.path()) else {
                continue;
            };
            let mut prob_dirs: Vec<_> = prob_entries
                .filter_map(Result::ok)
                .filter(|e| e.path().is_dir())
                .collect();
            prob_dirs.sort_by_key(|e| e.file_name());

            for prob_entry in prob_dirs {
                let slug = prob_entry.file_name().to_string_lossy().to_string();
                match self.load_problem(&cat_name, &slug, &prob_entry.path()) {
                    Ok(bundle) => report.problems.push(bundle),
                    Err(mut errs) => report.issues.append(&mut errs),
                }
            }
        }

        report
    }

    pub fn load_problem(
        &self,
        category_dir_name: &str,
        slug: &str,
        dir: &Path,
    ) -> Result<ProblemBundle, Vec<ConfigIssue>> {
        let dir_category = Category::from_str(category_dir_name).map_err(|_| {
            vec![ConfigIssue {
                problem_slug: slug.to_string(),
                category: category_dir_name.to_string(),
                path: dir.to_path_buf(),
                kind: ConfigIssueKind::UnknownCategory {
                    category: category_dir_name.to_string(),
                },
            }]
        })?;

        let mut issues = Vec::new();
        let meta_raw = match read_required_file(slug, dir_category, dir, "meta.toml", &mut issues)
        {
            Some(raw) => raw,
            None => return Err(issues),
        };

        let meta: ProblemMeta = toml::from_str(&meta_raw).map_err(|err| {
            vec![ConfigIssue {
                problem_slug: slug.to_string(),
                category: dir_category.as_str().to_string(),
                path: dir.join("meta.toml"),
                kind: ConfigIssueKind::InvalidToml {
                    file: "meta.toml".to_string(),
                    detail: err.to_string(),
                },
            }]
        })?;

        if meta.category != dir_category {
            return Err(vec![ConfigIssue {
                problem_slug: slug.to_string(),
                category: dir_category.as_str().to_string(),
                path: dir.join("meta.toml"),
                kind: ConfigIssueKind::CategoryMismatch {
                    expected: dir_category.as_str().to_string(),
                    actual: meta.category.as_str().to_string(),
                },
            }]);
        }

        let prompt_md = read_required_file(slug, dir_category, dir, "prompt.md", &mut issues);

        let module = self.modules.get(&dir_category).ok_or_else(|| {
            vec![ConfigIssue {
                problem_slug: slug.to_string(),
                category: dir_category.as_str().to_string(),
                path: dir.to_path_buf(),
                kind: ConfigIssueKind::UnknownCategory {
                    category: dir_category.as_str().to_string(),
                },
            }]
        })?;

        let content = match module.validate_and_load(slug, dir, &meta) {
            Ok(c) => Some(c),
            Err(mut mod_issues) => {
                issues.append(&mut mod_issues);
                None
            }
        };

        if issues.is_empty() {
            Ok(ProblemBundle {
                slug: slug.to_string(),
                dir: dir.to_path_buf(),
                meta,
                prompt_md: prompt_md.unwrap(),
                content: content.unwrap(),
            })
        } else {
            Err(issues)
        }
    }
}
