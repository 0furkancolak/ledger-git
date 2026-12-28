//! Everything the window can do, found by typing a part of its name.

use std::path::PathBuf;

use super::icons;
use super::update_bar::{CHECKS_LABEL, LOOK_LABEL};
use crate::app::page::{Page, Pages};
use crate::app::reports::BlameTarget;
use crate::app::{App, Scope};
use crate::git::ChangeKind;
use crate::git::diff::Comparison;
use crate::text::{printable, printable_path};

#[cfg(test)]
mod tests;

/// More would not be read, and typing one more letter is quicker.
const MOST_MATCHES: usize = 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Open(Page),
    WriteMessage,
    Search,
    SearchFor(String),
    /// Puts the start of a filter into the search field.
    AddFilter(&'static str),
    ClearSearch,
    Fetch,
    Reload,
    StageAll,
    UnstageAll,
    AskStashMessage,
    ApplyStash(String),
    AskBranchName {
        commit: String,
    },
    AskTagName {
        commit: String,
    },
    CompareFromHere,
    CopyId(String),
    CopyMessage,
    FileHistory(PathBuf),
    Blame(BlameTarget),
    SwitchTo(String),
    ShowCommit(String),
    ToggleScope,
    ToggleDiffLayout,
    ToggleTheme,
    ShowShortcuts,
    LookForUpdate,
    ChangeUpdateChecks,
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub icon: &'static str,
    pub title: String,
    /// The key that does the same, or an explanation.
    pub hint: String,
    pub command: Command,
}

impl Entry {
    fn new(icon: &'static str, title: impl Into<String>, hint: impl Into<String>, command: Command) -> Self {
        Self { icon, title: title.into(), hint: hint.into(), command }
    }
}

/// What fits the page comes first, then the rest, then every branch and tag.
pub fn entries(app: &App, pages: &Pages) -> Vec<Entry> {
    let mut entries = selected_file_entries(app);
    entries.extend(selected_commit_entries(app, pages));
    entries.extend(change_entries(app));
    entries.extend(general_entries(app));
    entries.extend(ref_entries(app));
    entries
}

fn selected_file_entries(app: &App) -> Vec<Entry> {
    let Some(file) = app.files.selected().filter(|file| file.change.kind != ChangeKind::Untracked) else {
        return Vec::new();
    };
    let path = file.change.path.clone();
    let name = printable_path(&path);
    let revision = match &file.comparison {
        Comparison::Commit { id } => Some(id.clone()),
        Comparison::Between { to, .. } => Some(to.clone()),
        Comparison::IndexToWorkTree | Comparison::HeadToIndex => None,
    };
    let mut entries = vec![Entry::new(
        icons::FILE_HISTORY,
        "History of this file",
        name.clone(),
        Command::FileHistory(path.clone()),
    )];
    if file.change.kind != ChangeKind::Deleted {
        let command = Command::Blame(BlameTarget { path, revision });
        entries.push(Entry::new(icons::BLAME, "Who wrote this file", name, command));
    }
    entries
}

fn selected_commit_entries(app: &App, pages: &Pages) -> Vec<Entry> {
    if let (Page::Stashes, Some(stash)) = (pages.current(), pages.selected_stash(app)) {
        let command = Command::ApplyStash(stash.id.clone());
        return vec![Entry::new(icons::STASH, "Apply this stash", printable(&stash.description), command)];
    }
    let Some(commit) = app.history.selected_commit().filter(|_| pages.current() == Page::History) else {
        return Vec::new();
    };
    let id = || commit.id.clone();
    let short = || commit.short_id.clone();
    vec![
        Entry::new(
            icons::NEW_BRANCH,
            "New branch from this commit",
            short(),
            Command::AskBranchName { commit: id() },
        ),
        Entry::new(icons::TAG, "Tag this commit", short(), Command::AskTagName { commit: id() }),
        Entry::new(icons::COMPARE, "Compare from this commit", short(), Command::CompareFromHere),
        Entry::new(icons::COPY, "Copy commit id", short(), Command::CopyId(id())),
        Entry::new(icons::COPY, "Copy commit message", short(), Command::CopyMessage),
    ]
}

fn change_entries(app: &App) -> Vec<Entry> {
    let tree = &app.snapshot.tree;
    let mut entries = Vec::new();
    if !tree.unstaged.is_empty() {
        entries.push(Entry::new(icons::PLUS, "Stage all changes", "", Command::StageAll));
    }
    if !tree.staged.is_empty() {
        entries.push(Entry::new(icons::CLOSE, "Unstage all changes", "", Command::UnstageAll));
    }
    if tree.change_count() > 0 {
        entries.push(Entry::new(icons::STASH, "Stash all changes", "", Command::AskStashMessage));
    }
    entries
}

