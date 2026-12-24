//! What the screen shows, and which git work is needed to keep it true.
//!
//! One job runs at a time. Changes to the state only mark parts as outdated;
//! `App::advance` then picks the next job, so moving quickly through a list
//! never builds up a queue of diffs nobody will look at.

use std::path::Path;

use crate::git::actions::CommitOutcome;
use crate::git::diff::{Comparison, DiffLine};
use crate::git::history::{Commit, PAGE_SIZE};
use crate::git::status::WorkingTree;
use crate::git::{FileChange, GitError, Repository};

pub mod cursor;
mod job;
mod keys;
pub mod message;

use cursor::{Cursor, Scroll};
use job::{Action, Findings, Job, RunningJob};
use message::MessageEditor;

/// The next page is read when the selection gets this close to the last loaded commit.
const PAGE_MARGIN: usize = 50;
/// The first history row stands for the uncommitted changes.
const WORKING_TREE_ROW: usize = 0;
const WAIT_FOR_ACTION: &str = "An action is running; press Esc to cancel it";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    History,
    Files,
    Diff,
}

/// What receives the keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dialog {
    None,
    CommitMessage,
    Error { explanation: String, scroll: Scroll },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    pub comparison: Comparison,
    pub change: FileChange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paging {
    MoreToLoad,
    AllLoaded,
    /// Loading failed or was cancelled; reloading tries again.
    Stopped,
}

pub struct History {
    head: Option<String>,
    pub commits: Vec<Commit>,
    pub paging: Paging,
    pub cursor: Cursor,
}

impl History {
    fn starting_at(head: Option<String>) -> Self {
        let paging = if head.is_some() { Paging::MoreToLoad } else { Paging::AllLoaded };
        Self { head, commits: Vec::new(), paging, cursor: Cursor::default() }
    }

    pub fn row_count(&self) -> usize {
        self.commits.len() + 1
    }

    pub fn selected_commit(&self) -> Option<&Commit> {
        self.commits.get(self.cursor.selected().checked_sub(1)?)
    }

    fn next_page(&self) -> Option<Job> {
        let near_end = self.cursor.selected() + PAGE_MARGIN >= self.commits.len();
        let head = self.head.clone().filter(|_| near_end && self.paging == Paging::MoreToLoad)?;
        Some(Job::ReadCommits { head, skip: self.commits.len() })
    }

    /// A page may arrive after the history it belongs to was replaced.
    fn expects(&self, job: &Job) -> bool {
        matches!(job, Job::ReadCommits { head, skip }
            if Some(head) == self.head.as_ref() && *skip == self.commits.len())
    }

    fn append(&mut self, page: Vec<Commit>) {
        if page.len() < PAGE_SIZE {
            self.paging = Paging::AllLoaded;
        }
        self.commits.extend(page);
    }
}

#[derive(Default)]
pub struct Files {
    pub entries: Vec<FileEntry>,
    pub cursor: Cursor,
}

impl Files {
    pub fn selected(&self) -> Option<&FileEntry> {
        self.entries.get(self.cursor.selected())
    }

    /// Keeps the selected file if it is still listed, otherwise the selected position.
    fn replace(&mut self, entries: Vec<FileEntry>) {
        let same_file = self.selected().and_then(|selected| {
            entries.iter().position(|entry| {
                entry.comparison == selected.comparison && entry.change.path == selected.change.path
            })
        });
        self.entries = entries;
        self.cursor.select(same_file.unwrap_or(self.cursor.selected()), self.entries.len());
    }
}

#[derive(Default)]
pub struct DiffView {
    /// `None` until the diff of the selected file has been read.
    pub lines: Option<Vec<DiffLine>>,
    pub scroll: Scroll,
    pub first_column: usize,
}

/// Parts of the state that no longer match the repository or the selection.
#[derive(Default)]
struct Outdated {
    working_tree: bool,
    commit_files: bool,
    diff: bool,
}

pub struct App {
    repository: Repository,
    pub focus: Panel,
    pub dialog: Dialog,
    pub working_tree: WorkingTree,
    pub history: History,
    pub files: Files,
    pub diff: DiffView,
    pub message: MessageEditor,
    pub notice: String,
    outdated: Outdated,
    requested_action: Option<Action>,
    running: Option<RunningJob>,
    should_quit: bool,
}

impl App {
    pub fn new(repository: Repository) -> Self {
        Self {
            repository,
            focus: Panel::History,
            dialog: Dialog::None,
            working_tree: WorkingTree::default(),
            history: History::starting_at(None),
            files: Files::default(),
            diff: DiffView::default(),
            message: MessageEditor::default(),
            notice: String::new(),
            outdated: Outdated { working_tree: true, ..Outdated::default() },
            requested_action: None,
            running: None,
            should_quit: false,
        }
    }

