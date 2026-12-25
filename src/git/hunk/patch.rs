//! Reduces a hunk to some of its changed lines.

use super::Direction;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub enum LineChoice<'a> {
    All,
    /// Positions in the hunk; its `@@` line is number 0.
    Only(&'a [usize]),
}

impl LineChoice<'_> {
    fn includes(self, position: usize) -> bool {
        match self {
            Self::All => true,
            Self::Only(positions) => positions.contains(&position),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Marker {
    Context,
    Added,
    Removed,
}

impl Marker {
    fn of(line: &[u8]) -> Option<Self> {
        match line.first() {
            // Git leaves out the space of an empty line when `diff.suppressBlankEmpty` is set.
            Some(b' ' | b'\n') => Some(Self::Context),
            Some(b'+') => Some(Self::Added),
            Some(b'-') => Some(Self::Removed),
            _ => None,
        }
    }

    /// What becomes of a changed line that was not chosen. The index has the old version while
    /// staging, and the new one while unstaging; what it has must stay as it is.
    fn when_not_chosen(self, direction: Direction) -> Option<Self> {
        let is_in_index = match direction {
            Direction::Stage => self != Self::Added,
            Direction::Unstage => self != Self::Removed,
        };
        is_in_index.then_some(Self::Context)
    }

    fn is_in_old(self) -> bool {
        self != Self::Added
    }

    fn is_in_new(self) -> bool {
        self != Self::Removed
    }
}

struct Line<'a> {
    marker: Marker,
    /// With its line break, and without its marker.
    content: &'a [u8],
    /// The note that follows the last line of a file without a line break at its end.
    end_note: Option<&'a [u8]>,
}

/// The hunk with only the chosen lines, and with a header that fits the index as it is now.
/// `None` when nothing would change, or when the result would not be a valid patch.
pub fn select(hunk: &[u8], choice: LineChoice, direction: Direction) -> Option<Vec<u8>> {
    let mut parts = hunk.split_inclusive(|byte| *byte == b'\n');
    let start = Start::parse(parts.next()?, direction)?;
    let mut lines: Vec<Line> = Vec::new();
    let mut is_last_omitted = false;
    for (index, part) in parts.enumerate() {
        if part.starts_with(b"\\") {
            if let Some(line) = lines.last_mut().filter(|_| !is_last_omitted) {
                line.end_note = Some(part);
            }
            continue;
        }
        let original = Marker::of(part)?;
        let is_kept = original == Marker::Context || choice.includes(index + 1);
        let marker = if is_kept { Some(original) } else { original.when_not_chosen(direction) };
        is_last_omitted = marker.is_none();
        let content = part.strip_prefix(b" ").or(part.strip_prefix(b"+")).or(part.strip_prefix(b"-"));
        let content = content.unwrap_or(part);
        lines.extend(marker.map(|marker| Line { marker, content, end_note: None }));
    }
    let has_changes = lines.iter().any(|line| line.marker != Marker::Context);
    (has_changes && are_ends_at_the_end(&lines)).then(|| write(&start, &lines))
}

/// A line without a line break can only be the last one of a version that contains it.
fn are_ends_at_the_end(lines: &[Line]) -> bool {
    let is_valid_in = |is_in_version: fn(Marker) -> bool| {
        let mut version = lines.iter().filter(|line| is_in_version(line.marker)).rev().skip(1);
        version.all(|line| line.end_note.is_none())
    };
    is_valid_in(Marker::is_in_old) && is_valid_in(Marker::is_in_new)
}

/// How many lines of the index come before the hunk. The other version has as many, because
/// no other hunk is applied together with this one.
struct Start {
    lines_before: usize,
}

impl Start {
    fn parse(header: &[u8], direction: Direction) -> Option<Self> {
        let header = String::from_utf8_lossy(header);
        let mut ranges = header.split(' ').skip(1);
        let (old, new) = (ranges.next()?, ranges.next()?);
        let range = match direction {
            Direction::Stage => old.strip_prefix('-')?,
            Direction::Unstage => new.strip_prefix('+')?,
        };
        let (start, count) = range.split_once(',').unwrap_or((range, "1"));
        let start: usize = start.parse().ok()?;
        // An empty range names the line before it, any other its first line.
        let lines_before = if count == "0" { start } else { start.checked_sub(1)? };
        Some(Self { lines_before })
    }

    fn range(&self, count: usize) -> String {
        let start = if count == 0 { self.lines_before } else { self.lines_before + 1 };
        format!("{start},{count}")
    }
}

fn write(start: &Start, lines: &[Line]) -> Vec<u8> {
    let count =
        |is_in_version: fn(Marker) -> bool| lines.iter().filter(|line| is_in_version(line.marker)).count();
    let (old, new) = (start.range(count(Marker::is_in_old)), start.range(count(Marker::is_in_new)));
    let mut patch = format!("@@ -{old} +{new} @@\n").into_bytes();
    for line in lines {
        patch.push(match line.marker {
            Marker::Context => b' ',
            Marker::Added => b'+',
            Marker::Removed => b'-',
        });
        patch.extend_from_slice(line.content);
        patch.extend_from_slice(line.end_note.unwrap_or_default());
    }
    patch
}
