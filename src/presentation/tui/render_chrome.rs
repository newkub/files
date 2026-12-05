//! Chrome overlays — footer hints + modal overlays.

use ratatui::layout::Rect;
use ratatui::Frame;
use ratatui_ui::{ConfirmDialog, Footer, HelpModal};

use super::app::{FilesTuiApp, Mode};
use super::meta;

impl FilesTuiApp {
    pub(crate) fn render_hint(&self, area: Rect, frame: &mut Frame<'_>) {
        let items: Vec<(&str, &str)> = match self.focus {
                super::app::Focus::Tree => vec![
                    ("Tab", "pin/recent"),
                    ("m", "pin dir"),
                    ("Enter", "jump"),
                    ("j/k", "move"),
                    ("?", "help"),
                ],
                super::app::Focus::List => vec![
                    ("j/k", "move"),
                    ("l/h", "expand/out"),
                    ("e", "accordion"),
                    ("m", "pin"),
                    ("v/V", "mark"),
                    ("R", "batch rename"),
                    ("/", "filter"),
                    ("d", "trash"),
                    ("?", "help"),
                ],
                super::app::Focus::Preview => vec![
                    ("e", "edit"),
                    ("d", "diff"),
                    ("Tab", "focus"),
                    ("?", "help"),
                ],
                super::app::Focus::Inspector => {
                    vec![("Tab", "focus"), ("j/k", "scroll"), ("?", "help")]
                }
        };
        Footer::from_items(&items, &self.theme).render(area, frame.buffer_mut());
    }

    pub(crate) fn render_overlays(&mut self, area: Rect, frame: &mut Frame<'_>) {
        if self.help_open {
            HelpModal::new(&self.theme)
                .sections(meta::help_sections())
                .title("tui — keys")
                .render(area, frame.buffer_mut());
        }
        if self.mode == Mode::ConfirmDelete {
            let msg = if self.batch_delete.is_empty() {
                let name = self
                    .uc
                    .selected_entry()
                    .map(|e| e.name.clone())
                    .unwrap_or_default();
                format!("Move '{name}' to trash?")
            } else {
                format!("Move {} marked item(s) to trash?", self.batch_delete.len())
            };
            ConfirmDialog::new(&self.theme)
                .title("Delete")
                .message(msg)
                .render(area, frame.buffer_mut());
        }
        if self.mode == Mode::Palette {
            self.render_palette(area, frame);
        }
        if self.mode == Mode::ContentSearch {
            self.render_content_search(area, frame);
        }
        if self.mode == Mode::Usage {
            self.render_usage(area, frame);
        }
        if self.ctrl_held || self.ctrl_held_at.is_some() {
            self.render_chord_hint(area, frame);
        }
        if self.peek_open {
            self.render_peek(area, frame);
        }
        self.toast_manager().render(area, frame.buffer_mut());
    }
}
