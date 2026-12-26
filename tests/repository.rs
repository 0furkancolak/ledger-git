//! The git layer against real repositories.

mod common;

use std::fs;
use std::path::Path;
use std::thread;

use common::{TestRepository, is_running, recorded_pid, wait_until};
use ledger_git::git::actions::CommitOutcome;
use ledger_git::git::diff::{Comparison, DiffLine, LineKind};
use ledger_git::git::history::PAGE_SIZE;
use ledger_git::git::status::WorkingTree;
use ledger_git::git::{ChangeKind, FileChange, GitError, Repository};
use ledger_git::process::CancelToken;

#[cfg(unix)]
const AWKWARD_NAMES: [&str; 9] = [
    "with space.txt",
    "with\nnewline.txt",
    "çğış öü 日本.txt",
    "-n",
    "-",
    ":(top)magic",
    "star*.txt",
    "quote\"'$(touch hacked).txt",
    " leading and trailing ",
];
/// Windows refuses line breaks, `:`, `*` and `"` in names, and a space at the end.
#[cfg(windows)]
const AWKWARD_NAMES: [&str; 7] = [
    "with space.txt",
    "çğış öü 日本.txt",
    "-n",
    "-",
    "star[-]other.txt",
    "quote'$(touch hacked)%PATH%.txt",
    " leading",
];

fn token() -> CancelToken {
    CancelToken::default()
}

fn status(repository: &Repository) -> WorkingTree {
    repository.working_tree(&token()).unwrap()
}

fn texts(lines: &[DiffLine], kind: LineKind) -> Vec<&str> {
    lines.iter().filter(|line| line.kind == kind).map(|line| line.text.as_str()).collect()
}

fn find<'a>(changes: &'a [FileChange], path: &str) -> &'a FileChange {
    changes.iter().find(|change| change.path == Path::new(path)).unwrap_or_else(|| panic!("no {path:?}"))
}

#[test]
fn awkward_names_can_be_diffed_staged_unstaged_and_committed() {
    let test = TestRepository::with_commit(&[("start", "")]);
    let repository = test.open();
    for name in AWKWARD_NAMES {
        test.write(name, "content\n");
    }
    // Would be staged too if `star*.txt` or `star[-]other.txt` were a pattern.
    test.write("star-other.txt", "other\n");

    for name in AWKWARD_NAMES {
        let change = find(&status(&repository).unstaged, name).clone();
        let diff = repository.diff(&Comparison::IndexToWorkTree, &change, &token()).unwrap();
        assert_eq!(texts(&diff, LineKind::Added), ["+content"], "{name:?}");

        repository.stage(&change, &token()).unwrap();
        let tree = status(&repository);
        assert_eq!(tree.staged.len(), 1, "{name:?}");
        let diff = repository.diff(&Comparison::HeadToIndex, &tree.staged[0], &token()).unwrap();
        assert_eq!(texts(&diff, LineKind::Added), ["+content"], "{name:?}");
        let has_readable_header = texts(&diff, LineKind::Header)[0].contains("çğış");
        assert_eq!(has_readable_header, name.contains("çğış"));

        repository.unstage(&tree.staged[0], &token()).unwrap();
        assert!(status(&repository).staged.is_empty(), "{name:?}");
        assert_eq!(fs::read(test.file(name)).unwrap(), b"content\n");
        repository.stage(&change, &token()).unwrap();
        repository.commit(name, &token()).unwrap();
    }

    let head = status(&repository).head.unwrap();
    let files = repository.commit_files(&head, &token()).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, Path::new(AWKWARD_NAMES.last().unwrap()));
    assert!(!test.file("hacked").exists());
    assert_eq!(status(&repository).unstaged.len(), 1);
}

#[cfg(target_os = "linux")] // macOS file systems refuse names that are not UTF-8.
#[test]
fn a_name_that_is_not_utf8_can_be_staged() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let test = TestRepository::empty();
    test.write(OsStr::from_bytes(b"caf\xe9"), "x\n");
    let repository = test.open();
    repository.stage(&status(&repository).unstaged[0], &token()).unwrap();
    assert_eq!(status(&repository).staged[0].path.as_os_str().as_bytes(), b"caf\xe9");
}

