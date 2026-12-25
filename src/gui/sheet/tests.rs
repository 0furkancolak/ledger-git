use super::*;

fn sheet(items: &[Item]) -> Sheet {
    let mut sheet = Sheet::new();
    sheet.update(items.to_vec());
    sheet
}

#[test]
fn the_list_always_has_as_many_rows_as_there_are_items() {
    let before = [Item::Uncommitted, Item::Commit(0), Item::Commit(1), Item::PageEnd];
    let mut sheet = sheet(&before);
    assert_eq!(sheet.state.item_count(), 4);
    let opened = [Item::Uncommitted, Item::Commit(0), Item::Details, Item::Commit(1), Item::PageEnd];
    for items in [opened.to_vec(), before.to_vec(), Vec::new(), vec![Item::Note; 3], vec![Item::Note; 5]] {
        sheet.update(items);
        assert_eq!(sheet.state.item_count(), sheet.items.len());
    }
}

#[test]
fn rows_below_an_opened_commit_keep_their_place() {
    let mut sheet = sheet(&[Item::Commit(0), Item::Commit(1), Item::Commit(2)]);
    sheet.state.scroll_to(ListOffset { item_ix: 2, offset_in_item: px(0.0) });
    sheet.update(vec![Item::Commit(0), Item::Details, Item::Commit(1), Item::Commit(2)]);
    assert_eq!(sheet.state.logical_scroll_top().item_ix, 3);
}

fn diff(kinds: &[LineKind]) -> Diff {
    let lines = kinds.iter().map(|kind| crate::git::diff::DiffLine { kind: *kind, text: " x".into() });
    let split_rows = vec![SplitRow::Pair { old: Some(0), new: Some(1) }];
    Diff { lines: lines.collect(), split_rows, marker_width: 1, ..Diff::default() }
}

#[test]
fn a_new_file_never_has_an_empty_column() {
    let both_sides = diff(&[LineKind::Removed, LineKind::Added]);
    assert_eq!(diff_items(&both_sides, DiffLayout::SideBySide), [Item::Pair { old: Some(0), new: Some(1) }]);
    assert_eq!(diff_items(&both_sides, DiffLayout::OneColumn), [Item::Line(0), Item::Line(1)]);
    let new_file = diff(&[LineKind::Added, LineKind::Added]);
    assert_eq!(diff_items(&new_file, DiffLayout::SideBySide), [Item::Line(0), Item::Line(1)]);
}
