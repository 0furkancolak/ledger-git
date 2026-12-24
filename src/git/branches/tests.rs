use super::*;

#[test]
fn reads_local_and_remote_branches_but_no_tags_or_aliases() {
    let listing = "refs/heads/çalışma\0a1\0*\0\n\
                   refs/remotes/origin/HEAD\0b2\0 \0refs/remotes/origin/main\n\
                   refs/remotes/origin/main\0b2\0 \0\n\
                   refs/tags/v1\0c3\0 \0\n";
    let refs = parse(listing.into()).unwrap();
    let names: Vec<_> = refs.branches.iter().map(|branch| (branch.kind, branch.name.as_str())).collect();
    assert_eq!(names, [(BranchKind::Local, "çalışma"), (BranchKind::Remote, "origin/main")]);
    assert!(refs.branches[0].is_current);
    assert!(!refs.branches[1].is_current);
}

#[test]
fn a_moved_tag_makes_the_listing_differ() {
    let before = parse(b"refs/tags/v1\0a\0 \0\n".to_vec()).unwrap();
    let after = parse(b"refs/tags/v1\0b\0 \0\n".to_vec()).unwrap();
    assert_ne!(before, after);
}

#[test]
fn an_incomplete_record_is_an_error() {
    assert!(parse(b"refs/heads/main\0abc\n".to_vec()).is_err());
}
