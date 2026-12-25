//! Stashes, remotes, new branches and tags, blame, comparisons, conflicts and statistics.

mod common;

use std::fs;
use std::path::Path;

use common::TestRepository;
use ledger_git::git::diff::{Comparison, LineKind};
use ledger_git::git::remote::Distance;
use ledger_git::git::{ChangeKind, FileChange, GitError, Repository};
use ledger_git::process::CancelToken;

fn token() -> CancelToken {
    CancelToken::default()
}

fn commit(test: &TestRepository, message: &str) {
    test.git(["add", "--all"]);
    test.git(["commit", "--quiet", "--allow-empty", "--message", message]);
}

fn head(test: &TestRepository) -> String {
    test.git(["rev-parse", "HEAD"]).trim().to_owned()
}

fn paths(files: &[FileChange]) -> Vec<&Path> {
    files.iter().map(|file| file.path.as_path()).collect()
}

fn found(repository: &Repository, query: &str) -> Vec<String> {
    let tips = [repository.working_tree(&token()).unwrap().head.unwrap()];
    let commits = repository.search(query, &tips, &token()).unwrap();
    commits.into_iter().map(|commit| commit.subject).collect()
}

#[test]
fn all_changes_are_stashed_and_brought_back() {
    let test = TestRepository::with_commit(&[("a", "1\n")]);
    test.write("a", "2\n");
    test.write("yeni dosya", "x\n");
    let repository = test.open();
    repository.stash("yarım kalan iş", &token()).unwrap();
    assert_eq!(fs::read_to_string(test.file("a")).unwrap(), "1\n");
    assert!(!test.file("yeni dosya").exists());

    let stashes = repository.stashes(&token()).unwrap();
    let [stash] = stashes.as_slice() else { panic!("{stashes:?}") };
    assert_eq!((stash.name.as_str(), stash.description.as_str()), ("stash@{0}", "On main: yarım kalan iş"));
    assert_eq!(paths(&repository.commit_files(&stash.id, &token()).unwrap()), [Path::new("a")]);
    let untracked = repository.untracked_part(&stash.id, &token()).unwrap().unwrap();
    assert_eq!(paths(&repository.commit_files(&untracked, &token()).unwrap()), [Path::new("yeni dosya")]);

    repository.apply_stash(&stash.id, &token()).unwrap();
    assert_eq!(fs::read_to_string(test.file("a")).unwrap(), "2\n");
    assert_eq!(fs::read_to_string(test.file("yeni dosya")).unwrap(), "x\n");
    assert_eq!(repository.stashes(&token()).unwrap(), stashes);
}

#[test]
fn a_stash_never_overwrites_local_changes() {
    let test = TestRepository::with_commit(&[("a", "1\n")]);
    test.write("a", "2\n");
    let repository = test.open();
    repository.stash("", &token()).unwrap();
    test.write("a", "3\n");
    let stash = &repository.stashes(&token()).unwrap()[0];
    assert!(matches!(repository.apply_stash(&stash.id, &token()), Err(GitError::Rejected(_))));
    assert_eq!(fs::read_to_string(test.file("a")).unwrap(), "3\n");
}

#[test]
fn fetching_finds_new_commits_without_touching_local_branches() {
    let origin = TestRepository::with_commit(&[("a", "1")]);
    let test = TestRepository::empty();
    let repository = test.open();
    assert!(matches!(repository.fetch(&token()), Err(GitError::NoRemote)));

    test.git(["remote", "add", "origin", origin.path().to_str().unwrap()]);
    repository.fetch(&token()).unwrap();
    test.git(["switch", "--quiet", "--track", "origin/main"]);
    commit(&test, "Yerel");
    let before = head(&test);
    commit(&origin, "Uzak 1");
    commit(&origin, "Uzak 2");
    repository.fetch(&token()).unwrap();

    let distance = repository.working_tree(&token()).unwrap().distance;
    assert_eq!(distance, Some(Distance { ahead: 1, behind: 2 }));
    assert_eq!(head(&test), before);
}

#[test]
fn a_failed_fetch_shows_what_git_says() {
    let test = TestRepository::with_commit(&[("a", "1")]);
    test.git(["remote", "add", "origin", "/no/such/repository"]);
    let error = test.open().fetch(&token()).unwrap_err().to_string();
    assert!(error.contains("/no/such/repository"), "{error}");
}

/// Git asks for a password through the program in `core.askPass`.
#[test]
fn fetching_never_asks_for_a_password() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4096];
            let _ = stream.read(&mut request);
            let answer = "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"x\"\r\n\
                          Content-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    let test = TestRepository::with_commit(&[("a", "1")]);
    test.git(["remote", "add", "origin", &format!("http://127.0.0.1:{port}/x.git")]);
    test.git(["config", "http.proxy", ""]);
    let asked = test.file("asked");
    test.write("ask", format!("#!/bin/sh\ntouch '{}'\necho x\n", asked.display()));
    test.git(["config", "core.askPass", test.file("ask").to_str().unwrap()]);
    assert!(matches!(test.open().fetch(&token()), Err(GitError::Rejected(_))));
    assert!(!asked.exists());
}

#[test]
fn a_branch_and_a_tag_start_at_an_old_commit() {
    let test = TestRepository::with_commit(&[("a", "1")]);
    let first = head(&test);
    commit(&test, "Second");
    let repository = test.open();
    repository.create_tag("v1", &first, &token()).unwrap();
    repository.create_branch("yeni/dal", &first, &token()).unwrap();
    assert_eq!(repository.working_tree(&token()).unwrap().branch, "yeni/dal");
    assert_eq!(head(&test), first);
    let refs = repository.refs(&token()).unwrap();
    assert_eq!((refs.tags[0].name.as_str(), refs.tags[0].target.as_str()), ("v1", first.as_str()));

    for name in ["main", "-f", "a b", "--detach"] {
        let result = repository.create_branch(name, &first, &token());
        assert!(matches!(result, Err(GitError::Rejected(_))), "{name}");
    }
    assert!(repository.create_tag("v1", "HEAD", &token()).is_err());
    assert!(repository.create_tag("-d", &first, &token()).is_err());
    assert_eq!(repository.refs(&token()).unwrap().tags, refs.tags);
}

