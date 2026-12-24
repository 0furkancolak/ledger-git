//! Searching commits, reading their messages, listing branches and switching between them.

mod common;

use std::fs;

use common::TestRepository;
use ledger_git::git::branches::BranchKind;
use ledger_git::git::history::PAGE_SIZE;
use ledger_git::git::{GitError, Repository};
use ledger_git::process::CancelToken;

fn token() -> CancelToken {
    CancelToken::default()
}

fn head(repository: &Repository) -> String {
    repository.working_tree(&token()).unwrap().head.unwrap()
}

fn commit(test: &TestRepository, message: &str, author: &str) {
    let author = format!("--author={author} <a@example.invalid>");
    test.git(["commit", "--quiet", "--allow-empty", &format!("--message={message}"), &author]);
}

fn found(repository: &Repository, query: &str) -> Vec<String> {
    let commits = repository.search(query, &[head(repository)], &token()).unwrap();
    commits.into_iter().map(|commit| commit.subject).collect()
}

fn repository_to_search() -> TestRepository {
    let test = TestRepository::empty();
    commit(&test, "Fix the parser", "Ada");
    commit(&test, "Update readme\n\nMentions the PARSER in its body", "Işık Çelik");
    commit(&test, "100% [a-z].* done", "Ada");
    test
}

#[test]
fn a_search_covers_messages_and_authors_without_regard_to_case() {
    let test = repository_to_search();
    let repository = test.open();
    assert_eq!(found(&repository, "parser").len(), 2);
    assert_eq!(found(&repository, "Çelik"), ["Update readme"]);
    assert_eq!(found(&repository, " ada ").len(), 2);
    assert!(found(&repository, "nowhere").is_empty());
}

#[test]
fn a_search_text_is_neither_a_pattern_nor_an_option() {
    let test = repository_to_search();
    let repository = test.open();
    assert_eq!(found(&repository, "[a-z].*"), ["100% [a-z].* done"]);
    assert!(found(&repository, "--all").is_empty());
}

#[test]
fn a_commit_is_found_by_the_start_of_its_id() {
    let test = repository_to_search();
    let repository = test.open();
    let id = head(&repository);
    assert_eq!(found(&repository, &id), ["100% [a-z].* done"]);
    assert_eq!(found(&repository, &id[..8].to_uppercase()), ["100% [a-z].* done"]);
    // The name of a branch is not an id.
    test.git(["branch", "beef"]);
    assert!(found(&repository, "beef").is_empty());
}

#[test]
fn unusable_searches_are_refused() {
    let test = repository_to_search();
    let repository = test.open();
    let tips = [head(&repository)];
    for query in ["  ", "a\nb", &"x".repeat(1000)] {
        assert!(matches!(repository.search(query, &tips, &token()), Err(GitError::UnusableQuery)));
    }
}

#[test]
fn a_message_is_read_completely() {
    let test = TestRepository::empty();
    commit(&test, "Subject\n\nFirst line\n\n  indented\nÜçüncü", "Ada");
    let repository = test.open();
    let message = repository.commit_message(&head(&repository), &token()).unwrap();
    assert_eq!(message, "Subject\n\nFirst line\n\n  indented\nÜçüncü");
}

#[test]
fn history_covers_several_branches_and_knows_parents() {
    let test = TestRepository::with_commit(&[("f", "")]);
    test.git(["switch", "--quiet", "--create", "side"]);
    commit(&test, "Side", "Ada");
    test.git(["switch", "--quiet", "main"]);
    commit(&test, "Main", "Ada");
    let repository = test.open();
    let refs = repository.refs(&token()).unwrap();
    let tips: Vec<_> = refs.branches.iter().map(|branch| branch.tip.clone()).collect();
    let commits = repository.commits(&tips, 0, PAGE_SIZE, &token()).unwrap();
    assert_eq!(commits.len(), 3);
    assert_eq!(commits[0].parents, [commits[2].id.clone()]);
    assert_eq!(commits[1].parents, [commits[2].id.clone()]);
    assert!(commits[2].parents.is_empty());
}

#[test]
fn branches_are_listed_and_can_be_switched() {
    let test = TestRepository::with_commit(&[("f", "main\n")]);
    test.git(["switch", "--quiet", "--create", "özellik/yeni"]);
    test.write("f", "side\n");
    test.git(["commit", "--quiet", "--all", "--message=Side"]);
    test.git(["update-ref", "refs/remotes/origin/far", "HEAD"]);
    let repository = test.open();
    repository.switch("main", &token()).unwrap();
    assert_eq!(fs::read_to_string(test.file("f")).unwrap(), "main\n");

    let refs = repository.refs(&token()).unwrap();
    let local: Vec<_> = refs.local_branches().map(|branch| (&*branch.name, branch.is_current)).collect();
    assert_eq!(local, [("main", true), ("özellik/yeni", false)]);
    let remote = refs.branches.iter().find(|branch| branch.kind == BranchKind::Remote).unwrap();
    assert_eq!(remote.name, "origin/far");
}

#[test]
fn switching_never_overwrites_local_changes() {
    let test = TestRepository::with_commit(&[("f", "main\n")]);
    test.git(["switch", "--quiet", "--create", "side"]);
    test.write("f", "side\n");
    test.git(["commit", "--quiet", "--all", "--message=Side"]);
    test.write("f", "not committed\n");
    let error = test.open().switch("main", &token()).unwrap_err().to_string();
    assert!(error.contains("would be overwritten"), "{error}");
    assert_eq!(fs::read_to_string(test.file("f")).unwrap(), "not committed\n");
    assert_eq!(test.git(["branch", "--show-current"]), "side\n");
}

#[test]
fn switching_creates_no_branch_and_does_not_detach() {
    let test = TestRepository::with_commit(&[("f", "")]);
    test.git(["update-ref", "refs/remotes/origin/far", "HEAD"]);
    test.git(["tag", "v1"]);
    let repository = test.open();
    for name in ["far", "v1", "origin/far", "--detach", "missing"] {
        assert!(repository.switch(name, &token()).is_err(), "{name}");
    }
    assert_eq!(test.git(["branch", "--show-current"]), "main\n");
    assert_eq!(repository.refs(&token()).unwrap().local_branches().count(), 1);
}
