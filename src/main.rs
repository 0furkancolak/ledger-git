use std::io::{self, Write};
use std::process::ExitCode;

use ledger_git::cli::{self, Invocation};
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
        Ok(Invocation::Open(path)) => terminal::run(&path),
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
