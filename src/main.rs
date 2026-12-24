use std::error::Error;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use ledger_git::cli::{self, Interface, Invocation};
use ledger_git::terminal;

fn main() -> ExitCode {
    let outcome = match cli::parse(std::env::args_os().skip(1)) {
        Ok(Invocation::ShowHelp) => {
            println!("{}", cli::HELP);
            Ok(())
        }
        Ok(Invocation::ShowVersion) => {
            println!("ledger-git {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Ok(Invocation::Open { path, interface: Interface::Terminal }) => terminal::run(&path),
        Ok(Invocation::Open { path, interface: Interface::Window }) => open_window(&path),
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
fn open_window(path: &Path) -> Result<(), Box<dyn Error>> {
    ledger_git::gui::run(path)
}

#[cfg(not(feature = "gui"))]
fn open_window(_path: &Path) -> Result<(), Box<dyn Error>> {
    Err("this program was built without the window; \
         install it with: cargo install --locked --path . --features gui"
        .into())
}
