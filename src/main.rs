use std::error::Error;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use ledger_git::cli::{self, Interface, Invocation};
use ledger_git::{opening, terminal};

fn main() -> ExitCode {
    #[cfg(windows)]
    if let Some(process) = ledger_git::console::process_to_stop(std::env::args().skip(1)) {
        return ledger_git::console::press_ctrl_c(process);
    }

    let outcome = match cli::parse(std::env::args_os().skip(1), opening::default_interface()) {
        Ok(Invocation::ShowHelp) => {
            println!("{}", cli::HELP);
            Ok(())
        }
        Ok(Invocation::ShowVersion) => {
            println!("ledger-git {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Ok(Invocation::Open { path, interface: Interface::Terminal }) => {
            terminal::run(path.as_deref().unwrap_or(Path::new(".")))
        }
        Ok(Invocation::Open { path, interface: Interface::Window }) => open_window(path.as_deref()),
        Err(error) => Err(error.into()),
    };

    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // `eprintln!` would panic if the terminal window was closed.
            let _ = writeln!(io::stderr(), "ledger-git: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(feature = "gui")]
fn open_window(path: Option<&Path>) -> Result<(), Box<dyn Error>> {
    ledger_git::gui::run(path)
}

#[cfg(not(feature = "gui"))]
fn open_window(_path: Option<&Path>) -> Result<(), Box<dyn Error>> {
    Err("this program was built without the window; \
         install it with: cargo install --locked --path . --features gui"
        .into())
}
