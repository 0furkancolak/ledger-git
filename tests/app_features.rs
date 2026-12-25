//! Hunks, search, branches and refreshing, driven by key events.

mod common;

use common::screen::Screen;
use common::{TestRepository, wait_until};
use ledger_git::app::{Dialog, Scope};
use ledger_git::git::diff::Comparison;
use ratatui::crossterm::event::{Event, KeyCode};

/// Advances like the event loop does, until routine work has changed what is shown.
fn wait_for_screen(screen: &mut Screen, expected: &str) {
    wait_until("the change is noticed", || {
        screen.app.advance();
        screen.draw();
        screen.text().contains(expected)
    });
}

fn numbered(changed_lines: &[usize]) -> String {
    let line =
        |number| if changed_lines.contains(&number) { "changed\n".into() } else { format!("{number}\n") };
    (1..=40).map(line).collect()
}

fn repository_with_two_hunks() -> TestRepository {
    let test = TestRepository::with_commit(&[("f", &numbered(&[]))]);
    test.write("f", numbered(&[2, 38]));
    test
}

fn focus_diff(screen: &mut Screen) {
    screen.press(KeyCode::Tab);
    screen.press(KeyCode::Tab);
    screen.draw();
}

#[test]
fn one_hunk_is_staged_and_unstaged_with_keys() {
    let test = repository_with_two_hunks();
    let mut screen = Screen::open(&test);
    focus_diff(&mut screen);
    screen.press(KeyCode::Char('n'));
    screen.press(KeyCode::Char(' '));
    screen.settle();
    assert_eq!(test.git(["show", ":f"]), numbered(&[38]));
    screen.assert_shows("[ ] M f");
    screen.assert_shows("[x] M f");

    // The last unstaged hunk takes the selection along to the staged file.
    screen.press(KeyCode::Char('s'));
    screen.settle();
    assert_eq!(test.git(["show", ":f"]), numbered(&[2, 38]));
    assert_eq!(screen.app.selected_comparison(), Some(&Comparison::HeadToIndex));
    screen.press(KeyCode::Char('u'));
    screen.settle();
    assert_eq!(test.git(["show", ":f"]), numbered(&[38]));
}

#[test]
fn a_second_press_does_not_stage_an_unseen_hunk() {
    let test = repository_with_two_hunks();
    let mut screen = Screen::open(&test);
    focus_diff(&mut screen);
    screen.press(KeyCode::Char('s'));
    screen.press(KeyCode::Char('s'));
    screen.app.advance();
    screen.press(KeyCode::Char('s'));
    screen.settle();
    assert_eq!(test.git(["show", ":f"]), numbered(&[2]));
    screen.assert_shows("Key ignored");
}

#[test]
fn hunks_of_an_old_commit_cannot_be_staged() {
    let test = TestRepository::with_commit(&[("f", "x\n")]);
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Down);
    screen.settle();
    focus_diff(&mut screen);
    screen.press(KeyCode::Char(' '));
    assert!(!screen.app.is_acting());
}

fn repository_with_two_branches() -> TestRepository {
    let test = TestRepository::with_commit(&[("f", "main\n")]);
    test.git(["switch", "--quiet", "--create", "side"]);
    test.write("f", "side\n");
    test.git(["commit", "--quiet", "--all", "--message=Side work\n\nBecause of reasons"]);
    test.git(["switch", "--quiet", "main"]);
    test
}

#[test]
fn a_search_limits_the_history_until_escape() {
    let test = TestRepository::empty();
    test.import_commits(300);
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Char('/'));
    screen.app.handle_event(&Event::Paste("commit 12\nignored".into()));
    screen.draw();
    screen.assert_shows("Search messages, authors and commit ids");
    screen.press(KeyCode::Enter);
    screen.settle();
    // 12 and 120 to 129; none of them is on the first page.
    screen.assert_shows(" 11 commits ");
    screen.assert_shows("search: commit 12");
    assert!(screen.app.history.graph.rows.is_empty());

    screen.press(KeyCode::Esc);
    screen.settle();
    screen.assert_shows("200+ commits");
    screen.assert_hides("search:");
    assert_eq!(screen.app.history.graph.rows.len(), 200);
}

