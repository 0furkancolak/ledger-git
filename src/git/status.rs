//! Branch and changed files, from `git status --porcelain=v2 -z`.

use std::fs::File;
use std::io::Read;

use super::remote::Distance;
use super::{
    ChangeKind, Conflict, FileChange, GitError, MESSAGE_LIMIT, Repository, nul_terminated, path_from_bytes,
    read_converted, read_list,
};
use crate::process::CancelToken;

#[cfg(test)]
mod tests;

const MALFORMED: GitError = GitError::UnexpectedOutput("status record");
const UNCHANGED: u8 = b'.';

/// Space separated fields of each record type; the last one is the path.
const ORDINARY_FIELDS: usize = 9;
const RENAME_FIELDS: usize = 10;
const CONFLICT_FIELDS: usize = 11;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkingTree {
    pub branch: String,
    /// The current commit; `None` in a repository without commits.
    pub head: Option<String>,
    /// `None` without an upstream branch.
    pub distance: Option<Distance>,
    pub unstaged: Vec<FileChange>,
    pub staged: Vec<FileChange>,
    /// The message git suggests for the commit that ends a merge, without its comments.
    pub prepared_message: Option<String>,
}

impl WorkingTree {
    pub fn change_count(&self) -> usize {
        self.unstaged.len() + self.staged.len()
    }
}

impl Repository {
    pub fn working_tree(&self, cancel: &CancelToken) -> Result<WorkingTree, GitError> {
        let mut tree = parse(&self.status_listing(cancel)?)?;
        tree.prepared_message = self.prepared_message(cancel)?;
        Ok(tree)
    }

    pub(super) fn status_listing(&self, cancel: &CancelToken) -> Result<Vec<u8>, GitError> {
        let mut command = self.reading_command();
        command.args(["status", "--porcelain=v2", "-z", "--branch", "--untracked-files=all"]);
        read_list(&mut command, cancel)
    }

    pub(super) fn prepared_message(&self, cancel: &CancelToken) -> Result<Option<String>, GitError> {
        let Ok(file) = File::open(&self.prepared_message_file) else { return Ok(None) };
        let mut message = Vec::new();
        if file.take(MESSAGE_LIMIT as u64).read_to_end(&mut message).is_err() {
            return Ok(None);
        }
        // Git knows which character starts a comment; it can be configured.
        let mut command = self.reading_command();
        command.args(["stripspace", "--strip-comments"]);
        let message = read_converted(&mut command, Some(message), cancel)?;
        let message = String::from_utf8_lossy(&message).trim_end().to_owned();
        Ok(Some(message).filter(|message| !message.is_empty()))
    }
}

pub(super) fn parse(output: &[u8]) -> Result<WorkingTree, GitError> {
    let mut tree = WorkingTree::default();
    let mut records = nul_terminated(output);
    while let Some(record) = records.next() {
        let (record_type, rest) = record.split_at_checked(2).ok_or(MALFORMED)?;
        match record_type {
            b"# " => read_header(rest, &mut tree),
            b"1 " => read_tracked(record, ORDINARY_FIELDS, None, &mut tree)?,
            b"2 " => {
                let original = records.next().ok_or(MALFORMED)?;
                read_tracked(record, RENAME_FIELDS, Some(original), &mut tree)?;
            }
            b"u " => {
                let path = last_field(record, CONFLICT_FIELDS)?;
                let letters = record.split(|byte| *byte == b' ').nth(1).unwrap_or_default();
                let conflict = Some(Conflict::from_status_letters(letters).ok_or(MALFORMED)?);
                tree.unstaged.push(FileChange { conflict, ..change(ChangeKind::Conflicted, path, None) });
            }
            b"? " => tree.unstaged.push(change(ChangeKind::Untracked, rest, None)),
            b"! " => {}
            _ => return Err(MALFORMED),
        }
    }
    Ok(tree)
}

/// Unknown headers are skipped, as the format documentation asks.
fn read_header(header: &[u8], tree: &mut WorkingTree) {
    let header = String::from_utf8_lossy(header);
    match header.split_once(' ') {
        Some(("branch.head", name)) => tree.branch = name.to_owned(),
        Some(("branch.ab", distance)) => tree.distance = Distance::parse(distance),
        Some(("branch.oid", id)) if id != "(initial)" => tree.head = Some(id.to_owned()),
        _ => {}
    }
}

/// One record describes both sides: the index against HEAD, and the file against the index.
fn read_tracked(
    record: &[u8],
    field_count: usize,
    original: Option<&[u8]>,
    tree: &mut WorkingTree,
) -> Result<(), GitError> {
    let path = last_field(record, field_count)?;
    let mut fields = record.split(|byte| *byte == b' ').skip(1);
    let (Some(&[index_state, file_state]), Some(submodule)) = (fields.next(), fields.next()) else {
        return Err(MALFORMED);
    };
    for (state, side) in [(index_state, &mut tree.staged), (file_state, &mut tree.unstaged)] {
        if state != UNCHANGED {
            let kind = ChangeKind::from_status_letter(state).ok_or(MALFORMED)?;
            side.push(change(kind, path, original));
        }
    }
    if has_only_inner_changes(submodule)
        && let Some(change) = tree.unstaged.last_mut().filter(|_| file_state == b'M')
    {
        change.kind = ChangeKind::SubmoduleContent;
    }
    Ok(())
}

/// The field is `N...` for files and `S<c><m><u>` for submodules, where `C` means a new commit.
fn has_only_inner_changes(submodule: &[u8]) -> bool {
    submodule.starts_with(b"S.")
}

fn last_field(record: &[u8], field_count: usize) -> Result<&[u8], GitError> {
    let path = record.splitn(field_count, |byte| *byte == b' ').nth(field_count - 1);
    path.filter(|path| !path.is_empty()).ok_or(MALFORMED)
}

fn change(kind: ChangeKind, path: &[u8], original: Option<&[u8]>) -> FileChange {
    let original_path = original.filter(|_| kind.has_original_path()).map(path_from_bytes);
    FileChange { path: path_from_bytes(path), original_path, kind, conflict: None }
}
