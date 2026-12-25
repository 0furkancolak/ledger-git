//! Work that was put away. It can be put away and brought back, but never dropped here.

use std::borrow::Cow;

use super::{ACTION_TIMEOUT, GitError, MESSAGE_LIMIT, Repository, nul_terminated, read_list, run_action};
use crate::process::CancelToken;

/// Id, name such as `stash@{0}`, seconds since 1970, and description, each terminated by NUL.
const STASH_FORMAT: &str = "--format=%H%x00%gd%x00%at%x00%gs";
const STASH_FIELDS: usize = 4;
const MOST_STASHES: &str = "--max-count=1000";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stash {
    /// A commit whose first parent is the commit the work was based on.
    pub id: String,
    pub name: String,
    pub timestamp: Option<i64>,
    pub description: String,
}

impl Repository {
    pub fn stashes(&self, cancel: &CancelToken) -> Result<Vec<Stash>, GitError> {
        let mut command = self.reading_command();
        command.args(["stash", "list", "-z", "--no-show-signature", MOST_STASHES, STASH_FORMAT]);
        let output = read_list(&mut command, cancel)?;
        let fields: Vec<_> = nul_terminated(&output).map(String::from_utf8_lossy).collect();
        let (records, []) = fields.as_chunks::<STASH_FIELDS>() else {
            return Err(GitError::UnexpectedOutput("stash record"));
        };
        let stash = |record: &[Cow<str>; STASH_FIELDS]| {
            let [id, name, timestamp, description] = record.each_ref().map(|field| field.to_string());
            Stash { id, name, timestamp: timestamp.parse().ok(), description }
        };
        Ok(records.iter().map(stash).collect())
    }

    /// Puts all uncommitted changes away, untracked files included.
    pub fn stash(&self, message: &str, cancel: &CancelToken) -> Result<(), GitError> {
        if message.len() > MESSAGE_LIMIT {
            return Err(GitError::MessageTooLong);
        }
        let mut command = self.command();
        command.args(["stash", "push", "--quiet", "--include-untracked"]);
        if !message.trim().is_empty() {
            command.arg(format!("--message={}", message.trim()));
        }
        run_action(&mut command, None, ACTION_TIMEOUT, cancel)
    }

    /// Brings the changes back and keeps the stash. Git refuses to overwrite local changes.
    /// The id stays right when another program adds or removes a stash.
    pub fn apply_stash(&self, id: &str, cancel: &CancelToken) -> Result<(), GitError> {
        let mut command = self.command();
        command.args(["stash", "apply", "--quiet", id]);
        run_action(&mut command, None, ACTION_TIMEOUT, cancel)
    }

    /// The commit that holds the untracked files of a stash, if it has any.
    pub fn untracked_part(&self, id: &str, cancel: &CancelToken) -> Result<Option<String>, GitError> {
        let mut command = self.reading_command();
        command.args(["rev-list", "--parents", "--max-count=1", id, "--"]);
        let output = read_list(&mut command, cancel)?;
        // The stash itself, its base, its index, and then the untracked files.
        Ok(String::from_utf8_lossy(&output).split_whitespace().nth(3).map(str::to_owned))
    }
}
