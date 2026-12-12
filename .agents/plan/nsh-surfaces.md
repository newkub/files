# cli-files multi-surface refactor via nsh.dev

## Goal

Refactor `cli-files` (D:\opensource\cli-files) so one core library supports multiple surfaces —
existing CLI + ratatui TUI (unchanged behavior), a native MCP server subcommand, and an NSH
(nsh.dev) desktop/TUI app — with a documented, honest position on the web target.

## Evidence

Verified against the working tree:

- Single crate: `Cargo.toml` `[lib] name = "cli_files"` + `[[bin]] name = "cli-files"` (Cargo.toml:13-22).
- Clean-arch layering is already real: `src/lib.rs` exposes `adapters`, `application`, `domain`,
  `presentation`, `shared`; `src/domain/mod.rs:1` states "pure models and operations. No I/O".
- Ports are already trait-based: `src/application/ports.rs` — `FileSystem` (:10), `Preview` enum
  (:38), `Previewer` (:74), `SystemOps` (:80), `GitOps` (:98), `SettingsOps` (:184).
- Use case is generic over ports: `src/application/usecase.rs:15`
  `FilesUseCase<F: FileSystem, P: Previewer, S: SystemOps>`; git has its own
  `GitUseCase<G: GitOps>` (`src/application/git.rs:10`).
- CLI dispatch is a flat match on subcommands: `src/cli.rs:94-110` (ls, tree, cat/preview, find,
  mkdir, rm, mv, cp, info, diff, open, edit, watch, du, config, check, pwd); `--json` flag exists;
  bare invocation returns `Outcome::Interactive` → `presentation::tui::run` (`src/main.rs`).
- TUI is ~40 modules under `src/presentation/tui/` (`mod.rs`); `run()` entry in `run.rs`.
- Round-1 review additions (verified):
  - `src/shared/kernel/mod.rs:40-44` has `impl From<arboard::Error> for Error` — the "always-on
    wasm-safe" kernel is NOT wasm-safe while `arboard` is unconditional; must be cfg-gated or
    moved.
  - `src/cli.rs:13` and `src/cli/cmds.rs:10-16` import gated adapters (`FsAdapter`, `GitAdapter`,
    `LspManager`, `PreviewAdapter`, `Settings`, `SystemAdapter`, `Watcher`) unconditionally —
    the bin target breaks under `--no-default-features` unless imports/subcommands are gated.
  - `src/cli/cmds.rs:576` (`cmd_edit`) uses `std::process::Command` — a second process-spawn
    surface beyond `formatter.rs:5`/`system.rs:57`.
  - `src/domain/git.rs:3` re-export must be cfg-gated together with the module.
- Round-2 review additions (verified):
  - `src/application/ports.rs:5` does `use crate::domain::git::GitReport` and `GitOps::status`
    returns it (:103) — ports.rs is always-on, so the `GitOps` trait itself must be
    `#[cfg(feature = "git")]` (trait + import gated together). Audit always-on callers of
    `GitOps`/`GitReport` before gating; if any exist they gate too.
  - MCP stdio requires `initialize`, `notifications/initialized` (notification, no reply),
    `ping`, `tools/list`, `tools/call` — plan must implement all five.
  - `src/adapters/watcher.rs:85` uses `std::thread::spawn` — confirms whole-module gating.
  - `src/cli/cmds.rs` adapter usage per command: `FsAdapter`/`PreviewAdapter`/`Settings` are
    always-on; `GitAdapter`→`git`; `LspManager`/`SystemAdapter`/`Watcher`→`native`;
    `cmd_check` (:788-832) uses `LspManager` AND falls back through `gather_info`→`GitAdapter`
    (:419) — gate `check` under `native` and make its fallback skip git when `git` is off.
  - `src/application/mod.rs:4` `pub mod git;` and `src/presentation/mod.rs:3` `pub mod tui;`
    need the cfg attributes directly.
- Platform-only deps are concentrated, not scattered:
  - `trash` — only `src/adapters/filesystem.rs:91,98`.
  - `open`, `arboard` — only `src/adapters/system.rs:24,30`.
  - `syntect` — only `src/presentation/tui/highlight.rs:11-16`.
  - `wrikka_terminal_sdk` — only `src/presentation/tui/term_grid.rs:8,43,71,108`.
  - `imagesize` — `src/adapters/preview.rs:104`.
  - `std::process::Command` (external tools) — `src/adapters/formatter.rs:5`.
