//! Commits in pages, and the files changed by one commit.

use std::collections::HashSet;
use std::process::Command;

use super::filter::Filter;
use super::{
    ChangeKind, FileChange, GitError, Repository, nul_terminated, path_from_bytes, read_converted, read_list,
};
use crate::process::CancelToken;

#[cfg(test)]
mod tests;

pub const PAGE_SIZE: usize = 200;

/// Id, short id, parents, author, date, seconds since 1970, refs and subject, each terminated by NUL.
const COMMIT_FORMAT: &str = "--format=%H%x00%h%x00%P%x00%an%x00%ad%x00%at%x00%D%x00%s";
const COMMIT_FIELDS: usize = 8;

/// How many of the newest matches a search shows for each kind of match.
pub const SEARCH_LIMIT: usize = 1000;
const QUERY_LIMIT: usize = 200;
/// Shorter abbreviations would match by accident.
const SHORTEST_ID: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub short_id: String,
    pub parents: Vec<String>,
    pub author: String,
    pub date: String,
    /// When it was written, in seconds since 1970. A damaged commit may lack it.
    pub timestamp: Option<i64>,
    /// Branches and tags that point here, as git words them.
    pub refs: String,
    pub subject: String,
}

impl Repository {
    /// Lists up to `count` commits reachable from `tips`, after the first `skip`.
    /// Paging from fixed commits keeps pages consistent when a branch moves.
    pub fn commits(
        &self,
        tips: &[String],
        skip: usize,
        count: usize,
        cancel: &CancelToken,
    ) -> Result<Vec<Commit>, GitError> {
        let mut command = self.log_command();
        command.arg(COMMIT_FORMAT).arg(format!("--max-count={count}")).arg(format!("--skip={skip}"));
        parse_commits(&read_converted(&mut command, Some(revisions(tips)), cancel)?)
    }

    /// Finds commits reachable from `tips` that match `query`, see `Filter`. Newest first.
    pub fn search(
        &self,
        query: &str,
        tips: &[String],
        cancel: &CancelToken,
    ) -> Result<Vec<Commit>, GitError> {
        let query = query.trim();
        if query.is_empty() || query.len() > QUERY_LIMIT || query.contains(char::is_control) {
            return Err(GitError::UnusableQuery);
        }
        let filter = Filter::parse(query).map_err(GitError::UnusableFilter)?;
        // In the order git lists them, which decides between commits of the same second.
        let mut found: Vec<String> = Vec::new();
        for text_option in text_options(&filter) {
            let mut command = self.log_command();
            command.args(["--format=%H", "--fixed-strings", "--regexp-ignore-case"]);
            command.arg(format!("--max-count={SEARCH_LIMIT}")).args(text_option).args(filter.arguments());
            let ids = read_converted(&mut command, Some(revisions(tips)), cancel)?;
            found.extend(nul_terminated(&ids).map(|id| String::from_utf8_lossy(id).into_owned()));
        }
        if filter.has_only_text() {
            found.extend(self.commit_with_id(&filter.text, cancel)?);
        }
        if found.is_empty() {
            return Ok(Vec::new());
        }
        let mut seen = HashSet::new();
        found.retain(|id| seen.insert(id.clone()));
        let mut command = self.log_command();
        command.args(["--no-walk=sorted", COMMIT_FORMAT]);
        parse_commits(&read_converted(&mut command, Some(revisions(&found)), cancel)?)
    }

