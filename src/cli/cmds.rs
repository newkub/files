//! One-shot command handlers for `cli-files` subcommands.
//!
//! Split from `cli.rs` — arg parsing/dispatch lives there; this module
//! holds the per-command implementations and their private helpers.

#[cfg(feature = "native")]
use std::io::Write;
use std::path::{Path, PathBuf};
#[cfg(feature = "native")]
use std::time::{Duration, Instant};

use cli_files::adapters::filesystem::FsAdapter;
#[cfg(feature = "git")]
use cli_files::adapters::git::GitAdapter;
#[cfg(feature = "native")]
use cli_files::adapters::lsp::LspManager;
use cli_files::adapters::preview::PreviewAdapter;
use cli_files::adapters::settings::Settings;
#[cfg(feature = "native")]
use cli_files::adapters::system::SystemAdapter;
#[cfg(feature = "native")]
use cli_files::adapters::watcher::Watcher;
#[cfg(feature = "git")]
use cli_files::application::git::GitUseCase;
use cli_files::application::ports::{FileSystem, Preview, Previewer};
#[cfg(feature = "native")]
use cli_files::application::ports::SystemOps;
use cli_files::application::settings::SettingsUseCase;
use cli_files::domain::models::{FileEntry, FileKind};

use super::{cwd, fs, k, need, take_flag, take_opt};

// ── ls ──────────────────────────────────────────────────────────────

pub(super) fn cmd_ls(args: &mut Vec<String>, json: bool) -> Result<(), String> {
    let long = take_flag(args, "-l") || take_flag(args, "--long");
    let dir = args
        .first()
        .map(PathBuf::from)
        .unwrap_or_else(cwd);
    let entries = k(fs().list_dir(&dir))?;
    if json {
        let v: Vec<serde_json::Value> = entries
            .iter()
            .map(entry_json)
            .collect();
        println!("{}", serde_json::Value::Array(v));
    } else if long {
        for e in &entries {
            let kind = match e.kind {
                FileKind::Dir => 'd',
                FileKind::Symlink => 'l',
                FileKind::File => '-',
                FileKind::Other => '?',
            };
            println!("{kind} {:>10}  {}  {}", e.size, fmt_mtime(e), e.name);
        }
    } else {
        let names: Vec<String> = entries
            .iter()
            .map(|e| {
                if e.is_dir() {
                    format!("{}/", e.name)
                } else {
                    e.name.clone()
                }
            })
            .collect();
        println!("{}", names.join("  "));
    }
    Ok(())
}

fn entry_json(e: &FileEntry) -> serde_json::Value {
    serde_json::json!({
        "name": e.name,
        "path": e.path,
        "kind": match e.kind {
            FileKind::Dir => "dir",
            FileKind::File => "file",
            FileKind::Symlink => "symlink",
            FileKind::Other => "other",
        },
        "size": e.size,
        "modified": e.modified
            .map(|m| chrono::DateTime::<chrono::Local>::from(m)
                .format("%Y-%m-%dT%H:%M:%S")
                .to_string()),
    })
}

