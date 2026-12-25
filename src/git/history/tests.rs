use std::path::Path;

use super::*;

#[test]
fn splits_commits_into_fields() {
    let commits = parse_commits(
        b"id1\0i1\0id2 id3\0Ada\0today\x001800000000\0HEAD -> main\0First\0id2\0i2\0\0Can\0now\0\0\0\0",
    )
    .unwrap();
    assert_eq!(commits.len(), 2);
    assert_eq!(commits[0].refs, "HEAD -> main");
    assert_eq!(commits[0].parents, ["id2", "id3"]);
    assert!(commits[1].parents.is_empty());
    assert_eq!(commits[1].author, "Can");
    assert_eq!(commits[1].subject, "");
}

#[test]
fn an_incomplete_commit_is_an_error() {
    assert!(parse_commits(b"id\0short\0author\0").is_err());
}

#[test]
fn a_rename_names_the_original_first() {
    let files = parse_files("M\0a\nb\0R087\0eski ad\0yeni ad\0".as_bytes()).unwrap();
    assert_eq!(files[0].path, Path::new("a\nb"));
    assert_eq!(files[1].path, Path::new("yeni ad"));
    assert_eq!(files[1].original_path.as_deref(), Some(Path::new("eski ad")));
}

#[test]
fn malformed_file_lists_are_errors() {
    for output in ["Z\0a\0", "M\0", "R100\0only one\0", "\0"] {
        assert!(parse_files(output.as_bytes()).is_err(), "{output:?} was accepted");
    }
}
