use super::SplitRow::{Pair, Whole};
use super::*;

fn rows(kinds: &[LineKind]) -> Vec<SplitRow> {
    let lines: Vec<_> = kinds.iter().map(|kind| DiffLine { kind: *kind, text: String::new() }).collect();
    side_by_side(&lines, 0)
}

#[test]
fn replaced_lines_are_next_to_each_other() {
    use LineKind::{Added, Context, Hunk, Removed};
    let expected = [
        Whole(0),
        Pair { old: Some(1), new: Some(1) },
        Pair { old: Some(2), new: Some(4) },
        Pair { old: Some(3), new: None },
        Pair { old: Some(5), new: Some(5) },
        Pair { old: None, new: Some(6) },
    ];
    assert_eq!(rows(&[Hunk, Context, Removed, Removed, Added, Context, Added]), expected);
}

#[test]
fn a_missing_line_break_does_not_separate_the_sides() {
    use LineKind::{Added, Note, Removed};
    assert_eq!(rows(&[Removed, Note, Added]), [Pair { old: Some(0), new: Some(2) }, Whole(1)]);
}
