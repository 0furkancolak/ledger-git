//! A selected row in a list, and the part of the list that is on screen.

use std::ops::Range;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Movement {
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    selected: usize,
    first_visible: usize,
    height: usize,
}

impl Cursor {
    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn select(&mut self, row: usize, row_count: usize) {
        self.selected = row.min(row_count.saturating_sub(1));
    }

    /// Follows a row to its new place, at the same height on the screen where possible.
    pub fn follow(&mut self, row: usize, row_count: usize) {
        let height_on_screen = self.selected.saturating_sub(self.first_visible);
        self.select(row, row_count);
        self.first_visible = self.selected.saturating_sub(height_on_screen);
    }

    pub fn move_by(&mut self, movement: Movement, row_count: usize) {
        let row = moved(self.selected, movement, self.height, row_count);
        self.select(row, row_count);
    }

    /// Adapts to the drawn height and returns the rows to draw, keeping the selection among them.
    pub fn visible_rows(&mut self, height: usize, row_count: usize) -> Range<usize> {
        self.height = height;
        let last_start = row_count.saturating_sub(height);
        let lowest_start = (self.selected + 1).saturating_sub(height);
        self.first_visible =
            self.first_visible.clamp(lowest_start, self.selected.max(lowest_start)).min(last_start);
        self.first_visible..(self.first_visible + height).min(row_count)
    }
}

/// A scroll position without a selected row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scroll {
    first_visible: usize,
    height: usize,
}

impl Scroll {
    /// Shows the last rows, however many there turn out to be.
    pub fn at_end() -> Self {
        Self { first_visible: usize::MAX, height: 0 }
    }

    pub fn show_from(&mut self, row: usize) {
        self.first_visible = row;
    }

    /// Moves when the row count is known only while drawing, which then corrects the position.
    pub fn move_unbounded(&mut self, movement: Movement) {
        self.first_visible = moved(self.first_visible, movement, self.height, usize::MAX);
    }

    pub fn move_by(&mut self, movement: Movement, row_count: usize) {
        let row = moved(self.first_visible, movement, self.height, row_count);
        self.first_visible = row.min(row_count.saturating_sub(self.height));
    }

    pub fn visible_rows(&mut self, height: usize, row_count: usize) -> Range<usize> {
        self.height = height;
        self.first_visible = self.first_visible.min(row_count.saturating_sub(height));
        self.first_visible..(self.first_visible + height).min(row_count)
    }
}

fn moved(row: usize, movement: Movement, page: usize, row_count: usize) -> usize {
    match movement {
        Movement::Up => row.saturating_sub(1),
        Movement::Down => row.saturating_add(1),
        Movement::PageUp => row.saturating_sub(page),
        Movement::PageDown => row.saturating_add(page),
        Movement::First => 0,
        Movement::Last => row_count.saturating_sub(1),
    }
}
