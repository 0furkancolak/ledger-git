//! What is shown, and which git work is needed to keep it true. The terminal screen and the
//! window both draw this state and pass on what the user does.
//!
//! One job runs at a time. Changes to the state only mark parts as outdated;
//! `App::advance` then picks the next job, so moving quickly through a list
//! never builds up a queue of diffs nobody will look at.

use std::collections::{HashSet, VecDeque};
use std::path::Path;

use crate::git::actions::CommitOutcome;
use crate::git::branches::Branch;
use crate::git::diff::{Comparison, Diff, Hunk};
use crate::git::filter::Filter;
use crate::git::history::Commit;
use crate::git::snapshot::Snapshot;
use crate::git::{ChangeKind, FileChange, GitError, Repository};

pub mod cursor;
pub mod files;
pub mod graph;
pub mod history;
mod job;
mod keys;
pub mod message;
pub mod page;
mod refresh;
pub mod reports;
pub mod subject;

use cursor::{Cursor, Scroll};
use files::{DiffView, FileEntry, FileOrder, Files, working_tree_entries};
use history::{History, Paging, Source};
use job::{Action, Findings, Job, LookReason, RunningJob};
use message::MessageEditor;
use refresh::RefreshTimer;
use reports::{Report, Reports};
use subject::{Details, Subject};

/// The notice after something did not work, next to the explanation.
const FAILED: &str = "Failed";
const KEY_IGNORED: &str = "Key ignored, the previous action was still running";
const HUNK_KEY_IGNORED: &str = "Key ignored, the diff was still being read";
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
    Search,
    Branches(Cursor),
    /// The whole message of the selected commit.
    CommitDetails(Scroll),
    Help(Scroll),
    Error {
        explanation: String,
        scroll: Scroll,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    News,
    Problem,
}

/// Which branches the history starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    CurrentBranch,
    AllBranches,
}

/// Parts of the state that no longer match the repository or the selection.
#[derive(Default)]
struct Outdated {
    repository: bool,
    details: bool,
    diff: bool,
}

pub struct App {
    repository: Repository,
    pub focus: Panel,
    pub dialog: Dialog,
    pub snapshot: Snapshot,
    pub scope: Scope,
    pub history: History,
    pub files: Files,
    pub diff: DiffView,
    pub message: MessageEditor,
    pub search_input: MessageEditor,
    pub notice: String,
    pub notice_kind: NoticeKind,
    /// Counts the notices, because the same text may be news again.
    pub notice_number: usize,
    /// Shown instead of the selected history row.
    visited: Option<Subject>,
    pub reports: Reports,
    /// The whole message of the selected commit, once it has been read.
    pub commit_message: Option<String>,
    pub file_order: FileOrder,
    /// The last history row on the screen, for a view that scrolls without selecting.
    pub last_visible_commit: usize,
    /// Before this, an empty list of files does not mean that there are none.
    pub are_files_known: bool,
    /// Whether the repository has been read at least once.
    has_looked: bool,
    query: Option<String>,
    outdated: Outdated,
    /// Everything is read again, even what does not seem to have changed.
    is_reloading: bool,
    refresh: RefreshTimer,
    /// Waiting for their turn, so quick key presses are not lost.
    requested_actions: VecDeque<Action>,
    running: Option<RunningJob>,
    should_quit: bool,
}

impl App {
    pub fn new(repository: Repository) -> Self {
        Self {
            repository,
            focus: Panel::History,
            dialog: Dialog::None,
            snapshot: Snapshot::default(),
            scope: Scope::CurrentBranch,
            history: History::empty(),
            files: Files::default(),
            diff: DiffView::default(),
            message: MessageEditor::default(),
            search_input: MessageEditor::default(),
            notice: String::new(),
            notice_kind: NoticeKind::News,
            notice_number: 0,
            visited: None,
            reports: Reports::new(),
            commit_message: None,
            file_order: FileOrder::ByPath,
            last_visible_commit: 0,
            are_files_known: true,
            has_looked: false,
            query: None,
            outdated: Outdated { repository: true, ..Outdated::default() },
            is_reloading: false,
            refresh: RefreshTimer::new(),
            requested_actions: VecDeque::new(),
            running: None,
            should_quit: false,
        }
    }

    pub fn repository_root(&self) -> &Path {
        self.repository.root()
    }

    /// Stops everything and waits until no git process is left.
    pub fn shut_down(&mut self) {
        self.should_quit = true;
        self.requested_actions.clear();
        self.running = None;
    }

