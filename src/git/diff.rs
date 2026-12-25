//! Diffs as classified lines, ready to be coloured.

use std::ffi::{OsStr, OsString};
use std::ops::Deref;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::Path;
use std::process::Command;

use super::{
    ChangeKind, DIFF_LIMIT, FileChange, GitError, READ_TIMEOUT, Repository, ensure_success, explain_failure,
};
use crate::process::{self, CancelToken, Completeness, Output, Overflow, Request};
use crate::syntax::{self, Highlighter, Language};
use crate::text;

mod numbers;
mod pairs;
#[cfg(test)]
mod tests;
mod words;

pub use numbers::LineNumbers;
pub use pairs::SplitRow;
pub use words::changed_parts;

/// `git diff --no-index` reports "files differ" with this exit code.
const FILES_DIFFER: i32 = 1;

/// Characters with a meaning in a `glob` pathspec.
const GLOB_CHARACTERS: &[u8] = b"*?[]\\";

/// Only the diff of a conflict, which has several marker columns, is searched for these.
const CONFLICT_MARKERS: [&[u8]; 4] = [b"<<<<<<<", b"|||||||", b"=======", b">>>>>>>"];

/// Which two versions of a file are compared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Comparison {
    IndexToWorkTree,
    HeadToIndex,
    Commit {
        id: String,
    },
    /// Two commits that need not be related.
    Between {
        from: String,
        to: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Header,
    Hunk,
    Context,
    Added,
    Removed,
    /// Separates the two sides of a conflict.
    ConflictMarker,
    Note,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: LineKind,
    /// Safe to print: control characters are already escaped.
    pub text: String,
}

impl DiffLine {
    pub(crate) fn note(text: impl Into<String>) -> Self {
        Self { kind: LineKind::Note, text: text.into() }
    }

    pub fn is_header(&self) -> bool {
        self.kind == LineKind::Header
    }
}

/// A block of changed lines that can be staged on its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    /// Where its `@@` line is among `Diff::lines`.
    pub first_line: usize,
    pub line_count: usize,
    /// The original bytes, from the `@@` line to the end.
    patch: Vec<u8>,
}

