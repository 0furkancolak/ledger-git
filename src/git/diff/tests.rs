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

fn diff(patch: &str) -> Diff {
    Diff::new(classify(patch.as_bytes()), split_hunks(patch.as_bytes()))
}

fn numbers(patch: &str) -> Vec<(Option<usize>, Option<usize>)> {
    diff(patch).numbers.iter().map(|numbers| (numbers.old, numbers.new)).collect()
}

#[test]
fn lines_are_numbered_in_the_old_and_the_new_file() {
    let patch = "--- a/f\n@@ -3,3 +5,3 @@ fn -1 +1\n same\n-old\n+new\n\\ No newline\n@@ -90 +92,0 @@\n-x\n";
    let none = (None, None);
    let expected = [none, none, (Some(3), Some(5)), (Some(4), None), (None, Some(6)), none, none];
    assert_eq!(numbers(patch)[..7], expected);
    assert_eq!(numbers(patch)[7], (Some(90), None));
}

#[test]
fn a_conflict_diff_numbers_only_the_new_file() {
    let patch = "diff --cc f\n@@@ -1,2 -1,2 +1,3 @@@\n +theirs\n- ours\n  both\n";
    let expected = [(None, Some(1)), (None, None), (None, Some(2))];
    assert_eq!(numbers(patch)[2..], expected);
}

#[test]
fn absurd_line_numbers_are_left_out() {
    let patch = format!("@@ -x +{} @@\n a\n b\n", usize::MAX);
    assert_eq!(numbers(&patch)[1..], [(None, Some(usize::MAX)), (None, None)]);
}

#[test]
fn the_content_starts_after_the_headers() {
    let patch = format!("--- a/{}\n+++ b/f\n@@ -1 +1 @@\n-a\n+longest content line\n", "x".repeat(99));
    let shown = diff(&patch);
    assert_eq!((shown.content_start, shown.longest_line, shown.longest_content_line), (2, 0, 4));
    assert_eq!(diff("old mode 100644\nnew mode 100755\n").content_start, 0);
}

#[test]
fn lines_know_their_hunk() {
    let shown = diff("--- a/f\n@@ -1 +1 @@\n-a\n+b\n@@ -9 +9 @@\n-c\n");
    let hunks: Vec<_> = (0..6).map(|line| shown.hunk_at(line)).collect();
    assert_eq!(hunks, [None, Some(0), Some(0), Some(0), Some(1), Some(1)]);
}