#[test]
fn a_new_branch_never_overwrites_local_changes() {
    let test = TestRepository::with_commit(&[("a", "1")]);
    let first = head(&test);
    test.write("a", "2");
    commit(&test, "Second");
    test.write("a", "3");
    assert!(test.open().create_branch("eski", &first, &token()).is_err());
    assert_eq!(fs::read_to_string(test.file("a")).unwrap(), "3");
    assert_eq!(test.open().working_tree(&token()).unwrap().branch, "main");
}

#[test]
fn every_line_knows_its_commit() {
    let test = TestRepository::with_commit(&[("dosya adı", "bir\niki\n")]);
    let first = head(&test);
    test.write("dosya adı", "bir\nİKİ\n");
    commit(&test, "Büyük harf");
    test.write("dosya adı", "bir\nİKİ\nüç\n");
    let blame = |revision| test.open().blame(Path::new("dosya adı"), revision, &token()).unwrap();
    let now = blame(None);
    let subjects: Vec<_> =
        now.lines.iter().map(|line| now.origins[line.origin].subject.as_str()).take(2).collect();
    assert_eq!(subjects, ["Initial", "Büyük harf"]);
    assert_eq!(now.origins[now.lines[0].origin].author, "Test Kişisi");
    assert!(!now.origins[now.lines[2].origin].is_committed());
    assert_eq!(blame(Some(&first)).lines.len(), 2);
}

#[test]
fn two_commits_are_compared() {
    let test = TestRepository::with_commit(&[("a", "1\n"), ("b", "1\n")]);
    let first = head(&test);
    test.write("a", "2\n");
    commit(&test, "Second");
    test.write("c", "3\n");
    commit(&test, "Third");
    let (repository, last) = (test.open(), head(&test));
    let files = repository.files_between(&first, &last, &token()).unwrap();
    assert_eq!(paths(&files), [Path::new("a"), Path::new("c")]);
    let comparison = Comparison::Between { from: last, to: first };
    let diff = repository.diff(&comparison, &files[0], &token()).unwrap();
    let texts: Vec<_> = diff.lines.iter().map(|line| line.text.as_str()).collect();
    assert!(texts.ends_with(&["-2", "+1"]), "{texts:?}");
}

#[test]
fn a_conflict_is_shown_with_its_markers() {
    let test = TestRepository::with_commit(&[("a", "1\n")]);
    test.git(["switch", "--quiet", "-c", "yan"]);
    test.write("a", "yan\n");
    commit(&test, "Yan");
    test.git(["switch", "--quiet", "main"]);
    test.write("a", "ana\n");
    commit(&test, "Ana");
    test.git_fails(["merge", "yan"]);
    let repository = test.open();
    let change = repository.working_tree(&token()).unwrap().unstaged.remove(0);
    assert_eq!(change.kind, ChangeKind::Conflicted);
    let diff = repository.diff(&Comparison::IndexToWorkTree, &change, &token()).unwrap();
    let markers = diff.lines.iter().filter(|line| line.kind == LineKind::ConflictMarker).count();
    assert_eq!(markers, 3);
    let contents: Vec<_> = (diff.content_start..diff.lines.len()).map(|line| diff.content(line)).collect();
    assert_eq!(contents[1..], ["<<<<<<< HEAD", "ana", "=======", "yan", ">>>>>>> yan"]);
}

#[test]
fn filters_can_be_combined() {
    let test = TestRepository::with_commit(&[("eski ad.txt", "bir\niki\nüç\ndört\n")]);
    test.git(["mv", "eski ad.txt", "yeni ad.txt"]);
    commit(&test, "Yeniden adlandır");
    test.write("başka", "aranan_isim\n");
    test.git(["add", "--all"]);
    let author = "--author=Ada Deneme <ada@example.invalid>";
    test.git(["commit", "--quiet", author, "--date=2020-05-05T12:00:00", "--message=Başka dosya"]);
    let repository = test.open();
    assert_eq!(found(&repository, "file:\"yeni ad.txt\""), ["Yeniden adlandır", "Initial"]);
    assert_eq!(found(&repository, "code:aranan_isim"), ["Başka dosya"]);
    assert_eq!(found(&repository, "author:ada"), ["Başka dosya"]);
    assert_eq!(found(&repository, "başka author:kişisi"), [""; 0]);
    assert_eq!(found(&repository, "since:1d").len(), 3);
    assert_eq!(found(&repository, "until:2001-01-01"), [""; 0]);
    let error = repository.search("since:banana", &[head(&test)], &token()).unwrap_err();
    assert!(error.to_string().contains("banana"));
}

#[test]
fn statistics_cover_the_current_branch() {
    let test = TestRepository::with_commit(&[("a", "1"), ("b", "1")]);
    commit(&test, "Second");
    let statistics = test.open().statistics(&token()).unwrap();
    assert_eq!((statistics.commit_count, statistics.tracked_file_count), (2, 2));
    assert_eq!(statistics.authors, [("Test Kişisi".to_owned(), 2)]);
    assert_eq!(statistics.commits_per_day.values().sum::<usize>(), 2);
    assert_eq!(TestRepository::empty().open().statistics(&token()).unwrap().commit_count, 0);
}
