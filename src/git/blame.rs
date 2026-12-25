//! Who last changed each line of a file, and in which commit.

use std::collections::HashMap;
use std::path::Path;

use super::{GitError, Repository, read_list};
use crate::process::CancelToken;
use crate::syntax::{self, Highlighter, Span};
use crate::text;

#[cfg(test)]
mod tests;

const MALFORMED: GitError = GitError::UnexpectedOutput("blame record");
/// The id git gives to lines that are not committed yet.
const NOT_COMMITTED: u8 = b'0';

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Origin {
    pub id: String,
    pub author: String,
    pub timestamp: Option<i64>,
    pub subject: String,
}

impl Origin {
    pub fn is_committed(&self) -> bool {
        self.id.bytes().any(|byte| byte != NOT_COMMITTED)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlameLine {
    /// The position in `Blame::origins`.
    pub origin: usize,
    /// Safe to print.
    pub text: String,
    /// The colours of the text. Empty for a language that is not known.
    pub syntax: Vec<Span>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Blame {
    pub origins: Vec<Origin>,
    pub lines: Vec<BlameLine>,
}

impl Repository {
    /// `revision` is a commit id; without one, the file as it is now is explained.
    pub fn blame(
        &self,
        path: &Path,
        revision: Option<&str>,
        cancel: &CancelToken,
    ) -> Result<Blame, GitError> {
        let mut command = self.reading_command();
        command.args(["blame", "--porcelain", "--no-textconv", "--encoding=UTF-8"]).args(revision);
        command.arg("--").arg(path);
        let mut blame = parse(&read_list(&mut command, cancel)?)?;
        if let Some(language) = syntax::language_of(path) {
            let mut highlighter = Highlighter::new(language);
            for line in &mut blame.lines {
                line.syntax = highlighter.highlight(&line.text);
            }
        }
        Ok(blame)
    }
}

/// Every line has a header with its commit. Details of a commit come only with its first line.
/// The content follows a tab, so it cannot be mistaken for a header.
fn parse(output: &[u8]) -> Result<Blame, GitError> {
    let mut blame = Blame::default();
    let mut known: HashMap<String, usize> = HashMap::new();
    let mut current = None;
    for line in output.split_inclusive(|byte| *byte == b'\n') {
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        if let Some(content) = line.strip_prefix(b"\t") {
            let origin = current.take().ok_or(MALFORMED)?;
            blame.lines.push(BlameLine { origin, text: text::printable_line(content), syntax: Vec::new() });
            continue;
        }
        let header = String::from_utf8_lossy(line);
        let (key, value) = header.split_once(' ').unwrap_or((&header, ""));
        match current {
            None => {
                let index = *known.entry(key.to_owned()).or_insert_with(|| {
                    blame.origins.push(Origin { id: key.to_owned(), ..Origin::default() });
                    blame.origins.len() - 1
                });
                current = Some(index);
            }
            Some(index) => describe(&mut blame.origins[index], key, value),
        }
    }
    if current.is_some() { Err(MALFORMED) } else { Ok(blame) }
}

fn describe(origin: &mut Origin, key: &str, value: &str) {
    match key {
        "author" => value.clone_into(&mut origin.author),
        "author-time" => origin.timestamp = value.parse().ok(),
        "summary" => value.clone_into(&mut origin.subject),
        _ => {}
    }
}
