//! The changed files of the selected history row, and the diff of the selected file.

use super::cursor::{Cursor, Scroll};
use crate::git::FileChange;
use crate::git::diff::{Comparison, Diff};
use crate::git::status::WorkingTree;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    pub comparison: Comparison,
    pub change: FileChange,
}

#[derive(Default)]
pub struct Files {
    pub entries: Vec<FileEntry>,
    pub cursor: Cursor,
}

impl Files {
    pub fn selected(&self) -> Option<&FileEntry> {
        self.entries.get(self.cursor.selected())
    }

    /// Keeps the selected file if it is still listed, otherwise the selected position. A file
    /// that was just staged or unstaged is still the same file.
    pub(super) fn replace(&mut self, entries: Vec<FileEntry>) {
        let same_file = self.selected().and_then(|selected| {
            let has_same_path = |entry: &FileEntry| entry.change.path == selected.change.path;
            entries
                .iter()
                .position(|entry| has_same_path(entry) && entry.comparison == selected.comparison)
                .or_else(|| entries.iter().position(has_same_path))
        });
        self.entries = entries;
        self.cursor.select(same_file.unwrap_or(self.cursor.selected()), self.entries.len());
    }
}

/// Sorted by path, so a file keeps its place when it is staged or unstaged.
pub(super) fn working_tree_entries(tree: &WorkingTree) -> Vec<FileEntry> {
    let unstaged = tree.unstaged.iter().map(|change| (Comparison::IndexToWorkTree, change));
    let staged = tree.staged.iter().map(|change| (Comparison::HeadToIndex, change));
    let mut entries: Vec<_> = unstaged
        .chain(staged)
        .map(|(comparison, change)| FileEntry { comparison, change: change.clone() })
        .collect();
    entries.sort_by(|a, b| a.change.path.cmp(&b.change.path));
    entries
}

#[derive(Default)]
pub struct DiffView {
    /// `None` until the diff of the selected file has been read.
    pub content: Option<Diff>,
    pub scroll: Scroll,
    pub first_column: usize,
    selected_hunk: usize,
}

impl DiffView {
    pub(super) fn show(&mut self, diff: Diff) {
        self.selected_hunk = self.selected_hunk.min(diff.hunks.len().saturating_sub(1));
        self.content = Some(diff);
    }

    pub fn line_count(&self) -> usize {
        self.content.as_ref().map_or(0, |diff| diff.lines.len())
    }

    /// The line at the top when `height` lines are visible.
    pub fn first_visible_line(&mut self, height: usize) -> usize {
        let line_count = self.line_count();
        self.scroll.visible_rows(height, line_count).start
    }

    /// The position of the selected hunk among `Diff::hunks`, if there is any.
    pub fn selected_hunk(&self) -> Option<usize> {
        let hunk_count = self.content.as_ref().map_or(0, |diff| diff.hunks.len());
        Some(self.selected_hunk).filter(|hunk| *hunk < hunk_count)
    }

    /// The `@@` line of the selected hunk.
    pub fn selected_hunk_line(&self) -> Option<usize> {
        Some(self.content.as_ref()?.hunks.get(self.selected_hunk()?)?.first_line)
    }

    /// Selects a hunk, if it exists, and brings its first line to the top.
    pub fn select_hunk(&mut self, hunk: usize) {
        if let Some(hunk_data) = self.content.as_ref().and_then(|diff| diff.hunks.get(hunk)) {
            self.selected_hunk = hunk;
            self.scroll.show_from(hunk_data.first_line);
        }
    }

    pub fn select_next_hunk(&mut self) {
        self.select_hunk(self.selected_hunk + 1);
    }

    pub fn select_previous_hunk(&mut self) {
        self.select_hunk(self.selected_hunk.saturating_sub(1));
    }

    pub(super) fn scroll_right(&mut self, columns: usize) {
        let longest = self.content.as_ref().and_then(|diff| diff.lines.get(diff.longest_line));
        let last_column = longest.map_or(0, |line| line.text.chars().count()).saturating_sub(1);
        self.first_column = (self.first_column + columns).min(last_column);
    }
}