fn fmt_mtime(e: &FileEntry) -> String {
    e.modified
        .map(|m| {
            chrono::DateTime::<chrono::Local>::from(m)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "-".into())
}

// ── tree ────────────────────────────────────────────────────────────

pub(super) fn cmd_tree(args: &mut Vec<String>, json: bool) -> Result<(), String> {
    let depth: Option<usize> = match take_opt(args, "--depth") {
        Some(v) => Some(
            v.parse::<usize>()
                .map_err(|_| format!("invalid --depth '{v}'"))?,
        ),
        None => None,
    };
    let root = args.first().map(PathBuf::from).unwrap_or_else(cwd);
    if json {
        let mut rows: Vec<(PathBuf, String, usize, FileKind)> = Vec::new();
        walk_tree(&fs(), &root, 0, depth.unwrap_or(usize::MAX), &mut rows);
        let v: Vec<serde_json::Value> = rows
            .iter()
            .map(|(p, n, d, k)| {
                serde_json::json!({
                    "name": n,
                    "path": p,
                    "depth": d,
                    "kind": match k {
                        FileKind::Dir => "dir",
                        FileKind::File => "file",
                        FileKind::Symlink => "symlink",
                        FileKind::Other => "other",
                    },
                })
            })
            .collect();
        println!("{}", serde_json::Value::Array(v));
    } else {
        println!("{}", root.display());
        print_tree(&fs(), &root, depth.unwrap_or(usize::MAX), "");
    }
    Ok(())
}

/// Print `dir`'s children as a `tree`-style listing under `prefix`.
fn print_tree(fs: &FsAdapter, dir: &Path, max_depth: usize, prefix: &str) {
    if max_depth == 0 {
        return;
    }
    let Ok(entries) = fs.list_dir(dir) else {
        return; // unreadable dir — skip subtree
    };
    let n = entries.len();
    for (i, e) in entries.iter().enumerate() {
        let last = i + 1 == n;
        let conn = if last { "└── " } else { "├── " };
        let suffix = if e.is_dir() { "/" } else { "" };
        println!("{prefix}{conn}{}{suffix}", e.name);
        if e.is_dir() {
            let child_prefix = format!("{prefix}{}", if last { "    " } else { "│   " });
            print_tree(fs, &e.path, max_depth - 1, &child_prefix);
        }
    }
}

fn walk_tree(
    fs: &FsAdapter,
    dir: &Path,
    depth: usize,
    max: usize,
    out: &mut Vec<(PathBuf, String, usize, FileKind)>,
) {
    if depth > max {
        return;
    }
    let Ok(entries) = fs.list_dir(dir) else {
        return;
    };
    for e in entries {
        out.push((e.path.clone(), e.name.clone(), depth, e.kind));
        if e.is_dir() {
            walk_tree(fs, &e.path, depth + 1, max, out);
        }
    }
}

// ── cat / preview ───────────────────────────────────────────────────

pub(super) fn cmd_cat(args: &mut Vec<String>) -> Result<(), String> {
    let path = need(args, "<path>")?;
    let path = PathBuf::from(path);
    let meta = std::fs::symlink_metadata(&path).map_err(|e| format!("{path:?}: {e}"))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let entry = FileEntry {
        name: name.clone(),
        path: path.clone(),
        kind: if meta.is_dir() {
            FileKind::Dir
        } else if meta.file_type().is_symlink() {
            FileKind::Symlink
        } else {
            FileKind::File
        },
        size: meta.len(),
        modified: meta.modified().ok(),
        is_hidden: name.starts_with('.'),
    };
    match k(PreviewAdapter::new().preview(&entry))? {
        Preview::Text { lines, truncated, .. } => {
            for l in lines {
                println!("{l}");
            }
            if truncated {
                eprintln!("(truncated)");
            }
        }
        Preview::Dir { entries, children } => {
            println!("# {entries} item(s)");
            for c in children {
                println!("{c}");
            }
        }
        Preview::Image { width, height, bytes } => {
            println!("image {width}x{height} ({bytes} bytes)");
        }
        Preview::Binary { bytes } => {
            println!("binary file ({bytes} bytes)");
        }
        Preview::Unsupported => println!("(no preview)"),
    }
    Ok(())
}

// ── find ────────────────────────────────────────────────────────────

pub(super) fn cmd_find(args: &mut Vec<String>, json: bool) -> Result<(), String> {
    let pat = need(args, "<pattern>")?.to_lowercase();
    let root = args.get(1).map(PathBuf::from).unwrap_or_else(cwd);
    let mut hits: Vec<PathBuf> = Vec::new();
    find_walk(&fs(), &root, &pat, &mut hits);
    if json {
        let v: Vec<serde_json::Value> = hits
            .iter()
            .map(|p| serde_json::json!({ "path": p }))
            .collect();
        println!("{}", serde_json::Value::Array(v));
    } else {
        for p in hits {
            println!("{}", p.display());
        }
    }
    Ok(())
}

fn find_walk(fs: &FsAdapter, dir: &Path, pat: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs.list_dir(dir) else {
        return;
    };
    for e in entries {
        if e.name.to_lowercase().contains(pat) {
            out.push(e.path.clone());
        }
        if e.is_dir() {
            find_walk(fs, &e.path, pat, out);
        }
    }
}

// ── mutating ops ────────────────────────────────────────────────────

pub(super) fn cmd_mkdir(args: &mut Vec<String>) -> Result<(), String> {
    let path = PathBuf::from(need(args, "<path>")?);
    std::fs::create_dir_all(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(())
}

pub(super) fn cmd_rm(args: &mut Vec<String>) -> Result<(), String> {
    let recursive = take_flag(args, "-r") || take_flag(args, "--recursive");
    if args.is_empty() {
        return Err("missing <path>...".into());
    }
    let paths: Vec<PathBuf> = args.iter().map(PathBuf::from).collect();
    for path in &paths {
        let meta =
            std::fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if meta.is_dir() && !meta.file_type().is_symlink() && !recursive {
            return Err(format!("{}: is a directory (use --recursive)", path.display()));
        }
    }
    k(fs().delete(&paths))?;
    Ok(())
}

pub(super) fn cmd_mv(args: &mut Vec<String>) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: mv <src>... <dst>".into());
    }
    let dst = PathBuf::from(args.pop().expect("len checked"));
    let srcs: Vec<PathBuf> = args.iter().map(PathBuf::from).collect();
    if srcs.len() > 1 && !dst.is_dir() {
        return Err("destination must be a directory for multiple sources".into());
    }
    for src in srcs {
        if dst.is_dir() {
            if check_dir_dest(&src, &dst, "move")? {
                continue;
            }
            k(fs().move_into(&src, &dst))?;
        } else {
            if same_path(&src, &dst) {
                return Err(format!("{}: source and destination are the same", src.display()));
            }
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            k(fs().rename(&src, &dst))?;
        }
    }
    Ok(())
}

