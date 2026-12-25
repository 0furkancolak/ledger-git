//! What a search text asks for, such as `fix author:ada since:2026-01-31 file:src/main.rs`.

use std::fmt;

#[cfg(test)]
mod tests;

const DATE_FORMAT_HINT: &str = "a date like 2026-01-31, or an age like 30d or 8w";

/// All parts must match. Values with spaces are written in double quotes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    /// Part of the message or author, or the start of a commit id.
    pub text: String,
    pub author: Option<String>,
    pub since: Option<Moment>,
    pub until: Option<Moment>,
    /// A path from the root of the repository. A file is followed through renames.
    pub path: Option<String>,
    /// Commits that added or removed this text.
    pub content: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Moment {
    /// `YYYY-MM-DD`
    Date(String),
    DaysAgo(u32),
}

#[derive(Debug, PartialEq, Eq)]
pub enum FilterError {
    MissingValue(&'static str),
    Repeated(&'static str),
    UnusableDate(String),
    OpenQuote,
}

impl fmt::Display for FilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingValue(name) => write!(f, "{name}: needs a value right after the colon"),
            Self::Repeated(name) => write!(f, "{name}: can be used only once"),
            Self::UnusableDate(text) => write!(f, "{text:?} is not {DATE_FORMAT_HINT}"),
            Self::OpenQuote => write!(f, "a double quote is not closed"),
        }
    }
}

impl Filter {
    /// Words with an unknown prefix, such as `feat:`, are ordinary text.
    pub fn parse(query: &str) -> Result<Self, FilterError> {
        let mut filter = Self::default();
        let mut words = Vec::new();
        for word in split_words(query)? {
            match word.split_once(':') {
                Some(("author", value)) => set(&mut filter.author, "author", value.to_owned())?,
                Some(("file", value)) => set(&mut filter.path, "file", value.to_owned())?,
                Some(("code", value)) => set(&mut filter.content, "code", value.to_owned())?,
                Some(("since", value)) => set_moment(&mut filter.since, "since", value)?,
                Some(("until", value)) => set_moment(&mut filter.until, "until", value)?,
                _ => words.push(word),
            }
        }
        filter.text = words.join(" ");
        Ok(filter)
    }

    pub fn has_only_text(&self) -> bool {
        *self == Self { text: self.text.clone(), ..Self::default() }
    }

    /// The options and pathspecs of `git log` for everything but the text.
    pub(super) fn arguments(&self) -> Vec<String> {
        let mut arguments = Vec::new();
        arguments.extend(self.author.as_ref().map(|author| format!("--author={author}")));
        arguments.extend(self.since.as_ref().map(|moment| format!("--since={}", moment.start())));
        arguments.extend(self.until.as_ref().map(|moment| format!("--until={}", moment.end())));
        arguments.extend(self.content.as_ref().map(|content| format!("-S{content}")));
        if let Some(path) = &self.path {
            arguments.extend(["--follow".to_owned(), "--".to_owned(), format!(":(literal){path}")]);
        }
        arguments
    }
}

/// The search text that finds the history of a file.
pub fn query_for_file(path: &str) -> String {
    if path.contains(char::is_whitespace) { format!("file:\"{path}\"") } else { format!("file:{path}") }
}

fn set(field: &mut Option<String>, name: &'static str, value: String) -> Result<(), FilterError> {
    if value.is_empty() {
        return Err(FilterError::MissingValue(name));
    }
    match field.replace(value) {
        None => Ok(()),
        Some(_) => Err(FilterError::Repeated(name)),
    }
}

fn set_moment(field: &mut Option<Moment>, name: &'static str, value: &str) -> Result<(), FilterError> {
    if value.is_empty() {
        return Err(FilterError::MissingValue(name));
    }
    match field.replace(Moment::parse(value)?) {
        None => Ok(()),
        Some(_) => Err(FilterError::Repeated(name)),
    }
}

impl Moment {
    /// Git itself accepts any text and silently takes the current time when it means nothing.
    fn parse(text: &str) -> Result<Self, FilterError> {
        let unusable = || FilterError::UnusableDate(text.to_owned());
        for (unit, days) in [('d', 1), ('w', 7)] {
            if let Some(count) = text.strip_suffix(unit) {
                let count: u32 = count.parse().map_err(|_| unusable())?;
                return count.checked_mul(days).map(Self::DaysAgo).ok_or_else(unusable);
            }
        }
        if is_date(text) { Ok(Self::Date(text.to_owned())) } else { Err(unusable()) }
    }

    fn start(&self) -> String {
        match self {
            Self::Date(date) => format!("{date} 00:00:00"),
            Self::DaysAgo(days) => format!("{days} days ago"),
        }
    }

    fn end(&self) -> String {
        match self {
            Self::Date(date) => format!("{date} 23:59:59"),
            Self::DaysAgo(days) => format!("{days} days ago"),
        }
    }
}

fn is_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let [year, month, day] = parts[..] else { return false };
    let is_number = |part: &str, length| part.len() == length && part.bytes().all(|b| b.is_ascii_digit());
    let is_between = |part: &str, last: u8| part.parse().is_ok_and(|number: u8| (1..=last).contains(&number));
    is_number(year, 4)
        && is_number(month, 2)
        && is_number(day, 2)
        && is_between(month, 12)
        && is_between(day, 31)
}

fn split_words(query: &str) -> Result<Vec<String>, FilterError> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut is_quoted = false;
    for character in query.chars() {
        match character {
            '"' => is_quoted = !is_quoted,
            _ if character.is_whitespace() && !is_quoted => words.push(std::mem::take(&mut word)),
            _ => word.push(character),
        }
    }
    if is_quoted {
        return Err(FilterError::OpenQuote);
    }
    words.push(word);
    words.retain(|word| !word.is_empty());
    Ok(words)
}
