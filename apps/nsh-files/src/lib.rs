//! cli-files on NSH — a file browser sharing the `cli-files` core crate.
//!
//! Runs on every NSH target that has a filesystem: desktop (Win32/GTK/
//! AppKit), `nsh run --target tui`, and GPUI. Web is not supported yet —
//! browsers have no arbitrary filesystem (see `.agents/plan/nsh-surfaces.md`).

use std::path::{Path, PathBuf};

use cli_files::adapters::filesystem::FsAdapter;
use cli_files::adapters::preview::PreviewAdapter;
use cli_files::adapters::system::SystemAdapter;
use cli_files::application::ports::{FileSystem, Previewer, SystemOps};
use cli_files::domain::models::SortSpec;
use cli_files::domain::operations;
use nsh_base::{input, theme};
use nsh_core::element::desktop::window as app_window;
use nsh_core::prelude::*;

/// The components available to TSX through `cli-files/native`.
#[native_module("cli-files/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// One directory row — `Clone + PartialEq` for `each`.
#[derive(Clone, PartialEq)]
struct Row {
    name: String,
    path: PathBuf,
    is_dir: bool,
    size: u64,
}

fn load_rows(dir: &Path) -> std::result::Result<Vec<Row>, String> {
    let fs = FsAdapter::new();
    let mut entries = fs.list_dir(dir).map_err(|e| e.to_string())?;
    operations::sort_entries(&mut entries, &SortSpec::default());
    Ok(entries
        .into_iter()
        .map(|e| {
            let is_dir = e.is_dir();
            Row {
                name: e.name,
                path: e.path,
                is_dir,
                size: e.size,
            }
        })
        .collect())
}

fn preview_of(path: &Path) -> String {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) => return format!("{e}"),
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let entry = cli_files::domain::models::FileEntry {
        name,
        path: path.to_path_buf(),
        kind: cli_files::domain::models::FileKind::File,
        size: meta.len(),
        modified: meta.modified().ok(),
        is_hidden: false,
    };
    match PreviewAdapter::new().preview(&entry) {
        Ok(cli_files::application::ports::Preview::Text { lines, truncated, .. }) => {
            let mut s = lines.join("\n");
            if truncated {
                s.push_str("\n… (truncated)");
            }
            s
        }
        Ok(other) => format!("{other:?}"),
        Err(e) => e.to_string(),
    }
}

/// Apply the query filter to `rows`.
fn filter_rows(rows: &[Row], query: &str) -> Vec<Row> {
    let q = query.to_lowercase();
    rows.iter()
        .filter(|r| q.is_empty() || r.name.to_lowercase().contains(&q))
        .cloned()
        .collect()
}

/// Reload `cwd`'s rows off the engine thread, then update the signals.
fn refresh(
    cwd: Signal<PathBuf>,
    raw: Signal<Vec<Row>>,
    all: Signal<Vec<Row>>,
    query: Signal<String>,
    sel: Signal<usize>,
    preview: Signal<String>,
    status: Signal<String>,
) {
    let dir = cwd.get();
    status.set("loading…".into());
    spawn(async move {
        let result = blocking(move || load_rows(&dir)).await;
        match result {
            Ok(Ok(list)) => {
                sel.set(0);
                preview.set(String::new());
                all.set(filter_rows(&list, &query.get()));
                raw.set(list);
                status.set(String::new());
            }
            Ok(Err(e)) => status.set(e),
            Err(e) => status.set(format!("task failed: {e}")),
        }
    });
}

/// Re-filter `raw` into `all` after the query changes.
fn apply_filter(raw: Signal<Vec<Row>>, all: Signal<Vec<Row>>, query: Signal<String>) {
    all.set(filter_rows(&raw.get(), &query.get()));
}

fn load_preview(path: PathBuf, preview: Signal<String>) {
    spawn(async move {
        let text = blocking(move || preview_of(&path)).await.unwrap_or_else(|e| e.to_string());
        preview.set(text);
    });
}

fn selected_path(all: &Signal<Vec<Row>>, sel: &Signal<usize>) -> Option<PathBuf> {
    all.get().get(sel.get()).map(|r| r.path.clone())
}

fn button(label: &'static str, on_press: impl Fn() + 'static) -> impl IntoElement {
    view()
        .px_3()
        .py_1()
        .rounded_md()
        .bg(move || theme().secondary)
        .active(|s| s.opacity(0.7))
        .on_press(on_press)
        .child(text(label).text_size(px(13.0)))
}