    pub fn repository_root(&self) -> &Path {
        self.repository.root()
    }

    pub fn should_quit(&self) -> bool {
        self.should_quit
    }

    pub fn is_busy(&self) -> bool {
        self.running.is_some()
    }

    /// Whether git is changing the repository right now, or is about to.
    pub fn is_acting(&self) -> bool {
        self.requested_action.is_some()
            || self.running.as_ref().is_some_and(|running| matches!(running.job(), Job::Act(_)))
    }

    /// Takes in the result of the running job, if it is ready, and starts the next one.
    pub fn advance(&mut self) {
        if let Some(result) = self.running.as_ref().and_then(RunningJob::poll)
            && let Some(finished) = self.running.take()
        {
            self.apply(finished.job(), result);
        }
        if self.running.is_none() {
            self.running = self.next_job().map(|job| RunningJob::start(job, &self.repository));
        }
    }

    fn next_job(&mut self) -> Option<Job> {
        if let Some(action) = self.requested_action.take() {
            return Some(Job::Act(action));
        }
        if std::mem::take(&mut self.outdated.working_tree) {
            return Some(Job::ReadWorkingTree);
        }
        if std::mem::take(&mut self.outdated.commit_files)
            && let Some(commit) = self.history.selected_commit()
        {
            return Some(Job::ReadCommitFiles { id: commit.id.clone() });
        }
        if std::mem::take(&mut self.outdated.diff)
            && let Some(entry) = self.files.selected()
        {
            return Some(Job::ReadDiff(entry.clone()));
        }
        self.history.next_page()
    }

    fn apply(&mut self, job: &Job, result: Result<Findings, GitError>) {
        if matches!(job, Job::Act(_)) {
            // Even a failed or cancelled action may have changed something.
            self.outdated.working_tree = true;
        }
        match result {
            Ok(findings) => self.apply_findings(job, findings),
            // Whoever cancelled the job has already updated the state.
            Err(error) if error.is_cancellation() => {}
            Err(error) => self.apply_failure(job, &error),
        }
    }

    fn apply_findings(&mut self, job: &Job, findings: Findings) {
        match findings {
            Findings::WorkingTree(tree) => self.apply_working_tree(tree),
            Findings::Commits(page) => {
                if self.history.expects(job) {
                    self.history.append(page);
                }
            }
            Findings::CommitFiles(changes) => self.apply_commit_files(job, changes),
            Findings::Diff(lines) => {
                if matches!(job, Job::ReadDiff(entry) if self.files.selected() == Some(entry)) {
                    self.diff.lines = Some(lines);
                }
            }
            Findings::IndexChanged => {
                let is_staging = matches!(job, Job::Act(Action::Stage(_)));
                self.notice = if is_staging { "Staged" } else { "Unstaged" }.to_owned();
            }
            Findings::Committed(outcome) => {
                self.message.clear();
                self.notice = match outcome {
                    CommitOutcome::Completed => "Committed",
                    CommitOutcome::HooksInterrupted => "Committed, but its last hook was stopped",
                }
                .to_owned();
            }
        }
    }

    fn apply_failure(&mut self, job: &Job, error: &GitError) {
        match job {
            Job::ReadCommits { .. } => self.history.paging = Paging::Stopped,
            Job::ReadDiff(_) => self.diff.lines = Some(vec![DiffLine::note("The diff could not be read")]),
            _ => {}
        }
        if self.dialog == Dialog::CommitMessage {
            // A failed read must not interrupt typing. Actions cannot run while the dialog is open.
            self.notice = error.to_string();
        } else {
            self.notice = "Failed".to_owned();
            // Hooks usually explain themselves in their last lines.
            self.dialog = Dialog::Error { explanation: error.to_string(), scroll: Scroll::at_end() };
        }
    }

    fn apply_working_tree(&mut self, tree: WorkingTree) {
        if tree.head != self.history.head {
            self.history = History::starting_at(tree.head.clone());
        }
        self.working_tree = tree;
        if self.history.cursor.selected() == WORKING_TREE_ROW {
            self.show_files(working_tree_entries(&self.working_tree));
        }
    }

    fn apply_commit_files(&mut self, job: &Job, changes: Vec<FileChange>) {
        let Job::ReadCommitFiles { id } = job else { return };
        if self.history.selected_commit().is_some_and(|commit| commit.id == *id) {
            let comparison = Comparison::Commit { id: id.clone() };
            let entry = |change| FileEntry { comparison: comparison.clone(), change };
            self.show_files(changes.into_iter().map(entry).collect());
        }
    }

