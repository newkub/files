use std::path::PathBuf;

use cli_files::presentation::tui;
use cli_files::shared::kernel::Result;

fn main() -> Result<()> {
    // cli-files [--data-dir <dir>] [path]
    let mut data_dir: Option<PathBuf> = None;
    let mut start: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => {
                if let Some(d) = args.next() {
                    data_dir = Some(PathBuf::from(d));
                }
            }
            "-h" | "--help" => {
                println!("cli-files — terminal file explorer\n\nUsage: cli-files [--data-dir <dir>] [path]\n\n  --data-dir <dir>  state dir (env CLI_FILES_HOME, default ~/cli-files)\n  path              start directory (default: cwd)");
                return Ok(());
            }
            "-V" | "--version" => {
                println!("cli-files {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            _ if arg.starts_with('-') => {}
            _ => start = Some(PathBuf::from(arg)),
        }
    }
    if let Some(d) = data_dir {
        cli_files::application::paths::set_data_dir(d);
    }
    tui::run(start)
}
