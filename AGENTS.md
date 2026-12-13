---
name: files-cli
description: Wrikka files — terminal file manager (ratatui TUI + CLI + MCP server) over a clean-architecture Rust core
related:
  - follow-agents-md
  - follow-monorepo
---

# AGENTS.md — apps/files

## Goal

Standalone terminal file manager — clean-architecture Rust core
(`domain → application → adapters → presentation`) that runs on every
surface: interactive TUI, one-shot CLI commands, an MCP server for AI
agents, and a native desktop/TUI app under `apps/nsh-files`. See
`README.md` for the full surface.

## Scope

- Standalone crate: own `Cargo.toml` + `Cargo.lock` — NOT a bun/moon
  workspace and NOT part of the root cargo workspace. `apps/nsh-files/`
  is a nested crate for the native surface.
- Entry points: `src/lib.rs` + `src/main.rs`.

## Rules

- Keep the clean-architecture layering; `domain/` stays pure.
- Known gaps (deps audit, `.agents/reports/deps-audit.md`): three
  optional path deps resolve to missing paths —
  `../packages/packages/rs-lib-ratatui-ui`,
  `../packages/packages/rs-lib-git` (`wrikka-git`) and
  `../terminal-native` (`wrikka-terminal-sdk`) — all optional, but the
  features behind them cannot build until the sources land or the deps
  are removed.

## Expected Outcome

- `cargo test` green for the default feature set; optional surfaces
  pending the broken path deps above.
