//! Numbers about the history of the current branch.

use std::collections::{BTreeMap, HashMap};

use super::{GitError, Repository, nul_terminated, read_list};
use crate::process::CancelToken;

#[cfg(test)]
mod tests;

const AUTHOR_FIELDS: usize = 2;
const SECONDS_PER_DAY: i64 = 24 * 60 * 60;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    pub commit_count: usize,
    pub tracked_file_count: usize,
    /// Commits per author, most active first.
    pub authors: Vec<(String, usize)>,
    /// Commits per day, counted in days since 1970 (UTC).
    pub commits_per_day: BTreeMap<i64, usize>,
}

impl Repository {
    pub fn statistics(&self, cancel: &CancelToken) -> Result<Statistics, GitError> {
        let mut command = self.reading_command();
        command.args(["ls-files", "-z"]);
        let tracked_file_count = nul_terminated(&read_list(&mut command, cancel)?).count();
        let Some(head) = self.head(cancel)? else {
            return Ok(Statistics { tracked_file_count, ..Statistics::default() });
        };
        let mut command = self.reading_command();
        command.args(["log", "-z", "--no-show-signature", "--encoding=UTF-8", "--format=%aN%x00%at"]);
        command.args([&head, "--"]);
        let statistics = count(&read_list(&mut command, cancel)?)?;
        Ok(Statistics { tracked_file_count, ..statistics })
    }
}

fn count(log: &[u8]) -> Result<Statistics, GitError> {
    let fields: Vec<_> = nul_terminated(log).map(String::from_utf8_lossy).collect();
    let (records, []) = fields.as_chunks::<AUTHOR_FIELDS>() else {
        return Err(GitError::UnexpectedOutput("commit record"));
    };
    let mut per_author: HashMap<&str, usize> = HashMap::new();
    let mut commits_per_day = BTreeMap::new();
    for [author, timestamp] in records {
        *per_author.entry(author).or_default() += 1;
        if let Ok(timestamp) = timestamp.parse::<i64>() {
            *commits_per_day.entry(timestamp.div_euclid(SECONDS_PER_DAY)).or_default() += 1;
        }
    }
    let mut authors: Vec<_> = per_author.into_iter().map(|(name, count)| (name.to_owned(), count)).collect();
    authors.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(Statistics { commit_count: records.len(), tracked_file_count: 0, authors, commits_per_day })
}
