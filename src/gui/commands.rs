//! Carries out what was chosen in the list of commands.

use gpui::{Context, Window};
use ratatui::crossterm::event::KeyCode;

use super::palette::Command;
use super::palette_view::Question;
use super::theme;
use super::update_bar::{ChangeUpdateChecks, LookForUpdate};
use super::view::MainView;
use crate::app::page::Page;
use crate::app::{Dialog, Panel, Scope};
use crate::git::filter::query_for_file;
use crate::text::printable_path;

impl MainView {
    pub fn run_command(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        self.close_palette(window, cx);
        match command {
            Command::Open(page) => self.open_page(page, window, cx),
            Command::WriteMessage => self.write_message(window, cx),
            Command::Search => self.open_search(window, cx),
            Command::SearchFor(query) => self.search_for(&query, window, cx),
            Command::AddFilter(start) => self.add_filter(start, window, cx),
            Command::ClearSearch => self.app.search(""),
            Command::Fetch => self.app.fetch(),
            Command::Reload => self.app.reload(),
            Command::StageAll => self.app.stage_all(),
            Command::UnstageAll => self.app.unstage_all(),
            Command::AskStashMessage => self.ask(Question::StashMessage, window, cx),
            Command::ApplyStash(id) => self.app.apply_stash(&id),
            Command::AskBranchName { commit } => self.ask(Question::BranchName { commit }, window, cx),
            Command::AskTagName { commit } => self.ask(Question::TagName { commit }, window, cx),
            Command::CompareFromHere => self.compare_base = self.app.history.selected_commit().cloned(),
            Command::CopyId(id) => self.copy_text(id, window, cx),
            Command::CopyMessage => {
                if let Some(message) = self.app.commit_message.clone() {
                    self.copy_text(message, window, cx);
                }
            }
            Command::FileHistory(path) => {
                self.search_for(&query_for_file(&printable_path(&path)), window, cx);
            }
            Command::Blame(target) => {
                self.pages.blame(target, &mut self.app);
                self.lists.blame.scroll_to_start();
            }
            Command::SwitchTo(name) => self.switch_to(&name),
            Command::ShowCommit(id) => self.show_commit(&id, window, cx),
            Command::ToggleScope => self.app.set_scope(match self.app.scope {
                Scope::AllBranches => Scope::CurrentBranch,
                Scope::CurrentBranch => Scope::AllBranches,
            }),
            Command::ToggleDiffLayout => self.toggle_diff_layout(),
            Command::ToggleTheme => theme::toggle(window, cx),
            Command::ShowShortcuts => self.press(KeyCode::Char('?'), window, cx),
            Command::LookForUpdate => window.dispatch_action(Box::new(LookForUpdate), cx),
            Command::ChangeUpdateChecks => window.dispatch_action(Box::new(ChangeUpdateChecks), cx),
            Command::Quit => cx.quit(),
        }
        self.after_input(window, cx);
    }

    fn switch_to(&mut self, name: &str) {
        let branch = self.app.snapshot.refs.local_branches().find(|branch| branch.name == name).cloned();
        if let Some(branch) = branch {
            self.app.switch_to(&branch);
        }
    }

    pub fn search_for(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.app.dialog = Dialog::None;
        self.app.search(query);
        self.pages.open(Page::History, &mut self.app);
        self.lists.commits.scroll_to_start();
        self.focus_panel(Panel::History, window, cx);
        self.after_input(window, cx);
    }

    pub fn answer(&mut self, question: &Question, answer: &str, window: &mut Window, cx: &mut Context<Self>) {
        match question {
            Question::BranchName { commit } => self.app.create_branch(answer, commit),
            Question::TagName { commit } => self.app.create_tag(answer, commit),
            Question::StashMessage => self.app.stash(answer),
        }
        self.after_input(window, cx);
    }
}