#[test]
fn an_empty_repository_supports_the_whole_cycle() {
    let test = TestRepository::empty();
    let repository = test.open();
    assert_eq!(status(&repository), WorkingTree { branch: "main".into(), ..WorkingTree::default() });

    test.write("first", "one\n");
    repository.stage(&status(&repository).unstaged[0], &token()).unwrap();
    // Unstaging must also work when the file no longer matches what was staged.
    test.write("first", "two\n");
    repository.unstage(&status(&repository).staged[0], &token()).unwrap();
    assert!(status(&repository).staged.is_empty());
    assert_eq!(fs::read(test.file("first")).unwrap(), b"two\n");

    repository.stage(&status(&repository).unstaged[0], &token()).unwrap();
    repository.commit("İlk commit\n\n# not a comment\n", &token()).unwrap();
    let commits = repository.commits(&[status(&repository).head.unwrap()], 0, PAGE_SIZE, &token()).unwrap();
    assert_eq!(commits[0].subject, "İlk commit");
    assert_eq!(commits[0].author, "Test Kişisi");
    assert_eq!(test.git(["log", "--format=%b"]).trim(), "# not a comment");

    let change = &repository.commit_files(&commits[0].id, &token()).unwrap()[0];
    let comparison = Comparison::Commit { id: commits[0].id.clone() };
    let diff = repository.diff(&comparison, change, &token()).unwrap();
    assert_eq!(texts(&diff, LineKind::Added), ["+two"]);
}

#[test]
fn deletions_and_renames_are_staged_and_unstaged_as_a_whole() {
    let content = "a\nb\nc\nd\ne\n";
    let test = TestRepository::with_commit(&[("old name", content), ("gone", "x\n")]);
    let repository = test.open();
    fs::remove_file(test.file("gone")).unwrap();
    let deletion = status(&repository).unstaged[0].clone();
    assert_eq!(deletion.kind, ChangeKind::Deleted);
    repository.stage(&deletion, &token()).unwrap();
    repository.unstage(&status(&repository).staged[0], &token()).unwrap();
    assert_eq!(status(&repository).unstaged, [deletion]);

    test.git(["mv", "old name", "new name"]);
    let rename = status(&repository).staged[0].clone();
    assert_eq!(rename.kind, ChangeKind::Renamed);
    let diff = repository.diff(&Comparison::HeadToIndex, &rename, &token()).unwrap();
    assert!(texts(&diff, LineKind::Header).contains(&"rename from old name"));
    repository.unstage(&rename, &token()).unwrap();
    assert!(status(&repository).staged.is_empty());
    assert!(test.file("new name").exists());
}

#[test]
fn unstaging_a_copy_leaves_its_original_staged() {
    let content = "a\nb\nc\nd\ne\nf\ng\nh\n";
    let test = TestRepository::with_commit(&[("original", content)]);
    test.git(["config", "status.renames", "copies"]);
    test.write("copy", content);
    test.write("original", format!("{content}more\n"));
    test.git(["add", "--all"]);
    let repository = test.open();
    let copy = find(&status(&repository).staged, "copy").clone();
    assert_eq!(copy.kind, ChangeKind::Copied);
    repository.unstage(&copy, &token()).unwrap();
    assert_eq!(status(&repository).staged.len(), 1);
    assert_eq!(status(&repository).staged[0].path, Path::new("original"));
}

#[test]
fn a_merge_shows_what_it_brought_in() {
    let test = TestRepository::with_commit(&[("base", "base\n")]);
    test.git(["checkout", "--quiet", "-b", "side"]);
    test.write("from side", "side\n");
    test.git(["add", "--all"]);
    test.git(["commit", "--quiet", "--message=Side"]);
    test.git(["checkout", "--quiet", "main"]);
    test.git(["merge", "--quiet", "--no-ff", "--message=Merge", "side"]);
    let repository = test.open();
    let head = status(&repository).head.unwrap();
    let files = repository.commit_files(&head, &token()).unwrap();
    assert_eq!(files.len(), 1);
    let diff = repository.diff(&Comparison::Commit { id: head }, &files[0], &token()).unwrap();
    assert_eq!(texts(&diff, LineKind::Added), ["+side"]);
}

#[test]
fn a_conflict_is_listed_and_cannot_be_committed() {
    let test = TestRepository::with_commit(&[("f", "base\n")]);
    test.git(["checkout", "--quiet", "-b", "side"]);
    test.write("f", "side\n");
    test.git(["commit", "--quiet", "--all", "--message=Side"]);
    test.git(["checkout", "--quiet", "main"]);
    test.write("f", "main\n");
    test.git(["commit", "--quiet", "--all", "--message=Main"]);
    let merge = std::process::Command::new("git").current_dir(test.path()).args(["merge", "side"]).output();
    assert!(!merge.unwrap().status.success());

    let repository = test.open();
    let conflict = status(&repository).unstaged[0].clone();
    assert_eq!(conflict.kind, ChangeKind::Conflicted);
    let diff = repository.diff(&Comparison::IndexToWorkTree, &conflict, &token()).unwrap();
    assert!(diff.iter().any(|line| line.kind == LineKind::Hunk));
    assert!(matches!(repository.commit("Merge", &token()), Err(GitError::Rejected(_))));
}

