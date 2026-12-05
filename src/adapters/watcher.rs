//! Filesystem watcher — std-only polling scanner (no deps).
//! A background thread snapshots `(path, mtime, len)` every ~1.5s and
//! records the paths that changed; the event loop calls `take_dirty()`
//! each tick to trigger `reload()` or `take_changes()` to learn *what*
//! changed (the `watch` CLI subcommand prints these).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SKIP: &[&str] = &[".git", "target", "node_modules", ".tui"];

/// Recursive snapshot of file mtimes+sizes under `root`.
fn snapshot(root: &std::path::Path) -> HashMap<PathBuf, (u64, u64)> {
    let mut out = HashMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten().take(5000) {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if SKIP.contains(&name.as_str()) {
                continue;
            }
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() {
                stack.push(p);
            } else if md.is_file() {
                let mtime = md
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                out.insert(p, (mtime, md.len()));
            }
        }
    }
    out
}

/// Paths whose `(mtime, len)` differs between two snapshots —
/// additions, removals and modifications.
fn diff_snapshots(prev: &HashMap<PathBuf, (u64, u64)>, cur: &HashMap<PathBuf, (u64, u64)>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = prev
        .iter()
        .filter(|(p, v)| cur.get(*p) != Some(*v))
        .map(|(p, _)| p.clone())
        .collect();
    out.extend(
        cur.iter()
            .filter(|(p, _)| !prev.contains_key(*p))
            .map(|(p, _)| p.clone()),
    );
    out.sort();
    out
}

/// Watches `root`; `take_dirty()` reports changes since last call and
/// `take_changes()` returns the changed paths.
pub struct Watcher {
    dirty: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    changes: Arc<Mutex<Vec<PathBuf>>>,
}

impl Watcher {
    /// Start polling `root` every 1.5s.
    #[must_use]
    pub fn watch(root: PathBuf) -> Option<Self> {
        Self::watch_with_interval(root, Duration::from_millis(1500))
    }

    /// Start polling `root` every `interval`.
    #[must_use]
    pub fn watch_with_interval(root: PathBuf, interval: Duration) -> Option<Self> {
        let dirty = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let changes = Arc::new(Mutex::new(Vec::new()));
        let (d, s, c) = (dirty.clone(), stop.clone(), changes.clone());
        std::thread::spawn(move || {
            let mut prev = snapshot(&root);
            while !s.load(Ordering::Relaxed) {
                std::thread::sleep(interval);
                let cur = snapshot(&root);
                if cur != prev {
                    let mut changed = diff_snapshots(&prev, &cur);
                    prev = cur;
                    d.store(true, Ordering::Relaxed);
                    if let Ok(mut pending) = c.lock() {
                        pending.append(&mut changed);
                    }
                }
            }
        });
        Some(Self {
            dirty,
            stop,
            changes,
        })
    }

    /// `true` once since last call (clears the flag).
    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::Relaxed)
    }

    /// Drain and return the paths changed since the last call.
    #[must_use]
    pub fn take_changes(&self) -> Vec<PathBuf> {
        self.changes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain(..)
            .collect()
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
