//! Things that are read only when the user opens them: who wrote a file, and statistics.

use std::path::PathBuf;

use super::App;
use super::job::Job;
use crate::git::blame::Blame;
use crate::git::statistics::Statistics;

/// Which version of which file is explained line by line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlameTarget {
    pub path: PathBuf,
    /// A commit id; the file as it is now without one.
    pub revision: Option<String>,
}

/// Something to read, and what came of it.
#[derive(Debug)]
pub enum Report<T> {
    NotRequested,
    Reading,
    Ready(T),
    Failed(String),
}

impl<T> Report<T> {
    pub fn is_reading(&self) -> bool {
        matches!(self, Self::Reading)
    }
}

pub struct Reports {
    pub blame_target: Option<BlameTarget>,
    pub blame: Report<Blame>,
    pub statistics: Report<Statistics>,
}

impl Reports {
    pub(super) fn new() -> Self {
        Self { blame_target: None, blame: Report::NotRequested, statistics: Report::NotRequested }
    }

    pub(super) fn is_waiting(&self) -> bool {
        self.blame.is_reading() || self.statistics.is_reading()
    }

    pub(super) fn next_job(&self) -> Option<Job> {
        if self.blame.is_reading()
            && let Some(target) = &self.blame_target
        {
            return Some(Job::ReadBlame(target.clone()));
        }
        self.statistics.is_reading().then_some(Job::ReadStatistics)
    }

    pub(super) fn apply_blame(&mut self, target: &BlameTarget, blame: Report<Blame>) {
        // Another file may have been opened in the meantime.
        if self.blame_target.as_ref() == Some(target) {
            self.blame = blame;
        }
    }
}

impl App {
    pub fn read_blame(&mut self, target: BlameTarget) {
        self.reports.blame_target = Some(target);
        self.reports.blame = Report::Reading;
        self.cancel_running(|job| matches!(job, Job::ReadBlame(_)));
    }

    pub fn read_statistics(&mut self) {
        self.reports.statistics = Report::Reading;
    }
}