impl Hunk {
    pub(super) fn patch(&self) -> &[u8] {
        &self.patch
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diff {
    pub lines: Vec<DiffLine>,
    pub hunks: Vec<Hunk>,
    /// The position of the line with the most characters.
    pub longest_line: usize,
    /// How many characters at the start of a line say what happened to it. A conflict has one for
    /// each side.
    pub marker_width: usize,
    /// For each of the lines.
    pub numbers: Vec<LineNumbers>,
    /// The first line that is not a header. A diff of headers only counts as content.
    pub content_start: usize,
    /// The position of the longest line from `content_start` on.
    pub longest_content_line: usize,
    /// The content for two columns, the old version on the left.
    pub split_rows: Vec<SplitRow>,
    /// For each of the lines, the one that replaced it or that it replaced.
    pub counterparts: Vec<Option<usize>>,
    /// For the content of each of the lines, the parts with a meaning in its programming language.
    pub syntax: Vec<Vec<syntax::Span>>,
}

impl Diff {
    pub(crate) fn note(text: impl Into<String>) -> Self {
        Self::new(vec![DiffLine::note(text)], Vec::new())
    }

    fn new(lines: Vec<DiffLine>, hunks: Vec<Hunk>) -> Self {
        let content_start = lines.iter().position(|line| !line.is_header()).unwrap_or(0);
        let marker_width = marker_width(&lines);
        let split_rows = match marker_width {
            1 => pairs::side_by_side(&lines, content_start),
            // A conflict has more sides than there are columns.
            _ => (content_start..lines.len()).map(SplitRow::Whole).collect(),
        };
        Self {
            longest_line: longest_line(&lines, 0),
            longest_content_line: longest_line(&lines, content_start),
            marker_width,
            numbers: numbers::number_lines(&lines),
            counterparts: pairs::counterparts(&split_rows, lines.len()),
            split_rows,
            syntax: vec![Vec::new(); lines.len()],
            content_start,
            lines,
            hunks,
        }
    }

    /// The explanation, when there are no changes to show.
    pub fn as_note(&self) -> Option<&str> {
        match self.lines.as_slice() {
            [line] if line.kind == LineKind::Note => Some(&line.text),
            _ => None,
        }
    }

    /// A line as it is in the file, without the markers.
    pub fn content(&self, line: usize) -> &str {
        let line = &self.lines[line];
        match line.kind {
            LineKind::Added | LineKind::Removed | LineKind::Context | LineKind::ConflictMarker => {
                line.text.get(self.marker_width..).unwrap_or_default()
            }
            LineKind::Hunk | LineKind::Header | LineKind::Note => &line.text,
        }
    }

    /// Which hunk a line belongs to.
    pub fn hunk_at(&self, line: usize) -> Option<usize> {
        let following = self.hunks.partition_point(|hunk| hunk.first_line <= line);
        let index = following.checked_sub(1)?;
        (line - self.hunks[index].first_line < self.hunks[index].line_count).then_some(index)
    }
}

/// A hunk starts with one more `@` than its lines have markers.
fn marker_width(lines: &[DiffLine]) -> usize {
    let hunk = lines.iter().find(|line| line.kind == LineKind::Hunk);
    let at_signs = hunk.map_or(2, |line| line.text.bytes().take_while(|byte| *byte == b'@').count());
    at_signs.saturating_sub(1)
}

fn longest_line(lines: &[DiffLine], start: usize) -> usize {
    let candidates = lines.iter().enumerate().skip(start);
    let longest = candidates.max_by_key(|(_, line)| line.text.chars().count());
    longest.map_or(0, |(index, _)| index)
}

impl Deref for Diff {
    type Target = [DiffLine];

    fn deref(&self) -> &[DiffLine] {
        &self.lines
    }
}

impl Repository {
    pub fn diff(
        &self,
        comparison: &Comparison,
        change: &FileChange,
        cancel: &CancelToken,
    ) -> Result<Diff, GitError> {
        let mut diff = self.plain_diff(comparison, change, cancel)?;
        if let Some(language) = syntax::language_of(&change.path) {
            diff.syntax = highlighted(&diff, language);
        }
        Ok(diff)
    }

    fn plain_diff(
        &self,
        comparison: &Comparison,
        change: &FileChange,
        cancel: &CancelToken,
    ) -> Result<Diff, GitError> {
        match comparison {
            Comparison::Commit { id } => {
                let mut command = self.commit_diff_command();
                command.args(["--patch", "--no-ext-diff", "--no-textconv", id]);
                read_diff(with_paths(&mut command, change), cancel)
            }
            Comparison::Between { from, to } => {
                let mut command = self.commit_diff_command();
                command.args(["--patch", "--no-ext-diff", "--no-textconv", from, to]);
                read_diff(with_paths(&mut command, change), cancel)
            }
            Comparison::HeadToIndex => {
                let mut command = self.diff_command();
                command.arg("--cached");
                read_diff(with_paths(&mut command, change), cancel)
            }
            Comparison::IndexToWorkTree if change.kind == ChangeKind::Untracked => {
                self.untracked_diff(change, cancel)
            }
            Comparison::IndexToWorkTree => read_diff(with_paths(&mut self.diff_command(), change), cancel),
        }
    }

    /// Overrides the settings that would make the output something other than a patch, and
    /// text conversion, which runs programs and may store their results in the repository.
    fn diff_command(&self) -> Command {
        let mut command = self.reading_command();
        command.args([
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--submodule=short",
            "--find-renames",
            "--src-prefix=a/",
            "--dst-prefix=b/",
        ]);
        command
    }

    /// Git has nothing to compare an untracked file with, so it is compared with an empty one.
    fn untracked_diff(&self, change: &FileChange, cancel: &CancelToken) -> Result<Diff, GitError> {
        let file = self.root().join(&change.path);
        if change.path.as_os_str().as_encoded_bytes().ends_with(b"/") {
            return Ok(Diff::note("Another git repository"));
        }
        // `--no-index` would follow a link to a directory instead of showing the link.
        if let Ok(target) = file.read_link() {
            return Ok(Diff::note(format!("Symbolic link to {}", text::printable_path(&target))));
        }
        let mut command = self.diff_command();
        command.args(["--no-index", "--", "/dev/null"]);
        // A lone dash would mean standard input.
        command.arg(if change.path.as_os_str() == "-" { "./-".as_ref() } else { change.path.as_os_str() });

        let output = run_diff(&mut command, cancel)?;
        let differs = output.status.and_then(|status| status.code()) == Some(FILES_DIFFER);
        if differs && output.stdout.is_empty() {
            return Err(GitError::Rejected(explain_failure(&output)));
        }
        if !differs {
            ensure_diff_succeeded(&output)?;
        }
        Ok(parse(&output))
    }
}

/// The old and the new version are separate texts, each with its own comments of several lines.
fn highlighted(diff: &Diff, language: &'static Language) -> Vec<Vec<syntax::Span>> {
    let mut old = Highlighter::new(language);
    let mut new = Highlighter::new(language);
    let highlight = |line: usize| match diff.lines[line].kind {
        LineKind::Context => {
            old.highlight(diff.content(line));
            new.highlight(diff.content(line))
        }
        LineKind::Added => new.highlight(diff.content(line)),
        LineKind::Removed => old.highlight(diff.content(line)),
        LineKind::Hunk => {
            (old, new) = (Highlighter::new(language), Highlighter::new(language));
            Vec::new()
        }
        LineKind::Header | LineKind::ConflictMarker | LineKind::Note => Vec::new(),
    };
    (0..diff.lines.len()).map(highlight).collect()
}

fn with_paths<'a>(command: &'a mut Command, change: &FileChange) -> &'a mut Command {
    command.arg("--").args(pathspecs(change))
}

