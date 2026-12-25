use super::*;

#[test]
fn dates_and_days_belong_together() {
    let known = [("1970-01-01", 0), ("1969-12-31", -1), ("2000-02-29", 11_016), ("2026-12-25", 20_812)];
    for (text, number) in known {
        let day = Day::parse(text).unwrap();
        assert_eq!(day, Day(number), "{text}");
        let date = day.date();
        assert_eq!(format!("{:04}-{:02}-{:02}", date.year, date.month, date.day), text);
    }
    for text in ["", "2026-13-01", "abc", "2026-01-3é"] {
        assert_eq!(Day::parse(text), None, "{text}");
    }
}

#[test]
fn days_have_names() {
    let today = Day::parse("2026-12-25").unwrap();
    assert_eq!(today.name(Some(today)), "Today");
    assert_eq!(Day(today.0 - 1).name(Some(today)), "Yesterday");
    assert_eq!(today.name(None), "Friday, 25 December 2026");
    assert_eq!(today.weekday(), 4);
}

#[test]
fn today_follows_the_local_clock() {
    // 23:30 UTC is already the next day three hours further east.
    let (timestamp, now) = (1_798_155_045, 1_798_155_045 + 60);
    let utc = Day::of(timestamp);
    let date = utc.date();
    let local_date = format!("{:04}-{:02}-{:02} 02:30", date.year, date.month, date.day + 1);
    assert_eq!(timestamp.rem_euclid(SECONDS_PER_DAY) / 60, 23 * 60 + 30);
    assert_eq!(Day::local_today(&local_date, timestamp, now), Some(Day(utc.0 + 1)));
}
