//! Mouse zone registration + legacy click path. Split from `mouse.rs`.

use ratatui::layout::Rect;

use super::app::{FilesTuiApp, Focus, View};
use super::state::MouseZone;

/// Register click/scroll zones for a view's panels — called from render.
impl FilesTuiApp {
    /// Pre-zone Files click handling (panes.tree/list/preview).
    pub(crate) fn legacy_click(&mut self, col: u16, row: u16) {
        if self.view != View::Files {
            return;
        }
        if let Some(area) = self.panes.tree {
            if contains(area, col, row) {
                self.focus = Focus::Tree;
                self.refresh_tree_rows();
                let rel = row.saturating_sub(area.y + 1) as usize;
                self.tree_sel = rel.min(self.tree_rows.len().saturating_sub(1));
                return;
            }
        }
        if let Some(area) = self.panes.list {
            if contains(area, col, row) {
                self.focus = Focus::List;
                let rel = row.saturating_sub(area.y + 1) as usize;
                let visible = self.uc.visible();
                if let Some((_, idx)) = visible.get(self.list_scroll + rel) {
                    self.uc.select_index(*idx);
                }
                return;
            }
        }
        if let Some(area) = self.panes.preview {
            if contains(area, col, row) {
                self.focus = Focus::Preview;
            }
        }
    }
}

/// Register a click zone (kept for future panel zones).
#[allow(dead_code)]
pub(crate) fn push_zone(zones: &mut Vec<MouseZone>, area: Rect, kind: super::state::ZoneKind) {
    zones.push(MouseZone { area, kind });
}

pub(crate) const fn contains(area: Rect, col: u16, row: u16) -> bool {
    col >= area.x && col < area.x + area.width && row >= area.y && row < area.y + area.height
}
