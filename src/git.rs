//! Access to one repository through the `git` command.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use self::filter::FilterError;
use crate::process::{self, CancelToken, Completeness, Output, Overflow, ProcessError, Request};
use crate::text;

pub mod actions;
pub mod blame;
pub mod branches;
pub mod diff;
pub mod filter;
pub mod history;
mod hunk;
pub mod remote;
mod search_path;
pub mod snapshot;
pub mod stash;
pub mod statistics;
pub mod status;

const READ_TIMEOUT: Duration = Duration::from_secs(30);
/// Hooks and filters run as part of an action, and may include a whole test suite.
const ACTION_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const LIST_LIMIT: usize = 64 * 1024 * 1024;
const DIFF_LIMIT: usize = 4 * 1024 * 1024;
const MESSAGE_LIMIT: usize = 64 * 1024;

/// The repository is chosen by path only. These would silently redirect git elsewhere,
/// for example when the program is started from a hook.
const REDIRECTING_VARIABLES: [&str; 11] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_PREFIX",
    "GIT_NAMESPACE",
    "GIT_OBJECT_DIRECTORY",
    // These change the meaning of paths instead.
    "GIT_LITERAL_PATHSPECS",
    "GIT_GLOB_PATHSPECS",
    "GIT_NOGLOB_PATHSPECS",
    "GIT_ICASE_PATHSPECS",
];

#[derive(Debug)]
pub enum GitError {
    CannotStart,
    Process(ProcessError),
    /// Git exited with an error; the text is its own explanation.
    Rejected(String),
    UnexpectedOutput(&'static str),
    OutputTooLarge,
    EmptyMessage,
    MessageTooLong,
    SubmoduleContent,
    UnusableQuery,
    UnusableFilter(FilterError),
    NoRemote,
    HunkOutdated,
    NotDivisible,
    NestedRepositoryWithoutCommits(PathBuf),
}

impl GitError {
    pub fn is_cancellation(&self) -> bool {
        matches!(self, Self::Process(ProcessError::Cancelled))
    }
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CannotStart => {
                write!(
                    f,
                    "cannot start git; is it installed (on macOS: xcode-select --install, \
                     on Windows: winget install Git.Git), and does the repository still exist?"
                )
            }
            Self::Process(error) => write!(f, "git: {error}"),
            Self::Rejected(explanation) => write!(f, "{explanation}"),
            Self::UnexpectedOutput(what) => write!(f, "git printed an unexpected {what}"),
            Self::OutputTooLarge => write!(f, "git printed more than {} MiB", LIST_LIMIT / 1024 / 1024),
            Self::SubmoduleContent => {
                write!(f, "these changes are inside a submodule; commit them there first")
            }
            Self::NestedRepositoryWithoutCommits(path) => write!(
                f,
                "{} is a git repository without commits, so there is nothing to record yet; \
                 commit inside it first, or list it in .gitignore",
                text::printable_path(path)
            ),
            Self::UnusableQuery => write!(f, "a search needs 1 to 200 characters on one line"),
            Self::UnusableFilter(error) => write!(f, "{error}"),
            Self::NoRemote => write!(f, "this repository has no remote to fetch from"),
            Self::HunkOutdated => write!(f, "the file changed since this diff was read; try again"),
            Self::NotDivisible => write!(f, "this change can only be staged or unstaged as a whole file"),
            Self::EmptyMessage => write!(f, "the commit message is empty"),
            Self::MessageTooLong => write!(f, "the commit message is over {} KiB", MESSAGE_LIMIT / 1024),
        }
    }
}

impl std::error::Error for GitError {}

impl From<ProcessError> for GitError {
    fn from(error: ProcessError) -> Self {
        match error {
            ProcessError::Io(error) if is_missing(error.kind()) => Self::CannotStart,
            other => Self::Process(other),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
    Untracked,
    Conflicted,
    /// Edits inside a submodule, which only a commit made there can record.
    SubmoduleContent,
}

impl ChangeKind {
    fn from_status_letter(letter: u8) -> Option<Self> {
        match letter {
            b'A' => Some(Self::Added),
            b'M' => Some(Self::Modified),
            b'D' => Some(Self::Deleted),
            b'R' => Some(Self::Renamed),
            b'C' => Some(Self::Copied),
            b'T' => Some(Self::TypeChanged),
            b'U' => Some(Self::Conflicted),
            _ => None,
        }
    }

    /// The letter that stands for it on the screen, close to the ones git uses.
    pub fn letter(self) -> &'static str {
        match self {
            Self::Added => "A",
            Self::Modified => "M",
            Self::Deleted => "D",
            Self::Renamed => "R",
            Self::Copied => "C",
            Self::TypeChanged => "T",
            Self::Untracked => "?",
            Self::Conflicted => "U",
            Self::SubmoduleContent => "m",
        }
    }

    fn has_original_path(self) -> bool {
        matches!(self, Self::Renamed | Self::Copied)
    }
}

/// What the two sides of a merge did to a file, so that git could not decide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conflict {
    BothChanged,
    BothAdded,
    BothDeleted,
    AddedByUs,
    AddedByThem,
    DeletedByUs,
    DeletedByThem,
}

impl Conflict {
    /// The two letters of a `git status` record.
    fn from_status_letters(letters: &[u8]) -> Option<Self> {
        match letters {
            b"UU" => Some(Self::BothChanged),
            b"AA" => Some(Self::BothAdded),
            b"DD" => Some(Self::BothDeleted),
            b"AU" => Some(Self::AddedByUs),
            b"UA" => Some(Self::AddedByThem),
            b"DU" => Some(Self::DeletedByUs),
            b"UD" => Some(Self::DeletedByThem),
            _ => None,
        }
    }

