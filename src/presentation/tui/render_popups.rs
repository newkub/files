//! Popup overlays — Ctrl chord hint, usage screen, tool/file peeks.
//! Split from `render_chrome.rs`.

use ratatui::layout::Rect;
use ratatui::widgets::Widget;
use ratatui::Frame;
use ratatui_ui::Peek;

use super::app::FilesTuiApp;
use super::widgets;

impl FilesTuiApp {
    /// Ctrl chord cheat-sheet — small overlay while Ctrl is held.
    pub(crate) fn render_chord_hint(&self, area: Rect, frame: &mut Frame<'_>) {
        use ratatui::widgets::Clear;
        let w = 34u16.min(area.width);
        let h = (super::meta::CHORDS.len() as u16 / 2 + 4).min(area.height);
        let x = area.x + area.width.saturating_sub(w) / 2;
        let y = area.y + area.height.saturating_sub(h + 2);
        let rect = Rect::new(x, y, w, h);
        Clear.render(rect, frame.buffer_mut());
        let mut lines = vec![ratatui::text::Line::styled(
            " Ctrl chords ",
            self.theme
                .primary_style()
                .add_modifier(ratatui::style::Modifier::BOLD),
        )];
        let mut row: Vec<ratatui::text::Span<'static>> = vec![];
        for (i, (k, _, name)) in super::meta::CHORDS.iter().enumerate() {
            row.push(ratatui::text::Span::styled(
                format!(" ^{k}→{name} "),
                self.theme.primary_style(),
            ));
            if i % 2 == 1 {
                lines.push(ratatui::text::Line::from(std::mem::take(&mut row)));
            }
        }
        if !row.is_empty() {
            lines.push(ratatui::text::Line::from(row));
        }
        lines.push(ratatui::text::Line::styled(
            " ^1 files · Esc close ",
            self.theme.muted_style(),
        ));
        ratatui::widgets::Paragraph::new(ratatui::text::Text::from(lines))
            .block(
                ratatui::widgets::Block::default()
                    .borders(ratatui::widgets::Borders::ALL)
                    .border_type(ratatui::widgets::BorderType::Rounded),
            )
            .render(rect, frame.buffer_mut());
    }

    /// Full interactive usage screen — section list | bindings.
    pub(crate) fn render_usage(&self, area: Rect, frame: &mut Frame<'_>) {
        use ratatui::layout::{Constraint, Direction, Layout};
        use ratatui::widgets::{Block, BorderType, Clear, Paragraph};
        let popup = Rect::new(
            area.x + area.width / 10,
            area.y + area.height / 12,
            area.width * 8 / 10,
            area.height * 10 / 12,
        );
        Clear.render(popup, frame.buffer_mut());
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(22), Constraint::Min(0)])
            .split(popup);
        let sections = super::meta::usage_sections();
        // Left: section list.
        let mut sl = vec![];
        for (i, (name, _)) in sections.iter().enumerate() {
            let sel = i == self.usage_sel;
            sl.push(ratatui::text::Line::styled(
                format!(" {} {}", if sel { "▸" } else { " " }, name),
                if sel {
                    self.theme
                        .primary_style()
                        .add_modifier(ratatui::style::Modifier::BOLD)
                } else {
                    self.theme.muted_style()
                },
            ));
        }
        Paragraph::new(ratatui::text::Text::from(sl))
            .block(
                Block::default()
                    .title(" Usage ")
                    .borders(ratatui::widgets::Borders::ALL)
                    .border_type(BorderType::Rounded),
            )
            .render(cols[0], frame.buffer_mut());
        // Right: bindings of the selected section.
        let mut rl = vec![];
        if let Some((_, binds)) = sections.get(self.usage_sel) {
            for (keys, action) in binds {
                rl.push(ratatui::text::Line::from(vec![
                    ratatui::text::Span::styled(format!(" {keys:<22}"), self.theme.primary_style()),
                    ratatui::text::Span::raw(*action),
                ]));
            }
        }
        Paragraph::new(ratatui::text::Text::from(rl))
            .block(
                Block::default()
                    .title(sections.get(self.usage_sel).map(|s| s.0).unwrap_or(""))
                    .borders(ratatui::widgets::Borders::ALL)
                    .border_type(BorderType::Rounded),
            )
            .render(cols[1], frame.buffer_mut());
    }

    pub(crate) fn render_peek(&self, area: Rect, frame: &mut Frame<'_>) {
        let entry = self.uc.selected_entry().cloned();
        let preview = self.preview.clone();
        let lines = self
            .code_text
            .as_ref()
            .map(|t| t.lines.clone())
            .unwrap_or_else(|| {
                widgets::preview_lines(entry.as_ref(), preview.as_ref(), &self.theme)
            });
        let title = entry
            .as_ref()
            .map(|e| e.name.clone())
            .unwrap_or_else(|| "preview".into());
        let w = area.width * 3 / 4;
        let h = area.height * 3 / 4;
        Peek::new(&self.theme)
            .lines(lines)
            .title(title)
            .size(w.max(20), h.max(10))
            .render(area, frame.buffer_mut());
    }
}
