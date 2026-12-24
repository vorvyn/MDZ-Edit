//! Single-instance handoff using a PID lock and an inbox in the app data directory.
//! The first instance owns the GUI; later launches forward their file arguments and exit.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use mdpack_core::storage::AppPaths;

fn lock_path(paths: &AppPaths) -> PathBuf {
    paths.root.join("instance.lock")
}

fn inbox_dir(paths: &AppPaths) -> PathBuf {
    paths.root.join("inbox")
}

fn now_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

#[cfg(windows)]
fn pid_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    if pid == 0 {
        return false;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            false
        } else {
            CloseHandle(handle);
            true
        }
    }
}

#[cfg(not(windows))]
fn pid_alive(pid: u32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
}

fn enqueue(paths: &AppPaths, files: &[PathBuf]) -> std::io::Result<()> {
    let dir = inbox_dir(paths);
    fs::create_dir_all(&dir)?;
    let name = format!("{}-{}.json", std::process::id(), now_ms());
    let payload = serde_json::to_vec(&files.iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>())
        .map_err(std::io::Error::other)?;
    fs::write(dir.join(name), payload)
}

/// Returns true when this process is the primary instance.
/// Returns false when a live primary instance received the forwarded paths.
pub fn acquire_or_forward(paths: &AppPaths, files: &[PathBuf]) -> bool {
    let _ = paths.ensure();
    let lock = lock_path(paths);
    for _ in 0..3 {
        match OpenOptions::new().write(true).create_new(true).open(&lock) {
            Ok(mut file) => {
                let _ = write!(file, "{}", std::process::id());
                let _ = file.sync_all();
                return true;
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                let pid: u32 = fs::read_to_string(&lock).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
                if pid_alive(pid) {
                    let _ = enqueue(paths, files);
                    return false;
                }
                let _ = fs::remove_file(&lock);
            }
            Err(_) => return true,
        }
    }
    true
}

pub fn drain_inbox(paths: &AppPaths) -> Vec<PathBuf> {
    let dir = inbox_dir(paths);
    let Ok(read_dir) = fs::read_dir(&dir) else { return Vec::new(); };
    let mut entries: Vec<PathBuf> = read_dir.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json")).collect();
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
