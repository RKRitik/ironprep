use crate::error::PrepError;
use crate::model::{ProblemBundle, ProblemContent};
use crate::runner_dsa::DsaLanguage;
use crate::runner_sql::starter_sql_for;
use crate::spaced_repetition::{DueReview, SolvedRecord, collect_due_reviews, now_epoch_secs};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ProgressState {
    pub solved: HashMap<String, bool>,
    #[serde(default)]
    pub records: HashMap<String, SolvedRecord>,
}

/// Manages local user state under `./user_workspace/` without mutating `./problems/`.
pub struct UserWorkspace {
    root: PathBuf,
}

impl UserWorkspace {
    pub fn new(root: impl AsRef<Path>) -> Result<Self, PrepError> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root)?;
        let progress_path = root.join("progress.json");
        if !progress_path.exists() {
            let empty = serde_json::to_string_pretty(&ProgressState::default())
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
            fs::write(progress_path, empty)?;
        }
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn progress_path(&self) -> PathBuf {
        self.root.join("progress.json")
    }

    pub fn load_progress(&self) -> Result<ProgressState, PrepError> {
        let raw = fs::read_to_string(self.progress_path())?;
        serde_json::from_str(&raw)
            .map_err(|e| PrepError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))
    }

    pub fn save_progress(&self, state: &ProgressState) -> Result<(), PrepError> {
        let raw = serde_json::to_string_pretty(state)
            .map_err(|e| PrepError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;
        fs::write(self.progress_path(), raw)?;
        Ok(())
    }

    pub fn load_last_opened_problem(&self) -> Option<String> {
        let raw = fs::read_to_string(self.root.join("last-opened-problem.json")).ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub fn save_last_opened_problem(&self, problem_id: &str) -> Result<(), PrepError> {
        let raw = serde_json::to_string(problem_id)
            .map_err(|e| PrepError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;
        fs::write(self.root.join("last-opened-problem.json"), raw)?;
        Ok(())
    }

    pub fn is_solved(&self, problem_id: &str) -> Result<bool, PrepError> {
        let state = self.load_progress()?;
        Ok(state.solved.get(problem_id).copied().unwrap_or(false))
    }

    pub fn mark_solved(&self, problem_id: &str, solved: bool) -> Result<ProgressState, PrepError> {
        self.mark_solved_at(problem_id, solved, now_epoch_secs())
    }

    pub fn mark_solved_at(
        &self,
        problem_id: &str,
        solved: bool,
        now_secs: u64,
    ) -> Result<ProgressState, PrepError> {
        let mut state = self.load_progress()?;
        state.solved.insert(problem_id.to_string(), solved);
        if solved {
            state
                .records
                .entry(problem_id.to_string())
                .or_insert(SolvedRecord {
                    solved_at_epoch_secs: now_secs,
                    review_count: 0,
                    last_reviewed_at_epoch_secs: None,
                });
        } else {
            state.records.remove(problem_id);
        }
        self.save_progress(&state)?;
        Ok(state)
    }

    pub fn mark_reviewed(
        &self,
        problem_id: &str,
        now_secs: u64,
    ) -> Result<ProgressState, PrepError> {
        let mut state = self.load_progress()?;
        if !state.solved.get(problem_id).copied().unwrap_or(false) {
            return Err(PrepError::ProblemNotFound(format!(
                "cannot review unsolved problem '{problem_id}'"
            )));
        }
        let rec = state
            .records
            .entry(problem_id.to_string())
            .or_insert(SolvedRecord {
                solved_at_epoch_secs: now_secs,
                review_count: 0,
                last_reviewed_at_epoch_secs: None,
            });
        rec.review_count = rec.review_count.saturating_add(1);
        rec.last_reviewed_at_epoch_secs = Some(now_secs);
        self.save_progress(&state)?;
        Ok(state)
    }

    pub fn due_problems(
        &self,
        problems: &[ProblemBundle],
        now_secs: u64,
    ) -> Result<Vec<DueReview>, PrepError> {
        let state = self.load_progress()?;
        Ok(collect_due_reviews(problems, &state.records, now_secs))
    }

    /// Initializes starter files in `user_workspace/<category>/<slug>/` if they do not exist yet.
    pub fn ensure_starter_files(&self, bundle: &ProblemBundle) -> Result<PathBuf, PrepError> {
        let problem_ws = self
            .root
            .join(bundle.meta.category.as_str())
            .join(&bundle.slug);
        fs::create_dir_all(&problem_ws)?;

        match &bundle.content {
            ProblemContent::Dsa {
                starter_js,
                starter_java,
                ..
            } => {
                write_if_missing(&problem_ws.join("Solution.js"), starter_js)?;
                write_if_missing(&problem_ws.join("Solution.java"), starter_java)?;
            }
            ProblemContent::Sql { .. } => {
                let default_sql = starter_sql_for(bundle);
                write_if_missing(&problem_ws.join("query.sql"), &default_sql)?;
            }
            ProblemContent::SystemDesign { starter_canvas, .. } => {
                let canvas_json = serde_json::to_string_pretty(starter_canvas)
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
                write_if_missing(&problem_ws.join("design.canvas.json"), &canvas_json)?;
            }
        }

        Ok(problem_ws)
    }

    pub fn sql_dir(&self, slug: &str) -> PathBuf {
        self.root.join("sql").join(slug)
    }

    pub fn sql_query_path(&self, slug: &str) -> PathBuf {
        self.sql_dir(slug).join("query.sql")
    }

    pub fn reset_sql_file(&self, bundle: &ProblemBundle) -> Result<PathBuf, PrepError> {
        let dir = self.sql_dir(&bundle.slug);
        fs::create_dir_all(&dir)?;
        let path = dir.join("query.sql");
        fs::write(&path, starter_sql_for(bundle))?;
        Ok(path)
    }

    pub fn dsa_dir(&self, slug: &str) -> PathBuf {
        self.root.join("dsa").join(slug)
    }

    pub fn dsa_file_path(&self, slug: &str, lang: DsaLanguage) -> PathBuf {
        self.dsa_dir(slug).join(lang.filename())
    }

    pub fn reset_dsa_file(
        &self,
        bundle: &ProblemBundle,
        lang: DsaLanguage,
    ) -> Result<PathBuf, PrepError> {
        let dir = self.dsa_dir(&bundle.slug);
        fs::create_dir_all(&dir)?;
        let path = dir.join(lang.filename());
        if let ProblemContent::Dsa {
            starter_js,
            starter_java,
            ..
        } = &bundle.content
        {
            let content = match lang {
                DsaLanguage::JavaScript => starter_js,
                DsaLanguage::Java => starter_java,
            };
            fs::write(&path, content)?;
        }
        Ok(path)
    }
}

/// Watches `./user_workspace/` for external-editor saves (BYO-Editor compatibility).
pub struct WorkspaceWatcher {
    _watcher: RecommendedWatcher,
    rx: Receiver<PathBuf>,
}

impl WorkspaceWatcher {
    pub fn watch(dir: &Path) -> Result<Self, PrepError> {
        fs::create_dir_all(dir)?;
        let (tx, rx) = mpsc::channel();
        let mut watcher =
            notify::recommended_watcher(move |res: Result<notify::Event, notify::Error>| {
                if let Ok(event) = res
                    && matches!(event.kind, EventKind::Modify(_) | EventKind::Create(_))
                {
                    for path in event.paths {
                        let _ = tx.send(path);
                    }
                }
            })
            .map_err(|e| PrepError::Watcher(e.to_string()))?;

        watcher
            .watch(dir, RecursiveMode::Recursive)
            .map_err(|e| PrepError::Watcher(e.to_string()))?;

        Ok(Self {
            _watcher: watcher,
            rx,
        })
    }

    /// Non-blocking drain returning deduplicated changed file paths.
    pub fn drain_changed_paths(&self) -> Vec<PathBuf> {
        let mut seen = HashSet::new();
        let mut paths = Vec::new();
        while let Ok(path) = self.rx.try_recv() {
            if seen.insert(path.clone()) {
                paths.push(path);
            }
        }
        paths
    }

    /// Waits up to `timeout` for a modified file path (returns `None` on timeout).
    pub fn recv_timeout(&self, timeout: Duration) -> Option<PathBuf> {
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return None;
            }
            match self.rx.recv_timeout(remaining) {
                Ok(path) => {
                    if path.is_file() {
                        return Some(path);
                    }
                }
                Err(_) => return None,
            }
        }
    }
}

fn write_if_missing(path: &Path, content: &str) -> Result<(), std::io::Error> {
    if !path.exists() {
        fs::write(path, content)?;
    }
    Ok(())
}
