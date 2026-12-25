//! Staging and unstaging single lines. The work tree must never change.

mod common;

use std::fs;
use std::path::Path;

use common::TestRepository;
use ledger_git::git::diff::{Comparison, Diff};
use ledger_git::git::{FileChange, GitError, Repository};
use ledger_git::process::CancelToken;

const PATH: &str = "ödünç listesi.txt";

struct Fixture {
    test: TestRepository,
    repository: Repository,
}

impl Fixture {
    fn new(old: &str, new: &str) -> Self {
        let test = TestRepository::with_commit(&[(PATH, old)]);
        test.write(PATH, new);
        let repository = test.open();
        Self { test, repository }
    }

    fn change(&self, comparison: &Comparison) -> FileChange {
        let tree = self.repository.working_tree(&CancelToken::default()).unwrap();
        let changes = if *comparison == Comparison::HeadToIndex { tree.staged } else { tree.unstaged };
        changes.into_iter().find(|change| change.path == Path::new(PATH)).expect("the file is not listed")
    }

    /// Moves the lines with exactly these texts, which start with `+` or `-`.
    fn move_lines(&self, comparison: Comparison, texts: &[&str]) -> Result<(), GitError> {
        let token = CancelToken::default();
        let change = self.change(&comparison);
        let diff: Diff = self.repository.diff(&comparison, &change, &token).unwrap();
        let is_chosen = |index: &usize| texts.contains(&diff.lines[*index].text.as_str());
        let lines: Vec<usize> = (diff.content_start..diff.lines.len()).filter(is_chosen).collect();
        let hunk = &diff.hunks[diff.hunk_at(lines[0]).unwrap()];
        let positions: Vec<usize> = lines.iter().map(|line| line - hunk.first_line).collect();
        match comparison {
            Comparison::HeadToIndex => self.repository.unstage_lines(&change, hunk, &positions, &token),
            _ => self.repository.stage_lines(&change, hunk, &positions, &token),
        }
    }

    fn stage(&self, texts: &[&str]) -> Result<(), GitError> {
        self.move_lines(Comparison::IndexToWorkTree, texts)
    }

    fn unstage(&self, texts: &[&str]) -> Result<(), GitError> {
        self.move_lines(Comparison::HeadToIndex, texts)
    }

    #[track_caller]
    fn assert_staged(&self, expected: &str) {
        assert_eq!(self.test.git(["cat-file", "blob", &format!(":{PATH}")]), expected);
    }
}

#[test]
fn one_line_after_the_other_is_staged_and_unstaged() {
    let new = "a\nB\nc\nyeni\nd\n";
    let fixture = Fixture::new("a\nb\nc\nd\n", new);
    fixture.stage(&["+yeni"]).unwrap();
    fixture.assert_staged("a\nb\nc\nyeni\nd\n");
    fixture.stage(&["-b", "+B"]).unwrap();
    fixture.assert_staged(new);
    fixture.unstage(&["+yeni"]).unwrap();
    fixture.assert_staged("a\nB\nc\nd\n");
    fixture.unstage(&["-b"]).unwrap();
    fixture.assert_staged("a\nb\nB\nc\nd\n");
    assert_eq!(fs::read_to_string(fixture.test.file(PATH)).unwrap(), new);
}

#[test]
fn line_endings_and_a_missing_last_one_are_kept() {
    let fixture = Fixture::new("a\r\nb\r\nson", "a\r\nx\r\nb\r\nson!");
    fixture.stage(&["+x\\r"]).unwrap();
    fixture.assert_staged("a\r\nx\r\nb\r\nson");
    fixture.stage(&["-son", "+son!"]).unwrap();
    fixture.assert_staged("a\r\nx\r\nb\r\nson!");
}

#[test]
fn half_of_a_change_that_would_join_two_lines_is_refused() {
    let fixture = Fixture::new("son", "son\nek\n");
    assert!(matches!(fixture.stage(&["+ek"]), Err(GitError::NotDivisible)));
    fixture.assert_staged("son");
}

#[test]
fn a_new_file_can_only_be_staged_as_a_whole() {
    let fixture = Fixture::new("a\n", "b\n");
    fixture.test.git(["rm", "--quiet", "--cached", "--force", PATH]);
    fixture.test.git(["commit", "--quiet", "--message=Removed"]);
    assert!(matches!(fixture.stage(&["+b"]), Err(GitError::NotDivisible)));
}

/// Without context, only the line number tells one of these places from the other.
#[test]
fn the_right_one_of_several_equal_places_is_changed() {
    let fixture = Fixture::new("x\nx\nx\nx\nx\nx\n", "yeni\nyeni\nx\nx\nx\nx\nson\nx\nx\n");
    fixture.test.git(["config", "diff.context", "0"]);
    fixture.stage(&["+son"]).unwrap();
    fixture.assert_staged("x\nx\nx\nx\nson\nx\nx\n");
    fixture.stage(&["+yeni"]).unwrap();
    fixture.assert_staged("yeni\nyeni\nx\nx\nx\nx\nson\nx\nx\n");
}
