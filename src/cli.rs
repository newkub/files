//! Non-interactive subcommands for `cli-files`.
//!
//! `cli-files` (no args) or `cli-files tui [path]` launches the interactive
//! TUI; `cli-files <subcommand>` runs a one-shot text/`--json` command and
//! exits. File ops go through the `FileSystem`/`Previewer` ports where they
//! exist; traversal helpers use `FsAdapter::list_dir` directly.

use std::path::{Path, PathBuf};

use cli_files::adapters::filesystem::FsAdapter;
use cli_files::adapters::git::GitAdapter;
use cli_files::adapters::preview::PreviewAdapter;
use cli_files::application::git::GitUseCase;
use cli_files::application::ports::{FileSystem, Preview, Previewer};
use cli_files::domain::models::{FileEntry, FileKind};

/// Result of dispatching CLI args.
pub enum Outcome {
    /// Launch the interactive TUI with this start dir + data dir.
    Interactive {
        /// Optional start directory.
        start: Option<PathBuf>,
        /// Optional `--data-dir` override.
        data_dir: Option<PathBuf>,
    },
    /// Command finished; process exit code.
    Done(i32),
}

struct Args {
    data_dir: Option<PathBuf>,
    json: bool,
    positional: Vec<String>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        data_dir: None,
        json: false,
        positional: vec![],
    };
    let mut i = 0;
    while i < args.len() {
        let s = &args[i];
        if let Some(v) = s.strip_prefix("--data-dir=") {
            a.data_dir = Some(PathBuf::from(v));
        } else if s == "--data-dir" {
            i += 1;
            a.data_dir = args.get(i).map(PathBuf::from);
            if a.data_dir.is_none() {
                return Err("--data-dir needs a value".into());
            }
        } else if s == "--json" || s == "-j" {
            a.json = true;
        } else {
            // Everything else (subcommand, paths, per-command flags like
            // --depth/--long/--recursive) goes to the handler untouched.
            a.positional.push(s.clone());
        }
        i += 1;
    }
    Ok(a)
}

/// Dispatch argv (after binary name). No args / `tui` → interactive.
pub fn dispatch(args: &[String]) -> Result<Outcome, String> {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return Ok(Outcome::Done(0));
    }
    let a = parse(args)?;

    // `cli-files`, `cli-files tui [path]` or `cli-files --tui [path]` → TUI.
    if a.positional.is_empty() || matches!(a.positional[0].as_str(), "tui" | "--tui") {
        let start = a.positional.get(1).map(PathBuf::from);
        return Ok(Outcome::Interactive {
            start,
            data_dir: a.data_dir,
        });
    }

    let cmd = a.positional[0].as_str();
    let mut rest: Vec<String> = a.positional[1..].to_vec();
    let code = run(cmd, &mut rest, a.json);
    Ok(Outcome::Done(code))
}

fn run(cmd: &str, rest: &mut Vec<String>, json: bool) -> i32 {
    let r = match cmd {
        "ls" => cmd_ls(rest, json),
        "tree" => cmd_tree(rest, json),
        "cat" | "preview" => cmd_cat(rest),
        "find" => cmd_find(rest, json),
        "mkdir" => cmd_mkdir(rest),
        "rm" => cmd_rm(rest),
        "mv" => cmd_mv(rest),
        "cp" => cmd_cp(rest),
        "info" => cmd_info(rest, json),
        _ => {
            eprintln!("unknown command: {cmd}\n");
            print_help();
            return 2;
        }
    };
    match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}

/// Remove `--flag` (first occurrence); returns whether it was present.
fn take_flag(args: &mut Vec<String>, flag: &str) -> bool {
    if let Some(i) = args.iter().position(|a| a == flag) {
        args.remove(i);
        true
    } else {
        false
    }
}

/// Pop a `--name <value>` or `--name=<value>` option.
fn take_opt(args: &mut Vec<String>, name: &str) -> Option<String> {
    let eq = format!("{name}=");
    if let Some(i) = args.iter().position(|a| a == name) {
        if i + 1 < args.len() {
            let v = args[i + 1].clone();
            args.drain(i..=i + 1);
            return Some(v);
        }
        return None;
    }
    if let Some(i) = args.iter().position(|a| a.starts_with(&eq)) {
        let v = args[i][eq.len()..].to_string();
        args.remove(i);
        return Some(v);
    }
    None
}

fn need<'a>(args: &'a [String], what: &str) -> Result<&'a str, String> {
    args.first()
        .map(String::as_str)
        .ok_or_else(|| format!("missing {what}"))
}