pub(super) fn cmd_cp(args: &mut Vec<String>) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: cp <src>... <dst>".into());
    }
    let dst = PathBuf::from(args.pop().expect("len checked"));
    let srcs: Vec<PathBuf> = args.iter().map(PathBuf::from).collect();
    if srcs.len() > 1 && !dst.is_dir() {
        return Err("destination must be a directory for multiple sources".into());
    }
    for src in srcs {
        if dst.is_dir() {
            if check_dir_dest(&src, &dst, "copy")? {
                continue;
            }
            k(fs().copy_into(&src, &dst))?;
        } else {
            if same_path(&src, &dst) {
                return Err(format!("{}: source and destination are the same", src.display()));
            }
            copy_any(&src, &dst)?;
        }
    }
    Ok(())
}

/// `true` when `a` and `b` resolve to the same filesystem object.
fn same_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// `true` when `path` lies inside `dir` (canonicalized comparison).
fn path_within(path: &Path, dir: &Path) -> bool {
    let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    canon(path).starts_with(canon(dir))
}

/// Guard for `cp`/`mv` into a directory `dst_dir`: `Ok(true)` = skip
/// (source already inside destination — no-op), `Err` = copying a
/// directory into its own subtree.
fn check_dir_dest(src: &Path, dst_dir: &Path, verb: &str) -> Result<bool, String> {
    let Some(name) = src.file_name() else {
        return Ok(false);
    };
    let dest = dst_dir.join(name);
    if same_path(src, &dest) {
        return Ok(true);
    }
    if src.is_dir() && path_within(&dest, src) {
        return Err(format!(
            "{}: cannot {verb} a directory into itself",
            src.display()
        ));
    }
    Ok(false)
}

/// Copy `src` to the exact path `dst` (file or recursive dir copy).
fn copy_any(src: &Path, dst: &Path) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(src).map_err(|e| format!("{}: {e}", src.display()))?;
    if meta.is_dir() {
        std::fs::create_dir_all(dst).map_err(|e| format!("{}: {e}", dst.display()))?;
        for item in std::fs::read_dir(src).map_err(|e| format!("{}: {e}", src.display()))? {
            let item = item.map_err(|e| e.to_string())?;
            copy_any(&item.path(), &dst.join(item.file_name()))?;
        }
        Ok(())
    } else {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::copy(src, dst).map_err(|e| format!("{}: {e}", src.display()))?;
        Ok(())
    }
}

