//! Staging and unstaging one hunk of a file, or single lines of it.
//!
//! The hunk or its chosen lines become a small patch for `git apply --cached`, which changes the index and
//! never the work tree.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::diff::{Comparison, Diff, Hunk};
use super::{ACTION_TIMEOUT, ChangeKind, FileChange, GitError, Repository, run_action};
use crate::process::CancelToken;

mod patch;
#[cfg(test)]
mod tests;

use patch::LineChoice;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Stage,
    Unstage,
}

impl Repository {
    pub fn stage_hunk(&self, change: &FileChange, hunk: &Hunk, cancel: &CancelToken) -> Result<(), GitError> {
        self.apply_hunk(change, hunk, LineChoice::All, Direction::Stage, cancel)
    }

    pub fn unstage_hunk(
        &self,
        change: &FileChange,
        hunk: &Hunk,
        cancel: &CancelToken,
    ) -> Result<(), GitError> {
        self.apply_hunk(change, hunk, LineChoice::All, Direction::Unstage, cancel)
    }

    /// Stages only the changed lines at these positions of the hunk; the `@@` line is number 0.
    pub fn stage_lines(
        &self,
        change: &FileChange,
        hunk: &Hunk,
        lines: &[usize],
        cancel: &CancelToken,
    ) -> Result<(), GitError> {
        self.apply_hunk(change, hunk, LineChoice::Only(lines), Direction::Stage, cancel)
    }

    pub fn unstage_lines(
        &self,
        change: &FileChange,
        hunk: &Hunk,
        lines: &[usize],
        cancel: &CancelToken,
    ) -> Result<(), GitError> {
        self.apply_hunk(change, hunk, LineChoice::Only(lines), Direction::Unstage, cancel)
    }

    fn apply_hunk(
        &self,
        change: &FileChange,
        hunk: &Hunk,
        choice: LineChoice,
        direction: Direction,
        cancel: &CancelToken,
    ) -> Result<(), GitError> {
        let comparison = match direction {
            Direction::Stage => Comparison::IndexToWorkTree,
            Direction::Unstage => Comparison::HeadToIndex,
        };
        // Line numbers are only right for the version they were read from.
        let current = self.diff(&comparison, change, cancel)?;
        if !current.hunks.contains(hunk) {
            return Err(GitError::HunkOutdated);
        }
        if is_indivisible(change, &current) {
            if matches!(choice, LineChoice::Only(_)) {
                return Err(GitError::NotDivisible);
            }
            return match direction {
                Direction::Stage => self.stage(change, cancel),
                Direction::Unstage => self.unstage(change, cancel),
            };
        }
        if !matches!(change.kind, ChangeKind::Modified | ChangeKind::Renamed | ChangeKind::Copied) {
            return Err(GitError::NotDivisible);
        }
        let hunk = patch::select(hunk.patch(), choice, direction).ok_or(GitError::NotDivisible)?;
        let patch = patch_for(&change.path, &hunk);
        self.apply_to_index(&patch, direction, ApplyMode::CheckOnly, cancel)?;
        self.apply_to_index(&patch, direction, ApplyMode::Apply, cancel)
    }

    fn apply_to_index(
        &self,
        patch: &[u8],
        direction: Direction,
        mode: ApplyMode,
        cancel: &CancelToken,
    ) -> Result<(), GitError> {
        let mut command = self.command();
        // The user's settings may tell git to repair or ignore white space, which would stage
        // something other than what is shown. `--unidiff-zero` accepts `diff.context=0`.
        command.args(["apply", "--cached", "--unidiff-zero"]);
        command.args(["--whitespace=nowarn", "--no-ignore-whitespace"]);
        if direction == Direction::Unstage {
            command.arg("--reverse");
        }
        if mode == ApplyMode::CheckOnly {
            command.arg("--check");
        }
        run_action(&mut command, Some(patch.to_vec()), ACTION_TIMEOUT, cancel)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ApplyMode {
    CheckOnly,
    Apply,
}

/// New and deleted files, links and submodules have one hunk that is the whole change.
fn is_indivisible(change: &FileChange, diff: &Diff) -> bool {
    let is_whole_file =
        matches!(change.kind, ChangeKind::Untracked | ChangeKind::Added | ChangeKind::Deleted);
    let is_special = diff.lines.iter().any(|line| {
        line.is_header()
            && line.text.starts_with("index ")
            && (line.text.ends_with(" 120000") || line.text.ends_with(" 160000"))
    });
    is_whole_file || is_special
}

/// The header names only the current path, so a rename or a new file mode is not touched.
fn patch_for(path: &Path, hunk: &[u8]) -> Vec<u8> {
    let old = quoted(b"a/", path);
    let new = quoted(b"b/", path);
    let mut patch = format!("diff --git {old} {new}\n--- {old}\n+++ {new}\n").into_bytes();
    patch.extend_from_slice(hunk);
    patch
}

/// Quotes a path the way git reads it back, whatever bytes it contains.
fn quoted(prefix: &[u8], path: &Path) -> String {
    let mut quoted = String::from("\"");
    for byte in prefix.iter().chain(path.as_os_str().as_bytes()) {
        match byte {
            b'"' | b'\\' => quoted.extend(['\\', char::from(*byte)]),
            b' '..=b'~' => quoted.push(char::from(*byte)),
            _ => quoted.push_str(&format!("\\{byte:03o}")),
        }
    }
    quoted.push('"');
    quoted
}
