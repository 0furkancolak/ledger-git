//! What stands below what on a page. Everything scrolls together: a commit opens in its place
//! in the timeline, a file below its name, and its diff below that.

use gpui::{ListAlignment, ListOffset, ListState, px};

use super::calendar::Day;
use super::grouped::{Group, GroupedRow, GroupedRows};
use crate::app::App;
use crate::app::history::Paging;
use crate::app::page::{Page, Pages};
use crate::app::subject::Subject;
use crate::git::diff::{Diff, LineKind, SplitRow};
use crate::git::history::Commit;

#[cfg(test)]
mod tests;

/// Numbers are positions in the lists of the state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Uncommitted,
    Day {
        day: Day,
        first_commit: usize,
    },
    Commit(usize),
    Stash(usize),
    /// What the opened commit, stash or comparison says about itself.
    Details,
    GroupTitle(Group),
    File(usize),
    /// Something is still being read.
    Waiting,
    /// There are no files to list.
    NoFiles,
    /// The explanation of a diff without lines.
    Note,
    Line(usize),
    Pair {
        old: Option<usize>,
        new: Option<usize>,
    },
    FileEnd,
    /// Closes the opened commit.
    SheetEnd(usize),
    MoreCommits,
    /// Room below the last row, so it is not stuck to the edge.
    PageEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffLayout {
    SideBySide,
    OneColumn,
}

/// What is unfolded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unfolded {
    pub commit: bool,
    pub file: bool,
}

pub fn items(app: &App, pages: &Pages, unfolded: Unfolded, layout: DiffLayout) -> Vec<Item> {
    let opened = Opened { app, unfolded, layout };
    match pages.current() {
        Page::Changes => opened.uncommitted_files(),
        Page::History => opened.timeline(),
        Page::Stashes => opened.stashes(pages.stash_position()),
        Page::Compare => [vec![Item::Details], opened.files(), vec![Item::PageEnd]].concat(),
        Page::Blame | Page::Statistics => Vec::new(),
    }
}

struct Opened<'a> {
    app: &'a App,
    unfolded: Unfolded,
    layout: DiffLayout,
}

impl Opened<'_> {
    fn timeline(&self) -> Vec<Item> {
        let history = &self.app.history;
        let mut items = Vec::with_capacity(history.commits.len() + 8);
        if self.app.query().is_none() {
            items.push(Item::Uncommitted);
        }
        let selected = history.cursor.selected();
        let mut previous = None;
        for (index, commit) in history.commits.iter().enumerate() {
            let day = Day::parse(&commit.date);
            if day != previous {
                items.extend(day.map(|day| Item::Day { day, first_commit: index }));
                previous = day;
            }
            items.push(Item::Commit(index));
            // The first row of the state stands for the uncommitted changes.
            if self.unfolded.commit && selected == index + 1 && self.is_showing(commit) {
                items.push(Item::Details);
                items.extend(self.files());
                items.push(Item::SheetEnd(index));
            }
        }
        if history.paging != Paging::AllLoaded {
            items.push(Item::MoreCommits);
        }
        items.push(Item::PageEnd);
        items
    }

    fn is_showing(&self, commit: &Commit) -> bool {
        self.app.subject() == Subject::Commit { id: commit.id.clone() }
    }

    fn uncommitted_files(&self) -> Vec<Item> {
        let tree = &self.app.snapshot.tree;
        if tree.change_count() == 0 {
            return Vec::new();
        }
        let groups = GroupedRows::new(tree.unstaged.len(), tree.staged.len());
        let rows = (0..groups.row_count()).filter_map(|row| groups.row_at(row));
        let items = rows.flat_map(|row| match row {
            GroupedRow::Title(group) => vec![Item::GroupTitle(group)],
            GroupedRow::Item(index) => self.file(index),
        });
        items.chain([Item::PageEnd]).collect()
    }

    fn stashes(&self, selected: usize) -> Vec<Item> {
        let positions = 0..self.app.snapshot.stashes.len();
        let mut items: Vec<Item> = positions
            .flat_map(|index| {
                let is_open = self.unfolded.commit && index == selected;
                let contents =
                    if is_open { [vec![Item::Details], self.files()].concat() } else { Vec::new() };
                [vec![Item::Stash(index)], contents].concat()
            })
            .collect();
        if !items.is_empty() {
            items.push(Item::PageEnd);
        }
        items
    }

    fn files(&self) -> Vec<Item> {
        let count = self.app.files.entries.len();
        match (count, self.app.are_files_known) {
            (0, true) => vec![Item::NoFiles],
            (0, false) => vec![Item::Waiting],
            _ => (0..count).flat_map(|index| self.file(index)).collect(),
        }
    }

    fn file(&self, index: usize) -> Vec<Item> {
        let mut items = vec![Item::File(index)];
        if self.unfolded.file && self.app.files.cursor.selected() == index {
            match &self.app.diff.content {
                None => items.push(Item::Waiting),
                Some(diff) if diff.as_note().is_some() => items.push(Item::Note),
                Some(diff) => items.extend(diff_items(diff, self.layout)),
            }
            items.push(Item::FileEnd);
        }
        items
    }
}

fn diff_items(diff: &Diff, layout: DiffLayout) -> Vec<Item> {
    let has = |kind| diff.lines.iter().any(|line| line.kind == kind);
    // A new or deleted file would leave one of the columns empty.
    let has_two_sides = has(LineKind::Context) || (has(LineKind::Added) && has(LineKind::Removed));
    let is_conflict = diff.marker_width > 1;
    if layout == DiffLayout::OneColumn || !has_two_sides || is_conflict {
        return (diff.content_start..diff.lines.len()).map(Item::Line).collect();
    }
    let item = |row: &SplitRow| match *row {
        SplitRow::Whole(line) => Item::Line(line),
        SplitRow::Pair { old, new } => Item::Pair { old, new },
    };
    diff.split_rows.iter().map(item).collect()
}

/// The items of a page together with its scroll position.
pub struct Sheet {
    pub state: ListState,
    pub items: Vec<Item>,
}

impl Sheet {
    pub fn new() -> Self {
        /// How far beyond the visible part rows are prepared.
        const OVERDRAW: f32 = 300.0;
        Self { state: ListState::new(0, ListAlignment::Top, px(OVERDRAW)), items: Vec::new() }
    }

    /// Replaces only what is different, so everything else keeps its place on the screen.
    pub fn update(&mut self, items: Vec<Item>) {
        let same_at_start = self.items.iter().zip(&items).take_while(|(old, new)| old == new).count();
        let shorter = self.items.len().min(items.len()) - same_at_start;
        let same_from_end = self.items.iter().rev().zip(items.iter().rev());
        let same_at_end = same_from_end.take(shorter).take_while(|(old, new)| old == new).count();
        let replaced = same_at_start..self.items.len() - same_at_end;
        let count = items.len() - same_at_end - same_at_start;
        if !replaced.is_empty() || count > 0 {
            self.state.splice(replaced, count);
        }
        self.items = items;
    }

    pub fn position(&self, item: Item) -> Option<usize> {
        self.items.iter().position(|candidate| *candidate == item)
    }

    /// Moves only when the item is not on the screen.
    pub fn reveal(&self, item: Item) {
        /// Some rows stay visible above an item from far away.
        const ROWS_ABOVE: usize = 2;
        let Some(position) = self.position(item) else { return };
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
