use prep_core::error::ConfigIssue;
use prep_core::layout::{WindowBoundsConfig, WorkspaceLayout, load_layout, save_layout};
use prep_core::loader::{ProblemFilter, ProblemRegistry, collect_available_tags};
use prep_core::model::{Category, Difficulty, ProblemBundle};
use prep_core::scratchpad::{ScratchpadDocument, load_scratchpad, save_scratchpad};
use prep_core::spaced_repetition::{SolvedRecord, is_due_for_review, now_epoch_secs};
use prep_core::workspace::{ProgressState, UserWorkspace};
use std::path::{Path, PathBuf};

pub struct AppState {
    pub root_dir: PathBuf,
    pub problems: Vec<ProblemBundle>,
    pub issues: Vec<ConfigIssue>,
    pub filter: ProblemFilter,
    pub selected_problem_id: Option<String>,
    pub workspace: Option<UserWorkspace>,
    pub progress: ProgressState,
    pub layout: WorkspaceLayout,
    pub due_only: bool,
}

/// Resolves the IronPrep repository/data root (`<root>/problems`) so launching the
/// binary from `target/release/`, `~/.cargo/bin`, or Explorer still finds `problems/`.
pub fn resolve_app_root() -> PathBuf {
    if let Some(env_home) = std::env::var_os("IRONPREP_HOME") {
        let candidate = PathBuf::from(env_home);
        if candidate.join("problems").is_dir() {
            return candidate;
        }
    }

    if let Ok(cwd) = std::env::current_dir()
        && let Some(found) = find_problems_ancestor(&cwd)
    {
        return found;
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
        && let Some(found) = find_problems_ancestor(exe_dir)
    {
        return found;
    }

    if let Some(manifest_root) = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        && manifest_root.join("problems").is_dir()
    {
        return manifest_root.to_path_buf();
    }

    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn find_problems_ancestor(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| dir.join("problems").is_dir())
        .map(Path::to_path_buf)
}

impl AppState {
    pub fn load_default() -> Self {
        let root_dir = resolve_app_root();
        Self::load_from_root(root_dir)
    }

    pub fn load_from_root(root_dir: PathBuf) -> Self {
        let registry = ProblemRegistry::with_defaults();
        let report = registry.load_all(&root_dir.join("problems"));
        let selected_problem_id = report.problems.first().map(|p| p.meta.id.clone());

        let ws_dir = root_dir.join("user_workspace");
        let workspace = UserWorkspace::new(&ws_dir).ok();
        let progress = workspace
            .as_ref()
            .and_then(|ws| ws.load_progress().ok())
            .unwrap_or_default();
        let layout = load_layout(&ws_dir);

        if let (Some(ws), Some(first)) = (&workspace, report.problems.first()) {
            let _ = ws.ensure_starter_files(first);
        }

        Self {
            root_dir,
            problems: report.problems,
            issues: report.issues,
            filter: ProblemFilter::default(),
            selected_problem_id,
            workspace,
            progress,
            layout,
            due_only: false,
        }
    }

    pub fn filtered_problems(&self) -> Vec<&ProblemBundle> {
        let base = self.filter.apply(&self.problems);
        if !self.due_only {
            return base;
        }
        let now = now_epoch_secs();
        base.into_iter()
            .filter(|p| {
                self.progress
                    .records
                    .get(&p.meta.id)
                    .is_some_and(|rec| is_due_for_review(rec, now))
            })
            .collect()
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
        if let Some(tag) = &self.filter.tag
            && !collect_available_tags(&self.problems, category).contains(tag)
        {
            self.filter.tag = None;
        }
    }

    pub fn set_difficulty_filter(&mut self, difficulty: Option<Difficulty>) {
        self.filter.difficulty = difficulty;
    }

    pub fn set_tag_filter(&mut self, tag: Option<String>) {
        self.filter.tag = tag;
    }

    pub fn available_tags(&self) -> Vec<String> {
        collect_available_tags(&self.problems, self.filter.category)
    }

    pub fn set_search_query(&mut self, query: String) {
        self.filter.search_query = query;
    }

    pub fn is_solved(&self, id: &str) -> bool {
        self.progress.solved.get(id).copied().unwrap_or(false)
    }

    pub fn toggle_solved(&mut self, id: &str) {
        let next = !self.is_solved(id);
        self.mark_solved(id, next);
    }

    pub fn mark_solved(&mut self, id: &str, solved: bool) {
        if let Some(ws) = &self.workspace
            && let Ok(updated) = ws.mark_solved(id, solved)
        {
            self.progress = updated;
            return;
        }
        self.progress.solved.insert(id.to_string(), solved);
        if solved {
            self.progress
                .records
                .entry(id.to_string())
                .or_insert(SolvedRecord {
                    solved_at_epoch_secs: now_epoch_secs(),
                    review_count: 0,
                    last_reviewed_at_epoch_secs: None,
                });
        } else {
            self.progress.records.remove(id);
        }
    }

    pub fn toggle_due_only(&mut self) {
        self.due_only = !self.due_only;
    }

    pub fn solved_record(&self, id: &str) -> Option<&SolvedRecord> {
        self.progress.records.get(id)
    }

    pub fn is_due_for_review(&self, id: &str) -> bool {
        let now = now_epoch_secs();
        self.progress
            .records
            .get(id)
            .is_some_and(|rec| is_due_for_review(rec, now))
    }

    pub fn due_count(&self) -> usize {
        let now = now_epoch_secs();
        self.problems
            .iter()
            .filter(|p| {
                self.progress
                    .records
                    .get(&p.meta.id)
                    .is_some_and(|rec| is_due_for_review(rec, now))
            })
            .count()
    }

    pub fn mark_reviewed(&mut self, id: &str) {
        let now = now_epoch_secs();
        if let Some(ws) = &self.workspace
            && let Ok(updated) = ws.mark_reviewed(id, now)
        {
            self.progress = updated;
            return;
        }
        if let Some(rec) = self.progress.records.get_mut(id) {
            rec.review_count = rec.review_count.saturating_add(1);
            rec.last_reviewed_at_epoch_secs = Some(now);
        }
    }

    pub fn save_layout(&self) {
        let ws_dir = self.root_dir.join("user_workspace");
        let _ = save_layout(&ws_dir, &self.layout);
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.layout.zoom = zoom;
        self.layout = self.layout.clone().sanitized();
        self.save_layout();
    }

    pub fn set_window_bounds(&mut self, bounds: WindowBoundsConfig) {
        if self.layout.window == Some(bounds) {
            return;
        }
        self.layout.window = Some(bounds);
        self.layout = self.layout.clone().sanitized();
        self.save_layout();
    }

    pub fn set_pane_sizes(&mut self, sizes: [f32; 3]) {
        if self.layout.pane_sizes == sizes {
            return;
        }
        self.layout.pane_sizes = sizes;
        self.layout = self.layout.clone().sanitized();
        self.save_layout();
    }

    pub fn move_pane(&mut self, from_ix: usize, to_ix: usize) -> bool {
        if self.layout.move_pane(from_ix, to_ix) {
            self.save_layout();
            true
        } else {
            false
        }
    }

    pub fn set_sql_split_sizes(&mut self, sizes: [f32; 2]) {
        if self.layout.sql_split_sizes == sizes {
            return;
        }
        self.layout.sql_split_sizes = sizes;
        self.layout = self.layout.clone().sanitized();
        self.save_layout();
    }

    pub fn set_dsa_split_sizes(&mut self, sizes: [f32; 2]) {
        if self.layout.dsa_split_sizes == sizes {
            return;
        }
        self.layout.dsa_split_sizes = sizes;
        self.layout = self.layout.clone().sanitized();
        self.save_layout();
    }

    pub fn set_prompt_split_sizes(&mut self, sizes: [f32; 2]) {
        if self.layout.prompt_split_sizes == sizes {
            return;
        }
        self.layout.prompt_split_sizes = sizes;
        self.layout = self.layout.clone().sanitized();
        self.save_layout();
    }

    pub fn load_scratchpad_for(&self, slug: &str) -> ScratchpadDocument {
        load_scratchpad(&self.root_dir.join("user_workspace"), slug)
    }

    pub fn save_scratchpad_for(&self, slug: &str, doc: &ScratchpadDocument) {
        let _ = save_scratchpad(&self.root_dir.join("user_workspace"), slug, doc);
    }

    pub fn reset_layout(&mut self) {
        let window = self.layout.window;
        self.layout = WorkspaceLayout {
            window,
            ..WorkspaceLayout::default()
        };
        self.save_layout();
    }
}
