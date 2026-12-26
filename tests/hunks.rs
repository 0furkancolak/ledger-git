//! Staging and unstaging single hunks. The work tree must never change.

mod common;

use std::fs;
use std::path::Path;

use common::TestRepository;
use ledger_git::git::diff::{Comparison, Hunk};
use ledger_git::git::{FileChange, GitError, Repository};
use ledger_git::process::CancelToken;

const STAGED: Comparison = Comparison::HeadToIndex;
const UNSTAGED: Comparison = Comparison::IndexToWorkTree;

fn token() -> CancelToken {
    CancelToken::default()
}

/// Lines `1` to `20`, with other text on some of them, so changes far apart become two hunks.
fn numbered(line_ending: &str, replacements: &[(usize, &str)]) -> String {
    (1..=20)
        .map(|number| {
            let replacement = replacements.iter().find(|(line, _)| *line == number);
            replacement.map_or(number.to_string(), |(_, text)| (*text).to_owned()) + line_ending
        })
        .collect()
}

fn change(repository: &Repository, comparison: &Comparison, path: &str) -> FileChange {
    let tree = repository.working_tree(&token()).unwrap();
    let changes = if *comparison == STAGED { tree.staged } else { tree.unstaged };
    changes.into_iter().find(|change| change.path == Path::new(path)).expect("the file is not listed")
}

fn hunks(repository: &Repository, comparison: &Comparison, path: &str) -> Vec<Hunk> {
    repository.diff(comparison, &change(repository, comparison, path), &token()).unwrap().hunks
}

fn stage(repository: &Repository, path: &str, hunk: &Hunk) -> Result<(), GitError> {
    repository.stage_hunk(&change(repository, &UNSTAGED, path), hunk, &token())
}

fn unstage(repository: &Repository, path: &str, hunk: &Hunk) -> Result<(), GitError> {
    repository.unstage_hunk(&change(repository, &STAGED, path), hunk, &token())
}

fn staged_content(test: &TestRepository, path: &str) -> String {
    test.git(["cat-file", "blob", &format!(":{path}")])
}

/// Stages both hunks of a file one by one, second first, and unstages them again.
#[track_caller]
fn assert_hunks_can_be_moved(path: &str, line_ending: &str) {
    let old = numbered(line_ending, &[]);
    let new = numbered(line_ending, &[(2, "İKİ"), (18, "ON SEKİZ")]);
    let test = TestRepository::with_commit(&[(path, &old)]);
    test.write(path, &new);
    let repository = test.open();

    let both = hunks(&repository, &UNSTAGED, path);
    assert_eq!(both.len(), 2);
    stage(&repository, path, &both[1]).unwrap();
    assert_eq!(staged_content(&test, path), numbered(line_ending, &[(18, "ON SEKİZ")]));
    stage(&repository, path, &hunks(&repository, &UNSTAGED, path)[0]).unwrap();
    assert_eq!(staged_content(&test, path), new);

    unstage(&repository, path, &hunks(&repository, &STAGED, path)[0]).unwrap();
    assert_eq!(staged_content(&test, path), numbered(line_ending, &[(18, "ON SEKİZ")]));
    unstage(&repository, path, &hunks(&repository, &STAGED, path)[0]).unwrap();
    assert_eq!(staged_content(&test, path), old);
    assert_eq!(fs::read_to_string(test.file(path)).unwrap(), new);
}

#[test]
fn hunks_are_staged_and_unstaged_one_by_one() {
    assert_hunks_can_be_moved("f", "\n");
}

#[test]
fn windows_line_endings_are_kept() {
    assert_hunks_can_be_moved("f", "\r\n");
}

#[cfg(unix)]
const AWKWARD_NAMES: [&str; 5] =
    ["şarkı sözü.txt", "with \"quotes\" and \\", "tab\tand\nline break", "-", " a/b/ c "];
#[cfg(windows)]
const AWKWARD_NAMES: [&str; 4] = ["şarkı sözü.txt", "with 'quotes' and %PATH%", "-", " a/b/ c"];

#[test]
fn awkward_names_are_no_problem() {
    for path in AWKWARD_NAMES {
        assert_hunks_can_be_moved(path, "\n");
    }
}

#[test]
fn a_missing_line_break_at_the_end_is_added_and_removed() {
    for (old, new) in [("one\ntwo", "one\ntwo\n"), ("one\ntwo\n", "one\ntwo"), ("one\ntwo", "one\nthree")] {
        let test = TestRepository::with_commit(&[("f", old)]);
        test.write("f", new);
        let repository = test.open();
        stage(&repository, "f", &hunks(&repository, &UNSTAGED, "f")[0]).unwrap();
        assert_eq!(staged_content(&test, "f"), new);
        unstage(&repository, "f", &hunks(&repository, &STAGED, "f")[0]).unwrap();
        assert_eq!(staged_content(&test, "f"), old);
    }
}

