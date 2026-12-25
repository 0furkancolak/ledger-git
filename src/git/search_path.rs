//! Where git and the programs of hooks are looked for.

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

const SYSTEM_DIRECTORIES: &str = "/usr/bin:/bin";
/// A program started from the Finder gets a `PATH` without these. Homebrew and MacPorts install
/// git, Git LFS and most programs that hooks call into them.
const PACKAGE_DIRECTORIES: [&str; 3] = ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"];

/// The value of `PATH` for git.
pub fn for_git() -> OsString {
    extended(env::var_os("PATH").as_deref())
}

/// Adds the missing directories at the end, so what was found before is still found first.
/// Relative entries are left out: they would run programs that a repository contains.
fn extended(path: Option<&OsStr>) -> OsString {
    let given = env::split_paths(path.unwrap_or(OsStr::new(SYSTEM_DIRECTORIES)));
    let mut directories: Vec<PathBuf> = given.filter(|directory| directory.is_absolute()).collect();
    for directory in PACKAGE_DIRECTORIES.map(Path::new) {
        if !directories.iter().any(|known| known == directory) {
            directories.push(directory.to_owned());
        }
    }
    // Joining fails only for names with a colon, which splitting cannot return.
    env::join_paths(directories).unwrap_or_else(|_| SYSTEM_DIRECTORIES.into())
}
