use super::*;

#[test]
fn days_have_a_date_and_a_name() {
    let known = [("1970-01-01", 0), ("1969-12-31", -1), ("2000-02-29", 11_016), ("2026-12-25", 20_812)];
    for (text, number) in known {
        let date = Day(number).date();
        assert_eq!(format!("{:04}-{:02}-{:02}", date.year, date.month, date.day), text);
    }
    assert_eq!(Day(20_812).name(), "Friday, 25 December 2026");
    assert_eq!(Day(20_812).weekday(), 4);
}
