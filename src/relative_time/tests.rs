use super::*;

const NOW: i64 = 1_800_000_000;

fn before(seconds: i64) -> Option<String> {
    relative_time(NOW - seconds, NOW)
}

#[test]
fn the_largest_fitting_unit_is_used() {
    assert_eq!(before(0).as_deref(), Some("just now"));
    assert_eq!(before(MINUTE - 1).as_deref(), Some("just now"));
    assert_eq!(before(MINUTE).as_deref(), Some("1 minute ago"));
    assert_eq!(before(HOUR - 1).as_deref(), Some("59 minutes ago"));
    assert_eq!(before(HOUR).as_deref(), Some("1 hour ago"));
    assert_eq!(before(2 * DAY - 1).as_deref(), Some("1 day ago"));
    assert_eq!(before(LONGEST_AGO - 1).as_deref(), Some("29 days ago"));
}

#[test]
fn old_future_and_absurd_times_are_left_to_the_date() {
    assert_eq!(before(LONGEST_AGO), None);
    assert_eq!(before(-1), None);
    assert_eq!(relative_time(i64::MIN, NOW), None);
    assert_eq!(relative_time(i64::MAX, NOW), None);
}