// ── info ────────────────────────────────────────────────────────────

/// Metadata + git status for `path` as a JSON value (shared by `info`
/// and the `check` fallback).
fn gather_info(path: &Path) -> Result<serde_json::Value, String> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let kind = if meta.is_dir() {
        "dir"
    } else if meta.file_type().is_symlink() {
        "symlink"
    } else {
        "file"
    };
    let mtime = meta
        .modified()
        .ok()
        .map(|m| {
            chrono::DateTime::<chrono::Local>::from(m)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string()
        })
        .unwrap_or_else(|| "-".into());

    // Git status of this file when inside a repo. `git -C` needs a dir,
    // so probe the parent for file paths.
    #[cfg(feature = "git")]
    let mut git_status = String::new();
    #[cfg(not(feature = "git"))]
    let git_status = String::new();
    #[cfg(feature = "git")]
    {
        let git = GitUseCase::new(GitAdapter::new());
        let probe = if path.is_dir() {
            path.to_path_buf()
        } else {
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(Path::to_path_buf)
                .unwrap_or_else(|| path.to_path_buf())
        };
        if let Some(root) = git.repo_root(&probe) {
            if let Ok(report) = git.status(&root) {
                // canonicalize() yields \\?\ verbatim paths on Windows — strip
                // the prefix so it compares equal to git's plain output.
                let canon = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
                let canon_str = canon.to_string_lossy().into_owned();
                let target =
                    PathBuf::from(canon_str.strip_prefix(r"\\?\").unwrap_or(&canon_str));
                for e in &report.entries {
                    let abs = report.root.join(&e.path);
                    if abs == target || abs.ends_with(&target) || target.ends_with(&abs) {
                        git_status = if e.is_untracked() {
                            "untracked".into()
                        } else {
                            format!("{}{}", e.x, e.y)
                        };
                        break;
                    }
                }
                if git_status.is_empty() && report.entries.is_empty() {
                    git_status = "clean".into();
                }
            }
        }
    }

    Ok(serde_json::json!({
        "path": path,
        "kind": kind,
        "size": meta.len(),
        "modified": mtime,
        "git": git_status,
    }))
}

fn print_info(v: &serde_json::Value) {
    let s = |k: &str| match v.get(k) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    };
    println!("path:     {}", s("path"));
    println!("kind:     {}", s("kind"));
    println!("size:     {}", s("size"));
    println!("modified: {}", s("modified"));
    let git = s("git");
    if !git.is_empty() {
        println!("git:      {git}");
    }
}

pub(super) fn cmd_info(args: &mut Vec<String>, json: bool) -> Result<(), String> {
    let path = PathBuf::from(need(args, "<path>")?);
    let v = gather_info(&path)?;
    if json {
        println!("{v}");
    } else {
        print_info(&v);
    }
    Ok(())
}

// ── diff ────────────────────────────────────────────────────────────

/// `cli-files diff [path] [--staged|--cached] [--json]` — `git diff`
/// (worktree vs HEAD) or `git diff --cached`, scoped to `path` when
/// inside a repo.
#[cfg(feature = "git")]
pub(super) fn cmd_diff(args: &mut Vec<String>, json: bool) -> Result<(), String> {
    let staged = take_flag(args, "--staged") || take_flag(args, "--cached");
    let raw = args.first().cloned();
    let git = GitUseCase::new(GitAdapter::new());

    // Repo discovery: the path itself when it's a dir, else its parent.
    let probe = raw.as_ref().map(PathBuf::from).unwrap_or_else(cwd);
    let base = if probe.is_dir() {
        probe.clone()
    } else {
        probe
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| probe.clone())
    };
    let root = git
        .repo_root(&base)
        .ok_or_else(|| "not inside a git repository".to_string())?;

    // Scope to `path` as a repo-relative pathspec when possible.
    let rel = raw.as_ref().and_then(|r| {
        let p = PathBuf::from(r);
        let abs = if p.is_absolute() { p } else { cwd().join(p) };
        let canon = abs.canonicalize().unwrap_or(abs);
        let root_c = root.canonicalize().unwrap_or_else(|_| root.clone());
        canon
            .strip_prefix(&root_c)
            .ok()
            .map(|s| s.to_string_lossy().replace('\\', "/"))
            .or_else(|| Some(canon.to_string_lossy().into_owned()))
    });

    let text = if staged {
        k(git.diff_staged(&root, rel.as_deref()))?
    } else {
        k(git.diff(&root, rel.as_deref()))?
    };
    if json {
        println!(
            "{}",
            serde_json::json!({
                "root": root,
                "staged": staged,
                "diff": text,
            })
        );
    } else if text.trim().is_empty() {
        println!("(no changes)");
    } else {
        print!("{text}");
        if !text.ends_with('\n') {
            println!();
        }
    }
    Ok(())
}

