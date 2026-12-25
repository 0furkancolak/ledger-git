//! Lines of a diff that were marked with the mouse, to copy or stage them.

use std::ops::RangeInclusive;

use crate::git::diff::{Diff, LineKind};

#[cfg(test)]
mod tests;

/// The column where marking began. The other one is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Old,
    New,
    /// There is only one column.
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineSelection {
    pub side: Side,
    start: usize,
    end: usize,
}

impl LineSelection {
    pub fn starting_at(line: usize, side: Side) -> Self {
        Self { side, start: line, end: line }
    }

    pub fn extend_to(&mut self, line: usize) {
        self.end = line;
    }

    fn range(&self) -> RangeInclusive<usize> {
        self.start.min(self.end)..=self.start.max(self.end)
    }

    pub fn contains(&self, line: usize, side: Side) -> bool {
        side == self.side && self.range().contains(&line)
    }

    /// The marked lines that belong to the chosen column.
    pub fn lines<'a>(&self, diff: &'a Diff) -> impl Iterator<Item = usize> + 'a {
        let side = self.side;
        self.range().filter(move |line| match diff.lines.get(*line).map(|line| line.kind) {
            Some(LineKind::Context | LineKind::ConflictMarker) => true,
            Some(LineKind::Added) => side != Side::Old,
            Some(LineKind::Removed) => side != Side::New,
            Some(LineKind::Hunk | LineKind::Header | LineKind::Note) | None => false,
        })
    }

    pub fn changed_lines(&self, diff: &Diff) -> Vec<usize> {
        let is_change = |line: &usize| matches!(diff.lines[*line].kind, LineKind::Added | LineKind::Removed);
        self.lines(diff).filter(is_change).collect()
    }

    /// The text as it is in the file, without the markers of the diff.
    pub fn text(&self, diff: &Diff) -> String {
        self.lines(diff).map(|line| format!("{}\n", diff.lines[line].content())).collect()
    }
}
