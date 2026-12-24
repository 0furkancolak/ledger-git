//! The only operations that change the repository. None of them touches work tree files.
//!
//! Staging works on exact index entries with `update-index`. Commands that take pathspecs,
//! such as `add` and `restore`, would also change everything below a path that is a file
//! on one side and a directory on the other.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{
    ACTION_TIMEOUT, ChangeKind, FileChange, GitError, LIST_LIMIT, MESSAGE_LIMIT, Repository, command_in,
    ensure_success, nul_terminated, read_list, status,
};
use crate::process::{self, CancelToken, Overflow, Request};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitOutcome {
    Completed,
    /// The commit exists, but git was stopped while a later hook was running.
    HooksInterrupted,
}

impl Repository {
    pub fn stage(&self, change: &FileChange, cancel: &CancelToken) -> Result<(), GitError> {
        match change.kind {
            ChangeKind::SubmoduleContent => return Err(GitError::SubmoduleContent),
            ChangeKind::Deleted => return self.remove_from_index(&change.path, cancel),
            _ => {}
        }
        if change.path.as_os_str().as_encoded_bytes().ends_with(b"/") {
            self.ensure_nested_repository_has_commits(&change.path, cancel)?;
        }
        if let Some(original) = change.moved_from() {
            self.remove_from_index(original, cancel)?;
        }
        let mut command = self.command();
        // A nested repository is listed with a slash at the end, which `update-index` refuses.
        let path: PathBuf = change.path.components().collect();
        // `--remove` accepts a file that was deleted after it was listed.
        command.args(["update-index", "--add", "--remove", "--"]).arg(path);
        run_action(&mut command, None, cancel)
    }

    pub fn unstage(&self, change: &FileChange, cancel: &CancelToken) -> Result<(), GitError> {
        self.reset_index_entry(&change.path, cancel)?;
        change.moved_from().map_or(Ok(()), |original| self.reset_index_entry(original, cancel))
    }

    /// Commits what is staged. The message goes through standard input, so it can have any content.
    pub fn commit(&self, message: &str, cancel: &CancelToken) -> Result<CommitOutcome, GitError> {
        if message.trim().is_empty() {
            return Err(GitError::EmptyMessage);
        }
        if message.len() > MESSAGE_LIMIT {
            return Err(GitError::MessageTooLong);
        }
        let head_before = self.head(cancel)?;
        let mut command = self.command();
        // Without this variable a signing program cannot draw its prompt over the screen.
        command.env_remove("GPG_TTY").args(["commit", "--quiet", "--file=-"]);
        match run_action(&mut command, Some(message.as_bytes().to_vec()), cancel) {
            Ok(()) => Ok(CommitOutcome::Completed),
            // The cancelled token would stop this check as well, so it gets a new one.
            Err(GitError::Process(_)) if self.head(&CancelToken::default())? != head_before => {
                Ok(CommitOutcome::HooksInterrupted)
            }
            Err(error) => Err(error),
        }
    }

    /// Only the current commit of a nested repository is recorded, so there must be one.
    fn ensure_nested_repository_has_commits(
        &self,
        path: &Path,
        cancel: &CancelToken,
    ) -> Result<(), GitError> {
        let mut command = command_in(&self.root().join(path));
        command.args(["rev-parse", "--verify", "--quiet", "HEAD"]);
        match read_list(&mut command, cancel) {
            Err(GitError::Rejected(_)) => Err(GitError::NestedRepositoryWithoutCommits(path.to_owned())),
            result => result.map(drop),
        }
    }

    /// Makes one index entry equal to HEAD again.
    fn reset_index_entry(&self, path: &Path, cancel: &CancelToken) -> Result<(), GitError> {
        let Some(entry) = self.head_entry(path, cancel)? else {
            return self.remove_from_index(path, cancel);
        };
        let mut command = self.command();
        // Without `--replace` git refuses to drop other staged files that are in the way.
        command.args(["update-index", "--add", "--cacheinfo"]).arg(entry.as_cache_info(path));
        run_action(&mut command, None, cancel)
    }

    fn remove_from_index(&self, path: &Path, cancel: &CancelToken) -> Result<(), GitError> {
        let mut command = self.command();
        command.args(["update-index", "--force-remove", "--"]).arg(path);
        run_action(&mut command, None, cancel)
    }

    fn head_entry(&self, path: &Path, cancel: &CancelToken) -> Result<Option<TreeEntry>, GitError> {
        let Some(head) = self.head(cancel)? else { return Ok(None) };
        let mut command = self.reading_command();
        command.args(["--literal-pathspecs", "ls-tree", "-z", &head, "--"]).arg(path);
        let output = read_list(&mut command, cancel)?;
        nul_terminated(&output).next().map_or(Ok(None), TreeEntry::parse)
    }

    /// The current commit, or `None` in a repository without commits.
    fn head(&self, cancel: &CancelToken) -> Result<Option<String>, GitError> {
        let mut command = self.reading_command();
        command.args(["status", "--porcelain=v2", "-z", "--branch"]);
        command.args(["--untracked-files=no", "--ignore-submodules=all"]);
        Ok(status::parse(&read_list(&mut command, cancel)?)?.head)
    }
}

struct TreeEntry {
    mode: String,
    object: String,
}

impl TreeEntry {
    /// Reads `<mode> <type> <object>\t<path>`. A directory is not an entry of its own in the index.
    fn parse(record: &[u8]) -> Result<Option<Self>, GitError> {
        const MALFORMED: GitError = GitError::UnexpectedOutput("tree entry");

        let details = record.split(|byte| *byte == b'\t').next().unwrap_or_default();
        let details = std::str::from_utf8(details).map_err(|_| MALFORMED)?;
        match details.split(' ').collect::<Vec<_>>()[..] {
            [_, "tree", _] => Ok(None),
            [mode, _, object] => Ok(Some(Self { mode: mode.to_owned(), object: object.to_owned() })),
            _ => Err(MALFORMED),
        }
    }

    fn as_cache_info(&self, path: &Path) -> OsString {
        let mut info = OsString::from(format!("{},{},", self.mode, self.object));
        info.push(path);
        info
    }
}

fn run_action(command: &mut Command, stdin: Option<Vec<u8>>, cancel: &CancelToken) -> Result<(), GitError> {
    let request = Request {
        stdin,
        timeout: ACTION_TIMEOUT,
        output_limit: LIST_LIMIT,
        overflow: Overflow::DiscardExcess,
    };
    ensure_success(&process::run(command, request, cancel)?)
}