- `src/domain/git.rs:3` re-exports `wrikka_git::{parse_porcelain, GitFileStatus, GitReport}`;
  `src/adapters/git.rs:27-60` wraps `wrikka_git::Git`.
- `wrikka-git` (`D:\opensource\packages\packages\rs-lib-git`) deps = `thiserror` only
  (Cargo.toml), but `src/ops.rs:4,27` shells out via `std::process::Command::new("git")` —
  **not wasm-compatible**. `parse_porcelain` may be pure, but the crate as a whole is not wasm-safe.
- No `[features]` section exists in Cargo.toml today; all deps are unconditional.
- `nsh` CLI v0.7.2 installed (mise shim). `nsh init --template rust` scaffolds a Cargo app with
  `#[component]` root in `src/lib.rs`, `nsh.json` `"rust": "."`, `"root": "App"`. Rust targets:
  desktop (win/mac/linux), web (wasm), tui, ios, android, gpui — **no QuickJS**. Components use
  `nsh_core::prelude::*`, `view()`, `text()`, `signal()`, `spawn`, `fetch`.
- `cargo check` baseline was still compiling deps (cold cache) — "project builds" is
  unverified-but-likely; `target/` exists.

## Design

### Architecture

Keep the **single crate + cargo features** shape. Do not split a `core` crate — the layering
(domain/application/ports) is already dependency-injected; the only problem is unconditional
native deps, which features solve with far less churn than a workspace split.

Feature gates (all **default-on** so `cargo build`/`cargo test` keep working unchanged):

| Feature | Gates | Wasm? |
|---|---|---|
| `tui` (default) | `ratatui`, `crossterm`, `ratatui-ui`, `wrikka-terminal-sdk`, `syntect`; `presentation::tui`, `highlight.rs` | no |
| `native` (default) | `trash`, `open`, `arboard`; `adapters::{system, formatter, watcher, lsp*}`, `adapters::filesystem` trash calls, kernel `From<arboard::Error>` | no |
| `git` (default) | `wrikka-git` path dep; `adapters::git`, `application::git`, `domain::git` module + re-export, `ports::GitOps` trait | no |
| `mcp` (default) | `src/mcp/` JSON-RPC server module | yes (stdio only) |

Always-on (wasm-compile-clean): `domain::{models, operations}`, `application::{usecase,
file_ops, tree, settings, paths, validate}` minus `application::git`, `adapters::filesystem`
(cfg the `trash::` calls → return `Error::System("trash unavailable")` when `native` is off —
never silently `remove_file`), `adapters::preview` (cfg `imagesize` — fall back to
`Preview::Binary`), `adapters::settings`, `shared::kernel` (move the `From<arboard::Error>`
impl into `adapters::system.rs` behind `#[cfg(feature = "native")]` or cfg it in place).

The **bin target** must also compile under `--no-default-features`: `src/cli.rs:13` and
`src/cli/cmds.rs:10-16` imports get `#[cfg(feature = ...)]`, and each subcommand that needs a
gated adapter (`open`/`edit` → native+system, `diff` → git, `watch` → watcher, `check` → lsp,
`config`/`info --git` → git) is gated in the `run()` match with an `unknown/unsupported on
this build` arm. `cmd_edit`'s `std::process::Command` (`cmds.rs:576`) goes behind `native`.
Subcommands that only need always-on adapters (`ls`, `tree`, `cat`, `find`, `mkdir`, `rm`, `mv`,
`cp`, `du`, `pwd`, `mcp`) stay available — `rm` works because `filesystem.delete` degrades to a
clean error without `native`, matching `cmd_rm`'s existing error path.

Deps become `optional = true` under each feature via `dep:` syntax; `default = ["tui","native",
"git","mcp"]`. Wasm/NSH builds use `default-features = false, features = ["mcp"]` (or nothing).

### Key decisions

1. **Web target: deferred, with a stated reason and a designed bridge.** A browser has no
   arbitrary filesystem; `std::fs` does not exist on wasm. Option (c) — NSH File System Access
   API — is **needs-research** (no evidence it exists in nsh.dev docs; flagged as a research
   item, not a plan commitment). Option (b), a localhost bridge, is real but is a second server
   surface; the MCP server (work item 3) is the natural seed for it. Honest pick for this run:
   **defer the web UI**, keep the core wasm-clean so a future `cli-files serve` HTTP bridge or
   FSA adapter can sit on top. The NSH app's `nsh.json` targets desktop + tui only.
