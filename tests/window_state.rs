//! What the window adds to the shared state, without opening one.

mod common;

use std::path::Path;

use common::screen::Screen;
use common::{TestRepository, wait_until};
use ledger_git::app::Panel;
use ledger_git::app::files::FileOrder;
use ledger_git::app::page::{Direction, Page, Pages};
use ledger_git::git::diff::Comparison;

struct Window {
    screen: Screen,
    pages: Pages,
}

impl Window {
    fn open(test: &TestRepository) -> Self {
        let mut screen = Screen::open(test);
        screen.app.file_order = FileOrder::ByState;
        screen.app.reload();
        let mut window = Self { screen, pages: Pages::default() };
        window.settle();
        window
    }

    fn open_page(&mut self, page: Page) {
        self.pages.open(page, &mut self.screen.app);
        self.settle();
    }

    fn settle(&mut self) {
        wait_until("all git work is done", || {
            self.screen.app.advance();
            self.pages.settle(&mut self.screen.app);
            !self.screen.app.is_busy()
        });
    }

    fn search(&mut self, query: &str) {
        self.screen.app.search(query);
        self.settle();
    }

    fn selected_subject(&self) -> Option<&str> {
        self.screen.app.history.selected_commit().map(|commit| commit.subject.as_str())
    }

    fn files(&self) -> Vec<(&Path, bool)> {
        let entries = self.screen.app.files.entries.iter();
        entries
            .map(|entry| (entry.change.path.as_path(), entry.comparison == Comparison::HeadToIndex))
            .collect()
    }

    fn selected_path(&self) -> Option<&Path> {
        self.screen.app.files.selected().map(|entry| entry.change.path.as_path())
    }
}

fn commit(test: &TestRepository, subject: &str) {
    test.git(["commit", "--quiet", "--allow-empty", "--message", subject]);
}

#[test]
fn each_page_selects_only_what_it_shows() {
    let test = TestRepository::with_commit(&[("a", "1")]);
    commit(&test, "Second");
    test.write("new", "x");
    let mut window = Window::open(&test);
    assert_eq!(window.selected_subject(), None);
    assert_eq!(window.selected_path(), Some(Path::new("new")));

    window.open_page(Page::History);
    assert_eq!(window.selected_subject(), Some("Second"));
    window.screen.app.select_commit_row(0);
    window.settle();
    assert_eq!(window.selected_subject(), Some("Second"));

    window.open_page(Page::Changes);
    assert_eq!(window.selected_path(), Some(Path::new("new")));
}

#[test]
fn the_history_returns_to_its_last_commit() {
    let test = TestRepository::with_commit(&[("a", "1")]);
    commit(&test, "Second");
    let mut window = Window::open(&test);
    window.open_page(Page::History);
    window.screen.app.select_commit_row(2);
    window.settle();
    window.open_page(Page::Changes);
    commit(&test, "Third");
    window.screen.app.reload();
    window.settle();
    window.open_page(Page::History);
    assert_eq!(window.selected_subject(), Some("Initial"));
}

#[test]
fn a_search_selects_its_first_match_or_nothing() {
    let test = TestRepository::with_commit(&[("a", "1")]);
    commit(&test, "Second");
    let mut window = Window::open(&test);
    window.open_page(Page::History);
    window.search("initial");
    assert_eq!(window.selected_subject(), Some("Initial"));
    window.search("no such commit");
    assert_eq!(window.selected_subject(), None);
    window.search("");
    assert_eq!(window.selected_subject(), Some("Second"));
}

#[test]
fn an_empty_repository_has_an_empty_history() {
    let test = TestRepository::empty();
    let mut window = Window::open(&test);
    assert!(window.screen.app.has_looked());
    window.open_page(Page::History);
    assert_eq!(window.selected_subject(), None);
    assert_eq!(window.pages.current(), Page::History);
}

#[test]
fn the_focus_moves_only_between_visible_panels() {
    let test = TestRepository::with_commit(&[("a", "1")]);
    let mut window = Window::open(&test);
    assert_eq!(window.screen.app.focus, Panel::Files);
    let mut visited = |page, direction| {
        window.open_page(page);
        let mut step = || {
            window.pages.move_focus(direction, &mut window.screen.app);
            window.screen.app.focus
        };
        [step(), step(), step()]
    };
    assert_eq!(visited(Page::Changes, Direction::Next), [Panel::Diff, Panel::Files, Panel::Diff]);
    assert_eq!(visited(Page::History, Direction::Next), [Panel::Files, Panel::Diff, Panel::History]);
    assert_eq!(visited(Page::History, Direction::Previous), [Panel::Diff, Panel::Files, Panel::History]);
}

#[test]
fn files_are_grouped_by_state_and_staged_one_after_the_other() {
    let test = TestRepository::with_commit(&[("a", "1"), ("b", "1"), ("c", "1")]);
    for path in ["a", "b", "c"] {
        test.write(path, "2");
    }
    let mut window = Window::open(&test);
    let [a, b, c] = ["a", "b", "c"].map(Path::new);
    assert_eq!(window.files(), [(a, false), (b, false), (c, false)]);

    window.screen.app.select_file_row(1);
    window.screen.app.stage_file();
    window.settle();
    assert_eq!(window.files(), [(a, false), (c, false), (b, true)]);
    assert_eq!(window.selected_path(), Some(c));
    // Behind the last file of the group, the selection stays in the group.
    window.screen.app.stage_file();
    window.settle();
    assert_eq!(window.files(), [(a, false), (b, true), (c, true)]);
    assert_eq!(window.selected_path(), Some(a));

    window.screen.app.select_file_row(1);
    window.screen.app.unstage_file();
    window.settle();
    assert_eq!(window.files(), [(a, false), (b, false), (c, true)]);
    assert_eq!(window.selected_path(), Some(c));
}