    /// The name of the current branch, or `detached`.
    pub fn branch_label(&self) -> &str {
        // Git itself writes a detached HEAD as `(detached)`.
        self.snapshot.tree.branch.trim_matches(['(', ')'])
    }

    /// Before this, an empty list does not mean that there is nothing.
    pub fn has_looked(&self) -> bool {
        self.has_looked
    }

    pub fn query(&self) -> Option<&str> {
        self.query.as_deref()
    }

    pub fn should_quit(&self) -> bool {
        self.should_quit
    }

    /// Whether the user is waiting for something. Routine looks at the repository do not count.
    pub fn is_busy(&self) -> bool {
        let is_working = self.running.as_ref().is_some_and(|running| !is_routine(running.job()));
        is_working || self.has_pending_work()
    }

    fn has_pending_work(&self) -> bool {
        !self.requested_actions.is_empty()
            || self.outdated.repository
            || (self.outdated.details && self.subject() != Subject::WorkingTree)
            || (self.outdated.diff && self.files.selected().is_some())
            || self.reports.is_waiting()
            || self.history.needs_page(self.last_visible_commit)
    }

    /// What the listed files belong to.
    pub fn subject(&self) -> Subject {
        match (&self.visited, self.history.selected_commit()) {
            (Some(visited), _) => visited.clone(),
            (None, Some(commit)) => Subject::Commit { id: commit.id.clone() },
            (None, None) => Subject::WorkingTree,
        }
    }

    /// Whether git is changing the repository right now, or is about to.
    pub fn is_acting(&self) -> bool {
        self.unfinished_actions().next().is_some()
    }

    fn unfinished_actions(&self) -> impl Iterator<Item = &Action> {
        let running = self.running.as_ref().and_then(|running| match running.job() {
            Job::Act(action) => Some(action),
            _ => None,
        });
        running.into_iter().chain(&self.requested_actions)
    }

    /// Takes in the result of the running job, if it is ready, and starts the next one.
    /// Returns whether anything may look different now.
    pub fn advance(&mut self) -> bool {
        if self.should_quit {
            return false;
        }
        let was_busy = self.is_busy();
        let mut has_changed = false;
        if let Some(result) = self.running.as_ref().and_then(RunningJob::poll)
            && let Some(finished) = self.running.take()
        {
            has_changed = self.apply(&finished, result);
        }
        if self.running.is_none() {
            self.running = self.next_job().map(|job| RunningJob::start(job, &self.repository));
        }
        has_changed || was_busy != self.is_busy()
    }

    fn next_job(&mut self) -> Option<Job> {
        if let Some(action) = self.requested_actions.pop_front() {
            return Some(Job::Act(action));
        }
        if std::mem::take(&mut self.outdated.repository) {
            return Some(self.look_at_repository(LookReason::Requested));
        }
        let subject = self.subject();
        if std::mem::take(&mut self.outdated.details) && subject != Subject::WorkingTree {
            return Some(Job::ReadDetails(subject));
        }
        if std::mem::take(&mut self.outdated.diff)
            && let Some(entry) = self.files.selected()
        {
            return Some(Job::ReadDiff(entry.clone()));
        }
        if self.history.needs_page(self.last_visible_commit) {
            return Some(self.history.next_page());
        }
        if let Some(job) = self.reports.next_job() {
            return Some(job);
        }
        self.refresh.is_due().then(|| self.look_at_repository(LookReason::Routine))
    }

    fn look_at_repository(&self, reason: LookReason) -> Job {
        let is_work_tree_file = |entry: &&FileEntry| entry.comparison == Comparison::IndexToWorkTree;
        let watched_file = self.files.selected().filter(is_work_tree_file);
        Job::LookAtRepository { reason, watched_file: watched_file.map(|entry| entry.change.path.clone()) }
    }

    fn apply(&mut self, finished: &RunningJob, result: Result<Findings, GitError>) -> bool {
        let job = finished.job();
        if matches!(job, Job::Act(_)) {
            // Even a failed or cancelled action may have changed something.
            self.outdated.repository = true;
        }
        if matches!(job, Job::LookAtRepository { .. }) {
            self.refresh.finished(finished.elapsed());
        }
        match result {
            Ok(Findings::Snapshot(snapshot)) if is_routine(job) && *snapshot == self.snapshot => {
                return false;
            }
            Ok(findings) => self.apply_findings(job, findings),
            // Whoever cancelled the job has already updated the state.
            Err(error) if error.is_cancellation() => {}
            Err(error) => self.apply_failure(job, &error),
        }
        true
    }

