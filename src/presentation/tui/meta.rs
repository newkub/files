//! Small display helpers — breadcrumbs, sort label, tab table, help/usage.

use std::path::Path;

use ratatui::text::Line;
use ratatui_ui::HelpSection;

use crate::domain::models::{SortBy, SortOrder};

use super::app::View;

pub use super::meta_usage::usage_sections;

/// Canonical top-level tabs — `(view, label)` in digit-key order.
pub const TABS: &[(View, &str)] = &[(View::Files, "Files")];

/// `Ctrl+<letter>` global chords — `(key, view, label)`.
pub const CHORDS: &[(char, View, &str)] = &[];

/// Path segments for the [`ratatui_ui::Breadcrumbs`] widget.
#[must_use]
pub fn breadcrumb_segments(cwd: &Path) -> Vec<Line<'static>> {
    let mut segments = vec![];
    for comp in cwd.components() {
        segments.push(Line::raw(comp.as_os_str().to_string_lossy().into_owned()));
    }
    if segments.is_empty() {
        segments.push(Line::raw(cwd.display().to_string()));
    }
    segments
}

/// Sort label for the status bar, e.g. `name ↑`.
#[must_use]
pub fn sort_label(by: SortBy, order: SortOrder) -> String {
    let arrow = match order {
        SortOrder::Asc => "↑",
        SortOrder::Desc => "↓",
    };
    let name = match by {
        SortBy::Name => "name",
        SortBy::Size => "size",
        SortBy::Modified => "modified",
        SortBy::Kind => "kind",
    };
    format!("{name} {arrow}")
}

/// Keybinding sections for the quick help modal (`?`).
#[must_use]
pub fn help_sections() -> Vec<HelpSection<'static>> {
    vec![
        HelpSection::new("Navigate")
            .binding("j k / ↑ ↓", "move")
            .binding("h l / ← →", "parent / enter dir")
            .binding("Enter", "open (dir → in, file → OS)")
            .binding("g G", "top / bottom")
            .binding("PgUp PgDn", "page")
            .binding("Tab / Shift+Tab", "cycle focus")
            .binding("1", "files tab")
            .binding("Ctrl+1", "files tab"),
        HelpSection::new("Files")
            .binding("/", "filter (fuzzy)")
            .binding("r", "rename")
            .binding("o / O", "new file / dir")
            .binding("d", "delete to trash")
            .binding("y x p", "yank / cut / paste")
            .binding("c", "copy path to clipboard")
            .binding("R . s S", "reload / hidden / sort / flip")
            .binding("\\", "search contents"),
        HelpSection::new("General")
            .binding("?", "quick help")
            .binding("help", "full usage (palette)")
            .binding("q", "quit")
            .binding("Esc", "close / cancel")
            .binding("mouse", "click panels · wheel scroll"),
    ]
}
