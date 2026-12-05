//! Per-file git status marks for the Files view (list colors + inspector).

use super::app::FilesTuiApp;

impl FilesTuiApp {
    /// Refresh `file_git` (abs path → status) for entries under cwd.
    pub(crate) fn refresh_file_git(&mut self) {
        self.file_git.clear();
        if self.settings.get("files.git_colors", "on") != "on" {
            return;
        }
        self.git_branch.clear();
        self.git_changes = 0;
        if let Ok(report) = self.git.status(self.uc.cwd()) {
            self.git_branch = report.branch.clone();
            self.git_changes = report.entries.len();
            for e in report.entries {
                self.file_git.insert(report.root.join(&e.path), e);
            }
        }
    }
}
