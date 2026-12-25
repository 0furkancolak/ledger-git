//! What the listed files belong to.

use super::files::FileEntry;
use crate::git::diff::Comparison;
use crate::git::{FileChange, GitError, Repository};
use crate::process::CancelToken;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Subject {
    WorkingTree,
    Commit { id: String },
    Stash { id: String },
    Between { from: String, to: String },
}

/// What had to be read about a subject.
#[derive(Debug)]
pub struct Details {
    pub message: Option<String>,
    pub files: Vec<FileEntry>,
}

impl Subject {
    pub(super) fn read(&self, repository: &Repository, cancel: &CancelToken) -> Result<Details, GitError> {
        match self {
            // Its files come with every look at the repository.
            Self::WorkingTree => Ok(Details { message: None, files: Vec::new() }),
            Self::Commit { id } => Ok(Details {
                message: Some(repository.commit_message(id, cancel)?),
                files: files_of_commit(id, repository, cancel)?,
            }),
            Self::Stash { id } => {
                let mut files = files_of_commit(id, repository, cancel)?;
                if let Some(untracked) = repository.untracked_part(id, cancel)? {
                    files.extend(files_of_commit(&untracked, repository, cancel)?);
                }
                Ok(Details { message: None, files })
            }
            Self::Between { from, to } => {
                let comparison = Comparison::Between { from: from.clone(), to: to.clone() };
                Ok(Details {
                    message: None,
                    files: entries(repository.files_between(from, to, cancel)?, &comparison),
                })
            }
        }
    }
}

fn files_of_commit(
    id: &str,
    repository: &Repository,
    cancel: &CancelToken,
) -> Result<Vec<FileEntry>, GitError> {
    let comparison = Comparison::Commit { id: id.to_owned() };
    Ok(entries(repository.commit_files(id, cancel)?, &comparison))
}

fn entries(files: Vec<FileChange>, comparison: &Comparison) -> Vec<FileEntry> {
    files.into_iter().map(|change| FileEntry { comparison: comparison.clone(), change }).collect()
}