    fn apply_findings(&mut self, job: &Job, findings: Findings) {
        match findings {
            Findings::Snapshot(snapshot) => self.apply_snapshot(*snapshot),
            Findings::Commits(page) => self.apply_commits(job, page),
            Findings::Details(details) => self.apply_details(job, details),
            Findings::Blame(blame) => {
                if let Job::ReadBlame(target) = job {
                    self.reports.apply_blame(target, Report::Ready(blame));
                }
            }
            Findings::Statistics(statistics) => self.reports.statistics = Report::Ready(statistics),
            Findings::Diff(diff) => {
                if matches!(job, Job::ReadDiff(entry) if self.files.selected() == Some(entry)) {
                    self.diff.show(diff);
                }
            }
            // Otherwise the end of the action would hide at once that a key had no effect.
            Findings::Staged | Findings::Unstaged
                if [KEY_IGNORED, HUNK_KEY_IGNORED].contains(&self.notice.as_str()) => {}
            Findings::Staged => self.notify("Staged"),
            Findings::Unstaged => self.notify("Unstaged"),
            Findings::Switched => self.notify("Switched branch"),
            Findings::Done(notice) => self.notify(notice),
            Findings::Committed(outcome) => {
                self.message.clear();
                self.snapshot.tree.prepared_message = None;
                self.notify(match outcome {
                    CommitOutcome::Completed => "Committed",
                    CommitOutcome::HooksInterrupted => "Committed, but its last hook was stopped",
                });
            }
        }
    }

    fn apply_failure(&mut self, job: &Job, error: &GitError) {
        match job {
            Job::ReadCommits { .. } => self.history.paging = Paging::Stopped,
            Job::ReadDiff(_) => self.diff.show(Diff::note("The diff could not be read")),
            // These have a page of their own that explains it.
            Job::ReadBlame(target) => {
                self.reports.apply_blame(target, Report::Failed(error.to_string()));
                return;
            }
            Job::ReadStatistics => {
                self.reports.statistics = Report::Failed(error.to_string());
                return;
            }
            _ => {}
        }
        if is_routine(job) || self.is_writing() {
            // Nobody asked for this right now, so it must not interrupt anything. Actions cannot
            // run while something is being written.
            self.show_notice(&error.to_string(), NoticeKind::Problem);
        } else {
            self.show_notice(FAILED, NoticeKind::Problem);
            // Hooks usually explain themselves in their last lines.
            self.dialog = Dialog::Error { explanation: error.to_string(), scroll: Scroll::at_end() };
        }
    }

    fn is_writing(&self) -> bool {
        matches!(self.dialog, Dialog::CommitMessage | Dialog::Search)
    }

    fn apply_snapshot(&mut self, snapshot: Snapshot) {
        let have_refs_changed = snapshot.refs != self.snapshot.refs;
        self.snapshot = snapshot;
        self.has_looked = true;
        let source = self.wanted_source();
        if std::mem::take(&mut self.is_reloading) || have_refs_changed || source != *self.history.source() {
            self.history.restart_from(source);
        }
        if self.subject() == Subject::WorkingTree {
            self.show_files(working_tree_entries(&self.snapshot.tree, self.file_order));
        }
    }

    fn wanted_source(&self) -> Source {
        let mut tips: Vec<String> = self.snapshot.tree.head.iter().cloned().collect();
        if self.scope == Scope::AllBranches {
            let mut listed: HashSet<String> = tips.iter().cloned().collect();
            let branch_tips = self.snapshot.refs.branches.iter().map(|branch| branch.tip.clone());
            tips.extend(branch_tips.filter(|tip| listed.insert(tip.clone())));
        }
        Source { tips, query: self.query.clone() }
    }

    fn apply_commits(&mut self, job: &Job, page: Vec<Commit>) {
        let Job::ReadCommits { source, skip, count } = job else { return };
        if !self.history.expects(source, *skip) {
            return;
        }
        let had_commit_selected = self.history.selected_commit().is_some();
        self.history.add_page(page, *count);
        if had_commit_selected && self.history.selected_commit().is_none() {
            self.reset_files();
        }
    }

