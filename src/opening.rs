//! Which repository to open when no path was given, and how the program was started.

use std::env;
#[cfg(all(windows, feature = "gui"))]
use std::io::IsTerminal;
use std::path::{Path, PathBuf, is_separator};

use crate::cli::Interface;
use crate::git::{GitError, Repository};

#[cfg(test)]
mod tests;

/// Where the program is inside an application of macOS.
const PROGRAMS_OF_AN_APPLICATION: &str = "Contents/MacOS";

/// Who opens an application by a double click has no terminal, and cannot add `--gui`.
pub fn default_interface() -> Interface {
    #[cfg(all(windows, feature = "gui"))]
    if std::io::stdout().is_terminal() && crate::console::is_ours_alone() {
        return Interface::Window;
    }
    env::current_exe().map_or(Interface::Terminal, |program| interface_of(&program))
}

fn interface_of(program: &Path) -> Interface {
    let bundle = program.parent().filter(|folder| folder.ends_with(PROGRAMS_OF_AN_APPLICATION));
    let application = bundle.and_then(|folder| folder.ancestors().nth(2));
    let is_application = application.is_some_and(|folder| folder.extension().is_some_and(|end| end == "app"));
    if is_application { Interface::Window } else { Interface::Terminal }
}

/// What a window can start with.
#[derive(Debug)]
pub enum Opening {
    Repository(Repository),
    /// The person chooses a folder. The problem is there when more than that is wrong.
    Choice {
        problem: Option<String>,
    },
}

/// Being outside of a repository is no mistake here: an application starts in `/`.
pub fn from_directory(directory: &Path) -> Opening {
    match Repository::discover(directory) {
        Ok(repository) => Opening::Repository(repository),
        Err(error) => {
            let is_problem = matches!(error, GitError::CannotStart) || is_inside_repository(directory);
            Opening::Choice { problem: is_problem.then(|| error.to_string()) }
        }
    }
}

/// Git may refuse a repository, for example one that belongs to somebody else.
fn is_inside_repository(directory: &Path) -> bool {
    directory.ancestors().any(|folder| folder.join(".git").exists())
}

/// The folder that somebody typed. `~` works as it does in a shell.
pub fn typed_folder(text: &str, home: Option<&Path>) -> Option<PathBuf> {
    let text = text.trim();
    let below_home = text.strip_prefix('~').filter(|rest| rest.is_empty() || rest.starts_with(is_separator));
    match (below_home, home) {
        (Some(rest), Some(home)) => Some(home.join(rest.trim_start_matches(is_separator))),
        _ => (!text.is_empty()).then(|| PathBuf::from(text)),
    }
}
