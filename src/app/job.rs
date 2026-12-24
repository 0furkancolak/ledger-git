//! Git work on a background thread, so the screen stays responsive.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::{self, JoinHandle};

use super::FileEntry;
use crate::git::actions::CommitOutcome;
use crate::git::diff::DiffLine;
use crate::git::history::Commit;
use crate::git::status::WorkingTree;
use crate::git::{FileChange, GitError, Repository};
use crate::process::CancelToken;

#[derive(Clone, Debug)]
pub enum Job {
    ReadWorkingTree,
    ReadCommits { head: String, skip: usize, count: usize },
    ReadCommitFiles { id: String },
    ReadDiff(FileEntry),
    Act(Action),
}

/// Something the user asked for that changes the repository.
#[derive(Clone, Debug)]
pub enum Action {
    Stage(FileChange),
    Unstage(FileChange),
    Commit { message: String },
}

#[derive(Debug)]
pub enum Findings {
    WorkingTree(WorkingTree),
    Commits(Vec<Commit>),
    CommitFiles(Vec<FileChange>),
    Diff(Vec<DiffLine>),
    IndexChanged,
    Committed(CommitOutcome),
}

impl Job {
    fn run(&self, repository: &Repository, cancel: &CancelToken) -> Result<Findings, GitError> {
        match self {
            Self::ReadWorkingTree => repository.working_tree(cancel).map(Findings::WorkingTree),
            Self::ReadCommits { head, skip, count } => {
                repository.commits(head, *skip, *count, cancel).map(Findings::Commits)
            }
            Self::ReadCommitFiles { id } => repository.commit_files(id, cancel).map(Findings::CommitFiles),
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
            Self::Stage(change) | Self::Unstage(change) => Some(change),
            Self::Commit { .. } => None,
        }
    }

    fn run(&self, repository: &Repository, cancel: &CancelToken) -> Result<Findings, GitError> {
        match self {
            Self::Stage(change) => repository.stage(change, cancel).map(|()| Findings::IndexChanged),
            Self::Unstage(change) => repository.unstage(change, cancel).map(|()| Findings::IndexChanged),
            Self::Commit { message } => repository.commit(message, cancel).map(Findings::Committed),
        }
    }
}

/// Dropping a running job cancels it and waits until its processes are gone.
pub struct RunningJob {
    job: Job,
    cancel: CancelToken,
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
        Self { job, cancel, result, thread: Some(thread) }
    }

    pub fn job(&self) -> &Job {
        &self.job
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
