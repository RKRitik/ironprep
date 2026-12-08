use crate::theme::{IronTheme, ThemeMode};
use prep_core::error::ConfigIssue;
use prep_core::loader::{ProblemFilter, ProblemRegistry};
use prep_core::model::{Category, Difficulty, ProblemBundle};
use prep_core::workspace::{ProgressState, UserWorkspace};
use std::path::Path;

pub struct AppState {
    pub problems: Vec<ProblemBundle>,
    pub issues: Vec<ConfigIssue>,
    pub filter: ProblemFilter,
    pub selected_problem_id: Option<String>,
    pub workspace: Option<UserWorkspace>,
    pub progress: ProgressState,
    pub theme_mode: ThemeMode,
}

impl AppState {
    pub fn load_default() -> Self {
        let registry = ProblemRegistry::with_defaults();
        let report = registry.load_all(Path::new("problems"));
        let selected_problem_id = report.problems.first().map(|p| p.meta.id.clone());

        let workspace = UserWorkspace::new("user_workspace").ok();
        let progress = workspace
            .as_ref()
            .and_then(|ws| ws.load_progress().ok())
            .unwrap_or_default();

        if let (Some(ws), Some(first)) = (&workspace, report.problems.first()) {
            let _ = ws.ensure_starter_files(first);
        }

        Self {
            problems: report.problems,
            issues: report.issues,
            filter: ProblemFilter::default(),
            selected_problem_id,
            workspace,
            progress,
            theme_mode: ThemeMode::Dark,
        }
    }

    pub fn theme(&self) -> IronTheme {
        IronTheme::from_mode(self.theme_mode)
    }

    pub fn toggle_theme(&mut self) {
        self.theme_mode = match self.theme_mode {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        };
    }

    pub fn filtered_problems(&self) -> Vec<&ProblemBundle> {
        self.filter.apply(&self.problems)
    }

    pub fn selected_problem(&self) -> Option<&ProblemBundle> {
        let id = self.selected_problem_id.as_deref()?;
        self.problems.iter().find(|p| p.meta.id == id)
    }

    pub fn select_problem(&mut self, id: &str) {
        if let Some(bundle) = self.problems.iter().find(|p| p.meta.id == id) {
            self.selected_problem_id = Some(bundle.meta.id.clone());
            if let Some(ws) = &self.workspace {
                let _ = ws.ensure_starter_files(bundle);
            }
        }
    }

    pub fn set_category_filter(&mut self, category: Option<Category>) {
        self.filter.category = category;
    }

    pub fn set_difficulty_filter(&mut self, difficulty: Option<Difficulty>) {
        self.filter.difficulty = difficulty;
    }

    pub fn set_search_query(&mut self, query: String) {
        self.filter.search_query = query;
    }

    pub fn is_solved(&self, id: &str) -> bool {
        self.progress.solved.get(id).copied().unwrap_or(false)
    }

    pub fn toggle_solved(&mut self, id: &str) {
        let next = !self.is_solved(id);
        if let Some(ws) = &self.workspace {
            if let Ok(updated) = ws.mark_solved(id, next) {
                self.progress = updated;
                return;
            }
        }
        self.progress.solved.insert(id.to_string(), next);
    }
}
