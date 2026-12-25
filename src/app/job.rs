//! Git work on a background thread, so the screen stays responsive.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::files::FileEntry;
use super::history::Source;
use super::reports::BlameTarget;
use super::subject::{Details, Subject};
use crate::git::actions::CommitOutcome;
use crate::git::blame::Blame;
use crate::git::diff::{Diff, Hunk};
use crate::git::history::Commit;
use crate::git::snapshot::Snapshot;
use crate::git::statistics::Statistics;
use crate::git::{FileChange, GitError, Repository};
use crate::process::CancelToken;

#[derive(Clone, Debug)]
pub enum Job {
    LookAtRepository { reason: LookReason, watched_file: Option<PathBuf> },
    ReadCommits { source: Source, skip: usize, count: usize },
    ReadDetails(Subject),
    ReadDiff(FileEntry),
    ReadBlame(BlameTarget),
    ReadStatistics,
    Act(Action),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookReason {
    /// The user, or an action of theirs, made it necessary.
    Requested,
    /// Another program may have changed something.
    Routine,
}

/// Something the user asked for that changes the repository.
#[derive(Clone, Debug)]
pub enum Action {
    Stage(FileChange),
    Unstage(FileChange),
    StageHunk {
        change: FileChange,
        hunk: Hunk,
    },
    UnstageHunk {
        change: FileChange,
        hunk: Hunk,
    },
    /// Several files in a row. When one fails, those before it stay staged.
    StageAll(Vec<FileChange>),
    UnstageAll(Vec<FileChange>),
    /// The numbers are positions in the hunk.
    StageLines {
        change: FileChange,
        hunk: Hunk,
        lines: Vec<usize>,
    },
    UnstageLines {
        change: FileChange,
        hunk: Hunk,
        lines: Vec<usize>,
    },
    Commit {
        message: String,
    },
    Switch {
        branch: String,
    },
    CreateBranch {
        name: String,
        commit: String,
    },
    CreateTag {
        name: String,
        commit: String,
    },
    Stash {
        message: String,
    },
    ApplyStash {
        id: String,
    },
    Fetch,
}

#[derive(Debug)]
pub enum Findings {
    Snapshot(Box<Snapshot>),
    Commits(Vec<Commit>),
    Details(Details),
    Blame(Blame),
    Statistics(Statistics),
    Diff(Diff),
    Staged,
    Unstaged,
    Switched,
    /// An action that has nothing else to report.
    Done(&'static str),
    Committed(CommitOutcome),
}

impl Job {
    fn run(&self, repository: &Repository, cancel: &CancelToken) -> Result<Findings, GitError> {
        match self {
            Self::LookAtRepository { watched_file, .. } => repository
                .snapshot(watched_file.as_deref(), cancel)
                .map(|snapshot| Findings::Snapshot(Box::new(snapshot))),
            Self::ReadCommits { source, skip, count } => match &source.query {
                Some(query) => repository.search(query, &source.tips, cancel),
                None => repository.commits(&source.tips, *skip, *count, cancel),
            }
            .map(Findings::Commits),
            Self::ReadDetails(subject) => subject.read(repository, cancel).map(Findings::Details),
            Self::ReadBlame(target) => {
                repository.blame(&target.path, target.revision.as_deref(), cancel).map(Findings::Blame)
            }
            Self::ReadStatistics => repository.statistics(cancel).map(Findings::Statistics),
            Self::ReadDiff(entry) => {
                repository.diff(&entry.comparison, &entry.change, cancel).map(Findings::Diff)
            }
            Self::Act(action) => action.run(repository, cancel),
        }
    }
}

impl Action {
    /// Different files can be staged in a row. Everything else depends on what the unfinished
    /// action leaves behind, which is not on the screen yet.
    pub fn can_follow(&self, unfinished: &Action) -> bool {
        match (self.changed_file(), unfinished.changed_file()) {
            (Some(file), Some(unfinished_file)) => file.path != unfinished_file.path,
            _ => false,
        }
    }

