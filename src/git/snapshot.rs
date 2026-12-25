//! Everything that can change from outside, read in one go.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::branches::Refs;
use super::stash::Stash;
use super::status::WorkingTree;
use super::{GitError, Repository, status};
use crate::process::CancelToken;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub tree: WorkingTree,
    pub refs: Refs,
    pub stashes: Vec<Stash>,
    /// What `git status` printed. It contains the ids of staged contents, so it also differs
    /// when a file was staged again without a change of its state.
    listing: Vec<u8>,
    /// Editing a file that is already modified does not change its status.
    watched_file: Option<FileStamp>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileStamp {
    path: PathBuf,
    size_and_time: Option<(u64, SystemTime)>,
}

impl Repository {
    /// `watched_file` is the file whose diff is on the screen.
    pub fn snapshot(&self, watched_file: Option<&Path>, cancel: &CancelToken) -> Result<Snapshot, GitError> {
        let listing = self.status_listing(cancel)?;
        let mut tree = status::parse(&listing)?;
        tree.prepared_message = self.prepared_message(cancel)?;
        let refs = self.refs(cancel)?;
        let stashes = self.stashes(cancel)?;
        let watched_file = watched_file.map(|path| self.stamp(path));
        Ok(Snapshot { tree, refs, stashes, listing, watched_file })
    }

    fn stamp(&self, path: &Path) -> FileStamp {
        let metadata = self.root().join(path).symlink_metadata().ok();
        let size_and_time = metadata.and_then(|data| Some((data.len(), data.modified().ok()?)));
        FileStamp { path: path.to_owned(), size_and_time }
    }
}
