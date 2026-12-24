//! Command line arguments.

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

#[cfg(test)]
mod tests;

pub const HELP: &str = "\
Usage: ledger-git [PATH]

Shows the history, changed files and diffs of the repository that contains PATH
(default: the current directory), and lets you stage, unstage and commit.

Options:
  -h, --help     Show this help
  -V, --version  Show the version";

#[derive(Debug, PartialEq, Eq)]
pub enum Invocation {
    Open(PathBuf),
    ShowHelp,
    ShowVersion,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ArgumentError {
    UnknownOption(String),
    TooManyPaths,
}

impl fmt::Display for ArgumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownOption(option) => write!(f, "unknown option {option:?} (see --help)"),
            Self::TooManyPaths => write!(f, "expected at most one path (see --help)"),
        }
    }
}

impl std::error::Error for ArgumentError {}

pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Invocation, ArgumentError> {
    let mut path = None;
    for argument in arguments {
        let text = argument.to_string_lossy();
        match text.as_ref() {
            "-h" | "--help" => return Ok(Invocation::ShowHelp),
            "-V" | "--version" => return Ok(Invocation::ShowVersion),
            option if option.starts_with('-') => return Err(ArgumentError::UnknownOption(option.to_owned())),
            _ if path.is_some() => return Err(ArgumentError::TooManyPaths),
            _ => path = Some(PathBuf::from(&argument)),
        }
    }
    Ok(Invocation::Open(path.unwrap_or_else(|| PathBuf::from("."))))
}