    fn show_files(&mut self, entries: Vec<FileEntry>) {
        let previous = self.files.selected().cloned();
        self.files.replace(entries);
        if self.files.selected() == previous.as_ref() {
            // The file may have been edited; its old diff stays until the new one is read.
            self.outdated.diff = true;
        } else {
            self.reset_diff();
        }
    }

    fn reset_diff(&mut self) {
        self.diff = DiffView::default();
        self.outdated.diff = true;
        self.cancel_running(|job| matches!(job, Job::ReadDiff(_)));
    }

    /// Called after another history row was selected.
    fn reset_files(&mut self) {
        self.files = Files::default();
        self.reset_diff();
        self.cancel_running(|job| matches!(job, Job::ReadCommitFiles { .. }));
        if self.history.cursor.selected() == WORKING_TREE_ROW {
            self.files.replace(working_tree_entries(&self.working_tree));
        } else {
            self.outdated.commit_files = true;
        }
    }

    fn scroll_diff_right(&mut self, columns: usize) {
        let widths = self.diff.lines.iter().flatten().map(|line| line.text.chars().count());
        let last_column = widths.max().unwrap_or(0).saturating_sub(1);
        self.diff.first_column = (self.diff.first_column + columns).min(last_column);
    }

    fn reload(&mut self) {
        self.history = History::starting_at(None);
        self.reset_files();
        self.outdated.working_tree = true;
        self.cancel_running(|job| !matches!(job, Job::Act(_)));
        self.notice = "Reloaded".to_owned();
    }

    fn request(&mut self, action: Action, notice: &str) {
        if self.is_acting() {
            self.notice = WAIT_FOR_ACTION.to_owned();
            return;
        }
        self.requested_action = Some(action);
        if self.history.selected_commit().is_some() {
            self.outdated.commit_files = true;
        }
        self.notice = notice.to_owned();
        // The action makes the reload that follows it necessary anyway.
        self.cancel_running(|_| true);
        self.outdated.diff = true;
    }

    fn cancel_running(&self, matches: impl FnOnce(&Job) -> bool) {
        if let Some(running) = self.running.as_ref().filter(|running| matches(running.job())) {
            running.cancel();
        }
    }

    fn cancel_by_user(&mut self) {
        self.requested_action = None;
        let Some(running) = &self.running else { return };
        if matches!(running.job(), Job::ReadCommits { .. }) {
            self.history.paging = Paging::Stopped;
        }
        if matches!(running.job(), Job::ReadDiff(_)) && self.diff.lines.is_none() {
            self.diff.lines = Some(vec![DiffLine::note("Cancelled, r reloads")]);
        }
        running.cancel();
        // An action may still turn out to have finished; `apply` has the last word.
        self.notice = "Cancelled".to_owned();
    }

    fn open_commit_dialog(&mut self) {
        if self.is_acting() {
            self.notice = WAIT_FOR_ACTION.to_owned();
        } else if self.working_tree.staged.is_empty() {
            self.notice = "Nothing is staged".to_owned();
        } else {
            self.dialog = Dialog::CommitMessage;
        }
    }

    fn submit_commit(&mut self) {
        if self.message.text().trim().is_empty() {
            self.notice = "The commit message is empty".to_owned();
            return;
        }
        self.dialog = Dialog::None;
        self.request(Action::Commit { message: self.message.text().to_owned() }, "Committing…");
    }

    fn stage_selected(&mut self) {
        if let Some(entry) =
            self.files.selected().filter(|entry| entry.comparison == Comparison::IndexToWorkTree)
        {
            self.request(Action::Stage(entry.change.clone()), "Staging…");
        }
    }

    fn unstage_selected(&mut self) {
        if let Some(entry) = self.files.selected().filter(|entry| entry.comparison == Comparison::HeadToIndex)
        {
            self.request(Action::Unstage(entry.change.clone()), "Unstaging…");
        }
    }

    fn toggle_selected(&mut self) {
        self.stage_selected();
        if !self.is_acting() {
            self.unstage_selected();
        }
    }
}

fn working_tree_entries(tree: &WorkingTree) -> Vec<FileEntry> {
    let unstaged = tree.unstaged.iter().map(|change| (Comparison::IndexToWorkTree, change));
    let staged = tree.staged.iter().map(|change| (Comparison::HeadToIndex, change));
    unstaged
        .chain(staged)
        .map(|(comparison, change)| FileEntry { comparison, change: change.clone() })
        .collect()
}
