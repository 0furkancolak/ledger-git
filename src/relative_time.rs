//! Points in time as people say them, such as `3 hours ago`.

#[cfg(test)]
mod tests;

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// Later than this, the date says more than a number of days.
const LONGEST_AGO: i64 = 30 * DAY;

/// `None` when the date itself should be shown, which is also so for a time in the future.
/// Both times are in seconds since 1970.
pub fn relative_time(then: i64, now: i64) -> Option<String> {
    let seconds = now.checked_sub(then)?;
    match seconds {
        ..0 | LONGEST_AGO.. => None,
        0..MINUTE => Some("just now".to_owned()),
        MINUTE..HOUR => Some(ago(seconds / MINUTE, "minute")),
        HOUR..DAY => Some(ago(seconds / HOUR, "hour")),
        DAY..LONGEST_AGO => Some(ago(seconds / DAY, "day")),
    }
}

fn ago(count: i64, unit: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural} ago")
}