#[test]
fn trailing_white_space_is_staged_as_it_is() {
    let test = TestRepository::with_commit(&[("f", "one\n")]);
    test.git(["config", "apply.whitespace", "fix"]);
    test.git(["config", "apply.ignoreWhitespace", "change"]);
    test.write("f", "one  \t\n\n\n");
    let repository = test.open();
    stage(&repository, "f", &hunks(&repository, &UNSTAGED, "f")[0]).unwrap();
    assert_eq!(staged_content(&test, "f"), "one  \t\n\n\n");
}

#[test]
fn user_settings_for_diffs_do_not_get_in_the_way() {
    for (name, value) in [("diff.noprefix", "true"), ("diff.mnemonicPrefix", "true"), ("diff.context", "0")] {
        let test = TestRepository::with_commit(&[("f", &numbered("\n", &[]))]);
        test.git(["config", name, value]);
        let new = numbered("\n", &[(2, "two"), (18, "eighteen")]);
        test.write("f", &new);
        let repository = test.open();
        stage(&repository, "f", &hunks(&repository, &UNSTAGED, "f")[1]).unwrap();
        assert_eq!(staged_content(&test, "f"), numbered("\n", &[(18, "eighteen")]), "{name}");
    }
}

#[test]
fn a_hunk_that_changed_in_the_meantime_is_refused() {
    let test = TestRepository::with_commit(&[("f", "one\n")]);
    test.write("f", "two\n");
    let repository = test.open();
    let outdated = hunks(&repository, &UNSTAGED, "f").remove(0);
    test.write("f", "three\n");
    assert!(matches!(stage(&repository, "f", &outdated), Err(GitError::HunkOutdated)));
    assert_eq!(staged_content(&test, "f"), "one\n");
}

#[test]
fn a_file_with_one_indivisible_change_is_handled_as_a_whole() {
    let test = TestRepository::with_commit(&[("deleted", "x\n")]);
    fs::remove_file(test.file("deleted")).unwrap();
    test.write("new", "y\n");
    let repository = test.open();
    for path in ["deleted", "new"] {
        stage(&repository, path, &hunks(&repository, &UNSTAGED, path)[0]).unwrap();
    }
    assert_eq!(test.git(["status", "--porcelain"]), "D  deleted\nA  new\n");
    for path in ["deleted", "new"] {
        unstage(&repository, path, &hunks(&repository, &STAGED, path)[0]).unwrap();
    }
    assert_eq!(test.git(["status", "--porcelain"]), " D deleted\n?? new\n");
    assert!(!test.file("deleted").exists());
}

#[cfg(unix)]
#[test]
fn a_changed_link_is_handled_as_a_whole() {
    use std::os::unix::fs::symlink;

    let test = TestRepository::empty();
    symlink("old", test.file("link")).unwrap();
    test.git(["add", "link"]);
    test.git(["commit", "--quiet", "--message=Link"]);
    fs::remove_file(test.file("link")).unwrap();
    symlink("new", test.file("link")).unwrap();
    let repository = test.open();
    stage(&repository, "link", &hunks(&repository, &UNSTAGED, "link")[0]).unwrap();
    assert_eq!(staged_content(&test, "link"), "new");
}

#[test]
fn unstaging_a_hunk_of_a_renamed_file_keeps_the_rename() {
    let test = TestRepository::with_commit(&[("old", &numbered("\n", &[]))]);
    test.git(["mv", "old", "new"]);
    test.write("new", numbered("\n", &[(2, "two"), (18, "eighteen")]));
    test.git(["add", "new"]);
    let repository = test.open();
    unstage(&repository, "new", &hunks(&repository, &STAGED, "new")[0]).unwrap();
    assert_eq!(staged_content(&test, "new"), numbered("\n", &[(18, "eighteen")]));
    assert_eq!(change(&repository, &STAGED, "new").original_path.as_deref(), Some(Path::new("old")));
}

#[cfg(unix)]
#[test]
fn a_new_file_mode_is_not_staged_with_a_hunk() {
    use std::os::unix::fs::PermissionsExt;
    let test = TestRepository::with_commit(&[("f", "one\n")]);
    test.write("f", "two\n");
    fs::set_permissions(test.file("f"), fs::Permissions::from_mode(0o755)).unwrap();
    let repository = test.open();
    stage(&repository, "f", &hunks(&repository, &UNSTAGED, "f")[0]).unwrap();
    assert!(test.git(["ls-files", "--stage", "f"]).starts_with("100644 "));
    assert_eq!(staged_content(&test, "f"), "two\n");
}

#[test]
fn conflicts_and_old_commits_offer_no_hunks_to_stage() {
    let test = TestRepository::with_commit(&[("f", "base\n")]);
    test.git(["switch", "--quiet", "--create", "side"]);
    test.write("f", "side\n");
    test.git(["commit", "--quiet", "--all", "--message=Side"]);
    test.git(["switch", "--quiet", "main"]);
    test.write("f", "main\n");
    test.git(["commit", "--quiet", "--all", "--message=Main"]);
    test.git_fails(["merge", "side"]);
    assert!(hunks(&test.open(), &UNSTAGED, "f").is_empty());
}
