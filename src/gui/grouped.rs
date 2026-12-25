//! A list of two groups with a title above each, as rows of one list.

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    First,
    Second,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupedRow {
    Title(Group),
    /// The position among the items of both groups.
    Item(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupedRows {
    first_count: usize,
    second_count: usize,
}

impl GroupedRows {
    pub fn new(first_count: usize, second_count: usize) -> Self {
        Self { first_count, second_count }
    }

    pub fn row_count(&self) -> usize {
        self.first_count + self.second_count + 2
    }

    pub fn item_count(&self, group: Group) -> usize {
        match group {
            Group::First => self.first_count,
            Group::Second => self.second_count,
        }
    }

    pub fn row_at(&self, row: usize) -> Option<GroupedRow> {
        let second_title = self.first_count + 1;
        match row {
            0 => Some(GroupedRow::Title(Group::First)),
            _ if row < second_title => Some(GroupedRow::Item(row - 1)),
            _ if row == second_title => Some(GroupedRow::Title(Group::Second)),
            _ if row < self.row_count() => Some(GroupedRow::Item(row - 2)),
            _ => None,
        }
    }

    pub fn row_of(&self, item: usize) -> usize {
        if item < self.first_count { item + 1 } else { item + 2 }
    }
}
