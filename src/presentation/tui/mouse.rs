//! Mouse handling for [`FilesTuiApp`] — zone-based hit-testing.

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use super::app::{FilesTuiApp, Focus, View};
use super::mouse_zones::contains;
use super::state::{MouseZone, ZoneKind};

impl FilesTuiApp {
    /// Handle a mouse event — wheel scrolling and left-click selection.
    pub(crate) fn handle_mouse(&mut self, mouse: MouseEvent) {
        match mouse.kind {
            MouseEventKind::ScrollUp => self.zone_scroll(-3, mouse.column, mouse.row),
            MouseEventKind::ScrollDown => self.zone_scroll(3, mouse.column, mouse.row),
            MouseEventKind::Down(MouseButton::Left)
                if !self.zone_click(mouse.column, mouse.row) =>
            {
                self.legacy_click(mouse.column, mouse.row);
            }
            _ => {}
        }
    }

    /// Topmost zone under the point (later registrations win).
    fn zone_at(&self, col: u16, row: u16) -> Option<&MouseZone> {
        self.mouse_zones
            .iter()
            .rev()
            .find(|z| contains(z.area, col, row))
    }

    fn zone_click(&mut self, col: u16, row: u16) -> bool {
        let Some(zone) = self.zone_at(col, row) else {
            return false;
        };
        match zone.kind {
            ZoneKind::Tab(i) => {
                self.goto_tab_sub(i as u8 + 1, 0);
                true
            }
            // Item/Panel/Scroll zones are only registered for the Files
            // panes — fall through to legacy click handling.
            _ => false,
        }
    }

    fn zone_scroll(&mut self, delta: isize, col: u16, row: u16) {
        if self.zone_at(col, row).is_some() {
            return;
        }
        if self.view == View::Files {
            self.scroll_files_focus(delta);
        }
    }

    /// Files-view wheel scroll by focus (used when no zone is under cursor).
    fn scroll_files_focus(&mut self, delta: isize) {
        match self.focus {
            Focus::List => self.step_list(delta, false),
            Focus::Tree => {
                self.refresh_tree_rows();
                let len = self.tree_rows.len();
                let d = delta.unsigned_abs();
                self.tree_sel = if delta < 0 {
                    self.tree_sel.saturating_sub(d)
                } else {
                    (self.tree_sel + d).min(len.saturating_sub(1))
                };
            }
            Focus::Preview | Focus::Inspector => {
                let d = delta.unsigned_abs() as u16;
                self.preview_scroll = if delta < 0 {
                    self.preview_scroll.saturating_sub(d)
                } else {
                    self.preview_scroll + d
                };
            }
        }
    }
}
