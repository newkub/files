use std::process::ExitCode;

mod cli;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::dispatch(&args) {
        Ok(cli::Outcome::Interactive { start, data_dir }) => {
            if let Some(d) = data_dir {
                cli_files::application::paths::set_data_dir(d);
            }
            #[cfg(feature = "tui")]
            {
                match cli_files::presentation::tui::run(start) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(e) => {
                        eprintln!("error: {e}");
                        ExitCode::from(1)
                    }
                }
            }
            #[cfg(not(feature = "tui"))]
            {
                let _ = start;
                eprintln!("error: the TUI requires the `tui` feature");
                ExitCode::from(1)
            }
        }
        Ok(cli::Outcome::Done(code)) => ExitCode::from(code as u8),
        Err(e) => {
            eprintln!("error: {e}");
            cli::print_help();
            ExitCode::from(2)
        }
    }
}