#[test]
fn unusual_untracked_files_have_a_readable_diff() {
    let test = TestRepository::empty();
    fs::create_dir(test.file("empty directory")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("empty directory", test.file("link")).unwrap();
    test.write("binary", b"\0\x01\x02");
    test.write("empty", "");
    test.write("large", "0123456789\n".repeat(500_000));
    fs::create_dir(test.file("nested")).unwrap();
    test.git(["init", "--quiet", "nested"]);

    let repository = test.open();
    let unstaged = status(&repository).unstaged;
    let diff_of =
        |name: &str| repository.diff(&Comparison::IndexToWorkTree, find(&unstaged, name), &token()).unwrap();
    #[cfg(unix)]
    assert_eq!(diff_of("link")[0].text, "Symbolic link to empty directory");
    assert_eq!(diff_of("nested/")[0].text, "Another git repository");
    assert!(diff_of("binary").iter().any(|line| line.text.starts_with("Binary files")));
    assert!(diff_of("empty").iter().any(|line| line.text.starts_with("new file")));
    assert_eq!(diff_of("large").last().unwrap().text, "The rest of this diff is not shown");
}

#[test]
fn user_settings_do_not_break_parsing() {
    let test = TestRepository::with_commit(&[("dir/f", "old\n")]);
    for (name, value) in [
        ("color.ui", "always"),
        ("diff.external", "false"),
        ("diff.noprefix", "true"),
        ("log.showSignature", "true"),
        ("status.showUntrackedFiles", "no"),
        ("status.relativePaths", "true"),
    ] {
        test.git(["config", name, value]);
    }
    test.write("dir/f", "new\n");
    test.write("dir/untracked", "x\n");
    // Opening a subdirectory works on the whole repository.
    let repository = Repository::discover(&test.file("dir")).unwrap();
    let tree = status(&repository);
    let change = find(&tree.unstaged, "dir/f");
    find(&tree.unstaged, "dir/untracked");
    let diff = repository.diff(&Comparison::IndexToWorkTree, change, &token()).unwrap();
    assert_eq!(texts(&diff, LineKind::Removed), ["-old"]);
    assert_eq!(texts(&diff, LineKind::Added), ["+new"]);
    assert_eq!(
        repository.commits(&[tree.head.unwrap()], 0, PAGE_SIZE, &token()).unwrap()[0].subject,
        "Initial"
    );
}

#[test]
fn history_pages_join_without_gaps() {
    let test = TestRepository::empty();
    test.import_commits(PAGE_SIZE + 5);
    let repository = test.open();
    let head = status(&repository).head.unwrap();
    let tips = [head];
    let first = repository.commits(&tips, 0, PAGE_SIZE, &token()).unwrap();
    let second = repository.commits(&tips, PAGE_SIZE, PAGE_SIZE, &token()).unwrap();
    assert_eq!((first.len(), second.len()), (PAGE_SIZE, 5));
    assert_eq!(first[PAGE_SIZE - 1].subject, "Commit 6");
    assert_eq!(second[0].subject, "Commit 5");
}

#[test]
fn hooks_run_with_their_own_path_patterns_and_can_reject() {
    let test = TestRepository::with_commit(&[("a.txt", "")]);
    test.install_hook("pre-commit", "git ls-files '*.txt' > .git/seen; echo 'kural ihlali' >&2; exit 1");
    test.write("b.txt", "");
    let repository = test.open();
    repository.stage(&status(&repository).unstaged[0], &token()).unwrap();
    let error = repository.commit("Message", &token()).unwrap_err();
    assert_eq!(error.to_string(), "kural ihlali");
    assert_eq!(fs::read_to_string(test.file(".git/seen")).unwrap(), "a.txt\nb.txt\n");
    assert_eq!(test.commit_count(), 1);
}

#[test]
fn a_cancelled_commit_leaves_no_process_lock_or_commit() {
    let test = TestRepository::with_commit(&[("f", "")]);
    test.install_hook("pre-commit", "sleep 300 & echo $! > .git/pid; wait");
    test.write("f", "changed\n");
    let repository = test.open();
    repository.stage(&status(&repository).unstaged[0], &token()).unwrap();

    let pid_file = test.file(".git/pid");
    let cancel = token();
    thread::scope(|scope| {
        let commit = scope.spawn(|| repository.commit("Message", &cancel));
        wait_until("the hook runs", || recorded_pid(&pid_file).is_some());
        cancel.cancel();
        assert!(commit.join().unwrap().unwrap_err().is_cancellation());
    });
    let pid = recorded_pid(&pid_file).unwrap();
    wait_until("the hook is gone", || !is_running(&pid));
    assert!(!test.file(".git/index.lock").exists());
    assert_eq!(test.commit_count(), 1);
    assert_eq!(status(&repository).staged.len(), 1);
}

#[test]
fn unusable_messages_are_refused() {
    let repository = TestRepository::empty();
    let repository = repository.open();
    assert!(matches!(repository.commit(" \n\t", &token()), Err(GitError::EmptyMessage)));
    assert!(matches!(repository.commit(&"a".repeat(65 * 1024), &token()), Err(GitError::MessageTooLong)));
}

#[test]
fn places_that_are_not_a_work_tree_are_refused() {
    let directory = tempfile::tempdir().unwrap();
    assert!(matches!(Repository::discover(directory.path()), Err(GitError::Rejected(_))));
    assert!(matches!(Repository::discover(&directory.path().join("missing")), Err(GitError::Rejected(_))));
}

#[test]
fn a_locked_index_is_reported() {
    let test = TestRepository::empty();
    test.write("f", "");
    test.write(".git/index.lock", "");
    let repository = test.open();
    let change = status(&repository).unstaged[0].clone();
    let error = repository.stage(&change, &token()).unwrap_err();
    assert!(error.to_string().contains("index.lock"));
    assert!(test.file(".git/index.lock").exists());
}

/// The tracked file `a` was replaced by a directory with two new files.
fn repository_with_a_file_turned_directory() -> TestRepository {
    let test = TestRepository::with_commit(&[("a", "old\n")]);
    fs::remove_file(test.file("a")).unwrap();
    test.write("a/x", "x\n");
    test.write("a/y", "y\n");
    test
}

fn paths(changes: &[FileChange]) -> Vec<&str> {
    changes.iter().map(|change| change.path.to_str().unwrap()).collect()
}

#[test]
fn a_file_turned_directory_is_staged_and_unstaged_one_entry_at_a_time() {
    let test = repository_with_a_file_turned_directory();
    let repository = test.open();
    repository.stage(find(&status(&repository).unstaged, "a"), &token()).unwrap();
    let tree = status(&repository);
    assert_eq!((paths(&tree.staged), paths(&tree.unstaged)), (vec!["a"], vec!["a/x", "a/y"]));

    repository.stage(find(&tree.unstaged, "a/x"), &token()).unwrap();
    let tree = status(&repository);
    assert_eq!((paths(&tree.staged), paths(&tree.unstaged)), (vec!["a", "a/x"], vec!["a/y"]));

    // The index cannot hold both `a` and `a/x`, so nothing may change.
    assert!(repository.unstage(find(&tree.staged, "a"), &token()).is_err());
    assert_eq!(status(&repository), tree);
    repository.unstage(find(&tree.staged, "a/x"), &token()).unwrap();
    repository.unstage(find(&status(&repository).staged, "a"), &token()).unwrap();
    assert!(status(&repository).staged.is_empty());
}

#[test]
fn staging_below_a_tracked_file_does_not_remove_that_file() {
    let test = repository_with_a_file_turned_directory();
    let repository = test.open();
    let tree = status(&repository);
    assert!(repository.stage(find(&tree.unstaged, "a/x"), &token()).is_err());
    assert_eq!(status(&repository), tree);
}

#[test]
fn the_diff_of_a_file_turned_directory_shows_only_that_file() {
    let test = repository_with_a_file_turned_directory();
    test.git(["add", "--all"]);
    let repository = test.open();
    let staged = status(&repository).staged;
    let diff = repository.diff(&Comparison::HeadToIndex, find(&staged, "a"), &token()).unwrap();
    assert_eq!((texts(&diff, LineKind::Removed), texts(&diff, LineKind::Added)), (vec!["-old"], vec![]));

    test.git(["commit", "--quiet", "--message=Directory"]);
    let id = status(&repository).head.unwrap();
    let files = repository.commit_files(&id, &token()).unwrap();
    let diff = repository.diff(&Comparison::Commit { id }, find(&files, "a"), &token()).unwrap();
    assert_eq!((texts(&diff, LineKind::Removed), texts(&diff, LineKind::Added)), (vec!["-old"], vec![]));
}

#[test]
fn a_rename_into_a_directory_of_the_same_name_shows_only_that_file() {
    let content = "a\nb\nc\nd\ne\n";
    let test = TestRepository::with_commit(&[("a", content)]);
    fs::remove_file(test.file("a")).unwrap();
    test.write("a/moved", content);
    test.write("a/other", "other\n");
    test.git(["add", "--all"]);
    let repository = test.open();
    let staged = status(&repository).staged;
    let rename = find(&staged, "a/moved");
    assert_eq!(rename.kind, ChangeKind::Renamed);
    let diff = repository.diff(&Comparison::HeadToIndex, rename, &token()).unwrap();
    assert_eq!(texts(&diff, LineKind::Added), ["+a", "+b", "+c", "+d", "+e"]);
}

#[test]
fn submodules_are_staged_by_commit_only() {
    let test = TestRepository::with_commit(&[("f", "")]);
    fs::create_dir(test.file("sub[1]")).unwrap();
    test.git(["init", "--quiet", "sub[1]"]);
    let commit_inside = |message: &str| {
        let identity =
            ["-c", "user.name=A", "-c", "user.email=a@example.invalid", "-c", "commit.gpgsign=false"];
        let commit = ["commit", "--quiet", "--all", "--allow-empty", "--message", message];
        test.git(["-C", "sub[1]"].into_iter().chain(identity).chain(commit));
    };
    test.write("sub[1]/inner", "one\n");
    test.git(["-C", "sub[1]", "add", "inner"]);
    commit_inside("One");
    let repository = test.open();
    repository.stage(find(&status(&repository).unstaged, "sub[1]/"), &token()).unwrap();
    assert_eq!(paths(&status(&repository).staged), ["sub[1]"]);
    repository.commit("Add submodule", &token()).unwrap();

    test.write("sub[1]/inner", "two\n");
    let tree = status(&repository);
    let edited = find(&tree.unstaged, "sub[1]");
    assert_eq!(edited.kind, ChangeKind::SubmoduleContent);
    assert!(matches!(repository.stage(edited, &token()), Err(GitError::SubmoduleContent)));

    commit_inside("Two");
    let tree = status(&repository);
    let moved = find(&tree.unstaged, "sub[1]");
    let diff = repository.diff(&Comparison::IndexToWorkTree, moved, &token()).unwrap();
    assert!(texts(&diff, LineKind::Added)[0].starts_with("+Subproject commit"));
    repository.stage(moved, &token()).unwrap();
    assert_eq!(paths(&status(&repository).staged), ["sub[1]"]);
}

#[test]
fn a_commit_that_exists_is_not_reported_as_cancelled() {
    let test = TestRepository::with_commit(&[("f", "")]);
    test.install_hook("post-commit", "echo $$ > .git/pid; sleep 300");
    test.write("f", "changed\n");
    test.git(["add", "f"]);
    let repository = test.open();
    let cancel = token();
    let outcome = thread::scope(|scope| {
        let commit = scope.spawn(|| repository.commit("Message", &cancel));
        wait_until("the hook runs", || recorded_pid(&test.file(".git/pid")).is_some());
        cancel.cancel();
        commit.join().unwrap().unwrap()
    });
    assert_eq!(outcome, CommitOutcome::HooksInterrupted);
    assert_eq!(test.commit_count(), 2);
}

#[test]
fn looking_around_neither_writes_nor_runs_configured_programs() {
    let test = TestRepository::with_commit(&[("f", "one\n"), (".gitattributes", "f diff=tc\n")]);
    test.install_hook("spy", "touch .git/ran; cat \"$1\" 2>/dev/null");
    let spy = test.file(".git/hooks/spy");
    let spy = spy.to_str().unwrap();
    test.write("f", "two\n");
    test.git(["commit", "--quiet", "--all", "--message=Two"]);
    for (name, value) in
        [("diff.tc.textconv", spy), ("diff.tc.cachetextconv", "true"), ("core.fsmonitor", spy)]
    {
        test.git(["config", name, value]);
    }
    let repository = test.open();
    let id = status(&repository).head.unwrap();
    let files = repository.commit_files(&id, &token()).unwrap();
    repository.diff(&Comparison::Commit { id }, &files[0], &token()).unwrap();
    test.write("f", "three\n");
    let tree = status(&repository);
    repository.diff(&Comparison::IndexToWorkTree, &tree.unstaged[0], &token()).unwrap();
    assert!(!test.file(".git/ran").exists());
    assert!(!test.file(".git/refs/notes").exists());
}

#[test]
fn a_missing_git_is_explained() {
    let missing = std::process::Command::new("/nowhere/git").spawn().unwrap_err();
    let error = GitError::from(ledger_git::process::ProcessError::Io(missing));
    assert!(error.to_string().contains("is it installed"));
}
