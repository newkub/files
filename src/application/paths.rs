//! Central data location — single source for the cli-files state dir.
//! Resolution order: `--data-dir` flag > `CLI_FILES_HOME` env >
//! `~/cli-files`. `settings.json` and other state live there.

use std::path::PathBuf;
use std::sync::OnceLock;

static DATA_DIR_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

/// Set the data dir from `--data-dir` (first call wins; call before
/// anything loads settings).
pub fn set_data_dir(dir: PathBuf) {
    let _ = DATA_DIR_OVERRIDE.set(dir);
}

/// Resolve the data dir: `--data-dir` > `CLI_FILES_HOME` > `~/cli-files`.
#[must_use]
pub fn data_dir() -> PathBuf {
    if let Some(d) = DATA_DIR_OVERRIDE.get() {
        return d.clone();
    }
    if let Ok(d) = std::env::var("CLI_FILES_HOME") {
        if !d.trim().is_empty() {
            return PathBuf::from(d);
        }
    }
    dirs_home().join("cli-files")
}

fn dirs_home() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}
