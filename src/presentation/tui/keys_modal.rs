//! Modal key handlers — Usage screen.

use crossterm::event::{KeyCode, KeyEvent};

use super::app::{FilesTuiApp, Mode};

impl FilesTuiApp {
    /// Usage screen — j/k move section · g/G ends · Esc/q close.
    pub(crate) fn usage_key(&mut self, key: KeyEvent) {
        let len = super::meta::usage_sections().len();
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.mode = Mode::Normal,
            KeyCode::Char('j') | KeyCode::Down => {
                self.usage_sel = (self.usage_sel + 1).min(len.saturating_sub(1));
            }
            KeyCode::Char('k') | KeyCode::Up => self.usage_sel = self.usage_sel.saturating_sub(1),
            KeyCode::Char('g') => self.usage_sel = 0,
            KeyCode::Char('G') => self.usage_sel = len.saturating_sub(1),
            _ => {}
        }
    }
}
