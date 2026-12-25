//! Branches, and switching between them.

use super::{ACTION_TIMEOUT, GitError, Repository, read_list, run_action};
use crate::process::CancelToken;

#[cfg(test)]
mod tests;

const LOCAL_PREFIX: &str = "refs/heads/";
const REMOTE_PREFIX: &str = "refs/remotes/";
const TAG_PREFIX: &str = "refs/tags/";
/// Name, commit, `*` for the current branch, and the target of a symbolic ref.
/// An annotated tag also has the object it describes.
const REF_FORMAT: &str = "--format=%(refname)%00%(objectname)%00%(HEAD)%00%(symref)%00%(*objectname)";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchKind {
    Local,
    Remote,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    pub kind: BranchKind,
    /// The id of its last commit.
    pub tip: String,
    pub is_current: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    /// The id of what it names, usually a commit.
    pub target: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refs {
    pub branches: Vec<Branch>,
    pub tags: Vec<Tag>,
    /// Everything git listed, tags included. Two equal listings mean that nothing moved.
    listing: Vec<u8>,
}

impl Refs {
    pub fn local_branches(&self) -> impl Iterator<Item = &Branch> {
        self.branches.iter().filter(|branch| branch.kind == BranchKind::Local)
    }
}

impl Repository {
    pub fn refs(&self, cancel: &CancelToken) -> Result<Refs, GitError> {
        let mut command = self.reading_command();
        command.args(["for-each-ref", REF_FORMAT, LOCAL_PREFIX, REMOTE_PREFIX, TAG_PREFIX]);
        parse(read_list(&mut command, cancel)?)
    }

    /// Switches to a local branch. Git refuses when that would overwrite local changes.
    pub fn switch(&self, branch: &str, cancel: &CancelToken) -> Result<(), GitError> {
        let mut command = self.command();
        command.args(["switch", "--quiet", "--no-guess", "--end-of-options", branch]);
        run_action(&mut command, None, ACTION_TIMEOUT, cancel)
    }

    /// Creates a branch at a commit and switches to it. Git refuses a name that is taken, and
    /// a switch that would overwrite local changes.
    pub fn create_branch(&self, name: &str, commit: &str, cancel: &CancelToken) -> Result<(), GitError> {
        let mut command = self.command();
        command.args(["switch", "--quiet", "--no-track", "-c", name, "--end-of-options", commit]);
        run_action(&mut command, None, ACTION_TIMEOUT, cancel)
    }

    /// Names a commit. Git refuses a name that is taken.
    pub fn create_tag(&self, name: &str, commit: &str, cancel: &CancelToken) -> Result<(), GitError> {
        let mut command = self.command();
        command.args(["tag", "--no-sign", "--end-of-options", name, commit]);
        run_action(&mut command, None, ACTION_TIMEOUT, cancel)
    }
}

fn parse(listing: Vec<u8>) -> Result<Refs, GitError> {
    let mut branches = Vec::new();
    let mut tags = Vec::new();
    // Ref names cannot contain line breaks.
    for line in listing.split(|byte| *byte == b'\n').filter(|line| !line.is_empty()) {
        let line = String::from_utf8_lossy(line);
        let [name, tip, head_mark, symbolic_target, described] = line.split('\0').collect::<Vec<_>>()[..]
        else {
            return Err(GitError::UnexpectedOutput("branch record"));
        };
        // `origin/HEAD` only repeats another remote branch.
        if !symbolic_target.is_empty() && name.starts_with(REMOTE_PREFIX) {
            continue;
        }
        if let Some(tag) = name.strip_prefix(TAG_PREFIX) {
            let target = if described.is_empty() { tip } else { described };
            tags.push(Tag { name: tag.to_owned(), target: target.to_owned() });
        } else if let Some((kind, name)) = branch_name(name) {
            let (name, tip) = (name.to_owned(), tip.to_owned());
            branches.push(Branch { name, kind, tip, is_current: head_mark == "*" });
        }
    }
    Ok(Refs { branches, tags, listing })
}

fn branch_name(ref_name: &str) -> Option<(BranchKind, &str)> {
    let local = ref_name.strip_prefix(LOCAL_PREFIX).map(|name| (BranchKind::Local, name));
    local.or_else(|| ref_name.strip_prefix(REMOTE_PREFIX).map(|name| (BranchKind::Remote, name)))
}
