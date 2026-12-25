//! Which line of the old and the new file each line of a diff is.

use super::{DiffLine, LineKind};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineNumbers {
    pub old: Option<usize>,
    pub new: Option<usize>,
}

pub(super) fn number_lines(lines: &[DiffLine]) -> Vec<LineNumbers> {
    let mut next = LineNumbers::default();
    lines
        .iter()
        .map(|line| match line.kind {
            LineKind::Header | LineKind::Note => LineNumbers::default(),
            LineKind::Hunk => {
                next = hunk_start(&line.text);
                LineNumbers::default()
            }
            LineKind::Context => LineNumbers { old: take(&mut next.old), new: take(&mut next.new) },
            LineKind::Removed => LineNumbers { old: take(&mut next.old), new: None },
            LineKind::Added | LineKind::ConflictMarker => LineNumbers { old: None, new: take(&mut next.new) },
        })
        .collect()
}

/// Reads `@@ -12,5 +14,6 @@`. The diff of a conflict has several old files, whose lines cannot
/// share one column, so only the new ones are numbered.
fn hunk_start(header: &str) -> LineNumbers {
    let ranges = || header.split(' ').skip(1).take_while(|part| !part.starts_with('@'));
    let mut old_starts = ranges().filter_map(|range| start(range, '-'));
    let old = old_starts.next().filter(|_| old_starts.next().is_none());
    LineNumbers { old, new: ranges().find_map(|range| start(range, '+')) }
}

fn start(range: &str, sign: char) -> Option<usize> {
    range.strip_prefix(sign)?.split(',').next()?.parse().ok()
}

fn take(next: &mut Option<usize>) -> Option<usize> {
    let number = *next;
    *next = next.and_then(|number| number.checked_add(1));
    number
}
