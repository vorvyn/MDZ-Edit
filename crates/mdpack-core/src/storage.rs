use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::i18n::Language;
use crate::util::{now_millis, sha256, short_hash, timestamp_slug};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileFingerprint {
    pub len: u64,
    pub modified: Option<SystemTime>,
    pub sha256: [u8; 32],
}

impl FileFingerprint {
    pub fn capture(path: &Path) -> Result<Self> {
        let meta = fs::metadata(path)?;
        let data = fs::read(path)?;
        Ok(Self { len: data.len() as u64, modified: meta.modified().ok(), sha256: sha256(&data) })
    }

    pub fn from_bytes(data: &[u8], modified: Option<SystemTime>) -> Self {
        Self { len: data.len() as u64, modified, sha256: sha256(data) }
    }

    /// Cheap check that does not read file contents. A true result means "must re-check".
    pub fn quick_changed(&self, path: &Path) -> bool {
        match fs::metadata(path) {
            Ok(meta) => meta.len() != self.len || meta.modified().ok() != self.modified,
            Err(_) => true,
        }
    }

    pub fn has_changed(&self, path: &Path) -> bool {
        match Self::capture(path) {
            Ok(other) => &other != self,
            Err(_) => true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct AppPaths {
    pub root: PathBuf,
    pub backups: PathBuf,
    pub recovery: PathBuf,
    pub cache: PathBuf,
    pub session_file: PathBuf,
    pub recent_file: PathBuf,
    pub settings_file: PathBuf,
}

impl AppPaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            backups: root.join("backups"),
            recovery: root.join("recovery"),
            cache: root.join("cache"),
            session_file: root.join("session.json"),
            recent_file: root.join("recent.json"),
            settings_file: root.join("settings.json"),
            root,
        }
    }

    pub fn discover() -> Self {
        if let Ok(value) = std::env::var("MDPACK_DATA_DIR") {
            if !value.trim().is_empty() {
                return Self::new(PathBuf::from(value));
            }
        }
        let base = dirs::data_local_dir()
            .or_else(|| dirs::data_dir())
            .unwrap_or_else(std::env::temp_dir);
        Self::new(base.join("MDZ Edit"))
    }

    pub fn ensure(&self) -> Result<()> {
        fs::create_dir_all(&self.root)?;
        fs::create_dir_all(&self.backups)?;
        fs::create_dir_all(&self.recovery)?;
        fs::create_dir_all(&self.cache)?;
        Ok(())
    }
}

pub fn doc_key(path: &Path) -> String {
    short_hash(path.to_string_lossy().replace('/', "\\").to_lowercase().as_bytes(), 16)
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut data = serde_json::to_vec_pretty(value)?;
    data.push(b'\n');
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(&data)?;
        file.sync_all()?;
    }
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err.into());
    }
    Ok(())
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let data = fs::read(path).ok()?;
    serde_json::from_slice(&data).ok()
}

pub fn backup_existing(file_path: &Path, backups_root: &Path, keep: usize) -> Result<Option<PathBuf>> {
    if !file_path.is_file() {
        return Ok(None);
    }
    let key = doc_key(file_path);
    let dir = backups_root.join(&key);
    fs::create_dir_all(&dir)?;
    let ext = file_path.extension().and_then(|e| e.to_str()).unwrap_or("mdz");
    let dest = dir.join(format!("{}.{ext}", timestamp_slug()));
    fs::copy(file_path, &dest)?;
    // Rotate: keep the newest `keep` files.
    let mut files: Vec<(SystemTime, PathBuf)> = fs::read_dir(&dir)?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            if p.is_file() {
                let modified = e.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH);
                Some((modified, p))
            } else {
                None
            }
        })
        .collect();
    files.sort_by_key(|(t, p)| (std::cmp::Reverse(*t), p.clone()));
    for (_, old) in files.into_iter().skip(keep.max(1)) {
        let _ = fs::remove_file(old);
    }
    Ok(Some(dest))
}

pub fn backups_for(backups_root: &Path, file_path: &Path) -> Vec<PathBuf> {
    let dir = backups_root.join(doc_key(file_path));
    let mut files: Vec<(SystemTime, PathBuf)> = fs::read_dir(&dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            if p.is_file() {
                let modified = e.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH);
                Some((modified, p))
            } else {
                None
            }
        })
        .collect();
    files.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
    files.into_iter().map(|(_, p)| p).collect()
}

/// Save the latest complete archive as a recovery snapshot in the app data directory.
pub fn write_recovery_snapshot(recovery_root: &Path, file_path: &Path, archive_file: &Path) -> Result<PathBuf> {
    fs::create_dir_all(recovery_root)?;
    let ext = file_path.extension().and_then(|e| e.to_str()).unwrap_or("mdz");
    let dest = recovery_root.join(format!("{}.{ext}", doc_key(file_path)));
    let tmp = recovery_root.join(format!("{}.recovery.tmp", doc_key(file_path)));
    fs::copy(archive_file, &tmp)?;
    if let Err(err) = fs::rename(&tmp, &dest) {
        let _ = fs::remove_file(&tmp);
        return Err(err.into());
    }
    Ok(dest)
}

