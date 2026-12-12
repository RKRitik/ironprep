use crate::error::PrepError;
use include_dir::{Dir, include_dir};
use std::fs;
use std::path::{Path, PathBuf};

static EMBEDDED_PROBLEMS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../../problems");

pub const DEFAULT_PROBLEM_REPO: &str = "RKRitik/ironprep";
pub const DEFAULT_PROBLEM_REF: &str = "main";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentSource {
    ExternalDir,
    SyncedGitHub,
    EmbeddedExtracted,
}

impl ContentSource {
    pub fn label(&self) -> &'static str {
        match self {
            ContentSource::ExternalDir => "local",
            ContentSource::SyncedGitHub => "github-synced",
            ContentSource::EmbeddedExtracted => "bundled",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub problems_dir: PathBuf,
    pub user_workspace_dir: PathBuf,
    pub source: ContentSource,
    pub synced_problems_dir: PathBuf,
}

pub fn resolve_paths() -> Result<AppPaths, PrepError> {
    let ironprep_home = std::env::var_os("IRONPREP_HOME").map(PathBuf::from);
    let external = resolve_external_problems_dir(ironprep_home.as_deref());
    let user_workspace_dir = resolve_user_workspace_dir(ironprep_home.as_deref());
    let synced_problems_dir = synced_problems_dir();

    if let Some(problems_dir) = external {
        return Ok(AppPaths {
            problems_dir,
            user_workspace_dir,
            source: ContentSource::ExternalDir,
            synced_problems_dir,
        });
    }

    if is_valid_problems_dir(&synced_problems_dir) {
        return Ok(AppPaths {
            problems_dir: synced_problems_dir.clone(),
            user_workspace_dir,
            source: ContentSource::SyncedGitHub,
            synced_problems_dir,
        });
    }

    let bundled_dir = user_data_root()
        .join("bundled-problems")
        .join(env!("CARGO_PKG_VERSION"));
    extract_embedded_dir(&EMBEDDED_PROBLEMS, &bundled_dir)?;
    Ok(AppPaths {
        problems_dir: bundled_dir,
        user_workspace_dir,
        source: ContentSource::EmbeddedExtracted,
        synced_problems_dir,
    })
}

pub fn resolve_external_problems_dir(ironprep_home: Option<&Path>) -> Option<PathBuf> {
    if let Some(home) = ironprep_home {
        let candidate = home.join("problems");
        if is_valid_problems_dir(&candidate) {
            return Some(candidate);
        }
    }

    if let Ok(cwd) = std::env::current_dir()
        && let Some(found) = find_problems_ancestor(&cwd)
    {
        let c = found.join("problems");
        if is_valid_problems_dir(&c) {
            return Some(c);
        }
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
        && let Some(found) = find_problems_ancestor(exe_dir)
    {
        let c = found.join("problems");
        if is_valid_problems_dir(&c) {
            return Some(c);
        }
    }

    if let Some(manifest_root) = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
    {
        let candidate = manifest_root.join("problems");
        if is_valid_problems_dir(&candidate) {
            return Some(candidate);
        }
    }

    None
}

pub fn resolve_user_workspace_dir(ironprep_home: Option<&Path>) -> PathBuf {
    if let Some(home) = ironprep_home {
        return home.join("user_workspace");
    }

    if let Ok(cwd) = std::env::current_dir() {
        let portable = cwd.join("user_workspace");
        if portable.is_dir() {
            return portable;
        }
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        let portable = exe_dir.join("user_workspace");
        if portable.is_dir() {
            return portable;
        }
    }

    user_data_root().join("user_workspace")
}

pub fn user_data_root() -> PathBuf {
    if let Some(base) = dirs::data_local_dir().or_else(dirs::data_dir) {
        return base.join("IronPrep");
    }
    if let Ok(cwd) = std::env::current_dir() {
        return cwd.join(".ironprep");
    }
    PathBuf::from(".ironprep")
}

pub fn synced_problems_dir() -> PathBuf {
    user_data_root().join("synced-problems")
}

pub fn sync_manifest_path() -> PathBuf {
    user_data_root().join("problem-sync.json")
}

pub fn is_valid_problems_dir(path: &Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    fs::read_dir(path)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .any(|e| e.path().is_dir())
}

fn find_problems_ancestor(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| dir.join("problems").is_dir())
        .map(Path::to_path_buf)
}

fn extract_embedded_dir(dir: &Dir<'_>, dest: &Path) -> Result<(), PrepError> {
    fs::create_dir_all(dest)?;
    for file in dir.files() {
        let Some(name) = file.path().file_name() else {
            continue;
        };
        let out = dest.join(name);
        if out.exists() {
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(out, file.contents())?;
    }
    for child in dir.dirs() {
        let Some(name) = child.path().file_name() else {
            continue;
        };
        extract_embedded_dir(child, &dest.join(name))?;
    }
    Ok(())
}