fn general_entries(app: &App) -> Vec<Entry> {
    let scope = match app.scope {
        Scope::AllBranches => "Show only the current branch",
        Scope::CurrentBranch => "Show all branches",
    };
    let mut entries = vec![
        Entry::new(icons::HISTORY, "Go to the history", "2", Command::Open(Page::History)),
        Entry::new(icons::DIFF, "Go to the changes", "1", Command::Open(Page::Changes)),
        Entry::new(icons::STASH, "Go to the stashes", "3", Command::Open(Page::Stashes)),
        Entry::new(icons::STATISTICS, "Go to the statistics", "4", Command::Open(Page::Statistics)),
        Entry::new(icons::DRAFT, "Write a commit message", "C", Command::WriteMessage),
        Entry::new(icons::SEARCH, "Search and filter commits", "/", Command::Search),
        Entry::new(icons::FETCH, "Fetch from the remotes", "F", Command::Fetch),
        Entry::new(icons::BRANCH, scope, "A", Command::ToggleScope),
        Entry::new(icons::COLUMNS, "One or two diff columns", "V", Command::ToggleDiffLayout),
        Entry::new(icons::DARK, "Light or dark", "T", Command::ToggleTheme),
        Entry::new(icons::RELOAD, "Read everything again", "R", Command::Reload),
        Entry::new(icons::KEYBOARD, "Keyboard shortcuts", "?", Command::ShowShortcuts),
        Entry::new(icons::FETCH, LOOK_LABEL, "", Command::LookForUpdate),
        Entry::new(icons::FETCH, CHECKS_LABEL, "", Command::ChangeUpdateChecks),
        Entry::new(icons::QUIT, "Quit", "", Command::Quit),
    ];
    if app.query().is_some() {
        entries.insert(0, Entry::new(icons::CLOSE, "Clear the search", "Esc", Command::ClearSearch));
    }
    if let Some(head) = &app.snapshot.tree.head {
        let command = Command::AskBranchName { commit: head.clone() };
        entries.push(Entry::new(
            icons::NEW_BRANCH,
            "New branch here",
            printable(app.branch_label()),
            command,
        ));
    }
    entries
}

fn ref_entries(app: &App) -> Vec<Entry> {
    let refs = &app.snapshot.refs;
    let switches = refs.local_branches().filter(|branch| !branch.is_current).map(|branch| {
        let title = format!("Switch to {}", printable(&branch.name));
        Entry::new(icons::BRANCH, title, "branch", Command::SwitchTo(branch.name.clone()))
    });
    let branches = refs.branches.iter().map(|branch| {
        let title = format!("Show {}", printable(&branch.name));
        Entry::new(icons::COMMIT, title, "latest commit", Command::ShowCommit(branch.tip.clone()))
    });
    let tags = refs.tags.iter().map(|tag| {
        let title = format!("Show {}", printable(&tag.name));
        Entry::new(icons::TAG, title, "tag", Command::ShowCommit(tag.target.clone()))
    });
    switches.chain(branches).chain(tags).collect()
}

/// The filters a search understands, each with an example.
pub fn filter_entries() -> Vec<Entry> {
    let entry =
        |icon, title: &str, hint: &str, start| Entry::new(icon, title, hint, Command::AddFilter(start));
    vec![
        entry(icons::USER, "By author", "author:ada", "author:"),
        entry(icons::CLOCK, "Since a day", "since:2026-01-31 or since:30d", "since:"),
        entry(icons::CLOCK, "Until a day", "until:2026-01-31 or until:8w", "until:"),
        entry(icons::FILE, "History of a file or directory", "file:src/main.rs", "file:"),
        entry(icons::DIFF, "Added or removed text", "code:\"fn main\"", "code:"),
    ]
}

/// The entries whose title has all letters of `text` in this order, best matches first.
pub fn matching(entries: Vec<Entry>, text: &str) -> Vec<Entry> {
    let text = text.trim();
    if text.is_empty() {
        return entries.into_iter().take(MOST_MATCHES).collect();
    }
    let mut scored: Vec<(usize, Entry)> =
        entries.into_iter().filter_map(|entry| Some((score(&entry.title, text)?, entry))).collect();
    // Equal matches keep their order.
    scored.sort_by_key(|(score, _)| *score);
    let mut found: Vec<Entry> = scored.into_iter().map(|(_, entry)| entry).take(MOST_MATCHES).collect();
    let title = format!("Search commits for “{}”", printable(text));
    found.push(Entry::new(icons::SEARCH, title, "", Command::SearchFor(text.to_owned())));
    found
}

/// Lower is better. Letters that follow each other or start a word count more.
fn score(title: &str, text: &str) -> Option<usize> {
    const JUMP: usize = 3;
    const INSIDE_A_WORD: usize = 2;
    let title: Vec<char> = title.to_lowercase().chars().collect();
    let wanted: Vec<char> = text.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    let score_from = |start: usize| -> Option<usize> {
        let mut score = 0;
        let mut position = start;
        for (index, letter) in wanted.iter().enumerate() {
            let skipped = title[position..].iter().position(|candidate| candidate == letter)?;
            let found = position + skipped;
            let skips_only_spaces = title[position..found].iter().all(|letter| letter.is_whitespace());
            let starts_word = found == 0 || !title[found - 1].is_alphanumeric();
            if index > 0 && !skips_only_spaces {
                score += JUMP + skipped;
            }
            if !starts_word && (index == 0 || skipped > 0) {
                score += INSIDE_A_WORD;
            }
            position = found + 1;
        }
        Some(score)
    };
    (0..title.len()).filter(|start| Some(&title[*start]) == wanted.first()).filter_map(score_from).min()
}
