//! Profile-owned project discovery. Listing never opens SQLite or starts agents.
use artex_core::{Error, Result};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub(crate) struct ProjectEntry {
    pub path: PathBuf,
    pub name: String,
    pub created_at: String,
    pub unavailable: Option<String>,
}

pub(crate) fn read_recent(profile: &Path) -> Result<Vec<PathBuf>> {
    match fs::read(profile.join("recent-workspaces.json")) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| {
            Error::new(
                "CORRUPT_STORE",
                "프로젝트 목록을 읽을 수 없습니다. 기존 목록 파일은 보존합니다.",
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(Error::io(e)),
    }
}

fn managed_root(profile: &Path) -> Result<PathBuf> {
    let root = fs::canonicalize(profile)
        .map_err(Error::io)?
        .join("projects");
    match fs::symlink_metadata(&root) {
        Ok(metadata) => {
            #[cfg(windows)]
            let reparse = {
                use std::os::windows::fs::MetadataExt;
                metadata.file_attributes() & 0x400 != 0
            };
            #[cfg(not(windows))]
            let reparse = false;
            if !metadata.is_dir() || metadata.file_type().is_symlink() || reparse {
                return Err(Error::new(
                    "PERMISSION_DENIED",
                    "앱 프로젝트 저장소가 일반 디렉터리가 아닙니다.",
                ));
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(Error::io(e)),
    }
    Ok(root)
}

pub(crate) fn managed_path(profile: &Path) -> Result<PathBuf> {
    // Names are display data, never filesystem components. Allocate only a
    // candidate: the existing service creates it after transition confirmation.
    Ok(managed_root(profile)?.join(artex_core::new_id("project")))
}

pub(crate) fn entry(path: &Path) -> ProjectEntry {
    let header = fs::read(path.join("project.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    let mut result = ProjectEntry {
        path: fs::canonicalize(path).unwrap_or_else(|_| path.to_owned()),
        name: header
            .as_ref()
            .and_then(|h| h["name"].as_str())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or("사용할 수 없는 프로젝트")
            .to_owned(),
        created_at: header
            .as_ref()
            .and_then(|h| h["created_at"].as_str())
            .unwrap_or("")
            .to_owned(),
        unavailable: None,
    };
    result.unavailable = match header {
        None => Some("프로젝트 정보를 찾거나 읽을 수 없습니다.".into()),
        Some(h)
            if h["format"] != "artex-workspace"
                || h["format_version"] != artex_core::project::FORMAT_VERSION
                || h["project_model_version"] != artex_core::project::MODEL_VERSION =>
        {
            Some("이전 형식 또는 지원하지 않는 프로젝트입니다.".into())
        }
        Some(h) if h["workspace_id"].as_str().is_none() || h["name"].as_str().is_none() => {
            Some("프로젝트 정보가 올바르지 않습니다.".into())
        }
        Some(_) => None,
    };
    result
}

pub(crate) fn load(profile: &Path, recent: &[PathBuf]) -> Result<Vec<ProjectEntry>> {
    let mut paths = recent.to_vec();
    match fs::read_dir(managed_root(profile)?) {
        Ok(entries) => {
            let mut managed = vec![];
            for item in entries {
                let item = item.map_err(Error::io)?;
                let metadata = fs::symlink_metadata(item.path()).map_err(Error::io)?;
                #[cfg(windows)]
                let reparse = {
                    use std::os::windows::fs::MetadataExt;
                    metadata.file_attributes() & 0x400 != 0
                };
                #[cfg(not(windows))]
                let reparse = false;
                // Discovery must not traverse links to unrelated directories.
                if metadata.is_dir()
                    && !metadata.file_type().is_symlink()
                    && !reparse
                    && item.path().join("project.json").is_file()
                {
                    managed.push(entry(&item.path()));
                }
            }
            managed.sort_by(|a, b| {
                b.created_at
                    .cmp(&a.created_at)
                    .then(a.name.cmp(&b.name))
                    .then(a.path.cmp(&b.path))
            });
            paths.extend(managed.into_iter().map(|e| e.path));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(Error::io(e)),
    }
    let mut result: Vec<ProjectEntry> = vec![];
    for path in paths {
        let item = entry(&path);
        if !result.iter().any(|old| old.path == item.path) {
            result.push(item);
        }
    }
    Ok(result)
}

pub(crate) fn remember(profile: &Path, recent: &mut Vec<PathBuf>, path: &Path) -> Result<()> {
    // Merge the existing compatible registry, without the former 12-item cap.
    // A corrupt registry must never be replaced by a silently empty list.
    let disk = read_recent(profile)?;
    let canonical = fs::canonicalize(path).map_err(Error::io)?;
    let mut next = vec![canonical];
    for path in recent.iter().chain(disk.iter()) {
        let path = fs::canonicalize(path).unwrap_or_else(|_| path.clone());
        if !next.contains(&path) {
            next.push(path);
        }
    }
    artex_host::tools::atomic_write(
        &profile.join("recent-workspaces.json"),
        &serde_json::to_vec_pretty(&next)?,
    )?;
    *recent = next;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn project_library_discovers_managed_and_existing_projects_without_rewriting_their_data() {
        let d = tempfile::tempdir().unwrap();
        let profile = d.path().join("profile");
        fs::create_dir_all(&profile).unwrap();
        let old = d.path().join("old-location");
        drop(artex_store::Store::create_project(&old, "Existing project").unwrap());
        let recent = vec![old.clone()];
        fs::write(
            profile.join("recent-workspaces.json"),
            serde_json::to_vec(&recent).unwrap(),
        )
        .unwrap();
        let before = fs::read(old.join("project.json")).unwrap();
        for i in 0..15 {
            let p = managed_path(&profile).unwrap();
            drop(artex_store::Store::create_project(&p, &format!("Managed {i}")).unwrap());
        }
        let list = load(&profile, &read_recent(&profile).unwrap()).unwrap();
        assert_eq!(list.len(), 16);
        assert!(list.iter().all(|p| p.unavailable.is_none()));
        assert_eq!(list[0].name, "Existing project");
        let mut recent = recent;
        for item in &list {
            remember(&profile, &mut recent, &item.path).unwrap();
        }
        assert_eq!(read_recent(&profile).unwrap().len(), 16);
        assert_eq!(
            load(&profile, &read_recent(&profile).unwrap())
                .unwrap()
                .len(),
            16
        );
        assert_eq!(fs::read(old.join("project.json")).unwrap(), before);
    }
    #[test]
    fn project_library_keeps_corrupt_registry_and_marks_missing_or_legacy_projects() {
        let d = tempfile::tempdir().unwrap();
        let profile = d.path();
        let bytes = b"{broken";
        fs::write(profile.join("recent-workspaces.json"), bytes).unwrap();
        let p = managed_path(profile).unwrap();
        drop(artex_store::Store::create_project(&p, "Retained managed project").unwrap());
        let mut recent = vec![];
        assert!(remember(profile, &mut recent, &p).is_err());
        assert_eq!(
            fs::read(profile.join("recent-workspaces.json")).unwrap(),
            bytes
        );
        assert_eq!(
            load(profile, &[]).unwrap()[0].name,
            "Retained managed project"
        );
        assert!(entry(&profile.join("missing")).unavailable.is_some());
        let legacy = profile.join("legacy");
        drop(artex_store::Store::create(&legacy, "Old format").unwrap());
        assert!(entry(&legacy).unavailable.is_some());
    }
}
