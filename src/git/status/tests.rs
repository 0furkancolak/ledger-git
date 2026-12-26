use std::path::Path;

use super::*;

const HASHES: &str = "100644 100644 100644 aaaa bbbb";

fn paths(changes: &[FileChange]) -> Vec<&Path> {
    changes.iter().map(|change| change.path.as_path()).collect()
}

#[test]
fn reads_the_branch_and_its_commit() {
    let tree = parse(b"# branch.oid abc\0# branch.head main\0# branch.ab +1 -0\0").unwrap();
    assert_eq!(tree.branch, "main");
    assert_eq!(tree.head.as_deref(), Some("abc"));
    assert_eq!(tree.distance, Some(Distance { ahead: 1, behind: 0 }));
}

#[test]
fn an_empty_repository_has_no_head() {
    let tree = parse(b"# branch.oid (initial)\0# branch.head main\0").unwrap();
    assert_eq!(tree.head, None);
}

#[test]
fn a_file_changed_on_both_sides_is_listed_twice() {
    let tree = parse(format!("1 MD N... {HASHES} a b\nc\0").as_bytes()).unwrap();
    assert_eq!(paths(&tree.staged), [Path::new("a b\nc")]);
    assert_eq!(tree.staged[0].kind, ChangeKind::Modified);
    assert_eq!(paths(&tree.unstaged), [Path::new("a b\nc")]);
    assert_eq!(tree.unstaged[0].kind, ChangeKind::Deleted);
}

#[test]
fn the_original_path_belongs_only_to_the_renamed_side() {
    let tree = parse(format!("2 RM N... {HASHES} R90 new name\0old name\0").as_bytes()).unwrap();
    assert_eq!(tree.staged[0].original_path.as_deref(), Some(Path::new("old name")));
    assert_eq!(tree.unstaged[0].original_path, None);
}

#[test]
fn reads_conflicts_and_untracked_files() {
    let tree = parse("u UU N... 1 2 3 4 a b c çatışma\0? yeni dosya\0! ignored\0".as_bytes()).unwrap();
    assert_eq!(paths(&tree.unstaged), [Path::new("çatışma"), Path::new("yeni dosya")]);
    assert_eq!(tree.unstaged[0].kind, ChangeKind::Conflicted);
    assert_eq!(tree.unstaged[1].kind, ChangeKind::Untracked);
}

#[test]
fn edits_inside_a_submodule_are_told_apart_from_its_new_commits() {
    let records = format!("1 .M S.MU {HASHES} edited\x001 .M SCM. {HASHES} moved\0");
    let tree = parse(records.as_bytes()).unwrap();
    assert_eq!(tree.unstaged[0].kind, ChangeKind::SubmoduleContent);
    assert_eq!(tree.unstaged[1].kind, ChangeKind::Modified);
}

#[test]
fn malformed_records_are_errors() {
    for output in
        ["x", "9 what\0", "1 M. short\0", "1 ?? N... 1 1 1 a b path\0", "2 R. N... 1 1 1 a b R1 new\0"]
    {
        assert!(parse(output.as_bytes()).is_err(), "{output:?} was accepted");
    }
}

#[test]
fn a_conflict_says_what_the_two_sides_did() {
    let known = [
        ("UU", Conflict::BothChanged),
        ("AA", Conflict::BothAdded),
        ("DD", Conflict::BothDeleted),
        ("AU", Conflict::AddedByUs),
        ("UA", Conflict::AddedByThem),
        ("DU", Conflict::DeletedByUs),
        ("UD", Conflict::DeletedByThem),
    ];
    for (letters, conflict) in known {
        let tree = parse(format!("u {letters} N... 1 2 3 4 a b c file\0").as_bytes()).unwrap();
        assert_eq!(tree.unstaged[0].conflict, Some(conflict));
    }
    assert!(parse(b"u MM N... 1 2 3 4 a b c file\0").is_err());
}
