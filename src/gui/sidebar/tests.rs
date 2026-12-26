use super::*;
use crate::git::branches::{Branch, Tag};

fn branch(kind: BranchKind) -> Branch {
    Branch { name: "a".to_owned(), kind, tip: "1".to_owned(), is_current: false }
}

#[test]
fn branches_and_tags_have_a_title_only_where_there_are_some() {
    let mut refs = Refs::default();
    assert_eq!(ref_rows(&refs), []);
    refs.branches = vec![branch(BranchKind::Remote), branch(BranchKind::Local)];
    let branches =
        [RefRow::Title("Branches"), RefRow::Branch(1), RefRow::Title("Remote branches"), RefRow::Branch(0)];
    assert_eq!(ref_rows(&refs), branches);
    refs.tags = vec![Tag { name: "v1".to_owned(), target: "1".to_owned() }];
    assert_eq!(ref_rows(&refs)[4..], [RefRow::Title("Tags"), RefRow::Tag(0)]);
}