// ── open / edit ─────────────────────────────────────────────────────

/// `cli-files open <path>...` — OS default handler for each path.
#[cfg(feature = "native")]
pub(super) fn cmd_open(args: &mut Vec<String>) -> Result<(), String> {
    if args.is_empty() {
        return Err("missing <path>...".into());
    }
    let sys = SystemAdapter::new();
    for a in args.iter() {
        k(sys.open_path(Path::new(a)))?;
    }
    Ok(())
}

/// `cli-files edit <path>...` — open in `$EDITOR` (or `$VISUAL`).
#[cfg(feature = "native")]
pub(super) fn cmd_edit(args: &mut Vec<String>) -> Result<(), String> {
    if args.is_empty() {
        return Err("missing <path>...".into());
    }
    let editor = std::env::var("EDITOR")
        .or_else(|_| std::env::var("VISUAL"))
        .map_err(|_| "EDITOR/VISUAL not set".to_string())?;
    let mut it = editor.split_whitespace();
    let prog = it.next().ok_or_else(|| "EDITOR is empty".to_string())?;
    let mut cmd = std::process::Command::new(prog);
    cmd.args(it).args(args.iter());
    let st = cmd
        .status()
        .map_err(|e| format!("{prog}: {e}"))?;
    if !st.success() {
        return Err(format!("{editor} exited with {st}"));
    }
    Ok(())
}

// ── watch ───────────────────────────────────────────────────────────

/// `cli-files watch [path] [--debounce ms]` — print changed paths as
/// the polling watcher detects them. Runs until Ctrl+C.
#[cfg(feature = "native")]
pub(super) fn cmd_watch(args: &mut Vec<String>) -> Result<(), String> {
    let debounce = match take_opt(args, "--debounce") {
        Some(v) => v
            .parse::<u64>()
            .map_err(|_| format!("invalid --debounce '{v}'"))?
            .clamp(200, 60_000),
        None => 1000,
    };
    let root = args.first().map(PathBuf::from).unwrap_or_else(cwd);
    let w = Watcher::watch_with_interval(root.clone(), Duration::from_millis(debounce))
        .ok_or_else(|| "failed to start watcher".to_string())?;
    eprintln!("watching {} ({} ms)", root.display(), debounce);
    let interval = Duration::from_millis(debounce);
    loop {
        std::thread::sleep(interval);
        for p in w.take_changes() {
            println!("{}", p.display());
        }
        let _ = std::io::stdout().flush();
    }
}

// ── du ──────────────────────────────────────────────────────────────

