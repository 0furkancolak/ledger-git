use super::*;

fn diff_rows(rows: &[DiffRow]) -> DiffRows {
    let mut diff_rows = DiffRows::new();
    diff_rows.update(rows.to_vec());
    diff_rows
}

fn lines(count: usize) -> Vec<DiffRow> {
    (0..count).map(DiffRow::Line).collect()
}

#[test]
fn the_list_always_has_as_many_rows_as_there_are_lines() {
    let mut diff_rows = diff_rows(&lines(4));
    assert_eq!(diff_rows.state.item_count(), 4);
    for rows in [lines(6), lines(4), Vec::new(), vec![DiffRow::Line(1); 3], vec![DiffRow::Line(1); 5]] {
        diff_rows.update(rows);
        assert_eq!(diff_rows.state.item_count(), diff_rows.rows.len());
    }
}

#[test]
fn rows_below_a_new_one_keep_their_place() {
    let mut diff_rows = diff_rows(&lines(3));
    diff_rows.state.scroll_to(ListOffset { item_ix: 2, offset_in_item: px(0.0) });
    let new = DiffRow::Pair { old: None, new: Some(9) };
    diff_rows.update(vec![DiffRow::Line(0), new, DiffRow::Line(1), DiffRow::Line(2)]);
    assert_eq!(diff_rows.state.logical_scroll_top().item_ix, 3);
}

#[test]
fn a_new_diff_is_shown_from_its_start() {
    let mut diff_rows = diff_rows(&[]);
    diff_rows.scroll_to_start();
    diff_rows.update(lines(50));
    assert_eq!(diff_rows.state.logical_scroll_top().item_ix, 0);
}

fn diff(kinds: &[LineKind]) -> Diff {
    let lines = kinds.iter().map(|kind| crate::git::diff::DiffLine { kind: *kind, text: " x".into() });
    let split_rows = vec![SplitRow::Pair { old: Some(0), new: Some(1) }];
    Diff { lines: lines.collect(), split_rows, marker_width: 1, ..Diff::default() }
}

#[test]
fn a_new_file_never_has_an_empty_column() {
    let both_sides = Some(diff(&[LineKind::Removed, LineKind::Added]));
    let pair = DiffRow::Pair { old: Some(0), new: Some(1) };
    assert_eq!(rows_of(both_sides.as_ref(), DiffLayout::SideBySide), [pair]);
    assert_eq!(rows_of(both_sides.as_ref(), DiffLayout::OneColumn), lines(2));
    let new_file = Some(diff(&[LineKind::Added, LineKind::Added]));
    assert_eq!(rows_of(new_file.as_ref(), DiffLayout::SideBySide), lines(2));
}