    fn apply_details(&mut self, job: &Job, details: Details) {
        if matches!(job, Job::ReadDetails(subject) if *subject == self.subject()) {
            self.commit_message = details.message;
            self.are_files_known = true;
            self.show_files(details.files);
        }
    }

    fn show_files(&mut self, entries: Vec<FileEntry>) {
        let previous = self.files.selected().cloned();
        self.files.replace(entries, self.file_order);
        if previous.is_none() {
            self.select_searched_file();
        }
        if self.files.selected() == previous.as_ref() {
            // The file may have been edited; its old diff stays until the new one is read.
            self.outdated.diff = true;
        } else {
            self.reset_diff();
        }
    }

    /// In the history of a file, only that file of a commit is of interest.
    fn select_searched_file(&mut self) {
        let filter = self.query.as_deref().and_then(|query| Filter::parse(query).ok());
        let Some(path) = filter.and_then(|filter| filter.path) else { return };
        let entries = &self.files.entries;
        if let Some(position) = entries.iter().position(|entry| entry.change.path.starts_with(&path)) {
            self.files.cursor.select(position, entries.len());
        }
    }

    fn reset_diff(&mut self) {
        self.diff.clear();
        self.outdated.diff = true;
        self.cancel_running(|job| is_routine(job) || matches!(job, Job::ReadDiff(_)));
    }

    /// Called after another history row was selected, or something else was opened.
    fn reset_files(&mut self) {
        self.files = Files::default();
        self.commit_message = None;
        self.reset_diff();
        self.cancel_running(|job| matches!(job, Job::ReadDetails(_)));
        self.are_files_known = self.subject() == Subject::WorkingTree;
        if self.are_files_known {
            self.files.replace(working_tree_entries(&self.snapshot.tree, self.file_order), self.file_order);
        } else {
            self.outdated.details = true;
        }
    }

    fn request(&mut self, action: Action, notice: &str) {
        if self.unfinished_actions().any(|unfinished| !action.can_follow(unfinished)) {
            self.notify(KEY_IGNORED);
            return;
        }
        self.requested_actions.push_back(action);
        if self.subject() != Subject::WorkingTree {
            self.outdated.details = true;
        }
        self.notify(notice);
        // The action makes the reload that follows it necessary anyway.
        self.cancel_running(|job| !matches!(job, Job::Act(_)));
        self.outdated.diff = true;
    }

    fn cancel_running(&self, matches: impl FnOnce(&Job) -> bool) {
        if let Some(running) = self.running.as_ref().filter(|running| matches(running.job())) {
            running.cancel();
        }
    }

    pub fn notify(&mut self, notice: &str) {
        self.show_notice(notice, NoticeKind::News);
    }

    fn show_notice(&mut self, notice: &str, kind: NoticeKind) {
        notice.clone_into(&mut self.notice);
        self.notice_kind = kind;
        self.notice_number += 1;
    }
}

/// What the user can do. Both interfaces call these.
impl App {
    pub fn select_commit_row(&mut self, row: usize) {
        let before = self.history.cursor.selected();
        self.history.cursor.select(row, self.history.row_count());
        if self.history.cursor.selected() != before {
            self.reset_files();
        }
    }

    pub fn select_file_row(&mut self, row: usize) {
        let before = self.files.cursor.selected();
        self.files.cursor.select(row, self.files.entries.len());
        if self.files.cursor.selected() != before {
            self.reset_diff();
        }
    }

    /// Reads everything again. What is on the screen stays until its replacement arrives.
    pub fn reload(&mut self) {
        self.is_reloading = true;
        self.outdated = Outdated { repository: true, details: true, diff: true };
        self.cancel_running(|job| !matches!(job, Job::Act(_)));
        self.notify("Reloaded");
    }

    pub fn cancel(&mut self) {
        if !self.requested_actions.is_empty() {
            self.requested_actions.clear();
            self.notify("Cancelled");
        }
        let Some(running) = self.running.as_ref().filter(|running| !is_routine(running.job())) else {
            return;
        };
        match running.job() {
            Job::Act(Action::Switch { .. }) => {
                self.notify("Switching branches cannot be cancelled");
                return;
            }
            Job::Act(action) if action.is_all_or_nothing() => {
                self.notify("This cannot be cancelled halfway");
                return;
            }
            Job::ReadBlame(target) => {
                self.reports.apply_blame(target, Report::Failed("Cancelled".to_owned()));
            }
            Job::ReadStatistics => self.reports.statistics = Report::Failed("Cancelled".to_owned()),
            Job::ReadCommits { .. } => self.history.paging = Paging::Stopped,
            Job::ReadDiff(_) if self.diff.content.is_none() => {
                self.diff.show(Diff::note("Cancelled, r reloads"));
            }
            _ => {}
        }
        self.cancel_running(|_| true);
        // An action may still turn out to have finished; `apply` has the last word.
        self.notify("Cancelled");
    }