/// Matches exactly the changed file. A path alone also matches everything below it, which
/// matters when a file was replaced by a directory of the same name.
fn pathspecs(change: &FileChange) -> Vec<OsString> {
    // Both sides are needed to recognise a rename. When one contains the other they cannot
    // be told apart from their neighbours, so the new file is shown on its own.
    let original = change
        .original_path
        .as_ref()
        .filter(|original| !original.starts_with(&change.path) && !change.path.starts_with(original));
    std::iter::once(&change.path)
        .chain(original)
        .flat_map(|path| [pathspec(b":(literal)", path, b""), excluded_contents(path)])
        .collect()
}

/// The contents are excluded by a pattern, because the literal `dir/` also matches a submodule.
fn excluded_contents(path: &Path) -> OsString {
    let mut escaped = Vec::new();
    for byte in path.as_os_str().as_bytes() {
        if GLOB_CHARACTERS.contains(byte) {
            escaped.push(b'\\');
        }
        escaped.push(*byte);
    }
    pathspec(b":(exclude,glob)", Path::new(OsStr::from_bytes(&escaped)), b"/**")
}

fn pathspec(magic: &[u8], path: &Path, suffix: &[u8]) -> OsString {
    OsString::from_vec([magic, path.as_os_str().as_bytes(), suffix].concat())
}

fn read_diff(command: &mut Command, cancel: &CancelToken) -> Result<Diff, GitError> {
    let output = run_diff(command, cancel)?;
    ensure_diff_succeeded(&output)?;
    Ok(parse(&output))
}

fn run_diff(command: &mut Command, cancel: &CancelToken) -> Result<Output, GitError> {
    let request = Request {
        stdin: None,
        timeout: READ_TIMEOUT,
        output_limit: DIFF_LIMIT,
        overflow: Overflow::StopProcess,
    };
    Ok(process::run(command, request, cancel)?)
}

/// A diff cut at the size limit is still worth showing, whatever became of the process.
fn ensure_diff_succeeded(output: &Output) -> Result<(), GitError> {
    if output.stdout_completeness == Completeness::Truncated { Ok(()) } else { ensure_success(output) }
}

fn parse(output: &Output) -> Diff {
    let mut lines = classify(&output.stdout);
    let mut hunks = split_hunks(&output.stdout);
    if lines.is_empty() {
        lines.push(DiffLine::note("No differences in content"));
    }
    if output.stdout_completeness != Completeness::Complete {
        // The last one may have lost its end.
        hunks.pop();
        lines.push(DiffLine::note("The rest of this diff is not shown"));
    }
    Diff::new(lines, hunks)
}

/// Finds the hunks of an ordinary diff. The diff of a conflict has none that could be applied.
fn split_hunks(patch: &[u8]) -> Vec<Hunk> {
    let mut hunks: Vec<Hunk> = Vec::new();
    let mut section = Section::Header;
    for (index, line) in patch.split_inclusive(|byte| *byte == b'\n').enumerate() {
        section = section.after(line);
        if !matches!(section, Section::Hunk { marker_columns: 1 }) {
            continue;
        }
        if line.starts_with(b"@@") {
            hunks.push(Hunk { first_line: index, line_count: 0, patch: Vec::new() });
        }
        if let Some(hunk) = hunks.last_mut() {
            hunk.line_count += 1;
            hunk.patch.extend_from_slice(line);
        }
    }
    hunks
}

fn classify(patch: &[u8]) -> Vec<DiffLine> {
    let mut section = Section::Header;
    patch
        .split_inclusive(|byte| *byte == b'\n')
        .map(|line| line.strip_suffix(b"\n").unwrap_or(line))
        .map(|line| {
            section = section.after(line);
            DiffLine { kind: section.kind_of(line), text: text::printable_line(line) }
        })
        .collect()
}

/// Tracking the section keeps a removed line `-- x` (printed as `--- x`) apart from a file header.
#[derive(Clone, Copy)]
enum Section {
    Header,
    /// Content lines start with one marker column per compared version.
    Hunk {
        marker_columns: usize,
    },
}

impl Section {
    fn after(self, line: &[u8]) -> Self {
        let at_signs = line.iter().take_while(|byte| **byte == b'@').count();
        if at_signs >= 2 {
            Self::Hunk { marker_columns: at_signs - 1 }
        } else if line.starts_with(b"diff ") {
            Self::Header
        } else {
            self
        }
    }

    fn kind_of(self, line: &[u8]) -> LineKind {
        let Self::Hunk { marker_columns } = self else {
            return LineKind::Header;
        };
        let markers = &line[..marker_columns.min(line.len())];
        let is_conflict_marker =
            markers.len() > 1 && CONFLICT_MARKERS.iter().any(|m| line[markers.len()..].starts_with(m));
        match line.first() {
            _ if is_conflict_marker => LineKind::ConflictMarker,
            Some(b'@') => LineKind::Hunk,
            Some(b'\\') => LineKind::Note,
            _ if markers.contains(&b'+') => LineKind::Added,
            _ if markers.contains(&b'-') => LineKind::Removed,
            _ => LineKind::Context,
        }
    }
}
