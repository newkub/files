//! Full usage screen data — `(section, [(keys, action)])` for `Mode::Usage`.
//! Split from `meta.rs`.

/// Full usage screen — `(section, [(keys, action)])` for `Mode::Usage`.
#[must_use]
pub fn usage_sections() -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
    vec![
        (
            "Global",
            vec![
                (": / Ctrl+K / Ctrl+P", "command palette"),
                ("?", "quick help overlay"),
                ("help", "this usage screen (palette → Help)"),
                ("q / Ctrl+C", "quit"),
                ("Esc", "close modal / cancel"),
                ("mouse", "click tab/panels/items · wheel scroll"),
            ],
        ),
        (
            "Files",
            vec![
                ("j k ↑ ↓", "move selection"),
                ("h l ← →", "parent dir / enter dir"),
                ("Enter", "preview — press again to open with OS"),
                ("/", "fuzzy filter"),
                ("\\", "search file contents (rg)"),
                (
                    "r o O d y x p c",
                    "rename · new file/dir · trash · yank/cut/paste · copy path",
                ),
                ("v V", "mark / clear marks"),
                ("R", "reload (or batch rename when marked)"),
                (". s S", "hidden · sort cycle · flip sort"),
                ("e", "accordion tree mode"),
                ("m", "pin dir · P pin mode"),
                ("~", "home dir"),
                ("space", "peek popup"),
                ("Tab", "cycle list/tree/preview focus"),
            ],
        ),
        (
            "Preview & Inspector",
            vec![
                ("j k PgUp PgDn", "scroll preview"),
                ("d", "toggle git diff"),
                ("H", "hex dump"),
                ("e", "edit file (Ctrl+S save)"),
                ("F", "format file"),
                ("[ ]", "inspector tab: info/deps/git"),
            ],
        ),
        (
            "Mouse",
            vec![
                ("click tab", "switch top-level tab"),
                ("click panel", "focus that panel"),
                ("click row", "select item"),
                ("wheel", "scroll hovered panel"),
            ],
        ),
    ]
}
