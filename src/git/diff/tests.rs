use super::*;

fn kinds(patch: &str) -> Vec<LineKind> {
    classify(patch.as_bytes()).into_iter().map(|line| line.kind).collect()
}

#[test]
fn classifies_each_kind_of_line() {
    use LineKind::*;
    let patch =
        "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1,2 @@ fn\n same\n-old\n+new\n\\ No newline\n";
    assert_eq!(kinds(patch), [Header, Header, Header, Hunk, Context, Removed, Added, Note]);
}

#[test]
fn content_that_looks_like_a_header_stays_content() {
    use LineKind::*;
    let patch = "--- a/f\n+++ b/f\n@@ -1 +1 @@\n--- old\n+++ new\ndiff --git a/g b/g\n--- a/g\n";
    assert_eq!(kinds(patch), [Header, Header, Hunk, Removed, Added, Header, Header]);
}

#[test]
fn a_conflict_diff_has_two_marker_columns() {
    use LineKind::*;
    assert_eq!(
        kinds("diff --cc f\n@@@ -1,1 -1,1 +1,3 @@@\n +theirs\n- ours\n  -context\n"),
        [Header, Hunk, Added, Removed, Context]
    );
}

#[test]
fn control_characters_are_escaped() {
    let lines = classify(b"@@ -0,0 +1 @@\n+a\x1b[2Jb\r\n");
    assert_eq!(lines[1].text, "+a\\u{1b}[2Jb\\r");
}

#[test]
fn hunks_keep_their_original_bytes() {
    let patch = b"diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1 +1 @@\n-a\xff\r\n+b\n@@ -9 +9,2 @@\n c\n+d\n\\ No newline\n";
    let hunks = split_hunks(patch);
    assert_eq!(hunks.len(), 2);
    assert_eq!((hunks[0].first_line, hunks[0].line_count), (3, 3));
    assert_eq!(hunks[0].patch(), b"@@ -1 +1 @@\n-a\xff\r\n+b\n");
    assert_eq!((hunks[1].first_line, hunks[1].line_count), (6, 4));
}

#[test]
fn a_conflict_has_no_hunks_to_stage() {
    assert!(split_hunks(b"diff --cc f\n@@@ -1,1 -1,1 +1,3 @@@\n +theirs\n- ours\n").is_empty());
}