/// `cli-files du [path] [--depth N] [--json]` — recursive size listing.
pub(super) fn cmd_du(args: &mut Vec<String>, json: bool) -> Result<(), String> {
    let depth = match take_opt(args, "--depth") {
        Some(v) => v
            .parse::<usize>()
            .map_err(|_| format!("invalid --depth '{v}'"))?,
        None => 1,
    };
    let root = args.first().map(PathBuf::from).unwrap_or_else(cwd);
    let meta = std::fs::symlink_metadata(&root).map_err(|e| format!("{}: {e}", root.display()))?;

    let mut rows: Vec<(PathBuf, usize, u64)> = Vec::new();
    if meta.is_dir() {
        du_walk(&fs(), &root, depth, 0, &mut rows)?;
    } else {
        rows.push((root.clone(), 0, meta.len()));
    }
    // For a dir, `total` is the sum of depth-1 rows (immediate children).
    let total: u64 = if meta.is_dir() {
        rows.iter()
            .filter(|(_, d, _)| *d == 1)
            .map(|(_, _, s)| s)
            .sum()
    } else {
        meta.len()
    };

    if json {
        let entries: Vec<serde_json::Value> = rows
            .iter()
            .map(|(p, d, s)| serde_json::json!({"path": p, "depth": d, "size": s}))
            .collect();
        println!(
            "{}",
            serde_json::json!({"root": root, "total": total, "entries": entries})
        );
    } else {
        for (p, _, s) in &rows {
            println!("{}\t{}", fmt_bytes(*s), p.display());
        }
        println!("{}\t{}\t(total)", fmt_bytes(total), root.display());
    }
    Ok(())
}

/// List `dir`'s children down to `depth` levels below `root` (depth 0 =
/// immediate children); each row carries the child's full recursive size.
fn du_walk(
    fs: &FsAdapter,
    dir: &Path,
    depth: usize,
    cur: usize,
    out: &mut Vec<(PathBuf, usize, u64)>,
) -> Result<(), String> {
    if cur >= depth {
        return Ok(());
    }
    let Ok(entries) = fs.list_dir(dir) else {
        return Ok(()); // unreadable dir — skip subtree
    };
    for e in entries {
        let size = if e.is_dir() { du_size(fs, &e.path) } else { e.size };
        out.push((e.path.clone(), cur + 1, size));
        if e.is_dir() {
            du_walk(fs, &e.path, depth, cur + 1, out)?;
        }
    }
    Ok(())
}

/// Full recursive byte size of `path` (symlinks count as their target).
fn du_size(fs: &FsAdapter, path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_dir() && !meta.file_type().is_symlink() {
        fs.list_dir(path)
            .map(|es| es.iter().map(|e| du_size(fs, &e.path)).sum())
            .unwrap_or(0)
    } else {
        meta.len()
    }
}

