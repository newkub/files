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
- Path deps resolve to `../../packages/rs-lib-*` and
  `../../apps/terminal/ext/terminal-native` inside the platform
  checkout — a standalone clone cannot build (same constraint as
  `ui/` in `apps/tasks`). `src/mcp/` is the MCP stdio server
  (`files mcp`, newline-delimited JSON-RPC 2.0).

## Expected Outcome

- `cargo test` green for the default feature set inside the platform
  checkout.
