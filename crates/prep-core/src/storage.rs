use crate::error::PrepError;
use include_dir::{Dir, include_dir};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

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

    let canonical = user_data_root().join("user_workspace");
    let mut legacy_roots = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        legacy_roots.push(cwd.join("user_workspace"));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        legacy_roots.push(exe_dir.join("user_workspace"));
    }

    for legacy in legacy_roots {
        if legacy != canonical && legacy.is_dir() {
            let _ = migrate_legacy_workspace(&legacy, &canonical);
        }
    }

    canonical
}

/// Moves data from the old portable workspace locations into the canonical app
/// data workspace without overwriting user files. Conflicts are retained under
/// `sync/migration-conflicts/` so an update can never destroy a solution. The
/// legacy file becomes active because the canonical file may only be a newly
/// created starter from the relaunch that exposed this migration.
fn migrate_legacy_workspace(source: &Path, target: &Path) -> Result<(), std::io::Error> {
    fs::create_dir_all(target)?;
    let conflict_root = target.join("sync").join("migration-conflicts");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    merge_workspace_dir(source, source, target, &conflict_root, stamp)
}

fn merge_workspace_dir(
    root: &Path,
    current: &Path,
    target: &Path,
    conflict_root: &Path,
    stamp: u64,
) -> Result<(), std::io::Error> {
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        let source_path = entry.path();
        let relative = source_path
            .strip_prefix(root)
            .map_err(std::io::Error::other)?;
        let target_path = target.join(relative);
        if source_path.is_dir() {
            if relative == Path::new("sync") {
                continue;
            }
            merge_workspace_dir(root, &source_path, target, conflict_root, stamp)?;
            continue;
        }
        if relative == Path::new("progress.json") {
            merge_progress_file(&source_path, &target_path)?;
            continue;
        }
        if !target_path.exists() {
            if let Some(parent) = target_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&source_path, &target_path)?;
        } else if fs::read(&source_path)? != fs::read(&target_path)? {
            let conflict_path = conflict_root.join(relative).with_extension(format!(
                "{}-canonical-conflict",
                relative
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .unwrap_or("file")
            ));
            let conflict_path = conflict_path.with_file_name(format!(
                "{}-{stamp}",
                conflict_path.file_name().unwrap().to_string_lossy()
            ));
            if let Some(parent) = conflict_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&target_path, conflict_path)?;
            fs::copy(&source_path, &target_path)?;
        }
    }
    Ok(())
}

fn merge_progress_file(source: &Path, target: &Path) -> Result<(), std::io::Error> {
    if !target.exists() {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source, target)?;
        return Ok(());
    }
    let Ok(mut local) = serde_json::from_slice::<Value>(&fs::read(target)?) else {
        return Ok(());
    };
    let Ok(remote) = serde_json::from_slice::<Value>(&fs::read(source)?) else {
        return Ok(());
    };
    merge_progress_object(&mut local, &remote);
    let bytes = serde_json::to_vec_pretty(&local).map_err(std::io::Error::other)?;
    fs::write(target, bytes)
}

fn merge_progress_object(local: &mut Value, legacy: &Value) {
    let (Some(local_obj), Some(legacy_obj)) = (local.as_object_mut(), legacy.as_object()) else {
        return;
    };
    if let Some(legacy_solved) = legacy_obj.get("solved").and_then(Value::as_object) {
        let solved = local_obj
            .entry("solved")
            .or_insert_with(|| Value::Object(Default::default()));
        if let Some(local_solved) = solved.as_object_mut() {
            for (id, value) in legacy_solved {
                let current = local_solved
                    .get(id)
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let incoming = value.as_bool().unwrap_or(false);
                local_solved.insert(id.clone(), Value::Bool(current || incoming));
            }
        }
    }
    if let Some(legacy_records) = legacy_obj.get("records").and_then(Value::as_object) {
        let records = local_obj
            .entry("records")
            .or_insert_with(|| Value::Object(Default::default()));
        if let Some(local_records) = records.as_object_mut() {
            for (id, incoming) in legacy_records {
                let Some(incoming_obj) = incoming.as_object() else {
                    continue;
                };
                let entry = local_records
                    .entry(id.clone())
                    .or_insert_with(|| Value::Object(Default::default()));
                let Some(entry_obj) = entry.as_object_mut() else {
                    continue;
                };
                for field in [
                    "solved_at_epoch_secs",
                    "review_count",
                    "last_reviewed_at_epoch_secs",
                ] {
                    let Some(value) = incoming_obj.get(field) else {
                        continue;
                    };
                    let replace = match (entry_obj.get(field), value) {
                        (Some(Value::Number(current)), Value::Number(incoming))
                            if field == "review_count" =>
                        {
                            incoming.as_u64() > current.as_u64()
                        }
                        (Some(Value::Number(current)), Value::Number(incoming)) => {
                            incoming.as_u64() < current.as_u64()
                        }
                        (Some(Value::Null), _) | (None, _) => true,
                        _ => false,
                    };
                    if replace {
                        entry_obj.insert(field.to_string(), value.clone());
                    }
                }
            }
        }
    }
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