#[test]
fn an_unusable_search_is_explained() {
    let test = repository_with_two_branches();
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Char('/'));
    screen.type_text(&"x".repeat(300));
    screen.press(KeyCode::Enter);
    screen.settle();
    screen.assert_shows("1 to 200 characters");
}

#[test]
fn all_branches_can_be_shown_with_the_whole_message() {
    let test = repository_with_two_branches();
    let mut screen = Screen::open(&test);
    screen.assert_hides("Side work");
    screen.press(KeyCode::Char('a'));
    screen.settle();
    assert_eq!(screen.app.scope, Scope::AllBranches);
    screen.assert_shows("Side work");
    let commits = &screen.app.history.commits;
    let side = commits.iter().position(|commit| commit.subject == "Side work").unwrap();
    screen.app.select_commit_row(side + 1);
    screen.press(KeyCode::Char('m'));
    screen.settle();
    screen.assert_shows("Because of reasons");
    screen.press(KeyCode::Esc);
    screen.press(KeyCode::Char('a'));
    screen.settle();
    screen.assert_hides("Side work");
}

#[test]
fn a_branch_is_switched_from_the_list() {
    let test = repository_with_two_branches();
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Char('b'));
    screen.draw();
    screen.assert_shows("* main");
    screen.press(KeyCode::Down);
    screen.press(KeyCode::Enter);
    screen.settle();
    screen.assert_shows("Switched branch");
    screen.assert_shows("(side)");
    screen.assert_shows("Side work");
}

#[test]
fn a_refused_switch_shows_the_reason_and_changes_nothing() {
    let test = repository_with_two_branches();
    test.write("f", "not committed\n");
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Char('b'));
    screen.press(KeyCode::Down);
    screen.press(KeyCode::Enter);
    screen.settle();
    screen.assert_shows("would be overwritten");
    assert_eq!(test.git(["status", "--porcelain", "--branch"]), "## main\n M f\n");
}

#[test]
fn escape_does_not_stop_a_switch_halfway() {
    let test = repository_with_two_branches();
    test.install_hook("post-checkout", "touch .git/started; sleep 1");
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Char('b'));
    screen.press(KeyCode::Down);
    screen.press(KeyCode::Enter);
    wait_until("the switch runs", || {
        screen.app.advance();
        test.file(".git/started").exists()
    });
    screen.press(KeyCode::Esc);
    screen.draw();
    screen.assert_shows("cannot be cancelled");
    screen.settle();
    screen.assert_shows("Switched branch");
}

#[test]
fn changes_made_elsewhere_appear_without_a_key() {
    let test = TestRepository::with_commit(&[("f", "one\n")]);
    test.write("f", "two\n");
    let mut screen = Screen::open(&test);
    // The same status with other content.
    test.write("f", "three\n");
    wait_for_screen(&mut screen, "+three");
    test.git(["commit", "--quiet", "--all", "--message=Elsewhere"]);
    wait_for_screen(&mut screen, "Elsewhere");
    test.git(["branch", "fresh"]);
    wait_for_screen(&mut screen, "fresh");
}

#[test]
fn a_failing_refresh_does_not_open_a_window() {
    let test = TestRepository::with_commit(&[("f", "")]);
    let mut screen = Screen::open(&test);
    std::fs::remove_dir_all(test.file(".git")).unwrap();
    wait_for_screen(&mut screen, "not a git repository");
    assert_eq!(screen.app.dialog, Dialog::None);
}

#[test]
fn the_help_lists_every_key() {
    let test = TestRepository::empty();
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Char('?'));
    screen.draw();
    screen.assert_shows("Switch to another local branch");
    // The longest line fits, so no word is broken.
    screen.assert_shows("file:a.rs code:x");
    screen.press(KeyCode::Esc);
    screen.draw();
    screen.assert_hides("Switch to another local branch");
}

#[test]
fn a_directory_that_disappears_is_not_blamed_on_a_missing_program() {
    let test = TestRepository::empty();
    let mut screen = Screen::open(&test);
    drop(test);
    screen.press(KeyCode::Char('r'));
    screen.settle();
    screen.assert_shows("does the repository still exist?");
}
