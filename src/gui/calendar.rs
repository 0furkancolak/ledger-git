//! Days as people name them. Everything is counted in days since 1 January 1970.

#[cfg(test)]
mod tests;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// 1 January 1970 was a Thursday.
const WEEKDAYS: [&str; 7] = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];
const SECONDS_PER_DAY: i64 = 24 * 60 * 60;
/// Four centuries always have the same number of days, and start on 1 March here.
const DAYS_PER_ERA: i64 = 146_097;
const DAYS_FROM_ERA_TO_1970: i64 = 719_468;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day(pub i64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    pub year: i64,
    /// From 1 to 12.
    pub month: usize,
    pub day: i64,
}

impl Date {
    pub fn month_name(self) -> &'static str {
        MONTHS[self.month - 1]
    }
}

impl Day {
    /// Reads the start of `2026-01-31 14:05`.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.get(..10)?.splitn(3, '-');
        let year: i64 = parts.next()?.parse().ok()?;
        let month: i64 = parts.next()?.parse().ok().filter(|month| (1..=12).contains(month))?;
        let day: i64 = parts.next()?.parse().ok().filter(|day| (1..=31).contains(day))?;
        // The year starts in March, so that a leap day is its last one.
        let months_since_march = (month + 9) % 12;
        let year = if month <= 2 { year - 1 } else { year };
        let (era, year_of_era) = (year.div_euclid(400), year.rem_euclid(400));
        let day_of_year = (153 * months_since_march + 2) / 5 + day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        Some(Self(era * DAYS_PER_ERA + day_of_era - DAYS_FROM_ERA_TO_1970))
    }

    /// The day of a time in seconds since 1970, in UTC.
    pub fn of(timestamp: i64) -> Self {
        Self(timestamp.div_euclid(SECONDS_PER_DAY))
    }

    /// Today where the user is: a commit has both its local date and its time in UTC.
    pub fn local_today(local_date: &str, timestamp: i64, now: i64) -> Option<Self> {
        let minutes = |range| local_date.get(range).and_then(|part: &str| part.parse::<i64>().ok());
        let time = minutes(11..13)? * 60 * 60 + minutes(14..16)? * 60;
        let local = Self::parse(local_date)?.0 * SECONDS_PER_DAY + time;
        let whole_minutes = timestamp - timestamp.rem_euclid(60);
        Some(Self::of(now + local - whole_minutes))
    }

    pub fn date(self) -> Date {
        let days = self.0 + DAYS_FROM_ERA_TO_1970;
        let (era, day_of_era) = (days.div_euclid(DAYS_PER_ERA), days.rem_euclid(DAYS_PER_ERA));
        let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let months_since_march = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * months_since_march + 2) / 5 + 1;
        let month = (months_since_march + 2) % 12 + 1;
        let year = era * 400 + year_of_era + i64::from(month <= 2);
        Date { year, month: month as usize, day }
    }

    /// 0 is Monday.
    pub fn weekday(self) -> i64 {
        (self.0 + 3).rem_euclid(7)
    }

    pub fn name(self, today: Option<Self>) -> String {
        match today.map(|today| today.0 - self.0) {
            Some(0) => return "Today".to_owned(),
            Some(1) => return "Yesterday".to_owned(),
            _ => {}
        }
        let date = self.date();
        let weekday = WEEKDAYS[self.0.rem_euclid(7) as usize];
        format!("{weekday}, {} {} {}", date.day, date.month_name(), date.year)
    }
}
