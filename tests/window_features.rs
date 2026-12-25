//! What only the window offers: single lines, stashes, comparisons, blame and statistics.

mod common;

use std::path::{Path, PathBuf};

use common::screen::Screen;
use common::{TestRepository, wait_until};
use ledger_git::app::Dialog;
use ledger_git::app::page::{Page, Pages};
use ledger_git::app::reports::{BlameTarget, Report};
use ledger_git::git::diff::LineKind;

struct Window {
    screen: Screen,
    pages: Pages,
}

impl Window {
    fn open(test: &TestRepository, page: Page) -> Self {
        let mut window = Self { screen: Screen::open(test), pages: Pages::default() };
        window.pages.open(page, &mut window.screen.app);
        window.settle();
        window
    }

    fn settle(&mut self) {
        wait_until("all git work is done", || {
            self.screen.app.advance();
            self.pages.settle(&mut self.screen.app);
            !self.screen.app.is_busy()
        });
    }

    fn paths(&self) -> Vec<&Path> {
        self.screen.app.files.entries.iter().map(|entry| entry.change.path.as_path()).collect()
    }

    fn lines_of(&self, kind: LineKind) -> Vec<usize> {
        let diff = self.screen.app.diff.content.as_ref().unwrap();
        (0..diff.lines.len()).filter(|line| diff.lines[*line].kind == kind).collect()
    }

    fn commit_id(&self, subject: &str) -> String {
        let commits = &self.screen.app.history.commits;
        commits.iter().find(|commit| commit.subject == subject).unwrap().id.clone()
    }

    fn explanation(&self) -> &str {
        match &self.screen.app.dialog {
            Dialog::Error { explanation, .. } => explanation,
            dialog => panic!("no error is shown, but {dialog:?}"),
        }
    }
}

fn commit(test: &TestRepository, subject: &str) {
    test.git(["add", "--all"]);
    test.git(["commit", "--quiet", "--message", subject]);
}

#[test]
fn one_line_is_staged_and_unstaged() {
    let test = TestRepository::with_commit(&[("a", "1\n2\n")]);
    test.write("a", "0\n1\n2\n3\n");
    let mut window = Window::open(&test, Page::Changes);
    let last = *window.lines_of(LineKind::Added).last().unwrap();
    window.screen.app.toggle_lines(&[last]);
    window.settle();
    assert_eq!(test.git(["show", ":a"]), "1\n2\n3\n");

    window.screen.app.select_file_row(1);
    window.settle();
    let staged = window.lines_of(LineKind::Added);
    window.screen.app.toggle_lines(&staged);
    window.settle();
    assert_eq!(test.git(["show", ":a"]), "1\n2\n");
}

#[test]
fn a_stash_is_made_shown_and_applied() {
    let test = TestRepository::with_commit(&[("a", "1\n")]);
    test.write("a", "2\n");
    test.write("yeni", "x\n");
    let mut window = Window::open(&test, Page::Stashes);
    window.screen.app.stash("Yarım iş");
    window.settle();
    assert_eq!(test.git(["status", "--short"]), "");
    let stash = window.pages.selected_stash(&window.screen.app).unwrap().clone();
    assert!(stash.description.ends_with("Yarım iş"));
    // Even when no commit was selected before, as after writing a draft.
    assert!(window.screen.app.history.selected_commit().is_none());
    assert!(window.pages.can_unfold(&window.screen.app));
    assert_eq!(window.paths(), [Path::new("a"), Path::new("yeni")]);

    window.screen.app.apply_stash(&stash.id);
    window.settle();
    assert_eq!(test.git(["show", ":a"]), "1\n");
    assert_eq!(std::fs::read_to_string(test.file("a")).unwrap(), "2\n");
    assert_eq!(window.screen.app.snapshot.stashes.len(), 1);

    // Nothing is overwritten when it does not fit any more.
    window.screen.app.apply_stash(&stash.id);
    window.settle();
    assert!(window.explanation().contains("overwritten"));
}

#[test]
fn two_commits_are_compared_on_their_own_page() {
    let test = TestRepository::with_commit(&[("a", "1\n")]);
    for (file, subject) in [("b", "Second"), ("c", "Third")] {
        test.write(file, "x\n");
        commit(&test, subject);
    }
    let mut window = Window::open(&test, Page::History);
    let commits = &window.screen.app.history.commits;
    let (from, to) = (commits[2].clone(), commits[0].clone());
    window.pages.compare(from, to, &mut window.screen.app);
    window.settle();
    assert_eq!(window.paths(), [Path::new("b"), Path::new("c")]);
    window.pages.open(Page::History, &mut window.screen.app);
    window.settle();
    assert_eq!(window.paths(), [Path::new("c")]);
}

#[test]
fn the_history_of_a_file_opens_that_file() {
    let test = TestRepository::with_commit(&[("a", "1\n"), ("dizin/z", "1\n")]);
    let mut window = Window::open(&test, Page::History);
    assert_eq!(window.screen.app.files.cursor.selected(), 0);
    window.screen.app.search("file:dizin/z");
    window.settle();
    let selected = window.screen.app.files.selected().unwrap();
    assert_eq!(selected.change.path, Path::new("dizin/z"));
}

#[test]
fn a_line_leads_to_the_commit_that_wrote_it() {
    let test = TestRepository::with_commit(&[("a", "1\n")]);
    test.write("a", "1\n2\n");
    commit(&test, "Second");
    let mut window = Window::open(&test, Page::History);
    window.pages.blame(BlameTarget { path: PathBuf::from("a"), revision: None }, &mut window.screen.app);
    window.settle();
    let Report::Ready(blame) = &window.screen.app.reports.blame else { panic!("no blame") };
    let first = blame.origins[blame.lines[0].origin].id.clone();
    window.pages.show_commit(&first, &mut window.screen.app);
    window.settle();
    assert_eq!(window.pages.current(), Page::History);
    assert_eq!(window.screen.app.history.selected_commit().unwrap().subject, "Initial");
}

#[test]
fn a_report_that_fails_says_why() {
    let test = TestRepository::with_commit(&[("a", "1\n")]);
    let mut window = Window::open(&test, Page::History);
    window.pages.blame(BlameTarget { path: PathBuf::from("yok"), revision: None }, &mut window.screen.app);
    window.settle();
    let Report::Failed(reason) = &window.screen.app.reports.blame else { panic!("it did not fail") };
    assert!(reason.contains("yok"), "{reason}");
    window.pages.open_statistics(&mut window.screen.app);
    window.settle();
    assert!(matches!(&window.screen.app.reports.statistics, Report::Ready(s) if s.commit_count == 1));
}

#[test]
fn a_branch_starts_at_an_old_commit() {
    let test = TestRepository::with_commit(&[("a", "1\n")]);
    test.write("a", "2\n");
    commit(&test, "Second");
    let mut window = Window::open(&test, Page::History);
    let first = window.commit_id("Initial");
    window.screen.app.create_branch("eski/iş", &first);
    window.settle();
    assert_eq!(window.screen.app.branch_label(), "eski/iş");
    assert_eq!(test.git(["rev-parse", "HEAD"]).trim(), first);
    window.screen.app.create_tag("v 1", &first);
    window.settle();
    assert!(window.explanation().contains("v 1"));
    assert_eq!(test.git(["tag"]), "");
}