    fn changed_file(&self) -> Option<&FileChange> {
        match self {
            Self::Stage(change)
            | Self::Unstage(change)
            | Self::StageHunk { change, .. }
            | Self::UnstageHunk { change, .. }
            | Self::StageLines { change, .. }
            | Self::UnstageLines { change, .. } => Some(change),
            Self::StageAll(_)
            | Self::UnstageAll(_)
            | Self::Commit { .. }
            | Self::Switch { .. }
            | Self::CreateBranch { .. }
            | Self::CreateTag { .. }
            | Self::Stash { .. }
            | Self::ApplyStash { .. }
            | Self::Fetch => None,
        }
    }

    /// Stopping these halfway would leave the files in a state between two versions.
    pub fn is_all_or_nothing(&self) -> bool {
        matches!(
            self,
            Self::Switch { .. } | Self::CreateBranch { .. } | Self::Stash { .. } | Self::ApplyStash { .. }
        )
    }

    fn run(&self, repository: &Repository, cancel: &CancelToken) -> Result<Findings, GitError> {
        match self {
            Self::Stage(change) => repository.stage(change, cancel).map(|()| Findings::Staged),
            Self::Unstage(change) => repository.unstage(change, cancel).map(|()| Findings::Unstaged),
            Self::StageHunk { change, hunk } => {
                repository.stage_hunk(change, hunk, cancel).map(|()| Findings::Staged)
            }
            Self::UnstageHunk { change, hunk } => {
                repository.unstage_hunk(change, hunk, cancel).map(|()| Findings::Unstaged)
            }
            Self::StageAll(changes) => {
                changes.iter().try_for_each(|change| repository.stage(change, cancel))?;
                Ok(Findings::Staged)
            }
            Self::UnstageAll(changes) => {
                changes.iter().try_for_each(|change| repository.unstage(change, cancel))?;
                Ok(Findings::Unstaged)
            }
            Self::StageLines { change, hunk, lines } => {
                repository.stage_lines(change, hunk, lines, cancel).map(|()| Findings::Staged)
            }
            Self::UnstageLines { change, hunk, lines } => {
                repository.unstage_lines(change, hunk, lines, cancel).map(|()| Findings::Unstaged)
            }
            Self::CreateBranch { name, commit } => {
                repository.create_branch(name, commit, cancel).map(|()| Findings::Done("Created the branch"))
            }
            Self::CreateTag { name, commit } => {
                repository.create_tag(name, commit, cancel).map(|()| Findings::Done("Created the tag"))
            }
            Self::Stash { message } => {
                repository.stash(message, cancel).map(|()| Findings::Done("Stashed the changes"))
            }
            Self::ApplyStash { id } => {
                repository.apply_stash(id, cancel).map(|()| Findings::Done("Applied the stash"))
            }
            Self::Fetch => repository.fetch(cancel).map(|()| Findings::Done("Fetched")),
            Self::Switch { branch } => repository.switch(branch, cancel).map(|()| Findings::Switched),
            Self::Commit { message } => repository.commit(message, cancel).map(Findings::Committed),
        }
    }
}

/// Dropping a running job cancels it and waits until its processes are gone.
pub struct RunningJob {
    job: Job,
    cancel: CancelToken,
    started: Instant,
    result: Receiver<Result<Findings, GitError>>,
    thread: Option<JoinHandle<()>>,
}

impl RunningJob {
    pub fn start(job: Job, repository: &Repository) -> Self {
        let cancel = CancelToken::default();
        let (sender, result) = mpsc::channel();
        let thread = thread::spawn({
            let (job, repository, cancel) = (job.clone(), repository.clone(), cancel.clone());
            // Nobody receives the result when the program is closing.
            move || drop(sender.send(job.run(&repository, &cancel)))
        });
        Self { job, cancel, started: Instant::now(), result, thread: Some(thread) }
    }

    pub fn job(&self) -> &Job {
        &self.job
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    /// The result, once there is one.
    pub fn poll(&self) -> Option<Result<Findings, GitError>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            // Only a panic on the job thread ends it without a result.
            Err(TryRecvError::Disconnected) => {
                Some(Err(GitError::Rejected("internal error: the job ended early".to_owned())))
            }
        }
    }
}

impl Drop for RunningJob {
    fn drop(&mut self) {
        self.cancel.cancel();
        if let Some(thread) = self.thread.take() {
            // A panic was already reported by the panic hook.
            let _ = thread.join();
        }
    }
}
