use crate::error::PrepError;
use crate::storage::{self, DEFAULT_PROBLEM_REF, DEFAULT_PROBLEM_REPO};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SyncManifest {
    pub repo: String,
    pub git_ref: String,
    pub commit_sha: String,
    pub synced_at_epoch_secs: u64,
}

#[derive(Debug, Clone)]
pub struct SyncReport {
    pub updated: bool,
    pub commit_sha: String,
    pub problems_dir: PathBuf,
    pub message: String,
}

pub fn load_manifest() -> Option<SyncManifest> {
    let path = storage::sync_manifest_path();
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn save_manifest(manifest: &SyncManifest) -> Result<(), PrepError> {
    let path = storage::sync_manifest_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let raw = serde_json::to_string_pretty(manifest)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(path, raw)?;
    Ok(())
}

pub fn sync_problems_from_github() -> Result<SyncReport, String> {
    sync_problems_from_github_repo(DEFAULT_PROBLEM_REPO, DEFAULT_PROBLEM_REF)
}

pub fn sync_problems_from_github_repo(repo: &str, git_ref: &str) -> Result<SyncReport, String> {
    let latest_sha = fetch_latest_commit_sha(repo, git_ref)?;
    let dest = storage::synced_problems_dir();
    let current = load_manifest();

    if let Some(m) = &current
        && m.commit_sha == latest_sha
        && m.repo == repo
        && storage::is_valid_problems_dir(&dest)
    {
        return Ok(SyncReport {
            updated: false,
            commit_sha: latest_sha,
            problems_dir: dest,
            message: "Problems are already up to date.".to_string(),
        });
    }

    let zip_bytes = download_repo_zipball(repo, &latest_sha)?;
    extract_problems_dir_from_zip(&zip_bytes, &dest)?;

    let manifest = SyncManifest {
        repo: repo.to_string(),
        git_ref: git_ref.to_string(),
        commit_sha: latest_sha.clone(),
        synced_at_epoch_secs: now_epoch_secs(),
    };
    save_manifest(&manifest).map_err(|e| e.to_string())?;

    Ok(SyncReport {
        updated: true,
        commit_sha: latest_sha,
        problems_dir: dest,
        message: "Problems synced from GitHub.".to_string(),
    })
}

fn fetch_latest_commit_sha(repo: &str, git_ref: &str) -> Result<String, String> {
    let url = format!("https://api.github.com/repos/{repo}/commits/{git_ref}");
    let body: serde_json::Value = ureq::get(&url)
        .set("User-Agent", "ironprep")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("failed to check GitHub for updates: {e}"))?
        .into_json()
        .map_err(|e| format!("failed to parse GitHub response: {e}"))?;
    body.get("sha")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "GitHub response missing commit sha".to_string())
}

fn download_repo_zipball(repo: &str, sha: &str) -> Result<Vec<u8>, String> {
    let url = format!("https://codeload.github.com/{repo}/zip/{sha}");
    let resp = ureq::get(&url)
        .set("User-Agent", "ironprep")
        .call()
        .map_err(|e| format!("failed to download problem bank: {e}"))?;
    let mut bytes = Vec::new();
    resp.into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| format!("failed to read problem bank download: {e}"))?;
    Ok(bytes)
}

fn extract_problems_dir_from_zip(zip_bytes: &[u8], dest: &Path) -> Result<(), String> {
    let reader = Cursor::new(zip_bytes);
    let mut archive = zip::ZipArchive::new(reader).map_err(|e| format!("invalid zip: {e}"))?;

    let temp = dest.with_extension("tmp-sync");
    if temp.exists() {
        fs::remove_dir_all(&temp).map_err(|e| format!("failed to clean temp dir: {e}"))?;
    }
    fs::create_dir_all(&temp).map_err(|e| format!("failed to create temp dir: {e}"))?;

    let mut extracted_any = false;
    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| format!("zip read error: {e}"))?;
        let Some(enclosed) = file.enclosed_name() else {
            continue;
        };
        let rel = strip_top_level_and_problems_prefix(&enclosed);
        let Some(rel) = rel else {
            continue;
        };
        if rel.as_os_str().is_empty() {
            continue;
        }
        let out_path = temp.join(&rel);
        if file.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| format!("failed to create dir: {e}"))?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("failed to create dir: {e}"))?;
        }
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)
            .map_err(|e| format!("failed to extract file: {e}"))?;
        fs::write(&out_path, buf).map_err(|e| format!("failed to write file: {e}"))?;
        extracted_any = true;
    }

    if !extracted_any || !storage::is_valid_problems_dir(&temp) {
        let _ = fs::remove_dir_all(&temp);
        return Err("downloaded archive did not contain a valid problems/ directory".to_string());
    }

    let backup = dest.with_extension("bak-sync");
    if backup.exists() {
        let _ = fs::remove_dir_all(&backup);
    }
    if dest.exists() {
        fs::rename(dest, &backup).map_err(|e| format!("failed to replace old problems: {e}"))?;
    }
    if let Err(e) = fs::rename(&temp, dest) {
        // best-effort restore
        let _ = fs::rename(&backup, dest);
        return Err(format!("failed to activate synced problems: {e}"));
    }
    let _ = fs::remove_dir_all(&backup);
    Ok(())
}

fn strip_top_level_and_problems_prefix(path: &Path) -> Option<PathBuf> {
    let mut comps = path.components();
    let _top = comps.next()?; // repo-sha folder
    let second = comps.next()?;
    if second.as_os_str() != "problems" {
        return None;
    }
    let mut out = PathBuf::new();
    for c in comps {
        out.push(c.as_os_str());
    }
    Some(out)
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
