//! The only operations that change the repository. None of them touches work tree files.

use std::process::Command;

use super::{
    ACTION_TIMEOUT, FileChange, GitError, LIST_LIMIT, MESSAGE_LIMIT, Repository, ensure_success, read_list,
    status,
};
use crate::process::{self, CancelToken, Overflow, Request};

impl Repository {
    pub fn stage(&self, change: &FileChange, cancel: &CancelToken) -> Result<(), GitError> {
        let mut command = self.path_command();
        // `--all` also records deletions.
        command.args(["add", "--all", "--"]).args(change.paths_to_update());
        run_action(&mut command, None, cancel)
    }

    pub fn unstage(&self, change: &FileChange, cancel: &CancelToken) -> Result<(), GitError> {
        let mut command = self.path_command();
        if self.has_commits(cancel)? {
            command.args(["restore", "--staged", "--"]);
        } else {
            // Without a commit there is nothing to restore from. `--cached` leaves the file alone;
            // `--force` accepts a file that was edited again after it was staged.
            command.args(["rm", "--cached", "--force", "--quiet", "--"]);
        }
        command.args(change.paths_to_update());
        run_action(&mut command, None, cancel)
    }

    /// Commits what is staged. The message goes through standard input, so it can have any content.
    pub fn commit(&self, message: &str, cancel: &CancelToken) -> Result<(), GitError> {
        if message.trim().is_empty() {
            return Err(GitError::EmptyMessage);
        }
        if message.len() > MESSAGE_LIMIT {
            return Err(GitError::MessageTooLong);
        }
        let mut command = self.command();
        // Without this variable a signing program cannot draw its prompt over the screen.
        command.env_remove("GPG_TTY").args(["commit", "--quiet", "--file=-"]);
        run_action(&mut command, Some(message.as_bytes().to_vec()), cancel)
    }

    /// Asked anew each time: a commit made elsewhere would turn `rm` into a staged deletion.
    fn has_commits(&self, cancel: &CancelToken) -> Result<bool, GitError> {
        let mut command = self.reading_command();
        command.args(["status", "--porcelain=v2", "-z", "--branch"]);
        command.args(["--untracked-files=no", "--ignore-submodules=all"]);
        Ok(status::parse(&read_list(&mut command, cancel)?)?.head.is_some())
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
