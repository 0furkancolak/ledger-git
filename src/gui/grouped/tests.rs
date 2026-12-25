use super::*;

fn rows(rows: GroupedRows) -> Vec<GroupedRow> {
    (0..rows.row_count() + 1).map_while(|row| rows.row_at(row)).collect()
}

#[test]
fn every_group_has_a_title_even_an_empty_one() {
    use GroupedRow::*;
    let titles = [Title(Group::First), Title(Group::Second)];
    assert_eq!(rows(GroupedRows::new(0, 0)), titles);
    assert_eq!(rows(GroupedRows::new(1, 0)), [titles[0], Item(0), titles[1]]);
    assert_eq!(rows(GroupedRows::new(1, 2)), [titles[0], Item(0), titles[1], Item(1), Item(2)]);
}

#[test]
fn every_item_is_found_exactly_once() {
    let rows = rows(GroupedRows::new(3, 2));
    for item in 0..5 {
        assert_eq!(rows.iter().filter(|row| **row == GroupedRow::Item(item)).count(), 1);
    }
}
