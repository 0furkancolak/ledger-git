//! What each key does.

use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::cursor::{Cursor, Movement, Scroll};
use super::message::MessageEditor;
use super::{App, Dialog, Panel, Scope, WAIT_FOR_ACTION};
use crate::git::branches::Branch;

const COLUMN_STEP: usize = 8;

impl App {
    pub fn handle_event(&mut self, event: &Event) {
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Release => self.handle_key(key),
            Event::Paste(text) if self.dialog == Dialog::CommitMessage => self.message.paste(text),
            Event::Paste(text) if self.dialog == Dialog::Search => {
                self.search_input.paste(text.lines().next().unwrap_or_default());
            }
            _ => {}
        }
    }

    fn handle_key(&mut self, key: &KeyEvent) {
        if is_control(key, 'c') {
            self.should_quit = true;
            return;
        }
        match &mut self.dialog {
            Dialog::Error { scroll, .. } | Dialog::CommitDetails(scroll) | Dialog::Help(scroll) => {
                match movement_for(key) {
                    Some(movement) => scroll.move_unbounded(movement),
                    None => self.dialog = Dialog::None,
                }
            }
            Dialog::Branches(cursor) => {
                let cursor = *cursor;
                self.handle_branch_key(key, cursor);
            }
            Dialog::Search => self.handle_search_key(key),
            Dialog::CommitMessage => self.handle_message_key(key),
            Dialog::None => self.handle_main_key(key),
        }
    }

    fn handle_main_key(&mut self, key: &KeyEvent) {
        // Ctrl+S belongs to the commit dialog; here it must not stage anything.
        if key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) {
            return;
        }
        if let Some(movement) = movement_for(key) {
            self.move_in_focused_panel(movement);
            return;
        }
        match key.code {
            KeyCode::Char('q') if self.is_acting() => {
                self.notify(WAIT_FOR_ACTION);
            }
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Esc if !self.is_busy() && self.query().is_some() => self.search(""),
            KeyCode::Esc => self.cancel(),
            KeyCode::Tab => self.focus = self.focus.next(),
            KeyCode::BackTab => self.focus = self.focus.previous(),
            KeyCode::Char('l') | KeyCode::Right => self.diff.scroll_right(COLUMN_STEP),
            KeyCode::Char('h') | KeyCode::Left => {
                self.diff.first_column = self.diff.first_column.saturating_sub(COLUMN_STEP);
            }
            KeyCode::Char('r') => self.reload(),
            KeyCode::Char('f') => self.fetch(),
            KeyCode::Char('c') => self.open_commit_dialog(),
            KeyCode::Char('a') => self.toggle_scope(),
            KeyCode::Char('/') => self.open_search(),
            KeyCode::Char('b') => self.open_branches(),
            KeyCode::Char('m') if self.history.selected_commit().is_some() => {
                self.dialog = Dialog::CommitDetails(Scroll::default());
            }
            KeyCode::Char('?') => self.dialog = Dialog::Help(Scroll::default()),
            _ => match self.focus {
                Panel::History => {}
                Panel::Files => self.handle_file_key(key),
                Panel::Diff => self.handle_hunk_key(key),
            },
        }
    }

    fn handle_file_key(&mut self, key: &KeyEvent) {
        match key.code {
            KeyCode::Char('s') => self.stage_file(),
            KeyCode::Char('u') => self.unstage_file(),
            KeyCode::Char(' ') => self.toggle_file(),
            _ => {}
        }
    }

    fn handle_hunk_key(&mut self, key: &KeyEvent) {
        match key.code {
            KeyCode::Char('n') => self.diff.select_next_hunk(),
            KeyCode::Char('p') => self.diff.select_previous_hunk(),
            KeyCode::Char('s') => self.stage_hunk(),
            KeyCode::Char('u') => self.unstage_hunk(),
            KeyCode::Char(' ') => self.toggle_hunk(),
            _ => {}
        }
    }

    fn toggle_scope(&mut self) {
        self.set_scope(match self.scope {
            Scope::CurrentBranch => Scope::AllBranches,
            Scope::AllBranches => Scope::CurrentBranch,
        });
    }

    fn open_search(&mut self) {
        let query = self.query().unwrap_or_default().to_owned();
        self.search_input.set_text(&query);
        self.dialog = Dialog::Search;
    }

    fn open_branches(&mut self) {
        let mut cursor = Cursor::default();
        let current = self.snapshot.refs.local_branches().position(|branch| branch.is_current);
        cursor.select(current.unwrap_or(0), self.snapshot.refs.local_branches().count());
        self.dialog = Dialog::Branches(cursor);
    }

    fn open_commit_dialog(&mut self) {
        if self.is_acting() {
            self.notify(WAIT_FOR_ACTION);
        } else if self.can_commit() {
            self.suggest_message();
            self.dialog = Dialog::CommitMessage;
        } else {
            self.notify("Nothing is staged");
        }
    }

    fn handle_branch_key(&mut self, key: &KeyEvent, mut cursor: Cursor) {
        self.dialog = Dialog::None;
        if let Some(movement) = movement_for(key) {
            cursor.move_by(movement, self.snapshot.refs.local_branches().count());
            self.dialog = Dialog::Branches(cursor);
        } else if key.code == KeyCode::Enter {
            let branch: Option<Branch> = self.snapshot.refs.local_branches().nth(cursor.selected()).cloned();
            if let Some(branch) = branch {
                self.switch_to(&branch);
            }
        }
    }

    fn handle_search_key(&mut self, key: &KeyEvent) {
        match key.code {
            KeyCode::Esc => self.dialog = Dialog::None,
            KeyCode::Enter => {
                self.dialog = Dialog::None;
                let query = self.search_input.text().to_owned();
                self.search(&query);
            }
            _ => edit(&mut self.search_input, key),
        }
    }

    fn move_in_focused_panel(&mut self, movement: Movement) {
        match self.focus {
            Panel::History => {
                let mut target = self.history.cursor;
                target.move_by(movement, self.history.row_count());
                self.select_commit_row(target.selected());
            }
            Panel::Files => {
                let mut target = self.files.cursor;
                target.move_by(movement, self.files.entries.len());
                self.select_file_row(target.selected());
            }
            Panel::Diff => self.diff.scroll.move_by(movement, self.diff.line_count()),
        }
    }

    fn handle_message_key(&mut self, key: &KeyEvent) {
        match key.code {
            _ if is_control(key, 's') => {
                if self.commit() {
                    self.dialog = Dialog::None;
                }
            }
            KeyCode::Esc => self.dialog = Dialog::None,
            KeyCode::Enter => self.message.insert('\n'),
            _ => edit(&mut self.message, key),
        }
    }
}

