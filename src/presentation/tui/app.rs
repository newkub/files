//! The `FilesTuiApp` — owns UI state and drives the event loop.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use ratatui_ui::toast::{Toast, ToastLevel};
use ratatui_ui::{Theme, ToastManager};

use crate::adapters::filesystem::FsAdapter;
use crate::adapters::git::GitAdapter;
use crate::adapters::lsp::LspManager;
use crate::adapters::preview::PreviewAdapter;
use crate::adapters::system::SystemAdapter;
use crate::application::git::GitUseCase;
use crate::application::ports::Preview;
use crate::application::tree::{DirTree, Row};
use crate::application::usecase::FilesUseCase;

pub use super::state::{Focus, Mode, PaneRects, View};

/// Concrete use-case type used by the app.
pub type UseCase = FilesUseCase<FsAdapter, PreviewAdapter, SystemAdapter>;

/// Cached dependency scan keyed by project root.
type DepsCache = Option<(PathBuf, Vec<(String, String)>)>;

/// The file-manager application.
pub struct FilesTuiApp {
    pub(crate) uc: UseCase,
    pub(crate) tree: DirTree<FsAdapter>,
    pub(crate) tree_root: PathBuf,
    pub(crate) tree_rows: Vec<Row>,
    pub(crate) tree_sel: usize,
    pub(crate) focus: Focus,
    pub(crate) mode: Mode,
    pub(crate) input: String,
    pub(crate) list_scroll: usize,
    pub(crate) tree_scroll: usize,
    pub(crate) preview_scroll: u16,
    pub(crate) preview: Option<Preview>,
    pub(crate) preview_path: Option<PathBuf>,
    pub(crate) code_text: Option<ratatui::text::Text<'static>>,
    pub(crate) peek_open: bool,
    pub(crate) help_open: bool,
    pub(crate) should_quit: bool,
    pub(crate) page: usize,
    pub(crate) theme: Theme,
    pub(crate) toasts: Vec<(Toast<'static>, Instant)>,
    pub(crate) panes: PaneRects,
    pub(crate) view: View,
    pub(crate) git: GitUseCase<GitAdapter>,
    /// Repo root for per-file git detail (diff/history/blame).
    pub(crate) git_dir: PathBuf,
    pub(crate) lsp: LspManager,
    pub(crate) tree_pinned: bool,
    pub(crate) file_git: std::collections::HashMap<PathBuf, crate::domain::git::GitFileStatus>,
    /// Current git branch (from last status refresh).
    pub(crate) git_branch: String,
    /// Changed-file count (from last status refresh).
    pub(crate) git_changes: usize,
    pub(crate) palette_sel: usize,
    /// Active palette tab index (0 = all).
    pub(crate) palette_tab: usize,
    /// Content-search hits + selection (`Mode::ContentSearch`).
    pub(crate) content_hits: Vec<crate::domain::models::SearchHit>,
    pub(crate) content_sel: usize,
    /// Whether the current query was already executed.
    pub(crate) content_done: bool,
    pub(crate) file_git_detail: Option<(Vec<String>, String, Vec<String>)>,
    pub(crate) file_blame: Vec<String>,
    pub(crate) preview_diff: bool,
    /// Hex-dump preview mode (`H`).
    pub(crate) preview_hex: bool,
    pub(crate) preview_diff_text: Option<String>,
    pub(crate) settings:
        crate::application::settings::SettingsUseCase<crate::adapters::settings::Settings>,
    /// Bulk-select marks (absolute paths) + pending batch delete.
    pub(crate) marked: std::collections::HashSet<std::path::PathBuf>,
    pub(crate) batch_delete: Vec<std::path::PathBuf>,
    pub(crate) accordion: bool,
    pub(crate) pin_mode: usize,
    pub(crate) insp_tab: usize,
    /// Tree pane tab: 0=tree 1=pin 2=recent.
    pub(crate) tree_tab: usize,
    /// Pinned dirs (session).
    pub(crate) pinned_dirs: Vec<std::path::PathBuf>,
    /// Recently visited dirs, newest first (session).
    pub(crate) recent_dirs: Vec<std::path::PathBuf>,
    pub(crate) preview_edit: bool,
    pub(crate) edit_buf: String,
    pub(crate) edit_cur: usize,
    pub(crate) completion: super::completion::CompletionState,
    pub(crate) deps_cache: std::cell::RefCell<DepsCache>,
    pub(crate) watcher: Option<crate::adapters::watcher::Watcher>,
    pub(crate) watch_root: std::path::PathBuf,
    /// Last single-Enter timestamp (double-Enter opens with OS).
    pub(crate) last_enter: Option<std::time::Instant>,
    /// Ctrl held — chord hint overlay visible.
    pub(crate) ctrl_held: bool,
    /// When the chord hint was last shown (auto-hide).
    pub(crate) ctrl_held_at: Option<std::time::Instant>,
    /// Mouse hit zones registered during the last render.
    pub(crate) mouse_zones: Vec<super::state::MouseZone>,
    /// Usage modal scroll + selected section.
    pub(crate) usage_scroll: u16,
    pub(crate) usage_sel: usize,
}

impl FilesTuiApp {
    /// Push a toast that expires after `secs` seconds.
    pub(crate) fn toast(&mut self, message: impl Into<String>, level: ToastLevel) {
        let msg = message.into();
        self.toasts
            .push((Toast::new(msg, level, &self.theme), Instant::now()));
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    /// Drop expired toasts and refresh the tree expansion for cwd.
    pub(crate) fn tick(&mut self) {
        self.flush_pending_digit();
        self.tick_completion();
        let cwd = self.uc.cwd().to_path_buf();
        if cwd != self.watch_root {
            self.watch_root = cwd.clone();
            self.watcher = crate::adapters::watcher::Watcher::watch(cwd);
        }
        if self
            .watcher
            .as_ref()
            .map(|w| w.take_dirty())
            .unwrap_or(false)
        {
            self.reload();
        }
        let now = Instant::now();
        self.toasts
            .retain(|(_, at)| now.duration_since(*at) < Duration::from_secs(4));
    }

    /// After any cwd change: expand ancestors so cwd is visible in the tree.
    pub(crate) fn sync_tree(&mut self) {
        self.tree.expand_ancestors(self.uc.cwd());
    }

    /// Active toast manager for rendering.
    pub(crate) fn toast_manager(&self) -> ToastManager<'static> {
        let active: Vec<Toast<'static>> = self.toasts.iter().map(|(t, _)| t.clone()).collect();
        ToastManager::new(&self.theme).toasts(active)
    }
}
