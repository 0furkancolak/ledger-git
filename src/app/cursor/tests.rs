use super::*;

#[test]
fn the_selection_stays_inside_the_list() {
    let mut cursor = Cursor::default();
    cursor.move_by(Movement::Up, 3);
    assert_eq!(cursor.selected(), 0);
    cursor.move_by(Movement::Last, 3);
    cursor.move_by(Movement::Down, 3);
    assert_eq!(cursor.selected(), 2);
    cursor.move_by(Movement::Down, 0);
    assert_eq!(cursor.selected(), 0);
}

#[test]
fn the_view_follows_the_selection() {
    let mut cursor = Cursor::default();
    assert_eq!(cursor.visible_rows(3, 10), 0..3);
    cursor.move_by(Movement::PageDown, 10);
    assert_eq!(cursor.visible_rows(3, 10), 1..4);
    cursor.move_by(Movement::Last, 10);
    assert_eq!(cursor.visible_rows(3, 10), 7..10);
    cursor.move_by(Movement::Up, 10);
    assert_eq!(cursor.visible_rows(3, 10), 7..10);
    cursor.move_by(Movement::First, 10);
    assert_eq!(cursor.visible_rows(3, 10), 0..3);
}

#[test]
fn a_view_without_height_or_rows_is_empty() {
    let mut cursor = Cursor::default();
    assert!(cursor.visible_rows(0, 10).is_empty());
    assert!(cursor.visible_rows(5, 0).is_empty());
}

#[test]
fn scrolling_stops_when_the_last_row_is_visible() {
    let mut scroll = Scroll::default();
    scroll.visible_rows(4, 10);
    scroll.move_by(Movement::Last, 10);
    assert_eq!(scroll.visible_rows(4, 10), 6..10);
    assert_eq!(scroll.visible_rows(20, 10), 0..10);
}
