//! Palette command table + fuzzy filter (split from palette.rs).

use ratatui_ui::fuzzy_score;

use super::palette::PaletteAction;

fn commands() -> Vec<(&'static str, &'static str, PaletteAction, &'static str)> {
    vec![
        ("Go to Files", "1", PaletteAction::Tab(0), "navigate"),
        ("Yank file", "y", PaletteAction::Yank, "files"),
        ("Paste", "p", PaletteAction::Paste, "files"),
        ("Rename file", "r", PaletteAction::Rename, "files"),
        ("New file", "o", PaletteAction::NewFile, "files"),
        ("New directory", "O", PaletteAction::NewDir, "files"),
        ("Delete to trash", "d", PaletteAction::Delete, "files"),
        (
            "Open with default app",
            "Enter",
            PaletteAction::Open,
            "files",
        ),
        ("Copy path", "c", PaletteAction::CopyPath, "files"),
        ("Filter files", "/", PaletteAction::Filter, "files"),
        (
            "Search file contents",
            "\\",
            PaletteAction::ContentSearch,
            "files",
        ),
        (
            "Toggle accordion tree",
            "e",
            PaletteAction::Accordion,
            "files",
        ),
        (
            "Preview: edit mode",
            "e",
            PaletteAction::PreviewEdit,
            "files",
        ),
        (
            "Preview: diff mode",
            "d",
            PaletteAction::PreviewDiff,
            "files",
        ),
        ("Help", "help", PaletteAction::Help, "system"),
        ("Quit", "q", PaletteAction::Quit, "system"),
    ]
}

/// Palette tab categories, in display order.
pub(crate) const PALETTE_TABS: [&str; 3] = ["all", "navigate", "files"];

pub(crate) type Filtered = Vec<(&'static str, &'static str, PaletteAction, usize)>;

pub(crate) fn filter_commands(query: &str, tab: usize) -> Filtered {
    let cat = PALETTE_TABS.get(tab).copied().unwrap_or("all");
    let mut rows: Filtered = commands()
        .into_iter()
        .filter(|(_, _, _, c)| cat == "all" || *c == cat)
        .filter_map(|(label, hint, action, _)| {
            let score = if query.is_empty() {
                Some(0)
            } else {
                fuzzy_score(query, label).or_else(|| fuzzy_score(query, hint))
            }?;
            Some((label, hint, action, score))
        })
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.3));
    rows
}