    /// Lists only the commits that match, or all of them when there is nothing to search for.
    pub fn search(&mut self, query: &str) {
        let query = Some(query.trim()).filter(|query| !query.is_empty()).map(str::to_owned);
        if query != self.query {
            self.query = query;
            self.restart_history();
        }
        // The commit that is open may be one of those found.
        let previous = self.files.selected().cloned();
        if self.subject() != Subject::WorkingTree {
            self.select_searched_file();
        }
        if self.files.selected() != previous.as_ref() {
            self.reset_diff();
        }
    }

    pub fn set_scope(&mut self, scope: Scope) {
        if scope != self.scope {
            self.scope = scope;
            self.restart_history();
        }
    }

    fn restart_history(&mut self) {
        self.history.restart_from(self.wanted_source());
        self.cancel_running(|job| is_routine(job) || matches!(job, Job::ReadCommits { .. }));
    }

    pub fn switch_to(&mut self, branch: &Branch) {
        if branch.is_current {
            self.notify("Already on this branch");
        } else {
            self.request(Action::Switch { branch: branch.name.clone() }, "Switching…");
        }
    }

    /// Shows the files of something other than the selected history row, or of that row again.
    pub fn visit(&mut self, subject: Option<Subject>) {
        if subject != self.visited {
            let before = self.subject();
            self.visited = subject;
            if self.subject() != before {
                self.reset_files();
            }
        }
    }

    /// Selects a commit in the history. One that is not loaded yet is searched for.
    pub fn show_commit(&mut self, id: &str) {
        match self.history.commits.iter().position(|commit| commit.id == id) {
            Some(index) => self.select_commit_row(index + 1),
            None => self.search(id),
        }
    }

    pub fn create_branch(&mut self, name: &str, commit: &str) {
        if let Some(name) = self.usable_name(name) {
            self.request(Action::CreateBranch { name, commit: commit.to_owned() }, "Creating the branch…");
        }
    }

    pub fn create_tag(&mut self, name: &str, commit: &str) {
        if let Some(name) = self.usable_name(name) {
            self.request(Action::CreateTag { name, commit: commit.to_owned() }, "Creating the tag…");
        }
    }

    /// Git knows the other rules for names, and explains them.
    fn usable_name(&mut self, name: &str) -> Option<String> {
        let name = name.trim();
        if name.is_empty() {
            self.notify("A name is needed");
        }
        (!name.is_empty()).then(|| name.to_owned())
    }

    /// Puts all uncommitted changes away.
    pub fn stash(&mut self, message: &str) {
        if self.snapshot.tree.change_count() == 0 {
            self.notify("There is nothing to stash");
        } else {
            self.request(Action::Stash { message: message.to_owned() }, "Stashing…");
        }
    }

    pub fn apply_stash(&mut self, id: &str) {
        self.request(Action::ApplyStash { id: id.to_owned() }, "Applying the stash…");
    }

    pub fn fetch(&mut self) {
        self.request(Action::Fetch, "Fetching…");
    }

    pub fn can_commit(&self) -> bool {
        !self.is_acting() && !self.snapshot.tree.staged.is_empty()
    }

    /// Commits `message`. Returns whether the commit was started.
    pub fn commit(&mut self) -> bool {
        if self.is_acting() {
            self.notify(WAIT_FOR_ACTION);
        } else if self.snapshot.tree.staged.is_empty() {
            self.notify("Nothing is staged");
        } else if self.message.text().trim().is_empty() {
            self.notify("The commit message is empty");
        } else {
            self.request(Action::Commit { message: self.message.text().to_owned() }, "Committing…");
            return true;
        }
        false
    }

    /// Fills an unused message with the one git prepared for a merge.
    pub fn suggest_message(&mut self) {
        self.message.suggest(self.snapshot.tree.prepared_message.as_deref());
    }

    pub fn stage_file(&mut self) {
        if let Some(change) = self.selected_change(&Comparison::IndexToWorkTree) {
            self.request(Action::Stage(change), "Staging…");
        }
    }

