//! Puts the old and the new version of the lines next to each other.

use super::{DiffLine, LineKind};

#[cfg(test)]
mod tests;

/// The numbers are positions in `Diff::lines`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitRow {
    /// Across both columns.
    Whole(usize),
    /// An unchanged line is on both sides. A missing side has no line for the other one.
    Pair { old: Option<usize>, new: Option<usize> },
}

/// Lines that were removed and added at the same place, until something else follows.
#[derive(Default)]
struct Block {
    removed: Vec<usize>,
    added: Vec<usize>,
    /// Such as the note that the last line has no line break.
    notes: Vec<usize>,
}

impl Block {
    fn finish(&mut self, rows: &mut Vec<SplitRow>) {
        let height = self.removed.len().max(self.added.len());
        rows.extend((0..height).map(|index| SplitRow::Pair {
            old: self.removed.get(index).copied(),
            new: self.added.get(index).copied(),
        }));
        rows.extend(self.notes.iter().map(|note| SplitRow::Whole(*note)));
        *self = Self::default();
    }
}

pub(super) fn side_by_side(lines: &[DiffLine], start: usize) -> Vec<SplitRow> {
    let mut rows = Vec::with_capacity(lines.len());
    let mut block = Block::default();
    for (index, line) in lines.iter().enumerate().skip(start) {
        match line.kind {
            LineKind::Removed => block.removed.push(index),
            LineKind::Added => block.added.push(index),
            LineKind::Note => block.notes.push(index),
            LineKind::Context => {
                block.finish(&mut rows);
                rows.push(SplitRow::Pair { old: Some(index), new: Some(index) });
            }
            LineKind::Hunk | LineKind::Header | LineKind::ConflictMarker => {
                block.finish(&mut rows);
                rows.push(SplitRow::Whole(index));
            }
        }
    }
    block.finish(&mut rows);
    rows
}

pub(super) fn counterparts(rows: &[SplitRow], line_count: usize) -> Vec<Option<usize>> {
    let mut counterparts = vec![None; line_count];
    for row in rows {
        if let SplitRow::Pair { old: Some(old), new: Some(new) } = *row
            && old != new
        {
            counterparts[old] = Some(new);
            counterparts[new] = Some(old);
        }
    }
    counterparts
}
