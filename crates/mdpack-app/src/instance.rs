//! Single-instance handoff using an OS file lock and an inbox in the app data directory.
//! The first instance owns the GUI; later launches forward their file arguments and exit.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use mdpack_core::storage::AppPaths;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};

fn lock_path(paths: &AppPaths) -> PathBuf {
    paths.root.join("instance.lock")
}

fn inbox_dir(paths: &AppPaths) -> PathBuf {
    paths.root.join("inbox")
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn enqueue(paths: &AppPaths, files: &[PathBuf]) -> std::io::Result<()> {
    let dir = inbox_dir(paths);
    fs::create_dir_all(&dir)?;
    let name = format!("{}-{}.json", std::process::id(), now_ms());
    let payload = serde_json::to_vec(
        &files
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect::<Vec<_>>(),
    )
    .map_err(std::io::Error::other)?;
    // Only publish complete messages to the directory watcher.
    let dest = dir.join(name);
    let pending = dest.with_extension("pending");
    fs::write(&pending, payload)?;
    fs::rename(pending, dest)
}

/// Hold the file for the lifetime of the event loop. A stale PID (or a reused
/// process ID) cannot consume the next launch after the window has closed.
pub fn acquire_or_forward(paths: &AppPaths, files: &[PathBuf]) -> std::io::Result<Option<fs::File>> {
    fs::create_dir_all(&paths.root)?;
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path(paths))?;
    match file.try_lock() {
        Ok(()) => {
            file.set_len(0)?;
            write!(file, "{}", std::process::id())?;
            Ok(Some(file))
        }
        Err(fs::TryLockError::WouldBlock) => {
            enqueue(paths, files)?;
            Ok(None)
        }
        Err(fs::TryLockError::Error(err)) => Err(err),
    }
}

/// Start listening before the first scan, so requests during startup are not lost.
pub fn watch_inbox(paths: &AppPaths) -> notify::Result<(RecommendedWatcher, async_channel::Receiver<()>)> {
    let dir = inbox_dir(paths);
    fs::create_dir_all(&dir)?;
    let (tx, rx) = async_channel::bounded(1);
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if !matches!(event, Ok(e) if e.kind.is_remove()) {
            let _ = tx.try_send(());
        }
    })?;
    watcher.watch(&dir, RecursiveMode::NonRecursive)?;
    Ok((watcher, rx))
}

pub fn drain_inbox(paths: &AppPaths) -> Vec<PathBuf> {
    let dir = inbox_dir(paths);
    let Ok(read_dir) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut entries: Vec<PathBuf> = read_dir
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    entries.sort();
    let mut out = Vec::new();
    for entry in entries {
        if let Ok(bytes) = fs::read(&entry) {
            if let Ok(list) = serde_json::from_slice::<Vec<String>>(&bytes) {
                for raw in list {
                    let path = PathBuf::from(raw);
                    if path.is_file() {
                        out.push(path);
                    }
                }
            }
        }
        let _ = fs::remove_file(entry);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_expires_and_requests_are_delivered_once() -> std::io::Result<()> {
        let paths = AppPaths::new(std::env::temp_dir().join(format!("mdz-open-{}-{}", std::process::id(), now_ms())));
        let owner = acquire_or_forward(&paths, &[])?.expect("first window");
        let doc = paths.root.join("中文 测试.mdz");
        fs::write(&doc, [])?;
        assert!(acquire_or_forward(&paths, std::slice::from_ref(&doc))?.is_none());
        assert_eq!(drain_inbox(&paths), [doc.clone()]);
        assert!(drain_inbox(&paths).is_empty());
        drop(owner);
        // A new window can start even while the PID stored on disk is still alive.
        assert!(acquire_or_forward(&paths, &[])?.is_some());
        fs::remove_file(doc)?;
        fs::remove_file(lock_path(&paths))?;
        fs::remove_dir(inbox_dir(&paths))?;
        fs::remove_dir(paths.root)
    }
}