    pub fn unstage_file(&mut self) {
        if let Some(change) = self.selected_change(&Comparison::HeadToIndex) {
            self.request(Action::Unstage(change), "Unstaging…");
        }
    }

    /// Conflicts are left out: staging one says that it is resolved.
    pub fn stage_all(&mut self) {
        let is_ready = |change: &&FileChange| {
            !matches!(change.kind, ChangeKind::Conflicted | ChangeKind::SubmoduleContent)
        };
        let changes: Vec<_> = self.snapshot.tree.unstaged.iter().filter(is_ready).cloned().collect();
        if changes.is_empty() {
            self.notify("There is nothing to stage");
        } else {
            self.request(Action::StageAll(changes), "Staging…");
        }
    }

    pub fn unstage_all(&mut self) {
        let changes = self.snapshot.tree.staged.clone();
        if changes.is_empty() {
            self.notify("Nothing is staged");
        } else {
            self.request(Action::UnstageAll(changes), "Unstaging…");
        }
    }

    pub fn toggle_file(&mut self) {
        match self.selected_comparison() {
            Some(Comparison::IndexToWorkTree) => self.stage_file(),
            Some(Comparison::HeadToIndex) => self.unstage_file(),
            _ => {}
        }
    }

    pub fn stage_hunk(&mut self) {
        if let Some(change) = self.selected_change(&Comparison::IndexToWorkTree)
            && let Some(hunk) = self.current_hunk()
        {
            self.request(Action::StageHunk { change, hunk }, "Staging the hunk…");
        }
    }

    pub fn unstage_hunk(&mut self) {
        if let Some(change) = self.selected_change(&Comparison::HeadToIndex)
            && let Some(hunk) = self.current_hunk()
        {
            self.request(Action::UnstageHunk { change, hunk }, "Unstaging the hunk…");
        }
    }

    pub fn toggle_hunk(&mut self) {
        match self.selected_comparison() {
            Some(Comparison::IndexToWorkTree) => self.stage_hunk(),
            Some(Comparison::HeadToIndex) => self.unstage_hunk(),
            _ => {}
        }
    }

    /// Stages or unstages single lines, given by their positions in the diff. They have to be in
    /// the same hunk, because each hunk moves the lines after it.
    pub fn toggle_lines(&mut self, lines: &[usize]) {
        let Some(hunk) = lines.first().and_then(|line| self.diff.content.as_ref()?.hunk_at(*line)) else {
            return;
        };
        self.diff.select_hunk(hunk);
        let Some(hunk) = self.current_hunk() else { return };
        let is_in_hunk = |line: &&usize| (hunk.first_line..hunk.first_line + hunk.line_count).contains(line);
        if !lines.iter().all(|line| is_in_hunk(&line)) {
            self.notify("Only lines of one hunk can be moved together");
            return;
        }
        let lines = lines.iter().map(|line| line - hunk.first_line).collect();
        if let Some(change) = self.selected_change(&Comparison::IndexToWorkTree) {
            self.request(Action::StageLines { change, hunk, lines }, "Staging the lines…");
        } else if let Some(change) = self.selected_change(&Comparison::HeadToIndex) {
            self.request(Action::UnstageLines { change, hunk, lines }, "Unstaging the lines…");
        }
    }

    /// Whether the selected file is staged, not staged, or part of a commit.
    pub fn selected_comparison(&self) -> Option<&Comparison> {
        self.files.selected().map(|entry| &entry.comparison)
    }

    fn selected_change(&self, comparison: &Comparison) -> Option<FileChange> {
        let entry = self.files.selected().filter(|entry| entry.comparison == *comparison)?;
        Some(entry.change.clone())
    }

    /// Nothing while the diff on the screen is about to be replaced: the same position may
    /// then hold another hunk.
    fn current_hunk(&mut self) -> Option<Hunk> {
        let is_being_replaced = self.running.as_ref().is_some_and(|running| {
            let job = running.job();
            matches!(job, Job::Act(_) | Job::ReadDiff(_) | Job::LookAtRepository { .. }) && !is_routine(job)
        });
        if is_being_replaced || self.outdated.diff || self.outdated.repository {
            self.notify(HUNK_KEY_IGNORED);
            return None;
        }
        self.diff.content.as_ref()?.hunks.get(self.diff.selected_hunk()?).cloned()
    }
}

fn is_routine(job: &Job) -> bool {
    matches!(job, Job::LookAtRepository { reason: LookReason::Routine, .. })
}
