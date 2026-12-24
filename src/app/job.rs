//! Git work on a background thread, so the screen stays responsive.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::files::FileEntry;
use super::history::Source;
use crate::git::actions::CommitOutcome;
use crate::git::diff::{Diff, Hunk};
use crate::git::history::Commit;
use crate::git::snapshot::Snapshot;
use crate::git::{FileChange, GitError, Repository};
use crate::process::CancelToken;

#[derive(Clone, Debug)]
pub enum Job {
    LookAtRepository { reason: LookReason, watched_file: Option<PathBuf> },
    ReadCommits { source: Source, skip: usize, count: usize },
    ReadCommitDetails { id: String },
    ReadDiff(FileEntry),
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
    StageHunk { change: FileChange, hunk: Hunk },
    UnstageHunk { change: FileChange, hunk: Hunk },
    Commit { message: String },
    Switch { branch: String },
}

#[derive(Debug)]
pub enum Findings {
    Snapshot(Box<Snapshot>),
    Commits(Vec<Commit>),
    CommitDetails { message: String, files: Vec<FileChange> },
    Diff(Diff),
    Staged,
    Unstaged,
    Switched,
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
            Self::ReadCommitDetails { id } => Ok(Findings::CommitDetails {
                message: repository.commit_message(id, cancel)?,
                files: repository.commit_files(id, cancel)?,
            }),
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
            | Self::UnstageHunk { change, .. } => Some(change),
            Self::Commit { .. } | Self::Switch { .. } => None,
        }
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