2. **MCP over hand-rolled JSON-RPC 2.0, not `rmcp`.** serde_json is already a dep; MCP
   `initialize`/`tools/list`/`tools/call` over stdio is ~300 lines and adds zero new deps.
   `rmcp` pulls a large async tree for no gain at this scale.
3. **NSH app lives in-repo at `apps/nsh-files/`** (new dir, own Cargo.toml, path-dep on
   `../../` lib with `default-features = false`). Keeps one focused session; can be moved out
   later. MVP scope: file browser — list dir, navigate, preview text, mkdir/rm/mv — via
   `FilesUseCase` with `FsAdapter`+`PreviewAdapter`+`SystemAdapter`, on `nsh run` desktop and
   `--target tui`.
4. **Refactor-first ordering.** Feature-gating is behavior-preserving and independently
   verifiable (`cargo check --no-default-features` must pass before any surface work).

### Rejected alternatives

- **Workspace split (`crates/core` + `crates/cli` + `apps/nsh`)**: cleaner long-term, but doubles
  the Cargo.toml surface and path-dep rewiring for marginal benefit when features already isolate
  the platform code. Revisit only if a second consumer crate appears.
- **`rmcp` crate**: async runtime + proc-macro surface for a stdio JSON-RPC loop we can write
  directly.
- **Web via NSH FSA now**: unverified API; would block the session on research.

## Work items

Ordered; each independently verifiable.

