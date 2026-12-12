use prep_core::error::ConfigIssue;
use prep_core::layout::{WindowBoundsConfig, WorkspaceLayout, load_layout, save_layout};
use prep_core::loader::{ProblemFilter, ProblemRegistry, collect_available_tags};
use prep_core::model::{CanvasDocument, Category, Difficulty, ProblemBundle, ProblemContent};
use prep_core::problem_sync;
use prep_core::scratchpad::{ScratchpadDocument, load_scratchpad, save_scratchpad};
use prep_core::spaced_repetition::{SolvedRecord, is_due_for_review, now_epoch_secs};
use prep_core::storage::{AppPaths, ContentSource, resolve_paths};
use prep_core::workspace::{ProgressState, UserWorkspace};
use std::path::PathBuf;

pub struct AppState {
    pub problems_dir: PathBuf,
    pub user_workspace_dir: PathBuf,
    pub content_source: ContentSource,
    pub sync_status: String,
    pub problems: Vec<ProblemBundle>,
    pub issues: Vec<ConfigIssue>,
    pub filter: ProblemFilter,
    pub selected_problem_id: Option<String>,
    pub workspace: Option<UserWorkspace>,
    pub progress: ProgressState,
    pub layout: WorkspaceLayout,
    pub due_only: bool,
    pub tags_expanded: bool,
}

impl AppState {
    pub fn load_default() -> Self {
        let paths = resolve_paths().unwrap_or_else(|_| {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            AppPaths {
                problems_dir: cwd.join("problems"),
                user_workspace_dir: cwd.join("user_workspace"),
                source: ContentSource::ExternalDir,
                synced_problems_dir: cwd.join("synced-problems"),
            }
        });
        Self::load_from_paths(paths)
    }

    pub fn load_from_paths(paths: AppPaths) -> Self {
        let registry = ProblemRegistry::with_defaults();
        let report = registry.load_all(&paths.problems_dir);
        let workspace = UserWorkspace::new(&paths.user_workspace_dir).ok();
        let restored_id = workspace
            .as_ref()
            .and_then(UserWorkspace::load_last_opened_problem);
        let selected_problem_id = restored_id
            .filter(|id| report.problems.iter().any(|p| &p.meta.id == id))
            .or_else(|| report.problems.first().map(|p| p.meta.id.clone()));
        let progress = workspace
            .as_ref()
            .and_then(|ws| ws.load_progress().ok())
            .unwrap_or_default();
        let layout = load_layout(&paths.user_workspace_dir);

        if let (Some(ws), Some(selected_id)) = (&workspace, selected_problem_id.as_ref())
            && let Some(selected) = report.problems.iter().find(|p| &p.meta.id == selected_id)
        {
            let _ = ws.ensure_starter_files(selected);
            let _ = ws.save_last_opened_problem(selected_id);
        }

        let state = Self {
            problems_dir: paths.problems_dir,
            user_workspace_dir: paths.user_workspace_dir,
            content_source: paths.source,
            sync_status: String::new(),
            problems: report.problems,
            issues: report.issues,
            filter: ProblemFilter::default(),
            selected_problem_id,
            workspace,
            progress,
            layout,
            due_only: false,
            tags_expanded: false,
        };

        // Refresh the problem bank in the background when not running from a local repo.
        if state.content_source != ContentSource::ExternalDir {
            std::thread::spawn(|| {
                let _ = problem_sync::sync_problems_from_github();
            });
        }

        state
    }

    pub fn content_source_label(&self) -> &'static str {
        self.content_source.label()
    }

    pub fn sync_problems_from_github(&mut self) {
        self.sync_status = "Syncing...".to_string();
        match problem_sync::sync_problems_from_github() {
            Ok(report) => {
                let short = if report.commit_sha.len() > 7 {
                    &report.commit_sha[..7]
                } else {
                    &report.commit_sha
                };
                self.sync_status = if report.updated {
                    format!("Synced {short}")
                } else {
                    "Up to date".to_string()
                };
                if self.content_source != ContentSource::ExternalDir {
                    self.problems_dir = report.problems_dir;
                    self.content_source = ContentSource::SyncedGitHub;
                    self.reload_problems();
                }
            }
            Err(err) => {
                self.sync_status = format!("Sync failed: {err}");
            }
        }
    }

    pub fn reload_problems(&mut self) {
        let registry = ProblemRegistry::with_defaults();
        let report = registry.load_all(&self.problems_dir);
        let selected = self.selected_problem_id.clone();
        self.problems = report.problems;
        self.issues = report.issues;
        let has_selected = selected
            .as_ref()
            .is_some_and(|id| self.problems.iter().any(|p| &p.meta.id == id));
        if !has_selected {
            self.selected_problem_id = self.problems.first().map(|p| p.meta.id.clone());
            if let (Some(ws), Some(id)) = (&self.workspace, self.selected_problem_id.as_deref()) {
                let _ = ws.save_last_opened_problem(id);
            }
        }
        if let (Some(ws), Some(sel)) = (&self.workspace, self.selected_problem_id.clone())
            && let Some(bundle) = self.problems.iter().find(|p| p.meta.id == sel)
        {
            let _ = ws.ensure_starter_files(bundle);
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
                let _ = ws.save_last_opened_problem(&bundle.meta.id);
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

    pub fn toggle_tags_expanded(&mut self) {
        self.tags_expanded = !self.tags_expanded;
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
        let _ = save_layout(&self.user_workspace_dir, &self.layout);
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
        load_scratchpad(&self.user_workspace_dir, slug)
    }

    pub fn save_scratchpad_for(&self, slug: &str, doc: &ScratchpadDocument) {
        let _ = save_scratchpad(&self.user_workspace_dir, slug, doc);
    }

    pub fn reset_layout(&mut self) {
        let window = self.layout.window;
        self.layout = WorkspaceLayout {
            window,
            ..WorkspaceLayout::default()
        };
        self.save_layout();
    }

    pub fn load_design_canvas(&self, slug: &str) -> Option<CanvasDocument> {
        let path = self
            .user_workspace_dir
            .join("system-design")
            .join(slug)
            .join("design.canvas.json");
        let raw = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub fn reference_canvas_for(&self, slug: &str) -> Option<CanvasDocument> {
        let bundle = self.problems.iter().find(|p| p.slug == slug)?;
        match &bundle.content {
            ProblemContent::SystemDesign {
                reference_canvas, ..
            } => Some(reference_canvas.clone()),
            _ => None,
        }
    }

    pub fn save_design_canvas(&self, slug: &str, document: &CanvasDocument) {
        let dir = self.user_workspace_dir.join("system-design").join(slug);
        if std::fs::create_dir_all(&dir).is_ok()
            && let Ok(raw) = serde_json::to_string_pretty(document)
        {
            let _ = std::fs::write(dir.join("design.canvas.json"), raw);
        }
    }
}