fn cwd() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn fs() -> FsAdapter {
    FsAdapter::new()
}

fn k<T>(r: cli_files::shared::kernel::Result<T>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

// ── ls ──────────────────────────────────────────────────────────────

fn cmd_ls(args: &mut Vec<String>, json: bool) -> Result<(), String> {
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

fn cmd_tree(args: &mut Vec<String>, json: bool) -> Result<(), String> {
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

fn cmd_cat(args: &mut Vec<String>) -> Result<(), String> {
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

fn cmd_find(args: &mut Vec<String>, json: bool) -> Result<(), String> {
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

fn cmd_mkdir(args: &mut Vec<String>) -> Result<(), String> {
    let path = PathBuf::from(need(args, "<path>")?);
    std::fs::create_dir_all(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(())
}

fn cmd_rm(args: &mut Vec<String>) -> Result<(), String> {
    let recursive = take_flag(args, "-r") || take_flag(args, "--recursive");
    let path = PathBuf::from(need(args, "<path>")?);
    let meta = std::fs::symlink_metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if meta.is_dir() && !meta.file_type().is_symlink() && !recursive {
        return Err(format!("{}: is a directory (use --recursive)", path.display()));
    }
    k(fs().delete(&[path]))?;
    Ok(())
}

fn cmd_mv(args: &mut Vec<String>) -> Result<(), String> {
    let src = PathBuf::from(need(args, "<src>")?);
    args.remove(0);
    let dst = PathBuf::from(need(args, "<dst>")?);
    if dst.is_dir() {
        k(fs().move_into(&src, &dst))?;
    } else {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        k(fs().rename(&src, &dst))?;
    }
    Ok(())
}

fn cmd_cp(args: &mut Vec<String>) -> Result<(), String> {
    let src = PathBuf::from(need(args, "<src>")?);
    args.remove(0);
    let dst = PathBuf::from(need(args, "<dst>")?);
    if dst.is_dir() {
        k(fs().copy_into(&src, &dst))?;
    } else {
        copy_any(&src, &dst)?;
    }
    Ok(())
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

fn cmd_info(args: &mut Vec<String>, json: bool) -> Result<(), String> {
    let path = PathBuf::from(need(args, "<path>")?);
    let meta = std::fs::symlink_metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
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
    let git = GitUseCase::new(GitAdapter::new());
    let mut git_status = String::new();
    let probe = if path.is_dir() {
        path.clone()
    } else {
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| path.clone())
    };
    if let Some(root) = git.repo_root(&probe) {
        if let Ok(report) = git.status(&root) {
            // canonicalize() yields \\?\ verbatim paths on Windows — strip
            // the prefix so it compares equal to git's plain output.
            let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
            let canon_str = canon.to_string_lossy().into_owned();
            let target = PathBuf::from(canon_str.strip_prefix(r"\\?\").unwrap_or(&canon_str));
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

    if json {
        println!(
            "{}",
            serde_json::json!({
                "path": path,
                "kind": kind,
                "size": meta.len(),
                "modified": mtime,
                "git": git_status,
            })
        );
    } else {
        println!("path:     {}", path.display());
        println!("kind:     {kind}");
        println!("size:     {}", meta.len());
        println!("modified: {mtime}");
        if !git_status.is_empty() {
            println!("git:      {git_status}");
        }
    }
    Ok(())
}

pub fn print_help() {
    eprintln!(
        "cli-files — terminal file explorer (TUI + CLI)\n\
         \n\
         USAGE:\n    \
         cli-files [tui] [path] [--data-dir <dir>]   interactive TUI (default)\n    \
         cli-files <cmd> [args] [--json]\n\
         \n\
         COMMANDS:\n    \
         ls [path] [-l|--long] [--json]   list directory entries\n    \
         tree [path] [--depth N] [--json]  recursive tree\n    \
         cat <path> | preview <path>     print file content / preview\n    \
         find <pattern> [path] [--json]  search names recursively\n    \
         mkdir <path>                    create directory (parents ok)\n    \
         rm <path> [-r|--recursive]      move to trash\n    \
         mv <src> <dst>                  move / rename\n    \
         cp <src> <dst>                  copy (recursive for dirs)\n    \
         info <path> [--json]            metadata + git status\n\
         \n\
         FLAGS:\n    \
         --data-dir <dir>                data dir (env CLI_FILES_HOME, default ~/cli-files)\n    \
         --json / -j                     machine-readable output"
    );
}
