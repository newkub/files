//! Non-interactive subcommands for `cli-files`.
//!
//! `cli-files` (no args) or `cli-files tui [path]` launches the interactive
//! TUI; `cli-files <subcommand>` runs a one-shot text/`--json` command and
//! exits. File ops go through the `FileSystem`/`Previewer` ports where they
//! exist; traversal helpers use `FsAdapter::list_dir` directly.

use std::path::PathBuf;


mod cmds;

use cli_files::adapters::filesystem::FsAdapter;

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
    // `--data-dir` must apply to subcommands too (settings.json lives
    // there), not just the interactive TUI.
    if let Some(d) = &a.data_dir {
        cli_files::application::paths::set_data_dir(d.clone());
    }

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
        "ls" => cmds::cmd_ls(rest, json),
        "tree" => cmds::cmd_tree(rest, json),
        "cat" | "preview" => cmds::cmd_cat(rest),
        "find" => cmds::cmd_find(rest, json),
        "mkdir" => cmds::cmd_mkdir(rest),
        "rm" => cmds::cmd_rm(rest),
        "mv" => cmds::cmd_mv(rest),
        "cp" => cmds::cmd_cp(rest),
        "info" => cmds::cmd_info(rest, json),
        #[cfg(feature = "git")]
        "diff" => cmds::cmd_diff(rest, json),
        #[cfg(not(feature = "git"))]
        "diff" => Err("diff requires the `git` feature".into()),
        #[cfg(feature = "native")]
        "open" => cmds::cmd_open(rest),
        #[cfg(not(feature = "native"))]
        "open" => Err("open requires the `native` feature".into()),
        #[cfg(feature = "native")]
        "edit" => cmds::cmd_edit(rest),
        #[cfg(not(feature = "native"))]
        "edit" => Err("edit requires the `native` feature".into()),
        #[cfg(feature = "native")]
        "watch" => cmds::cmd_watch(rest),
        #[cfg(not(feature = "native"))]
        "watch" => Err("watch requires the `native` feature".into()),
        "du" => cmds::cmd_du(rest, json),
        "config" => cmds::cmd_config(rest, json),
        #[cfg(feature = "native")]
        "check" => cmds::cmd_check(rest, json),
        #[cfg(not(feature = "native"))]
        "check" => Err("check requires the `native` feature".into()),
        "pwd" => cmds::cmd_pwd(rest),
        #[cfg(feature = "mcp")]
        "mcp" => cli_files::mcp::serve(),
        #[cfg(not(feature = "mcp"))]
        "mcp" => Err("mcp requires the `mcp` feature".into()),
        _ => {
            eprintln!("unknown command: {cmd}
");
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
pub(super) fn take_flag(args: &mut Vec<String>, flag: &str) -> bool {
    if let Some(i) = args.iter().position(|a| a == flag) {
        args.remove(i);
        true
    } else {
        false
    }
}

/// Pop a `--name <value>` or `--name=<value>` option.
pub(super) fn take_opt(args: &mut Vec<String>, name: &str) -> Option<String> {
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

pub(super) fn need<'a>(args: &'a [String], what: &str) -> Result<&'a str, String> {
    args.first()
        .map(String::as_str)
        .ok_or_else(|| format!("missing {what}"))
}

pub(super) fn cwd() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub(super) fn fs() -> FsAdapter {
    FsAdapter::new()
}

pub(super) fn k<T>(r: cli_files::shared::kernel::Result<T>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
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
         rm <path>... [-r|--recursive]   move to trash (multiple ok)\n    \
         mv <src>... <dst>               move / rename (multiple ok)\n    \
         cp <src>... <dst>               copy (recursive for dirs, multiple ok)\n    \
         info <path> [--json]            metadata + git status\n    \
         diff [path] [--staged] [--json] git diff (worktree or staged)\n    \
         open <path>...                  open with OS default handler\n    \
         edit <path>...                  open in $EDITOR/$VISUAL\n    \
         watch [path] [--debounce ms]    print changed paths (Ctrl+C to stop)\n    \
         du [path] [--depth N] [--json]  recursive size listing\n    \
         config [get|set|list] [k] [v]   read/write settings.json [--json]\n    \
         check <path> [--timeout ms]     LSP diagnostics (fallback: file info)\n    \
         pwd [--copy]                    print cwd (--copy: also to clipboard)\n\
         \n\
         FLAGS:\n    \
         --data-dir <dir>                data dir (env CLI_FILES_HOME, default ~/cli-files)\n    \
         --json / -j                     machine-readable output"
    );
}
