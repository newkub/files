# cli-files

A terminal file manager — clean-architecture Rust core (`domain → application →
adapters → presentation`) that runs on every surface: interactive TUI, one-shot
CLI commands, an MCP server for AI agents, and a native desktop/TUI app built
with [nsh.dev](https://nsh.dev).

## Surfaces

| Surface | How | Status |
| --- | --- | --- |
| TUI | `cli-files` or `cli-files tui [path]` | ✅ ratatui |
| CLI | `cli-files <cmd> [--json]` | ✅ `ls tree cat find mkdir rm mv cp info diff open edit watch du config check pwd` |
| MCP | `cli-files mcp` (stdio, JSON-RPC 2.0) | ✅ `tools/list` → `list_dir tree read_file find mkdir move copy remove file_info preview git_status git_diff` |
| Desktop / TUI (nsh) | `cd apps/nsh-files && nsh run` | ✅ `apps/nsh-files` — file browser sharing this crate |
| Web | — | ⏸ deferred — browsers have no arbitrary filesystem; core is kept wasm-compile-clean (`cargo check --no-default-features`) for a future NSH File System Access API or localhost bridge |

## Features

Default features (all on): `tui`, `native`, `git`, `mcp`.

```toml
[dependencies]
cli-files = { version = "...", default-features = false, features = ["native", "git"] }
```

- `tui` — ratatui TUI (implies `native` + `git`)
- `native` — trash, open-in-OS, clipboard, watcher, LSP check, formatter
- `git` — git status/diff/history via `wrikka-git`
- `mcp` — `cli-files mcp` JSON-RPC server

`cargo check --no-default-features` is the wasm-clean proxy: the core compiles
without any platform dependencies.

## MCP server

`cli-files mcp` speaks newline-delimited JSON-RPC 2.0 over stdio
(`initialize`, `notifications/initialized`, `ping`, `tools/list`,
`tools/call`). Destructive tools (`mkdir`, `move`, `copy`, `remove`) require
absolute paths. Point any MCP client at the binary, e.g.:

```json
{ "mcpServers": { "cli-files": { "command": "cli-files", "args": ["mcp"] } } }
```

## NSH app

`apps/nsh-files` is an [nsh.dev](https://nsh.dev) Rust app (`nsh init --template
rust`) that path-depends on this crate with `default-features = false,
features = ["native", "git"]`. It browses directories, previews files, and
supports mkdir/rename/trash/open through the same adapters. Run it with
`nsh run` inside `apps/nsh-files` (desktop) or `nsh run --target tui`.

## Development

```sh
cargo check                  # all default features
cargo check --no-default-features   # wasm-clean core
cargo test
cargo clippy --all-targets
```

Clean architecture: pure `domain` logic, `application` ports/use cases,
`adapters` for fs/preview/system/git/lsp, `presentation::tui` for the UI.
