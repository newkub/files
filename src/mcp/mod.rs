//! MCP server — JSON-RPC 2.0 over stdio (newline-delimited messages).
//!
//! Implements the MCP stdio transport: `initialize`,
//! `notifications/initialized`, `ping`, `tools/list`, `tools/call`.
//! File operations go through the same adapters the CLI uses.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::adapters::filesystem::FsAdapter;
use crate::adapters::preview::PreviewAdapter;
use crate::application::ports::{FileSystem, Preview, Previewer};

const PROTOCOL_VERSION: &str = "2024-11-05";

/// Serve MCP on stdin/stdout until EOF. Blocking; returns on stdin close.
pub fn serve() -> std::result::Result<(), String> {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("stdin: {e}"))?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(line) {
            Ok(req) => handle(&req, &mut out),
            Err(e) => respond_err(&mut out, Value::Null, -32700, &format!("parse error: {e}")),
        }
    }
    Ok(())
}

fn handle(req: &Value, out: &mut impl Write) {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    // Notifications (no id) never get a response.
    let Some(id) = id else { return };

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "cli-files", "version": env!("CARGO_PKG_VERSION") },
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or(Value::Null);
            call_tool(&params)
        }
        _ => {
            respond_err(out, id, -32601, &format!("method not found: {method}"));
            return;
        }
    };
    match result {
        Ok(v) => respond_ok(out, id, v),
        Err(e) => respond_err(out, id, -32602, &e),
    }
}

fn respond_ok(out: &mut impl Write, id: Value, result: Value) {
    let msg = json!({ "jsonrpc": "2.0", "id": id, "result": result });
    let _ = writeln!(out, "{msg}");
    let _ = out.flush();
}

fn respond_err(out: &mut impl Write, id: Value, code: i64, message: &str) {
    let msg = json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    });
    let _ = writeln!(out, "{msg}");
    let _ = out.flush();
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing argument '{key}'"))
}

fn opt_path_arg(args: &Value, key: &str) -> Result<PathBuf, String> {
    match args.get(key).and_then(Value::as_str) {
        Some(s) => Ok(PathBuf::from(s)),
        None => std::env::current_dir().map_err(|e| e.to_string()),
    }
}

/// Destructive tools must get absolute paths — an MCP client could
/// otherwise reach anywhere relative to an unexpected cwd.
fn abs_arg(args: &Value, key: &str) -> Result<PathBuf, String> {
    let s = str_arg(args, key)?;
    let p = PathBuf::from(s);
    if !p.is_absolute() {
        return Err(format!("'{key}' must be an absolute path"));
    }
    Ok(p)
}

fn tool_result(v: Value) -> Value {
    json!({
        "content": [{ "type": "text", "text": v.to_string() }],
    })
}

fn call_tool(params: &Value) -> std::result::Result<Value, String> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing tool name".to_string())?;
    let args = params.get("arguments").cloned().unwrap_or(json!({}));
    let fs = FsAdapter::new();

    let value = match name {
        "list_dir" => {
            let dir = opt_path_arg(&args, "path")?;
            let entries = fs.list_dir(&dir).map_err(|e| e.to_string())?;
            json!({
                "path": dir,
                "entries": entries.iter().map(entry_json).collect::<Vec<_>>(),
            })
        }
        "tree" => {
            let root = opt_path_arg(&args, "path")?;
            let depth = args
                .get("depth")
                .and_then(Value::as_u64)
                .unwrap_or(3) as usize;
            let mut rows = Vec::new();
            walk_tree(&fs, &root, 0, depth, &mut rows);
            json!({ "path": root, "entries": rows })
        }
        "read_file" => {
            let path = PathBuf::from(str_arg(&args, "path")?);
            let meta = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let entry = crate::domain::models::FileEntry {
                name,
                path: path.clone(),
                kind: if meta.is_dir() {
                    crate::domain::models::FileKind::Dir
                } else {
                    crate::domain::models::FileKind::File
                },
                size: meta.len(),
                modified: meta.modified().ok(),
                is_hidden: false,
            };
            match PreviewAdapter::new().preview(&entry) {
                Ok(Preview::Text { lines, truncated, .. }) => json!({
                    "path": path, "lines": lines, "truncated": truncated,
                }),
                Ok(other) => json!({ "path": path, "preview": format!("{other:?}") }),
                Err(e) => return Err(e.to_string()),
            }
        }
        "find" => {
            let pat = str_arg(&args, "pattern")?.to_lowercase();
            let root = opt_path_arg(&args, "path")?;
            let mut hits = Vec::new();
            find_walk(&fs, &root, &pat, &mut hits);
            json!({ "path": root, "matches": hits })
        }
        "mkdir" => {
            let path = abs_arg(&args, "path")?;
            std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            json!({ "created": path })
        }
        "move" => {
            let src = abs_arg(&args, "src")?;
            let dst = abs_arg(&args, "dst")?;
            if dst.is_dir() {
                fs.move_into(&src, &dst).map_err(|e| e.to_string())?;
            } else {
                fs.rename(&src, &dst).map_err(|e| e.to_string())?;
            }
            json!({ "moved": src, "to": dst })
        }
        "copy" => {
            let src = abs_arg(&args, "src")?;
            let dst = abs_arg(&args, "dst")?;
            if dst.is_dir() {
                fs.copy_into(&src, &dst).map_err(|e| e.to_string())?;
            } else {
                copy_file(&src, &dst)?;
            }
            json!({ "copied": src, "to": dst })
        }
        "remove" => {
            let recursive = args
                .get("recursive")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let path = abs_arg(&args, "path")?;
            let meta = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
            if meta.is_dir() && !meta.file_type().is_symlink() && !recursive {
                return Err("is a directory (pass recursive: true)".into());
            }
            fs.delete(std::slice::from_ref(&path)).map_err(|e| e.to_string())?;
            json!({ "removed": path })
        }
        "file_info" => {
            let path = PathBuf::from(str_arg(&args, "path")?);
            let meta = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
            json!({
                "path": path,
                "size": meta.len(),
                "is_dir": meta.is_dir(),
                "modified": meta.modified().ok()
                    .map(|m| chrono::DateTime::<chrono::Local>::from(m)
                        .format("%Y-%m-%d %H:%M:%S").to_string()),
            })
        }
        "preview" => {
            let path = PathBuf::from(str_arg(&args, "path")?);
            let meta = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let entry = crate::domain::models::FileEntry {
                name,
                path,
                kind: crate::domain::models::FileKind::File,
                size: meta.len(),
                modified: meta.modified().ok(),
                is_hidden: false,
            };
            let p = PreviewAdapter::new().preview(&entry).map_err(|e| e.to_string())?;
            json!({ "preview": format!("{p:?}") })
        }
        #[cfg(feature = "git")]
        "git_status" => {
            let dir = opt_path_arg(&args, "path")?;
            let git = crate::application::git::GitUseCase::new(
                crate::adapters::git::GitAdapter::new(),
            );
            let root = git
                .repo_root(&dir)
                .ok_or_else(|| "not inside a git repository".to_string())?;
            let report = git.status(&root).map_err(|e| e.to_string())?;
            json!({ "root": root, "report": format!("{report:?}") })
        }
        #[cfg(feature = "git")]
        "git_diff" => {
            let dir = opt_path_arg(&args, "path")?;
            let git = crate::application::git::GitUseCase::new(
                crate::adapters::git::GitAdapter::new(),
            );
            let root = git
                .repo_root(&dir)
                .ok_or_else(|| "not inside a git repository".to_string())?;
            let diff = git.diff(&root, None).map_err(|e| e.to_string())?;
            json!({ "root": root, "diff": diff })
        }
        _ => return Err(format!("unknown tool: {name}")),
    };
    Ok(tool_result(value))
}