1. **Feature-gate the crate (behavior-preserving refactor).**
   - Files: `Cargo.toml`; `src/lib.rs` (cfg-gate `presentation`, `application::git`,
     `adapters::{git,system,formatter,watcher,lsp*}`); `src/shared/kernel/mod.rs` (cfg or move
     the `From<arboard::Error>` impl); `src/adapters/filesystem.rs` (cfg trash calls → clean
     error, NOT `remove_file`); `src/adapters/preview.rs` (cfg imagesize); `src/application/
     {mod.rs,git.rs}`; `src/domain/{mod.rs,git.rs}` (gate module + `pub use` re-export);
     `src/presentation/mod.rs`; `src/application/ports.rs` (cfg `GitOps` trait + `GitReport`
     import under `git`); `src/cli.rs` + `src/cli/cmds.rs` (per-feature cfg imports + gate
     native/git-dependent subcommands incl. `cmd_edit`'s `std::process::Command` at :576 and
     `cmd_check`'s git fallback).
   - Done-means: `cargo check` (default features) clean; `cargo check --no-default-features`
     clean for BOTH lib and bin targets; `cargo test` green; `cli-files ls`/`cli-files` TUI
     smoke unchanged.
   - Risks: `wrikka-git`/`ratatui-ui`/`terminal-native` path deps must become `optional` without
     breaking the sibling repos; `GitOps` trait + its `GitReport` import in `ports.rs:5,98-181`
     gate together under `git` — verify no always-on module references them; gating subcommands
     changes `--help` output per feature set — keep the default-feature help text identical.

2. **Extract a wasm-clean `core` API surface.**
   - Files: `src/application/mod.rs`, `src/adapters/mod.rs` (re-exports), maybe a thin
     `src/core.rs` facade re-exporting `FilesUseCase`, `FileEntry`, `Preview`, adapters needed
     by NSH.
   - Done-means: a scratch `cargo check --target wasm32-unknown-unknown` (or `cargo check
     --no-default-features` as proxy) passes; no `std::process`, `std::fs`-only, or native dep
     leaks into the gated-off graph (audit via `cargo tree --no-default-features`).
   - Risks: `adapters::filesystem` uses `std::fs` — fine on wasm32-unknown-unknown? No: `std::fs`
     exists but fails at runtime; compile is OK, runtime is not. Document that wasm builds are
     compile-clean only; real wasm needs the FSA/bridge adapter (deferred).

3. **`cli-files mcp` subcommand — JSON-RPC 2.0 over stdio.**
   - Files: new `src/mcp/mod.rs` (+ `server.rs`, `tools.rs`) gated on `feature = "mcp"`;
     `src/cli.rs` dispatch (`"mcp" => ...`); `src/lib.rs`.
   - Tools (map to existing usecases/cmds): `list_dir` (ls), `tree`, `read_file` (cat),
     `find`, `mkdir`, `move`, `copy`, `remove`, `file_info`, `git_status`, `git_diff`,
     `preview` (returns `Preview` payload). Reuse `FilesUseCase`/`GitUseCase`; serialize via
     existing `serde_json`.
   - Protocol: newline-delimited JSON-RPC 2.0 implementing all five required methods —
     `initialize`, `notifications/initialized` (notification, no response), `ping`,
     `tools/list`, `tools/call`; unknown methods get a JSON-RPC error, notifications get none.
   - Done-means: `cli-files mcp` completes `initialize` → `notifications/initialized` →
     `ping` → `tools/list` → `tools/call`; verified by piping JSON-RPC lines
     (`echo ... | cli-files mcp`); MCP Inspector optional.
   - Risks: `remove`/`move` are destructive — require absolute-path args and mirror existing
     `cmd_rm`/`cmd_mv` validation (`src/application/validate.rs`); stdio framing must be
     newline-delimited JSON (MCP stdio transport).

4. **NSH app `apps/nsh-files/` (desktop + tui MVP).**
   - Files: new `apps/nsh-files/{Cargo.toml, nsh.json, src/lib.rs, src/app.rs}`; depends on
     `cli_files` path `../../` with `default-features = false`.
   - Scope: `#[component] App` root; signals for cwd + entries; `view()` list + preview pane;
     actions → `FilesUseCase::{reload, select_index}` + file_ops; `nsh run` (desktop) and
     `nsh run --target tui`.
   - Done-means: `nsh run` opens the file browser; navigate/list/preview/mkdir/rm/mv work;
     `nsh run --target tui` renders.
   - Risks: NSH Rust API surface unfamiliar — budget exploration time; `FsAdapter` may pull
     `native`-gated bits — if so, add a minimal `FsAdapter`-only path or a `core-fs` feature.
     Biggest unknown in the plan.

5. **Docs + wiring.**
   - Files: `README.md` (surface matrix: CLI/TUI/MCP/NSH, feature flags), `.agents/plan/`
     follow-ups (web bridge, FSA research).
   - Done-means: README documents `cargo build --no-default-features`, `cli-files mcp`, and
     `cd apps/nsh-files && nsh run`.

## Verification

```bash
cd D:\opensource\cli-files
cargo check                      # default features — must stay clean
cargo check --no-default-features # core-only — the wasm-clean proxy
cargo test                       # existing domain/application tests
cargo tree --no-default-features -e normal | findstr /i "ratatui crossterm trash open arboard syntect wrikka-git"  # expect empty
cargo run -- ls                  # CLI smoke
cargo run -- --help              # TUI launch path unchanged
echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' | cargo run -- mcp   # MCP handshake
cd apps\nsh-files && nsh run      # desktop NSH app
nsh run --target tui             # NSH TUI target
```

## Out of scope

- Web UI (deferred — see decision 1); NSH File System Access API (needs-research); iOS/android/gpui NSH targets; moving the NSH app out of this repo; `rmcp`; workspace split; changing existing CLI/TUI behavior.

## Risks

- **NSH Rust API unknowns** — `#[component]`/`signal`/`spawn` ergonomics and whether
  `nsh run` works headless on this Windows box are unverified; item 4 could absorb the session.
- **Feature-gate blast radius** — `wrikka-git`, `ratatui-ui`, `terminal-native` are path deps
  into sibling repos; making them optional must not break `D:\opensource\packages` builds
  (they build independently, but `cargo` feature unification in a future workspace could
  surprise).
- **Wasm honesty** — `std::fs` compiles for wasm32 but panics at runtime; the "wasm-clean"
  claim is compile-level only until a real web adapter (FSA or localhost bridge) exists.
- **Baseline unverified** — cold-cache `cargo check` never completed; first verification run
  may surface pre-existing breakage unrelated to this work.

## Feasibility verdict

**Desktop + TUI via nsh.dev: feasible.** The clean-arch ports (`ports.rs`) mean the NSH app can
drive `FilesUseCase` directly; platform deps are already concentrated in ~6 files, so
feature-gating is mechanical. **MCP: feasible** — stdio JSON-RPC by hand over existing
serde_json. **Web: not in this run** — no filesystem in the browser; needs either an NSH FSA
adapter (unverified) or a localhost bridge on top of the MCP server; the plan keeps the core
wasm-compile-clean so either path stays open.