    /// `None` also when the abbreviation is ambiguous.
    fn commit_with_id(&self, prefix: &str, cancel: &CancelToken) -> Result<Option<String>, GitError> {
        if prefix.len() < SHORTEST_ID || !prefix.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Ok(None);
        }
        // `--disambiguate` never reads the text as the name of a branch.
        let mut command = self.reading_command();
        command.arg("rev-parse").arg(format!("--disambiguate={prefix}"));
        let candidates = read_list(&mut command, cancel)?;
        let mut command = self.reading_command();
        command.args(["cat-file", "--batch-check=%(objecttype) %(objectname)"]);
        let types = read_converted(&mut command, Some(candidates), cancel)?;
        let types = String::from_utf8_lossy(&types);
        let mut commits = types.lines().filter_map(|line| line.strip_prefix("commit "));
        match (commits.next(), commits.next()) {
            (Some(id), None) => Ok(Some(id.to_owned())),
            _ => Ok(None),
        }
    }

    /// The whole message of a commit, with its line breaks.
    pub fn commit_message(&self, id: &str, cancel: &CancelToken) -> Result<String, GitError> {
        let mut command = self.log_command();
        command.args(["--no-walk", "--format=%B", id, "--"]);
        let output = read_list(&mut command, cancel)?;
        let message = nul_terminated(&output).next().unwrap_or_default();
        Ok(String::from_utf8_lossy(message).trim_end().to_owned())
    }

    fn log_command(&self) -> Command {
        let mut command = self.reading_command();
        command.args(["log", "-z", "--no-color", "--no-show-signature", "--encoding=UTF-8"]);
        command.args(["--date=format-local:%Y-%m-%d %H:%M", "--stdin"]);
        command
    }

    /// Lists the files a commit changed. A merge is compared with its first parent.
    pub fn commit_files(&self, id: &str, cancel: &CancelToken) -> Result<Vec<FileChange>, GitError> {
        let mut command = self.commit_diff_command();
        command.args(["--name-status", "-z", id, "--"]);
        parse_files(&read_list(&mut command, cancel)?)
    }

    /// Lists the files that differ between two commits.
    pub fn files_between(
        &self,
        from: &str,
        to: &str,
        cancel: &CancelToken,
    ) -> Result<Vec<FileChange>, GitError> {
        let mut command = self.commit_diff_command();
        command.args(["--name-status", "-z", from, to, "--"]);
        parse_files(&read_list(&mut command, cancel)?)
    }

    pub(super) fn commit_diff_command(&self) -> Command {
        let mut command = self.reading_command();
        command.args(["diff-tree", "-r", "--root", "--no-commit-id", "--find-renames"]);
        command.arg("--diff-merges=first-parent");
        command
    }
}

/// The text may be in the message or in the name of the author, and git can only look for both
/// at once. A second author would be an alternative to the first, not a further condition.
fn text_options(filter: &Filter) -> Vec<Option<String>> {
    if filter.text.is_empty() {
        return vec![None];
    }
    let in_message = Some(format!("--grep={}", filter.text));
    let in_author = Some(format!("--author={}", filter.text));
    if filter.author.is_some() { vec![in_message] } else { vec![in_message, in_author] }
}

/// Through standard input, because there may be more than fit on a command line.
fn revisions(ids: &[String]) -> Vec<u8> {
    ids.iter().flat_map(|id| [id.as_bytes(), b"\n"].concat()).collect()
}

fn parse_commits(output: &[u8]) -> Result<Vec<Commit>, GitError> {
    let fields: Vec<&[u8]> = nul_terminated(output).collect();
    let (records, []) = fields.as_chunks::<COMMIT_FIELDS>() else {
        return Err(GitError::UnexpectedOutput("commit record"));
    };
    Ok(records.iter().map(commit_from_fields).collect())
}

fn commit_from_fields(fields: &[&[u8]; COMMIT_FIELDS]) -> Commit {
    let [id, short_id, parents, author, date, timestamp, refs, subject] =
        fields.map(|field| String::from_utf8_lossy(field).into_owned());
    let parents = parents.split_whitespace().map(str::to_owned).collect();
    let timestamp = timestamp.parse().ok();
    Commit { id, short_id, parents, author, date, timestamp, refs, subject }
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
        files.push(FileChange { path, original_path, kind, conflict: None });
    }
    Ok(files)
}
