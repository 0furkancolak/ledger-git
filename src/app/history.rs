//! The listed commits: which ones, how many of them are loaded, and which one is selected.

use super::cursor::Cursor;
use super::graph::Graph;
use super::job::Job;
use crate::git::history::{Commit, PAGE_SIZE};

/// The next page is read when the selection gets this close to the last loaded commit.
const PAGE_MARGIN: usize = 50;
/// The first row stands for the uncommitted changes.
pub const WORKING_TREE_ROW: usize = 0;

/// Which commits are listed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    /// The commits to start from; empty in a repository without commits.
    pub tips: Vec<String>,
    /// Limits the list to matching commits.
    pub query: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paging {
    /// The listed commits are read again from the start, and stay listed until then.
    Outdated,
    MoreToLoad,
    AllLoaded,
    /// Loading failed or was cancelled; reloading tries again.
    Stopped,
}

pub struct History {
    source: Source,
    pub commits: Vec<Commit>,
    /// Without rows during a search, where neighbours in the list are not related.
    pub graph: Graph,
    pub paging: Paging,
    pub cursor: Cursor,
}

impl History {
    pub(super) fn empty() -> Self {
        Self {
            source: Source::default(),
            commits: Vec::new(),
            graph: Graph::default(),
            paging: Paging::AllLoaded,
            cursor: Cursor::default(),
        }
    }

    pub(super) fn source(&self) -> &Source {
        &self.source
    }

    /// Reads the list again, from `source`.
    pub(super) fn restart_from(&mut self, source: Source) {
        if source.tips.is_empty() {
            *self = Self::empty();
        } else {
            self.source = source;
            self.paging = Paging::Outdated;
        }
    }

    pub fn row_count(&self) -> usize {
        self.commits.len() + 1
    }

    pub fn selected_commit(&self) -> Option<&Commit> {
        self.commits.get(self.cursor.selected().checked_sub(1)?)
    }

    pub(super) fn is_working_tree_selected(&self) -> bool {
        self.cursor.selected() == WORKING_TREE_ROW
    }

    /// `last_visible_row` counts as well, because a window can be scrolled without selecting.
    pub(super) fn needs_page(&self, last_visible_row: usize) -> bool {
        let is_near_end = self.cursor.selected().max(last_visible_row) + PAGE_MARGIN >= self.commits.len();
        self.paging == Paging::Outdated || (self.paging == Paging::MoreToLoad && is_near_end)
    }

    pub(super) fn next_page(&self) -> Job {
        let loaded = self.commits.len();
        let (skip, count) = match self.paging {
            // One page more than before, so the selected commit is found behind newer ones.
            Paging::Outdated => (0, loaded + PAGE_SIZE),
            _ => (loaded, PAGE_SIZE),
        };
        Job::ReadCommits { source: self.source.clone(), skip, count }
    }

    /// A page may arrive after the history it belongs to was replaced.
    pub(super) fn expects(&self, source: &Source, skip: usize) -> bool {
        let expected_skip = if self.paging == Paging::Outdated { 0 } else { self.commits.len() };
        self.source == *source && skip == expected_skip
    }

    /// Adds a page, or replaces everything while keeping the selected commit selected.
    pub(super) fn add_page(&mut self, page: Vec<Commit>, requested_count: usize) {
        let is_last = self.source.query.is_some() || page.len() < requested_count;
        self.paging = match self.paging {
            Paging::Outdated => self.replace_commits(page, is_last),
            _ => {
                self.graph.extend(&page);
                self.commits.extend(page);
                if is_last { Paging::AllLoaded } else { Paging::MoreToLoad }
            }
        };
    }

    /// Drops what was read only to find the selected commit, or each reload would load more.
    fn replace_commits(&mut self, mut commits: Vec<Commit>, is_last: bool) -> Paging {
        let selected = self.selected_commit().map(|commit| &commit.id);
        let commit_index = selected.and_then(|id| commits.iter().position(|commit| commit.id == *id));
        let row = commit_index.map_or(WORKING_TREE_ROW, |index| index + 1);

        let is_search = self.source.query.is_some();
        let wanted_count = self.commits.len().max(PAGE_SIZE).max(row);
        let is_complete = is_search || (is_last && commits.len() <= wanted_count);
        if !is_search {
            commits.truncate(wanted_count);
        }
        self.commits = commits;
        self.graph = Graph::default();
        if !is_search {
            self.graph.extend(&self.commits);
        }
        self.cursor.follow(row, self.row_count());
        if is_complete { Paging::AllLoaded } else { Paging::MoreToLoad }
    }
}
