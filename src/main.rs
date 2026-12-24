use std::process::ExitCode;

use git_client::cli::{self, Invocation};
use git_client::terminal;

fn main() -> ExitCode {
    let outcome = match cli::parse(std::env::args_os().skip(1)) {
        Ok(Invocation::ShowHelp) => {
            println!("{}", cli::HELP);
            Ok(())
        }
        Ok(Invocation::ShowVersion) => {
            println!("git-client {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Ok(Invocation::Open(path)) => terminal::run(&path),
        Err(error) => Err(error.into()),
    };

    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("git-client: {error}");
            ExitCode::FAILURE
        }
    }
}