fn fmt_bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut v = n as f64;
    let mut u = 0;
    while v >= 1024.0 && u + 1 < UNITS.len() {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

// ── config ──────────────────────────────────────────────────────────

/// `cli-files config [get|set|list] [key] [value] [--json]` — read or
/// write `settings.json` via the settings use case.
pub(super) fn cmd_config(args: &mut Vec<String>, json: bool) -> Result<(), String> {
    let sub = args.first().map(String::as_str).unwrap_or("list");
    let rest: &[String] = args.get(1..).unwrap_or(&[]);
    let mut settings = SettingsUseCase::new(Settings::load(&cwd()));
    match sub {
        "list" => {
            let rows = settings.rows();
            if json {
                let v: Vec<serde_json::Value> = rows
                    .iter()
                    .map(|(k, label, val)| {
                        serde_json::json!({"key": k, "label": label, "value": val})
                    })
                    .collect();
                println!("{}", serde_json::Value::Array(v));
            } else {
                for (k, label, val) in &rows {
                    println!("{k:<28} {val:<8} {label}");
                }
            }
        }
        "get" => {
            let key = rest.first().ok_or_else(|| "missing <key>".to_string())?;
            cli_files::application::validate::setting_key(key)
                .map_err(|e| format!("{key}: {e}"))?;
            let known = cli_files::adapters::settings::OPTIONS
                .iter()
                .any(|(k, _, _)| k == key);
            let value = settings.get(key, if known { "off" } else { "" });
            if json {
                println!(
                    "{}",
                    serde_json::json!({"key": key, "value": value, "set": !value.is_empty()})
                );
            } else if value.is_empty() {
                println!("(unset)");
            } else {
                println!("{value}");
            }
        }
        "set" => {
            let key = rest.first().ok_or_else(|| "missing <key>".to_string())?;
            let value = rest.get(1).ok_or_else(|| "missing <value>".to_string())?;
            cli_files::application::validate::setting_key(key)
                .map_err(|e| format!("{key}: {e}"))?;
            if value.is_empty() {
                return Err("value must not be empty".into());
            }
            settings.set(key, value);
            if json {
                println!("{}", serde_json::json!({"key": key, "value": value}));
            } else {
                println!("{key} = {value}");
            }
        }
        other => {
            return Err(format!(
                "unknown config subcommand '{other}' (get|set|list)"
            ));
        }
    }
    Ok(())
}

// ── check ───────────────────────────────────────────────────────────

/// `cli-files check <path> [--timeout ms] [--json]` — LSP diagnostics
/// for `path` via the `.tui.toml` `[lsp]` servers (same manager the
/// TUI uses). Falls back to `info` output when no server is configured
/// for the file type.
#[cfg(feature = "native")]
pub(super) fn cmd_check(args: &mut Vec<String>, json: bool) -> Result<(), String> {
    let timeout = match take_opt(args, "--timeout") {
        Some(v) => v
            .parse::<u64>()
            .map_err(|_| format!("invalid --timeout '{v}'"))?
            .clamp(500, 120_000),
        None => 6_000,
    };
    let raw = need(args, "<path>")?;
    let path = PathBuf::from(raw);
    if !path.exists() {
        return Err(format!("{}: no such file or directory", path.display()));
    }
    // LSP needs absolute paths for stable uri/didOpen keys — but NOT
    // canonicalized: on Windows canonicalize() yields \\?\ verbatim
    // paths that don't round-trip through path_to_uri/uri_to_path.
    let path = if path.is_absolute() {
        path
    } else {
        cwd().join(path)
    };

    let dir = if path.is_dir() {
        path.clone()
    } else {
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| path.clone())
    };
    let mgr = LspManager::load(&dir);

    if path.is_dir() || !mgr.handles(&path) {
        eprintln!("note: no LSP server configured for this path; showing file info");
        let info = gather_info(&path)?;
        if json {
            let mut v = info;
            v["lsp"] = serde_json::json!(false);
            v["diagnostics"] = serde_json::json!([]);
            println!("{v}");
        } else {
            print_info(&info);
        }
        return Ok(());
    }

    eprintln!("checking {} ({} ms timeout)…", path.display(), timeout);
    mgr.open_file(&path);
    let deadline = Instant::now() + Duration::from_millis(timeout);
    let mut diags = Vec::new();
    while Instant::now() < deadline {
        diags = mgr.diagnostics(&path);
        if !diags.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    mgr.shutdown();
    diags.sort_by_key(|d| d.line);

    if json {
        let list: Vec<serde_json::Value> = diags
            .iter()
            .map(|d| {
                serde_json::json!({
                    "line": d.line + 1,
                    "severity": match d.severity {
                        1 => "error",
                        2 => "warning",
                        3 => "info",
                        _ => "hint",
                    },
                    "message": d.message,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::json!({"path": path, "lsp": true, "diagnostics": list})
        );
    } else if diags.is_empty() {
        println!("no diagnostics");
    } else {
        for d in &diags {
            let sev = match d.severity {
                1 => "error",
                2 => "warning",
                3 => "info",
                _ => "hint",
            };
            println!("{sev:7} {}:{}  {}", path.display(), d.line + 1, d.message);
        }
        println!("-- {} diagnostic(s)", diags.len());
    }
    Ok(())
}

// ── pwd ─────────────────────────────────────────────────────────────

/// `cli-files pwd [--copy]` — print the working directory; `--copy`
/// also puts it on the system clipboard (arboard via SystemAdapter).
pub(super) fn cmd_pwd(args: &mut Vec<String>) -> Result<(), String> {
    let copy = take_flag(args, "--copy");
    let p = cwd();
    #[cfg(feature = "native")]
    if copy {
        k(SystemAdapter::new().copy_text(&p.to_string_lossy()))?;
    }
    #[cfg(not(feature = "native"))]
    if copy {
        return Err("--copy requires the `native` feature".into());
    }
    println!("{}", p.display());
    Ok(())
}
