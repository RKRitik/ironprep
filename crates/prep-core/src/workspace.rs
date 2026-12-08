use crate::error::PrepError;
use crate::model::{ProblemBundle, ProblemContent};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ProgressState {
    pub solved: HashMap<String, bool>,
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

    pub fn is_solved(&self, problem_id: &str) -> Result<bool, PrepError> {
        let state = self.load_progress()?;
        Ok(state.solved.get(problem_id).copied().unwrap_or(false))
    }

    pub fn mark_solved(&self, problem_id: &str, solved: bool) -> Result<ProgressState, PrepError> {
        let mut state = self.load_progress()?;
        state.solved.insert(problem_id.to_string(), solved);
        self.save_progress(&state)?;
        Ok(state)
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
                let default_sql = "-- Write your SQL query here\n";
                write_if_missing(&problem_ws.join("query.sql"), default_sql)?;
            }
            ProblemContent::SystemDesign { starter_canvas, .. } => {
                let canvas_json = serde_json::to_string_pretty(starter_canvas)
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
                write_if_missing(&problem_ws.join("design.canvas.json"), &canvas_json)?;
            }
        }

        Ok(problem_ws)
    }
}

fn write_if_missing(path: &Path, content: &str) -> Result<(), std::io::Error> {
    if !path.exists() {
        fs::write(path, content)?;
    }
    Ok(())
}
