//! The two pages of the window. The terminal screen shows everything at once and needs none.

use super::history::{Paging, WORKING_TREE_ROW};
use super::{App, Panel};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// The uncommitted changes, and the message for the next commit.
    #[default]
    Changes,
    /// The commits, and what the selected one changed.
    History,
}

impl Page {
    fn panels(self) -> &'static [Panel] {
        match self {
            Self::Changes => &[Panel::Files, Panel::Diff],
            Self::History => &[Panel::History, Panel::Files, Panel::Diff],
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
