//! The days of the statistics. Everything is counted in days since 1 January 1970.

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

    pub fn name(self) -> String {
        let date = self.date();
        let weekday = WEEKDAYS[self.0.rem_euclid(7) as usize];
        format!("{weekday}, {} {} {}", date.day, date.month_name(), date.year)
    }
}