pub fn recovery_snapshot_for(recovery_root: &Path, file_path: &Path) -> Option<PathBuf> {
    let ext = file_path.extension().and_then(|e| e.to_str()).unwrap_or("mdz");
    let path = recovery_root.join(format!("{}.{ext}", doc_key(file_path)));
    path.is_file().then_some(path)
}

pub fn remove_recovery_snapshot(recovery_root: &Path, file_path: &Path) {
    let ext = file_path.extension().and_then(|e| e.to_str()).unwrap_or("mdz");
    let path = recovery_root.join(format!("{}.{ext}", doc_key(file_path)));
    let _ = fs::remove_file(path);
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct SessionState {
    #[serde(default)]
    pub tabs: Vec<String>,
    #[serde(default)]
    pub active: Option<usize>,
    #[serde(default)]
    pub cursor_positions: HashMap<String, usize>,
}

impl SessionState {
    pub fn load(paths: &AppPaths) -> Self {
        read_json(&paths.session_file).unwrap_or_default()
    }

    pub fn save(&self, paths: &AppPaths) -> Result<()> {
        write_json_atomic(&paths.session_file, self)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecentFile {
    pub path: String,
    pub title: String,
    #[serde(default)]
    pub opened_ms: u64,
}

impl RecentFile {
    pub fn new(path: &Path, title: &str) -> Self {
        Self {
            path: path.to_string_lossy().to_string(),
            title: title.to_string(),
            opened_ms: now_millis(),
        }
    }
}

pub fn load_recent(paths: &AppPaths) -> Vec<RecentFile> {
    // Do not probe every recent path (possibly a disconnected network drive) at startup.
    let mut list: Vec<RecentFile> = read_json(&paths.recent_file).unwrap_or_default();
    list.truncate(20);
    list
}

pub fn add_recent(paths: &AppPaths, list: &mut Vec<RecentFile>, path: &Path, title: &str) -> Result<()> {
    remember_recent(list, path, title);
    save_recent(paths, list)
}

pub fn save_recent(paths: &AppPaths, list: &[RecentFile]) -> Result<()> {
    write_json_atomic(&paths.recent_file, &list)
}

pub fn remember_recent(list: &mut Vec<RecentFile>, path: &Path, title: &str) {
    let key = path.to_string_lossy().replace('/', "\\").to_lowercase();
    list.retain(|r| r.path.replace('/', "\\").to_lowercase() != key);
    list.insert(0, RecentFile::new(path, title));
    list.truncate(20);
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub language: Language,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    #[serde(default = "default_true")]
    pub autosave_enabled: bool,
    #[serde(default = "default_autosave_ms")]
    pub autosave_ms: u64,
    #[serde(default = "default_true")]
    pub word_wrap: bool,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub last_update_check: u64,
}

fn default_theme() -> String { "system".to_string() }
pub fn default_font_size() -> f32 { 17.0 }
fn default_true() -> bool { true }
fn default_autosave_ms() -> u64 { 1500 }

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            theme: default_theme(),
            font_size: default_font_size(),
            autosave_enabled: true,
            autosave_ms: default_autosave_ms(),
            word_wrap: true,
            auto_check_updates: true,
            last_update_check: 0,
        }
    }
}

impl AppSettings {
    pub fn load(paths: &AppPaths) -> Self {
        read_json(&paths.settings_file).unwrap_or_default()
    }

    pub fn save(&self, paths: &AppPaths) -> Result<()> {
        write_json_atomic(&paths.settings_file, self)
    }
}

pub fn file_modified_ms(path: &Path) -> u64 {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn conflict_error(message: impl Into<String>) -> CoreError {
    CoreError::Conflict(message.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_and_update_preferences_are_backward_compatible_and_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(dir.path().to_path_buf());
        for old in [r#"{"theme":"dark"}"#, r#"{"theme":"dark","language":"unknown"}"#] {
            fs::write(&paths.settings_file, old).unwrap();
            let settings = AppSettings::load(&paths);
            assert_eq!(settings.language, Language::System);
            assert_eq!(settings.theme, "dark");
            assert!(settings.auto_check_updates);
            assert_eq!(settings.last_update_check, 0);
        }
        for language in [Language::English, Language::Chinese, Language::System] {
            let mut settings = AppSettings::load(&paths);
            settings.language = language;
            settings.auto_check_updates = false;
            settings.last_update_check = 123456;
            settings.save(&paths).unwrap();
            let loaded = AppSettings::load(&paths);
            assert_eq!(loaded.language, language);
            assert_eq!(loaded.theme, "dark");
            assert!(!loaded.auto_check_updates);
            assert_eq!(loaded.last_update_check, 123456);
        }
    }
}