fn edit(editor: &mut MessageEditor, key: &KeyEvent) {
    match key.code {
        KeyCode::Backspace => editor.delete_before(),
        KeyCode::Delete => editor.delete_after(),
        KeyCode::Left => editor.move_left(),
        KeyCode::Right => editor.move_right(),
        KeyCode::Up => editor.move_up(),
        KeyCode::Down => editor.move_down(),
        KeyCode::Home => editor.move_to_line_start(),
        KeyCode::End => editor.move_to_line_end(),
        KeyCode::Char(character) if !key.modifiers.contains(KeyModifiers::CONTROL) || is_alt_gr(key) => {
            editor.insert(character);
        }
        _ => {}
    }
}

impl Panel {
    fn next(self) -> Self {
        match self {
            Self::History => Self::Files,
            Self::Files => Self::Diff,
            Self::Diff => Self::History,
        }
    }

    fn previous(self) -> Self {
        self.next().next()
    }
}

/// Windows reports AltGr, which types `@` or `#` on many keyboards, as Ctrl and Alt.
fn is_alt_gr(key: &KeyEvent) -> bool {
    cfg!(windows) && key.modifiers.contains(KeyModifiers::CONTROL | KeyModifiers::ALT)
}

fn is_control(key: &KeyEvent, character: char) -> bool {
    key.code == KeyCode::Char(character) && key.modifiers.contains(KeyModifiers::CONTROL)
}

fn movement_for(key: &KeyEvent) -> Option<Movement> {
    match key.code {
        KeyCode::Up | KeyCode::Char('k') => Some(Movement::Up),
        KeyCode::Down | KeyCode::Char('j') => Some(Movement::Down),
        KeyCode::PageUp => Some(Movement::PageUp),
        KeyCode::PageDown => Some(Movement::PageDown),
        KeyCode::Home | KeyCode::Char('g') => Some(Movement::First),
        KeyCode::End | KeyCode::Char('G') => Some(Movement::Last),
        _ => None,
    }
}