    pub fn reason(self) -> &'static str {
        match self {
            Self::BothChanged => "both sides changed the same part of this file",
            Self::BothAdded => "both sides added this file with different content",
            Self::BothDeleted => "both sides removed or renamed this file",
            Self::AddedByUs => "only your side has this file",
            Self::AddedByThem => "only the other side has this file",
            Self::DeletedByUs => "your side deleted this file and the other side changed it",
            Self::DeletedByThem => "the other side deleted this file and your side changed it",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChange {
    pub path: PathBuf,
    /// Where a renamed or copied file came from.
    pub original_path: Option<PathBuf>,
    pub kind: ChangeKind,
    pub conflict: Option<Conflict>,
}

impl FileChange {
    /// The path a rename emptied. A copy leaves its original as it was, so staged changes
    /// of that file must not be affected.
    fn moved_from(&self) -> Option<&Path> {
        self.original_path.as_deref().filter(|_| self.kind == ChangeKind::Renamed)
    }
}

#[derive(Clone, Debug)]
pub struct Repository {
    root: PathBuf,
    /// Where git keeps the message it prepared for a merge, when there is one.
    prepared_message_file: PathBuf,
}

impl Repository {
    /// Finds the repository whose work tree contains `path`.
    pub fn discover(path: &Path) -> Result<Self, GitError> {
        if !path.is_dir() {
            return Err(GitError::Rejected(format!("{path:?} is not a directory")));
        }
        let root = locate(path, &["--show-toplevel"])?;
        let prepared_message_file = locate(&root, &["--path-format=absolute", "--git-path", "MERGE_MSG"])?;
        Ok(Self { root, prepared_message_file })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn command(&self) -> Command {
        command_in(&self.root)
    }

    /// Looking around must not write to the repository, run its hooks, or take the index
    /// lock away from a git command run elsewhere.
    fn reading_command(&self) -> Command {
        let mut command = self.command();
        // By default git prints non-ASCII letters in diff headers as octal codes.
        command.args(["--no-optional-locks", "-c", "core.quotePath=false", "-c", "core.fsmonitor=false"]);
        command
    }
}

fn command_in(directory: &Path) -> Command {
    let mut command = Command::new("git");
    command.current_dir(directory).env("PATH", search_path::for_git()).env("GIT_TERMINAL_PROMPT", "0");
    for variable in REDIRECTING_VARIABLES {
        command.env_remove(variable);
    }
    command
}

/// Asks `git rev-parse` for one path.
fn locate(directory: &Path, question: &[&str]) -> Result<PathBuf, GitError> {
    let mut command = command_in(directory);
    command.arg("rev-parse").args(question);
    let mut output = read_list(&mut command, &CancelToken::default())?;
    if output.pop() != Some(b'\n') || output.is_empty() {
        return Err(GitError::UnexpectedOutput("path"));
    }
    Ok(path_from_bytes(&output))
}

/// Runs a command whose output must be complete to be useful.
fn read_list(command: &mut Command, cancel: &CancelToken) -> Result<Vec<u8>, GitError> {
    read_converted(command, None, cancel)
}

fn read_converted(
    command: &mut Command,
    stdin: Option<Vec<u8>>,
    cancel: &CancelToken,
) -> Result<Vec<u8>, GitError> {
    let request =
        Request { stdin, timeout: READ_TIMEOUT, output_limit: LIST_LIMIT, overflow: Overflow::StopProcess };
    let output = process::run(command, request, cancel)?;
    if output.stdout_completeness == Completeness::Truncated {
        return Err(GitError::OutputTooLarge);
    }
    ensure_success(&output)?;
    if output.stdout_completeness == Completeness::StillOpen {
        return Err(GitError::UnexpectedOutput("end of output"));
    }
    Ok(output.stdout)
}

fn run_action(
    command: &mut Command,
    stdin: Option<Vec<u8>>,
    timeout: Duration,
    cancel: &CancelToken,
) -> Result<(), GitError> {
    let request = Request { stdin, timeout, output_limit: LIST_LIMIT, overflow: Overflow::DiscardExcess };
    ensure_success(&process::run(command, request, cancel)?)
}

fn ensure_success(output: &Output) -> Result<(), GitError> {
    if output.status.is_some_and(|status| status.success()) {
        return Ok(());
    }
    Err(GitError::Rejected(explain_failure(output)))
}

/// Git explains most failures on stderr, but some (such as an empty commit) on stdout.
fn explain_failure(output: &Output) -> String {
    let explanation = [&output.stderr, &output.stdout]
        .into_iter()
        .map(|stream| String::from_utf8_lossy(stream).trim().to_owned())
        .find(|text| !text.is_empty());
    match (explanation, output.status) {
        (Some(text), _) => text,
        (None, Some(status)) => format!("git failed without an explanation ({status})"),
        (None, None) => "git was stopped".to_owned(),
    }
}

/// The program or the directory it should run in. Windows has an error of its own for the directory.
fn is_missing(problem: io::ErrorKind) -> bool {
    problem == io::ErrorKind::NotFound || cfg!(windows) && problem == io::ErrorKind::NotADirectory
}

#[cfg(unix)]
fn path_from_bytes(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;

    PathBuf::from(std::ffi::OsString::from_vec(bytes.to_vec()))
}

/// Git for Windows writes every path as UTF-8, with `/` between the folders.
#[cfg(windows)]
fn path_from_bytes(bytes: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}

/// Splits the NUL terminated records of a `-z` listing.
fn nul_terminated(output: &[u8]) -> impl Iterator<Item = &[u8]> {
    output.split_inclusive(|byte| *byte == 0).map(|record| record.strip_suffix(&[0]).unwrap_or(record))
}
