# cli-files

A terminal file manager — clean-architecture Rust core (`domain → application → adapters → presentation`) that runs on every surface: interactive TUI, one-shot CLI commands, an MCP server for AI agents, and a native desktop/TUI app built with [nsh.dev](https://nsh.dev).

[API References](#api-references) · [Development](#development) · [License](#license)

## Introduction

One file-manager core, four surfaces — TUI, CLI, MCP, and an nsh app.

`cli-files` is a ratatui terminal file manager whose domain logic is pure Rust behind ports/adapters, so the same core powers an interactive TUI, scriptable one-shot commands (`--json` everywhere), a stdio MCP server for AI agents, and `apps/nsh-files`, an nsh.dev app sharing the crate.

## Features

Cargo feature gates select which surfaces compile in.

| Feature | Description | Concept | Principle |
|---|---|---|---|
| TUI | ratatui interactive file manager (implies `native` + `git`) | `presentation::tui` | Keyboard-first browsing |
| CLI | One-shot commands: `ls tree cat find mkdir rm mv cp info diff open edit watch du config check pwd` | `cli::dispatch` | Scriptable, `--json` output |
| MCP | `cli-files mcp` — newline-delimited JSON-RPC 2.0 over stdio | MCP `tools/list`/`tools/call` | Agents get file tools natively |
| Native | trash, open-in-OS, clipboard, watcher, LSP check, formatter | OS adapters | Real OS integration, optional |
| Git | git status/diff/history via `wrikka-git` | git adapter | VCS-aware browsing |
| NSH app | `apps/nsh-files` desktop/TUI app path-depending on this crate | nsh.dev runtime | Same core on native desktop |

Default features (all on): `tui`, `native`, `git`, `mcp`.

```toml
[dependencies]
cli-files = { version = "...", default-features = false, features = ["native", "git"] }
```

`cargo check --no-default-features` is the wasm-clean proxy: the core compiles without any platform dependencies.

## How it Works

Surfaces dispatch into `application` use cases; `domain` stays pure; `adapters` implement fs/preview/system/git/lsp ports.

```text
cli (dispatch) · tui (ratatui) · mcp (JSON-RPC stdio) · nsh app
        │
        ▼
application  use cases — file_ops, tree, git, settings, paths
        │  ports
        ▼
adapters     filesystem · preview · system · git · lsp · watcher · settings
        │
        ▼
domain       pure types and logic — no IO
```

## Get Started

Prerequisites — Rust 1.70+ (`rustup`); verify with `cargo --version`.

```bash
git clone https://github.com/wrikka/cli-files && cd cli-files
cargo build --release
./target/release/cli-files --help        # or: cargo install --path .
```

Expected: the help text lists the one-shot commands and `tui`/`mcp` surfaces.

## Usage

Four surfaces share one core; pick per workflow.

### TUI

```bash
cli-files              # interactive file manager
cli-files tui [path]   # start at a directory
```

### CLI

```bash
cli-files ls [--json]            # list directory
cli-files tree [path]            # recursive tree
cli-files cat <file>             # print file (alias: preview)
cli-files find <pattern>
cli-files mkdir|rm|mv|cp <args>
cli-files info|du <path> [--json]
cli-files diff <path>            # requires `git` feature
cli-files open|edit|watch <path> # requires `native` feature
cli-files check <path>           # LSP check, requires `native`
cli-files config <args> [--json] # settings
cli-files pwd
```

### MCP server

`cli-files mcp` speaks newline-delimited JSON-RPC 2.0 over stdio (`initialize`, `notifications/initialized`, `ping`, `tools/list`, `tools/call`). Destructive tools (`mkdir`, `move`, `copy`, `remove`) require absolute paths. Point any MCP client at the binary:

```json
{ "mcpServers": { "cli-files": { "command": "cli-files", "args": ["mcp"] } } }
```

### NSH app

`apps/nsh-files` is an [nsh.dev](https://nsh.dev) Rust app (`nsh init --template rust`) that path-depends on this crate with `default-features = false, features = ["native", "git"]`. It browses directories, previews files, and supports mkdir/rename/trash/open through the same adapters.

```bash
cd apps/nsh-files && nsh run          # desktop
cd apps/nsh-files && nsh run --target tui
```

## Configuration

Cargo features gate surfaces; settings persist via the `config` command.

| Variable / file | Required | Purpose |
|---|---|---|
| `--json` flag | no | Machine-readable output on CLI commands |
| Cargo features `tui`/`native`/`git`/`mcp` | no | Compile surfaces in or out (all on by default) |
| `cli-files config` | no | Read/write persisted settings |
| `.cargo/config.toml` | no | Standard Cargo configuration |

## For Agents

Agent-facing contract for contributors.

- `.agents/` — agent state (plans, reports, temp)
- MCP server — `cli-files mcp` exposes `list_dir tree read_file find mkdir move copy remove file_info preview git_status git_diff` as tools
- `src/application/ports.rs` — the port traits adapters implement

| Surface | Agent use |
|---|---|
| MCP | File operations from any MCP client |
| `--json` CLI | Scriptable one-shot ops |

## API References

CLI commands and MCP tools.

### `cli-files <command>`

| API | Option | Description |
|---|---|---|
| `cli-files <command>` | `--` | One-shot file ops; bare `cli-files` opens the TUI |
| | `--json` | JSON output (global flag) |
| | `ls` / `tree` | List directory / recursive tree |
| | `cat` / `preview` | Print file contents |
| | `find` | Search by pattern |
| | `mkdir` / `rm` / `mv` / `cp` | Create/remove/move/copy |
| | `info` / `du` | Metadata / disk usage |
| | `diff` | Git diff (needs `git` feature) |
| | `open` / `edit` / `watch` / `check` | OS open, editor, watcher, LSP check (need `native`) |
| | `config` / `pwd` | Settings / working directory |
| | `tui` | Interactive ratatui file manager (needs `tui`) |
| | `mcp` | JSON-RPC 2.0 stdio server (needs `mcp`) |

### MCP tools

| API | Option | Description |
|---|---|---|
| `tools/list` | `--` | `list_dir`, `tree`, `read_file`, `find`, `mkdir`, `move`, `copy`, `remove`, `file_info`, `preview`, `git_status`, `git_diff` |
| `tools/call` | `--` | Invoke a tool by name; destructive tools require absolute paths |

## Resources

Documentation and project files.

- `apps/nsh-files/README.md` — nsh.dev app guide
- `src/application/ports.rs` — adapter port contracts
- `Cargo.toml` — features and crate metadata
- [nsh.dev](https://nsh.dev) — the app framework `apps/nsh-files` uses

## Development

```bash
git clone https://github.com/wrikka/cli-files && cd cli-files
cargo check                  # all default features
cargo check --no-default-features   # wasm-clean core
cargo test
cargo clippy --all-targets
```

| Task | Command |
|---|---|
| Check | `cargo check` |
| Wasm-clean check | `cargo check --no-default-features` |
| Tests | `cargo test` |
| Lint | `cargo clippy --all-targets` |
| Run TUI | `cargo run` |

Clean architecture: pure `domain` logic, `application` ports/use cases, `adapters` for fs/preview/system/git/lsp, `presentation::tui` for the UI.

## License

MIT — declared in `Cargo.toml` (`license = "MIT"`).
