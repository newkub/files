//! Key dispatch for [`FilesTuiApp`] — normal-mode bindings live here;
//! modal input lives in `input.rs`, pointer input in `mouse.rs`.

use crossterm::event::KeyEvent;

use super::app::{FilesTuiApp, Mode, View};

/// Which modal text operation `input` is feeding.
#[derive(Debug, Clone, Copy)]
pub(crate) enum TextOp {
    /// Rename selected entry.
    Rename,
    /// Create entry (`true` = directory).
    New(bool),
    /// `R` batch rename pattern over marked files.
    BatchRename,
}

impl FilesTuiApp {
    /// Dispatch a key event based on the current mode.
    pub(crate) fn handle_key(&mut self, key: KeyEvent) {
        match self.mode.clone() {
            Mode::Normal => self.normal_key(key),
            Mode::Filter => self.filter_key(key),
            Mode::Rename => self.rename_key(key),
            Mode::BatchRename => self.text_key(key, TextOp::BatchRename),
            Mode::New(is_dir) => self.new_key(key, is_dir),
            Mode::ConfirmDelete => self.confirm_key(key),
            Mode::Palette => self.palette_key(key),
            Mode::PreviewEdit => self.edit_key(key),
            Mode::ContentSearch => self.content_search_key(key),
            Mode::Usage => self.usage_key(key),
        }
    }

    /// Ctrl held/released — drives the chord hint overlay.
    pub(crate) fn ctrl_key(&mut self, key: KeyEvent) {
        use crossterm::event::ModifierKeyCode;
        use crossterm::event::{KeyCode, KeyEventKind};
        if matches!(
            key.code,
            KeyCode::Modifier(ModifierKeyCode::LeftControl | ModifierKeyCode::RightControl)
        ) {
            self.ctrl_held = key.kind != KeyEventKind::Release;
            if self.ctrl_held {
                self.ctrl_held_at = Some(std::time::Instant::now());
            }
        }
    }

    /// Surface a `Result` as a toast on error.
    pub(crate) fn run_op(&mut self, result: crate::shared::kernel::Result<()>) {
        if let Err(e) = result {
            self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error);
        }
    }

    /// Called every tick — auto-hides the Ctrl chord hint.
    pub(crate) fn flush_pending_digit(&mut self) {
        if self
            .ctrl_held_at
            .is_some_and(|t| t.elapsed() > std::time::Duration::from_millis(1500))
        {
            self.ctrl_held = false;
            self.ctrl_held_at = None;
        }
    }

    /// Only one tab exists — kept for the mouse `ZoneKind::Tab` path.
    pub(crate) fn goto_tab_sub(&mut self, top: u8, _sub: u8) {
        if top == 1 {
            self.view = View::Files;
        }
    }
}
