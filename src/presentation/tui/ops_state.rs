//! App-state ops — preview edit buffer, deps cache, notes/tools refresh,
//! persisted-settings apply. Split from `ops.rs`.

use ratatui_ui::toast::ToastLevel;

use super::app::{FilesTuiApp, Mode};

impl FilesTuiApp {
    /// Toggle preview edit mode (loads file text).
    pub(crate) fn toggle_edit(&mut self) {
        if self.preview_edit {
            self.preview_edit = false;
            self.mode = Mode::Normal;
            return;
        }
        if let Some(entry) = self.uc.selected_entry() {
            if let Ok(text) = std::fs::read_to_string(&entry.path) {
                self.edit_buf = text;
                self.edit_cur = 0;
                self.preview_edit = true;
                self.mode = Mode::PreviewEdit;
            } else {
                self.toast("binary or unreadable file", ToastLevel::Error);
            }
        }
    }

    /// Save the edit buffer back to the selected file.
    pub(crate) fn save_edit(&mut self) {
        let Some(entry) = self.uc.selected_entry() else {
            return;
        };
        match std::fs::write(&entry.path, &self.edit_buf) {
            Ok(()) => self.toast("saved", ToastLevel::Success),
            Err(e) => self.toast(e.to_string(), ToastLevel::Error),
        }
    }

    /// Dependencies of the project at cwd (cached per dir).
    pub(crate) fn deps(&self) -> Vec<(String, String)> {
        let cwd = self.uc.cwd().to_path_buf();
        {
            let c = self.deps_cache.borrow();
            if let Some((d, v)) = &*c {
                if *d == cwd {
                    return v.clone();
                }
            }
        }
        let mut out = vec![];
        let read = |name: &str| std::fs::read_to_string(cwd.join(name)).unwrap_or_default();
        if let Ok(j) = serde_json::from_str::<serde_json::Value>(&read("package.json")) {
            for key in ["dependencies", "devDependencies"] {
                if let Some(obj) = j.get(key).and_then(|v| v.as_object()) {
                    for (n, v) in obj {
                        out.push((n.clone(), v.as_str().unwrap_or("?").to_string()));
                    }
                }
            }
        }
        let mut in_deps = false;
        for line in read("Cargo.toml").lines() {
            let t = line.trim();
            if t.starts_with('[') {
                in_deps = t == "[dependencies]" || t == "[workspace.dependencies]";
                continue;
            }
            if in_deps {
                if let Some((n, rest)) = t.split_once('=') {
                    out.push((
                        n.trim().to_string(),
                        rest.trim().trim_matches('"').to_string(),
                    ));
                }
            }
        }
        for l in read("requirements.txt").lines() {
            let t = l.trim();
            if !t.is_empty() && !t.starts_with('#') {
                out.push((
                    t.split(['=', '>', '<'])
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_string(),
                    t.to_string(),
                ));
            }
        }
        out.sort();
        out.dedup();
        out.truncate(200);
        *self.deps_cache.borrow_mut() = Some((cwd, out.clone()));
        out
    }

    /// Apply persisted settings that map to runtime state.
    pub(crate) fn apply_settings(&mut self) {
        let want = self.settings.get("files.show_hidden", "on") == "on";
        if want != self.uc.show_hidden {
            let _ = self.uc.toggle_hidden();
        }
        use crate::domain::models::{SortBy, SortOrder};
        let by = match self.settings.get("files.sort_by", "name").as_str() {
            "size" => SortBy::Size,
            "modified" => SortBy::Modified,
            "kind" => SortBy::Kind,
            _ => SortBy::Name,
        };
        let order = match self.settings.get("files.sort_order", "asc").as_str() {
            "desc" => SortOrder::Desc,
            _ => SortOrder::Asc,
        };
        let _ = self.uc.set_sort(by, order);
        super::icons::set_icon_set(&self.settings.get("ui.icons", "nerd"));
    }
}
