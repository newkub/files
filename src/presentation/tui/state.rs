//! App state enums — focus/view/mode/pane rects (split from app.rs).

use ratatui::layout::Rect;

/// Which pane has keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// Main file list.
    List,
    /// Sidebar directory tree.
    Tree,
    /// Preview pane.
    Preview,
    /// Right inspector pane (info/deps/git/outline).
    Inspector,
}

/// Which top-level tab is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// File explorer (tree + list + preview).
    Files,
}

impl View {
    /// Index into [`super::meta::TABS`] — `None` for Debug (hidden tab).
    #[must_use]
    pub fn tab_index(self) -> Option<usize> {
        Some(match self {
            View::Files => 0,
        })
    }
}

/// Modal/input mode the app is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Normal navigation.
    Normal,
    /// `/` incremental filter — `input` holds the query.
    Filter,
    /// `r` rename — `input` holds the new name.
    Rename,
    /// `R` with marks — `input` holds the rename pattern.
    BatchRename,
    /// `o`/`O` create — `input` holds the name; bool = is_dir.
    New(bool),
    /// `d` delete confirmation.
    ConfirmDelete,
    /// `:` command palette — `input` holds the query.
    Palette,
    /// Preview edit mode.
    PreviewEdit,
    /// `\` content search — `input` holds the query; results in `content_hits`.
    ContentSearch,
    /// `help` command — full interactive usage screen.
    Usage,
}

/// Last computed pane rectangles — used for mouse hit-testing.
#[derive(Debug, Default, Clone, Copy)]
pub struct PaneRects {
    /// Sidebar tree area.
    pub tree: Option<Rect>,
    /// Main list area.
    pub list: Option<Rect>,
    /// Preview area.
    pub preview: Option<Rect>,
}

/// A clickable/scrollable region registered during render.
#[derive(Debug, Clone)]
pub struct MouseZone {
    /// Screen rect that activates this zone.
    pub area: Rect,
    /// What the zone does.
    pub kind: ZoneKind,
}

/// Zone behaviour — view-local panel ids are interpreted per `View`.
#[derive(Debug, Clone, Copy)]
pub enum ZoneKind {
    /// Top tab bar — `usize` = index into `meta::TABS`.
    Tab(usize),
    /// Focus-only panel — click moves panel focus (view-local index).
    Panel(u8),
    /// Scrollable content — wheel scrolls this panel's offset.
    Scroll(u8),
    /// Selectable list — click picks the row under the cursor.
    /// `content` is the inner rect whose first row maps to index 0.
    Item { panel: u8, content: Rect },
}
