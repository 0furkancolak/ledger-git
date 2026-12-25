use super::*;

fn labels(decoration: &str) -> Vec<(RefKind, String)> {
    let labels = ref_labels(decoration, |name| name.starts_with("origin/"));
    labels.into_iter().map(|label| (label.kind, label.name)).collect()
}

#[test]
fn each_kind_of_ref_is_recognised() {
    let expected = [
        (RefKind::Current, "main".to_owned()),
        (RefKind::Tag, "v1,beta".to_owned()),
        (RefKind::RemoteBranch, "origin/main".to_owned()),
        (RefKind::Branch, "özellik/arama".to_owned()),
    ];
    assert_eq!(labels("HEAD -> main, tag: v1,beta, origin/main, özellik/arama"), expected);
}

#[test]
fn a_commit_without_refs_has_no_labels() {
    assert_eq!(labels(""), []);
    assert_eq!(labels("HEAD"), [(RefKind::Current, "HEAD".to_owned())]);
}