/// The application's root component: the file browser.
#[component]
pub fn App() -> impl IntoElement {
    let cwd = signal(
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from(".")),
    );
    let raw = signal(Vec::<Row>::new());
    let all = signal(Vec::<Row>::new());
    let query = signal(String::new());
    let sel = signal(0usize);
    let preview = signal(String::new());
    let status = signal(String::new());
    let name = signal(String::new());

    refresh(cwd, raw, all, query, sel, preview, status);

    let content = move || {
        view()
            .flex_1()
            .bg(move || theme().background)
            .text_color(move || theme().foreground)
            .flex_col()
            .child(
                // Header: cwd + status.
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(move || theme().border)
                    .child(
                        text(move || cwd.get().display().to_string())
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        text(move || status.get())
                            .text_size(px(12.0))
                            .text_color(move || theme().muted_foreground),
                    ),
            )
            .child(
                // Toolbar: filter input + actions.
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .child(
                        input()
                            .flex_1()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(move || theme().input)
                            .placeholder("filter…")
                            .on_change({
                                let raw = raw;
                                let all = all;
                                let query = query;
                                move |q: &str| {
                                    query.set(q.to_string());
                                    apply_filter(raw, all, query);
                                }
                            }),
                    )
                    .child(button("Up", {
                        let cwd = cwd;
                        move || {
                            if let Some(parent) = cwd.get().parent().map(Path::to_path_buf) {
                                if parent != cwd.get() {
                                    cwd.set(parent);
                                    refresh(cwd, raw, all, query, sel, preview, status);
                                }
                            }
                        }
                    }))
                    .child(button("Open", {
                        move || {
                            if let Some(p) = selected_path(&all, &sel) {
                                let _ = SystemAdapter::new().open_path(&p);
                            }
                        }
                    }))
                    .child(button("Rename", {
                        move || {
                            let Some(p) = selected_path(&all, &sel) else { return };
                            let new = name.get();
                            if new.is_empty() {
                                return;
                            }
                            let dest = p
                                .parent()
                                .map(|d| d.join(&new))
                                .unwrap_or_else(|| PathBuf::from(&new));
                            match FsAdapter::new().rename(&p, &dest) {
                                Ok(()) => {
                                    name.set(String::new());
                                    refresh(cwd, raw, all, query, sel, preview, status);
                                }
                                Err(e) => status.set(e.to_string()),
                            }
                        }
                    }))
                    .child(button("Trash", {
                        move || {
                            if let Some(p) = selected_path(&all, &sel) {
                                match FsAdapter::new().delete(&[p]) {
                                    Ok(()) => {
                                        refresh(cwd, raw, all, query, sel, preview, status)
                                    }
                                    Err(e) => status.set(e.to_string()),
                                }
                            }
                        }
                    })),
            )
            .child(
                // Body: file list | preview.
                view()
                    .flex_1()
                    .flex_row()
                    .child(
                        scroll()
                            .flex_1()
                            .child(each(
                                move || all.get(),
                                |r| r.path.clone(),
                                move |item, index| {
                                    let name = item.get().name.clone();
                                    let is_dir = item.get().is_dir;
                                    let path = item.get().path.clone();
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .px_3()
                                        .py_1()
                                        .bg(move || {
                                            if index.get() == sel.get() {
                                                theme().accent
                                            } else {
                                                theme().background
                                            }
                                        })
                                        .on_press(move || {
                                            if is_dir {
                                                cwd.set(path.clone());
                                                refresh(cwd, raw, all, query, sel, preview, status);
                                            } else {
                                                sel.set(index.get());
                                                load_preview(path.clone(), preview);
                                            }
                                        })
                                        .child(
                                            text(move || {
                                                let mut n = item.get().name.clone();
                                                if is_dir {
                                                    n.push('/');
                                                }
                                                n
                                            })
                                            .text_size(px(14.0))
                                        )
                                },
                            )),
                    )
                    .child(
                        view()
                            .w(px(320.0))
                            .border_l_1()
                            .border_color(move || theme().border)
                            .p_3()
                            .child(
                                scroll().flex_1().child(
                                    text(move || preview.get()).text_size(px(12.0)),
                                ),
                            ),
                    ),
            )
            .child(
                // Footer: new-name input + mkdir.
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .border_t_1()
                    .border_color(move || theme().border)
                    .child(
                        input()
                            .flex_1()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(move || theme().input)
                            .placeholder("new name…")
                            .on_change({
                                let name = name;
                                move |n: &str| name.set(n.to_string())
                            }),
                    )
                    .child(button("Mkdir", {
                        move || {
                            let n = name.get();
                            if n.is_empty() {
                                return;
                            }
                            match std::fs::create_dir_all(cwd.get().join(&n)) {
                                Ok(()) => {
                                    name.set(String::new());
                                    refresh(cwd, raw, all, query, sel, preview, status);
                                }
                                Err(e) => status.set(e.to_string()),
                            }
                        }
                    })),
            )
    };

    app_window().id("main").content(content)
}
