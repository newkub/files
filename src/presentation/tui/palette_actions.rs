//! Palette action executor — runs the selected `PaletteAction`.
//! Split from `palette.rs`.

use super::app::{FilesTuiApp, Mode, View};
use super::palette::PaletteAction;

impl FilesTuiApp {
    pub(crate) fn run_palette_action(&mut self, action: PaletteAction) {
        match action {
            PaletteAction::Tab(i) => {
                const V: [View; 1] = [View::Files];
                if let Some(v) = V.get(i) {
                    self.view = *v;
                }
            }
            PaletteAction::Yank => self.uc.yank(false),
            PaletteAction::Paste => self.paste(),
            PaletteAction::Rename => {
                self.mode = Mode::Rename;
                self.input.clear();
            }
            PaletteAction::NewFile => {
                self.mode = Mode::New(false);
                self.input.clear();
            }
            PaletteAction::NewDir => {
                self.mode = Mode::New(true);
                self.input.clear();
            }
            PaletteAction::Delete => self.mode = Mode::ConfirmDelete,
            PaletteAction::Open => self.open_selected(),
            PaletteAction::CopyPath => self.copy_path(),
            PaletteAction::Filter => {
                self.mode = Mode::Filter;
                self.input = self.uc.filter().to_string();
            }
            PaletteAction::Accordion => self.accordion = !self.accordion,
            PaletteAction::PreviewEdit => self.toggle_edit(),
            PaletteAction::PreviewDiff => self.toggle_preview_diff(),
            PaletteAction::Help => {
                self.mode = Mode::Usage;
                self.usage_sel = 0;
                self.usage_scroll = 0;
            }
            PaletteAction::Quit => self.should_quit = true,
            PaletteAction::ContentSearch => self.open_content_search(),
        }
    }
}
