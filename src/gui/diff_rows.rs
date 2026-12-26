//! The rows of the diff, in one or two columns.

use gpui::{ListAlignment, ListOffset, ListState, px};

use crate::git::diff::{Diff, LineKind, SplitRow};

#[cfg(test)]
mod tests;

/// Numbers are positions among the lines of the diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffRow {
    Line(usize),
    Pair { old: Option<usize>, new: Option<usize> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffLayout {
    SideBySide,
    OneColumn,
}

pub fn rows_of(diff: Option<&Diff>, layout: DiffLayout) -> Vec<DiffRow> {
    let Some(diff) = diff.filter(|diff| diff.as_note().is_none()) else { return Vec::new() };
    let has = |kind| diff.lines.iter().any(|line| line.kind == kind);
    // A new or deleted file would leave one of the columns empty.
    let has_two_sides = has(LineKind::Context) || (has(LineKind::Added) && has(LineKind::Removed));
    let is_conflict = diff.marker_width > 1;
    if layout == DiffLayout::OneColumn || !has_two_sides || is_conflict {
        return (diff.content_start..diff.lines.len()).map(DiffRow::Line).collect();
    }
    let row = |row: &SplitRow| match *row {
        SplitRow::Whole(line) => DiffRow::Line(line),
        SplitRow::Pair { old, new } => DiffRow::Pair { old, new },
    };
    diff.split_rows.iter().map(row).collect()
}

/// The rows together with their scroll position.
pub struct DiffRows {
    pub state: ListState,
    pub rows: Vec<DiffRow>,
}

impl DiffRows {
    pub fn new() -> Self {
        /// How far beyond the visible part rows are prepared.
        const OVERDRAW: f32 = 300.0;
        Self { state: ListState::new(0, ListAlignment::Top, px(OVERDRAW)), rows: Vec::new() }
    }

    /// Replaces only what is different, so everything else keeps its place on the screen.
    pub fn update(&mut self, rows: Vec<DiffRow>) {
        let same_at_start = self.rows.iter().zip(&rows).take_while(|(old, new)| old == new).count();
        let shorter = self.rows.len().min(rows.len()) - same_at_start;
        let same_from_end = self.rows.iter().rev().zip(rows.iter().rev());
        let same_at_end = same_from_end.take(shorter).take_while(|(old, new)| old == new).count();
        let replaced = same_at_start..self.rows.len() - same_at_end;
        let count = rows.len() - same_at_end - same_at_start;
        if !replaced.is_empty() || count > 0 {
            let top = self.state.logical_scroll_top();
            self.state.splice(replaced, count);
            // At the start, new rows belong on the screen and not above it.
            if top.item_ix == 0 && top.offset_in_item == px(0.0) {
                self.scroll_to_start();
            }
        }
        self.rows = rows;
    }

    pub fn height(&self) -> f32 {
        self.state.viewport_bounds().size.height.into()
    }

    /// Moves only when the line is not on the screen.
    pub fn reveal_line(&self, line: usize) {
        /// Some rows stay visible above a line from far away.
        const ROWS_ABOVE: usize = 2;
        let Some(position) = self.rows.iter().position(|row| *row == DiffRow::Line(line)) else { return };
        if self.state.bounds_for_item(position).is_some() {
            self.state.scroll_to_reveal_item(position);
        } else {
            let item_ix = position.saturating_sub(ROWS_ABOVE);
            self.state.scroll_to(ListOffset { item_ix, offset_in_item: px(0.0) });
        }
    }

    pub fn scroll_to_start(&self) {
        self.state.scroll_to(ListOffset { item_ix: 0, offset_in_item: px(0.0) });
    }
}
