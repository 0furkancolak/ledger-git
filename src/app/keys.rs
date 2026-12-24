//! What each key does.

use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::cursor::Movement;
use super::{App, Dialog, Panel, WAIT_FOR_ACTION};

const COLUMN_STEP: usize = 8;

impl App {
    pub fn handle_event(&mut self, event: &Event) {
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Release => self.handle_key(key),
            Event::Paste(text) if self.dialog == Dialog::CommitMessage => self.message.paste(text),
            _ => {}
        }
    }

    fn handle_key(&mut self, key: &KeyEvent) {
        if is_control(key, 'c') {
            self.should_quit = true;
            return;
        }
        match &mut self.dialog {
            Dialog::Error { scroll, .. } => match movement_for(key) {
                Some(movement) => scroll.move_unbounded(movement),
                None => self.dialog = Dialog::None,
            },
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
                self.notice = WAIT_FOR_ACTION.to_owned();
            }
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Esc => self.cancel_by_user(),
            KeyCode::Tab => self.focus = self.focus.next(),
            KeyCode::BackTab => self.focus = self.focus.previous(),
            KeyCode::Char('l') | KeyCode::Right => self.scroll_diff_right(COLUMN_STEP),
            KeyCode::Char('h') | KeyCode::Left => {
                self.diff.first_column = self.diff.first_column.saturating_sub(COLUMN_STEP);
            }
            KeyCode::Char('r') => self.reload(),
            KeyCode::Char('c') => self.open_commit_dialog(),
            KeyCode::Char('s') if self.focus == Panel::Files => self.stage_selected(),
            KeyCode::Char('u') if self.focus == Panel::Files => self.unstage_selected(),
            KeyCode::Char(' ') if self.focus == Panel::Files => self.toggle_selected(),
            _ => {}
        }
    }

    fn move_in_focused_panel(&mut self, movement: Movement) {
        match self.focus {
            Panel::History => {
                let before = self.history.cursor.selected();
                self.history.cursor.move_by(movement, self.history.row_count());
                if self.history.cursor.selected() != before {
                    self.reset_files();
                }
            }
            Panel::Files => {
                let before = self.files.cursor.selected();
                self.files.cursor.move_by(movement, self.files.entries.len());
                if self.files.cursor.selected() != before {
                    self.reset_diff();
                }
            }
            Panel::Diff => {
                let line_count = self.diff.lines.as_ref().map_or(0, Vec::len);
                self.diff.scroll.move_by(movement, line_count);
            }
        }
    }

    fn handle_message_key(&mut self, key: &KeyEvent) {
        if is_control(key, 's') {
            self.submit_commit();
            return;
        }
        match key.code {
            KeyCode::Esc => self.dialog = Dialog::None,
            KeyCode::Enter => self.message.insert('\n'),
            KeyCode::Backspace => self.message.delete_before(),
            KeyCode::Delete => self.message.delete_after(),
            KeyCode::Left => self.message.move_left(),
            KeyCode::Right => self.message.move_right(),
            KeyCode::Up => self.message.move_up(),
            KeyCode::Down => self.message.move_down(),
            KeyCode::Home => self.message.move_to_line_start(),
            KeyCode::End => self.message.move_to_line_end(),
            KeyCode::Char(character) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.message.insert(character);
            }
            _ => {}
        }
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