fn entry_json(e: &crate::domain::models::FileEntry) -> Value {
    json!({
        "name": e.name,
        "path": e.path,
        "kind": match e.kind {
            crate::domain::models::FileKind::Dir => "dir",
            crate::domain::models::FileKind::File => "file",
            crate::domain::models::FileKind::Symlink => "symlink",
            crate::domain::models::FileKind::Other => "other",
        },
        "size": e.size,
        "is_dir": e.is_dir(),
    })
}

fn walk_tree(
    fs: &FsAdapter,
    dir: &Path,
    depth: usize,
    max: usize,
    out: &mut Vec<Value>,
) {
    if depth > max {
        return;
    }
    let Ok(entries) = fs.list_dir(dir) else { return };
    for e in entries {
        out.push(json!({
            "name": e.name,
            "path": e.path,
            "depth": depth,
            "is_dir": e.is_dir(),
        }));
        if e.is_dir() {
            walk_tree(fs, &e.path, depth + 1, max, out);
        }
    }
}

fn find_walk(fs: &FsAdapter, dir: &Path, pat: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs.list_dir(dir) else { return };
    for e in entries {
        if e.name.to_lowercase().contains(pat) {
            out.push(e.path.clone());
        }
        if e.is_dir() {
            find_walk(fs, &e.path, pat, out);
        }
    }
}

fn copy_file(src: &Path, dst: &Path) -> std::result::Result<(), String> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::copy(src, dst).map_err(|e| e.to_string())?;
    Ok(())
}

fn tools() -> Vec<Value> {
    let mut t = vec![
        json!({"name":"list_dir","description":"List directory entries","inputSchema":{"type":"object","properties":{"path":{"type":"string"}}}}),
        json!({"name":"tree","description":"Recursive directory tree","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"depth":{"type":"integer"}}}}),
        json!({"name":"read_file","description":"Read a text file preview","inputSchema":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}}),
        json!({"name":"find","description":"Find files by name substring","inputSchema":{"type":"object","properties":{"pattern":{"type":"string"},"path":{"type":"string"}},"required":["pattern"]}}),
        json!({"name":"mkdir","description":"Create a directory","inputSchema":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}}),
        json!({"name":"move","description":"Move/rename a file or directory","inputSchema":{"type":"object","properties":{"src":{"type":"string"},"dst":{"type":"string"}},"required":["src","dst"]}}),
        json!({"name":"copy","description":"Copy a file or directory","inputSchema":{"type":"object","properties":{"src":{"type":"string"},"dst":{"type":"string"}},"required":["src","dst"]}}),
        json!({"name":"remove","description":"Delete a path via system trash","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"recursive":{"type":"boolean"}},"required":["path"]}}),
        json!({"name":"file_info","description":"File metadata","inputSchema":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}}),
        json!({"name":"preview","description":"Preview any file kind","inputSchema":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}}),
    ];
    #[cfg(feature = "git")]
    t.extend([
        json!({"name":"git_status","description":"Git repository status","inputSchema":{"type":"object","properties":{"path":{"type":"string"}}}}),
        json!({"name":"git_diff","description":"Git diff for a repo","inputSchema":{"type":"object","properties":{"path":{"type":"string"}}}}),
    ]);
    t
}
