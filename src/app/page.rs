//! The pages of the window. The terminal screen shows everything at once and needs none.

use super::cursor::{Cursor, Movement};
use super::history::{Paging, WORKING_TREE_ROW};
use super::reports::BlameTarget;
use super::subject::Subject;
use super::{App, Panel};
use crate::git::history::Commit;
use crate::git::stash::Stash;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// The uncommitted changes, and the message for the next commit.
    #[default]
    Changes,
    /// The commits, and what the selected one changed.
    History,
    Stashes,
    /// Two commits against each other.
    Compare,
    /// Who last changed each line of a file.
    Blame,
    Statistics,
}

impl Page {
    fn panels(self) -> &'static [Panel] {
        match self {
            Self::Changes | Self::Compare => &[Panel::Files, Panel::Diff],
            Self::Blame | Self::Statistics => &[Panel::Diff],
            // The list of stashes takes the place of the commits.
            Self::History | Self::Stashes => &[Panel::History, Panel::Files, Panel::Diff],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Next,
    Previous,
}

/// Which page is open, and which commit to return to.
#[derive(Default)]
pub struct Pages {
    current: Page,
    last_commit: Option<String>,
    stash: Cursor,
    /// The older one first.
    compared: Option<(Commit, Commit)>,
}

impl Pages {
    pub fn current(&self) -> Page {
        self.current
    }

    pub fn open(&mut self, page: Page, app: &mut App) {
        if page != self.current {
            self.current = page;
            app.focus = page.panels()[0];
            if page == Page::History {
                self.return_to_last_commit(app);
            }
        }
        self.settle(app);
    }

    /// Shows what leads from one commit to the other.
    pub fn compare(&mut self, from: Commit, to: Commit, app: &mut App) {
        self.compared = Some((from, to));
        self.open(Page::Compare, app);
    }

    pub fn compared(&self) -> Option<&(Commit, Commit)> {
        self.compared.as_ref()
    }

    pub fn blame(&mut self, target: BlameTarget, app: &mut App) {
        app.read_blame(target);
        self.open(Page::Blame, app);
    }

    pub fn open_statistics(&mut self, app: &mut App) {
        app.read_statistics();
        self.open(Page::Statistics, app);
    }

    /// Selects a commit in the history, wherever it was named.
    pub fn show_commit(&mut self, id: &str, app: &mut App) {
        self.last_commit = Some(id.to_owned());
        app.visit(None);
        app.show_commit(id);
        self.open(Page::History, app);
    }

    pub fn selected_stash<'a>(&self, app: &'a App) -> Option<&'a Stash> {
        app.snapshot.stashes.get(self.stash.selected())
    }

    pub fn stash_position(&self) -> usize {
        self.stash.selected()
    }

    /// Whether there is a commit or stash to open below its row.
    pub fn can_unfold(&self, app: &App) -> bool {
        match self.current {
            Page::Stashes => self.selected_stash(app).is_some(),
            Page::History => app.history.selected_commit().is_some(),
            Page::Changes | Page::Compare | Page::Blame | Page::Statistics => false,
        }
    }

    pub fn select_stash(&mut self, position: usize, app: &mut App) {
        self.stash.select(position, app.snapshot.stashes.len());
        self.settle(app);
    }

    pub fn move_stash(&mut self, movement: Movement, app: &mut App) {
        self.stash.move_by(movement, app.snapshot.stashes.len());
        self.settle(app);
    }

    /// What the page shows instead of the selected history row.
    fn visited(&self, app: &App) -> Option<Subject> {
        match (self.current, &self.compared) {
            (Page::Stashes, _) => {
                let stash = self.selected_stash(app);
                Some(stash.map_or(Subject::WorkingTree, |stash| Subject::Stash { id: stash.id.clone() }))
            }
            (Page::Compare, Some((from, to))) => {
                Some(Subject::Between { from: from.id.clone(), to: to.id.clone() })
            }
            _ => None,
        }
    }

    fn return_to_last_commit(&self, app: &mut App) {
        let last_commit = self.last_commit.as_ref();
        let index = last_commit.and_then(|id| app.history.commits.iter().position(|commit| commit.id == *id));
        if let Some(index) = index {
            app.select_commit_row(index + 1);
        }
    }

    /// Keeps the selection on what the page shows. Called after every change of the state.
    pub fn settle(&mut self, app: &mut App) {
        if !self.current.panels().contains(&app.focus) {
            app.focus = self.current.panels()[0];
        }
        self.stash.select(self.stash.selected(), app.snapshot.stashes.len());
        app.visit(self.visited(app));
        match self.current {
            Page::Changes => app.select_commit_row(WORKING_TREE_ROW),
            Page::History => {
                let is_nothing_selected = app.history.selected_commit().is_none();
                // The list is about to be replaced; until then its first commit means nothing.
                if is_nothing_selected && app.history.paging != Paging::Outdated {
                    app.select_commit_row(WORKING_TREE_ROW + 1);
                }
                if let Some(commit) = app.history.selected_commit() {
                    self.last_commit = Some(commit.id.clone());
                }
            }
            Page::Stashes | Page::Compare | Page::Blame | Page::Statistics => {}
        }
    }

    pub fn move_focus(&self, direction: Direction, app: &mut App) {
        let panels = self.current.panels();
        let position = panels.iter().position(|panel| *panel == app.focus).unwrap_or(0);
        let step = match direction {
            Direction::Next => 1,
            Direction::Previous => panels.len() - 1,
        };
        app.focus = panels[(position + step) % panels.len()];
    }
}
