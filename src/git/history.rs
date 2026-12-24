//! Commits in pages, and the files changed by one commit.

use std::process::Command;

use super::{ChangeKind, FileChange, GitError, Repository, nul_terminated, path_from_bytes, read_list};
use crate::process::CancelToken;

#[cfg(test)]
mod tests;

pub const PAGE_SIZE: usize = 200;

/// Id, short id, author, date, refs and subject, each terminated by NUL.
const COMMIT_FORMAT: &str = "--format=%H%x00%h%x00%an%x00%ad%x00%D%x00%s";
const COMMIT_FIELDS: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub short_id: String,
    pub author: String,
    pub date: String,
    /// Branches and tags that point here, as git words them.
    pub refs: String,
    pub subject: String,
}

impl Repository {
    /// Lists up to `count` commits reachable from `head`, after the first `skip`.
    /// Paging from a fixed commit keeps pages consistent when the branch moves.
    pub fn commits(
        &self,
        head: &str,
        skip: usize,
        count: usize,
        cancel: &CancelToken,
    ) -> Result<Vec<Commit>, GitError> {
        let mut command = self.reading_command();
        command
            .args(["log", "-z", "--no-color", "--no-show-signature", "--encoding=UTF-8"])
            .args(["--date=format-local:%Y-%m-%d %H:%M", COMMIT_FORMAT])
            .arg(format!("--max-count={count}"))
            .arg(format!("--skip={skip}"))
            .args([head, "--"]);
        parse_commits(&read_list(&mut command, cancel)?)
    }

    /// Lists the files a commit changed. A merge is compared with its first parent.
    pub fn commit_files(&self, id: &str, cancel: &CancelToken) -> Result<Vec<FileChange>, GitError> {
        let mut command = self.commit_diff_command();
        command.args(["--name-status", "-z", id, "--"]);
        parse_files(&read_list(&mut command, cancel)?)
    }

    pub(super) fn commit_diff_command(&self) -> Command {
        let mut command = self.reading_command();
        command.args(["diff-tree", "-r", "--root", "--no-commit-id", "--find-renames"]);
        command.arg("--diff-merges=first-parent");
        command
    }
}

fn parse_commits(output: &[u8]) -> Result<Vec<Commit>, GitError> {
    let fields: Vec<&[u8]> = nul_terminated(output).collect();
    let (records, []) = fields.as_chunks::<COMMIT_FIELDS>() else {
        return Err(GitError::UnexpectedOutput("commit record"));
    };
    Ok(records.iter().map(commit_from_fields).collect())
}

fn commit_from_fields(fields: &[&[u8]; COMMIT_FIELDS]) -> Commit {
    let [id, short_id, author, date, refs, subject] =
        fields.map(|field| String::from_utf8_lossy(field).into_owned());
    Commit { id, short_id, author, date, refs, subject }
}

fn parse_files(output: &[u8]) -> Result<Vec<FileChange>, GitError> {
    const MALFORMED: GitError = GitError::UnexpectedOutput("changed file record");

    let mut files = Vec::new();
    let mut fields = nul_terminated(output);
    while let Some(status) = fields.next() {
        // Renames carry a similarity score after the letter, such as `R100`.
        let letter = *status.first().ok_or(MALFORMED)?;
        let kind = ChangeKind::from_status_letter(letter).ok_or(MALFORMED)?;
        let original_path = match kind.has_original_path() {
            true => Some(path_from_bytes(fields.next().ok_or(MALFORMED)?)),
            false => None,
        };
        let path = path_from_bytes(fields.next().ok_or(MALFORMED)?);
        files.push(FileChange { path, original_path, kind });
    }
    Ok(files)
}
