use serde::Serialize;
use std::fmt;
use std::path::PathBuf;
use thiserror::Error;

/// Structured classification of problem configuration and format errors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ConfigIssueKind {
    MissingRequiredFile { file: String },
    EmptyFile { file: String },
    InvalidToml { file: String, detail: String },
    InvalidJson { file: String, detail: String },
    SchemaMismatch { detail: String },
    SqlValidationFailed { file: String, detail: String },
    CanvasIntegrityError { detail: String },
    McqValidationError { detail: String },
    CategoryMismatch { expected: String, actual: String },
    UnknownCategory { category: String },
}

/// A single actionable validation failure tied to a problem directory and file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConfigIssue {
    pub problem_slug: String,
    pub category: String,
    pub path: PathBuf,
    pub kind: ConfigIssueKind,
}

impl fmt::Display for ConfigIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}/{}] ({}): {:?}",
            self.category,
            self.problem_slug,
            self.path.display(),
            self.kind
        )
    }
}

/// Top-level error type for `prep-core`.
#[derive(Debug, Error)]
pub enum PrepError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Problem validation failed with {} issue(s)", .0.len())]
    ValidationFailed(Vec<ConfigIssue>),

    #[error("Problem not found: {0}")]
    ProblemNotFound(String),

    #[error("Unknown category: {0}")]
    UnknownCategory(String),

    #[error("SQL execution error: {0}")]
    SqlExecution(String),

    #[error("File watcher error: {0}")]
    Watcher(String),
}
