//! FilesTuiApp constructor — kept separate to respect the 250-line rule.

use std::path::PathBuf;

use crate::adapters::filesystem::FsAdapter;
use crate::adapters::git::GitAdapter;
use crate::adapters::lsp::LspManager;
use crate::adapters::preview::PreviewAdapter;
use crate::adapters::system::SystemAdapter;
use crate::application::git::GitUseCase;
use crate::application::tree::{fs_root, DirTree};
use crate::shared::kernel::Result;

use super::app::{Focus, Mode, PaneRects, UseCase, View};
use super::theme::github_dark_dimmed;

use super::app::FilesTuiApp;

impl FilesTuiApp {
    pub fn new(start: Option<PathBuf>) -> Result<Self> {
        let cwd =
            start.unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let settings_dir = cwd.clone();
        let fs = FsAdapter::new();
        let uc = UseCase::new(&cwd, fs, PreviewAdapter::new(), SystemAdapter::new())?;
        let tree = DirTree::new(FsAdapter::new());
        let root = fs_root(uc.cwd());
        let lsp = LspManager::load(&cwd);
        let mut app = Self {
            uc,
            tree,
            tree_root: root,
            tree_rows: vec![],
            tree_sel: 0,
            focus: Focus::List,
            mode: Mode::Normal,
            input: String::new(),
            list_scroll: 0,
            tree_scroll: 0,
            preview_scroll: 0,
            preview: None,
            preview_path: None,
            code_text: None,
            peek_open: false,
            help_open: false,
            should_quit: false,
            page: 15,
            theme: github_dark_dimmed(),
            toasts: vec![],
            panes: PaneRects::default(),
            // Files is home again — Tasks/Files also live inside the
            // Agents sidebars, so both places stay in sync.
            view: View::Files,
            git: GitUseCase::new(GitAdapter::new()),
            git_dir: cwd,
            lsp,
            tree_pinned: true,
            file_git: std::collections::HashMap::new(),
            git_branch: String::new(),
            git_changes: 0,
            palette_sel: 0,
            palette_tab: 0,
            content_hits: Vec::new(),
            content_sel: 0,
            content_done: false,
            file_git_detail: None,
            file_blame: Vec::new(),
            preview_diff: false,
            preview_hex: false,
            preview_diff_text: None,
            settings: crate::application::settings::SettingsUseCase::new(
                crate::adapters::settings::Settings::load(&settings_dir),
            ),
            marked: std::collections::HashSet::new(),
            batch_delete: Vec::new(),
            accordion: false,
            pin_mode: 0,
            insp_tab: 0,
            tree_tab: 0,
            pinned_dirs: Vec::new(),
            recent_dirs: Vec::new(),
            preview_edit: false,
            edit_buf: String::new(),
            edit_cur: 0,
            completion: super::completion::CompletionState::default(),
            deps_cache: std::cell::RefCell::new(None),
            watcher: None,
            watch_root: PathBuf::new(),
            last_enter: None,
            ctrl_held: false,
            ctrl_held_at: None,
            mouse_zones: Vec::new(),
            usage_scroll: 0,
            usage_sel: 0,
        };
        app.refresh_file_git();
        // restore Places lists from settings
        let dec = |key: &str| -> Vec<std::path::PathBuf> {
            serde_json::from_str::<Vec<String>>(&app.settings.get(key, "[]"))
                .unwrap_or_default()
                .into_iter()
                .map(std::path::PathBuf::from)
                .collect()
        };
        app.pinned_dirs = dec("places.pinned");
        app.recent_dirs = dec("places.recent");
        app.apply_settings();
        app.watch_root = app.uc.cwd().to_path_buf();
        app.watcher = crate::adapters::watcher::Watcher::watch(app.watch_root.clone());
        Ok(app)
    }
}
