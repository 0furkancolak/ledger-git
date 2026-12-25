use super::*;
use crate::git::diff::DiffLine;

fn diff() -> Diff {
    let line = |kind, text: &str| DiffLine { kind, text: text.to_owned() };
    let lines = vec![
        line(LineKind::Hunk, "@@ -1,2 +1,2 @@"),
        line(LineKind::Context, " aynı"),
        line(LineKind::Removed, "-eski"),
        line(LineKind::Added, "+yeni"),
    ];
    Diff { lines, marker_width: 1, ..Diff::default() }
}

fn marked(start: usize, end: usize, side: Side) -> LineSelection {
    let mut selection = LineSelection::starting_at(start, side);
    selection.extend_to(end);
    selection
}

#[test]
fn only_the_chosen_column_is_copied() {
    assert_eq!(marked(3, 0, Side::New).text(&diff()), "aynı\nyeni\n");
    assert_eq!(marked(1, 3, Side::Old).text(&diff()), "aynı\neski\n");
    assert_eq!(marked(1, 3, Side::Both).text(&diff()), "aynı\neski\nyeni\n");
}

#[test]
fn unchanged_lines_cannot_be_staged() {
    assert_eq!(marked(0, 3, Side::Both).changed_lines(&diff()), [2, 3]);
    assert_eq!(marked(1, 1, Side::Both).changed_lines(&diff()), [0; 0]);
}

#[test]
fn a_selection_behind_the_end_of_a_new_diff_is_empty() {
    assert_eq!(marked(7, 9, Side::Both).text(&diff()), "");
}
