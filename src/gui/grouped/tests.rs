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
fn items_are_found_again() {
    let grouped = GroupedRows::new(3, 2);
    for item in 0..5 {
        assert_eq!(grouped.row_at(grouped.row_of(item)), Some(GroupedRow::Item(item)));
    }
}
