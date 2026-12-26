//! What the keys do, and what a click on something in the lists does.

use gpui::{ClipboardItem, Context, KeyDownEvent, Window, point, px};
use ratatui::crossterm::event::KeyCode;

use super::diff_rows::DiffLayout;
use super::keys::{self, terminal_key};
use super::rows::ROW_HEIGHT;
use super::theme;
use super::view::MainView;
use crate::app::cursor::Movement;
use crate::app::page::{Direction, Page};
use crate::app::{Dialog, Panel};
use crate::git::diff::Comparison;
use crate::git::history::Commit;

const SCROLL_STEP: f32 = 60.0;
/// A page moves by a little less than what is visible.
const PAGE_OVERLAP: f32 = 40.0;
/// Far enough to reach either end of any page.
const WHOLE_PAGE: f32 = 1.0e9;

impl MainView {
    pub fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // Otherwise it is text for an input field.
        if self.focus.is_focused(window)
            && let Some(code) = terminal_key(&event.keystroke)
        {
            self.press(code, window, cx);
            cx.stop_propagation();
        }
    }

    /// Does what the key does.
    pub fn press(&mut self, code: KeyCode, window: &mut Window, cx: &mut Context<Self>) {
        match (&self.app.dialog, code) {
            (Dialog::None, _) => self.press_on_page(code, window, cx),
            (Dialog::Error { .. } | Dialog::Help(_) | Dialog::CommitDetails(_), _) => {
                match movement_of(code) {
                    Some(Movement::Up) => self.scroll_overlay(SCROLL_STEP),
                    Some(Movement::Down) => self.scroll_overlay(-SCROLL_STEP),
                    Some(_) => {}
                    None => self.app.dialog = Dialog::None,
                }
            }
            _ => self.app.dialog = Dialog::None,
        }
        self.after_input(window, cx);
    }

    fn press_on_page(&mut self, code: KeyCode, window: &mut Window, cx: &mut Context<Self>) {
        let page = self.pages.current();
        if let Some(movement) = movement_of(code) {
            self.move_on_page(movement, page);
            return;
        }
        match code {
            KeyCode::Char('1') => self.open_page(Page::Changes, window, cx),
            KeyCode::Char('2') => self.open_page(Page::History, window, cx),
            KeyCode::Char('3') => self.open_page(Page::Stashes, window, cx),
            KeyCode::Char('4') => self.open_page(Page::Statistics, window, cx),
            KeyCode::Char('c') => self.write_message(window, cx),
            KeyCode::Char('/') => self.open_search(window, cx),
            KeyCode::Char('b') => self.open_commands("Switch to ", window, cx),
            KeyCode::Char('v') => self.toggle_diff_layout(),
            KeyCode::Char('t') => theme::toggle(window, cx),
            KeyCode::Char(key @ ('s' | 'u' | ' ')) if self.selection.is_some() => {
                self.toggle_selected_lines(key);
            }
            KeyCode::Enter => self.go_on(),
            KeyCode::Esc => self.step_back(window, cx),
            // It would show the message of a commit that is not on this page.
            KeyCode::Char('m') if page != Page::History => {}
            _ => self.pass_on(code),
        }
    }

    fn move_on_page(&mut self, movement: Movement, page: Page) {
        let is_list = match (self.app.focus, page) {
            (_, Page::Blame | Page::Statistics) | (Panel::Diff, _) => false,
            (Panel::History, _) => true,
            (Panel::Files, _) => !self.app.files.entries.is_empty(),
        };
        if !is_list {
            self.scroll_page(movement, page);
        } else if self.app.focus == Panel::History && page == Page::Stashes {
            self.pages.move_stash(movement, &mut self.app);
        } else {
            self.pass_on(key_of(movement));
        }
    }

    /// Tells the shared state how much is visible, lets it handle the key, and follows it.
    fn pass_on(&mut self, code: KeyCode) {
        let commit_rows = (self.lists.commits.height() / ROW_HEIGHT) as usize;
        self.app.history.cursor.visible_rows(commit_rows, self.app.history.row_count());
        let file_rows = (self.lists.files.height() / ROW_HEIGHT) as usize;
        self.app.files.cursor.visible_rows(file_rows, self.app.files.entries.len());
        let hunk = self.app.diff.selected_hunk();

        self.app.handle_event(&keys::event(code));

        if self.app.diff.selected_hunk() != hunk
            && let Some(line) = self.app.diff.selected_hunk_line()
        {
            self.diff_rows.reveal_line(line);
        }
    }

    fn scroll_page(&self, movement: Movement, page: Page) {
        let viewport = match page {
            Page::Blame => self.lists.blame.height(),
            Page::Statistics => self.page_scroll.bounds().size.height.into(),
            _ => self.diff_rows.height(),
        };
        let distance = match movement {
            Movement::Up => -SCROLL_STEP,
            Movement::Down => SCROLL_STEP,
            Movement::PageUp => PAGE_OVERLAP - viewport,
            Movement::PageDown => viewport - PAGE_OVERLAP,
            Movement::First => -WHOLE_PAGE,
            Movement::Last => WHOLE_PAGE,
        };
        match page {
            Page::Blame => self.lists.blame.scroll_by(distance),
            Page::Statistics => scroll_by(&self.page_scroll, -distance),
            _ if movement == Movement::Last => self.diff_rows.state.scroll_to_end(),
            _ => self.diff_rows.state.scroll_by(px(distance)),
        }
    }

    fn scroll_overlay(&self, distance: f32) {
        scroll_by(&self.overlay_scroll, distance);
    }

    /// Goes on from the commits to the files of the selected one, and from there to the diff.
    fn go_on(&mut self) {
        let has_more = match self.app.focus {
            Panel::History => self.pages.can_unfold(&self.app),
            Panel::Files => !self.app.files.entries.is_empty(),
            Panel::Diff => false,
        };
        if has_more {
            self.pages.move_focus(Direction::Next, &mut self.app);
        }
    }

    pub fn click_commit(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_panel(Panel::History, window, cx);
        self.app.select_commit_row(index + 1);
        self.after_input(window, cx);
    }

    /// Compares with the commit that was chosen before, or else with the selected one.
    pub fn compare_with(&mut self, commit: Commit, window: &mut Window, cx: &mut Context<Self>) {
        let base = self.compare_base.take().or_else(|| self.app.history.selected_commit().cloned());
        let Some(base) = base.filter(|base| base.id != commit.id) else {
            self.app.notify("Choose two different commits to compare");
            self.after_input(window, cx);
            return;
        };
        let (from, to) = if base.timestamp <= commit.timestamp { (base, commit) } else { (commit, base) };
        self.pages.compare(from, to, &mut self.app);
        self.focus.focus(window, cx);
        self.after_input(window, cx);
    }

    pub fn click_stash(&mut self, position: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_panel(Panel::History, window, cx);
        self.pages.select_stash(position, &mut self.app);
        self.after_input(window, cx);
    }

    pub fn click_file(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_panel(Panel::Files, window, cx);
        self.app.select_file_row(index);
        self.after_input(window, cx);
    }

    /// `s` only stages, `u` only unstages, and the space bar does what is possible.
    fn toggle_selected_lines(&mut self, key: char) {
        let (Some(selection), Some(diff)) = (&self.selection, &self.app.diff.content) else { return };
        let lines = selection.changed_lines(diff);
        let is_possible = match (key, self.app.selected_comparison()) {
            ('s', comparison) => comparison == Some(&Comparison::IndexToWorkTree),
            ('u', comparison) => comparison == Some(&Comparison::HeadToIndex),
            _ => true,
        };
        if lines.is_empty() {
            self.app.notify("Mark an added or removed line first");
        } else if is_possible {
            self.app.toggle_lines(&lines);
        }
    }

    pub fn copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let diff = self.app.diff.content.as_ref();
        let text = self.selection.as_ref().zip(diff).map(|(selection, diff)| selection.text(diff));
        if let Some(text) = text.filter(|text| !text.is_empty()) {
            self.copy_text(text, window, cx);
        }
    }

    pub fn copy_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.app.notify("Copied");
        self.after_input(window, cx);
    }

    pub fn toggle_diff_layout(&mut self) {
        self.preferred_layout = match self.preferred_layout {
            DiffLayout::SideBySide => DiffLayout::OneColumn,
            DiffLayout::OneColumn => DiffLayout::SideBySide,
        };
        // Marked lines may belong to a column that is gone.
        self.selection = None;
    }

    pub fn focus_panel(&mut self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) {
        self.app.focus = panel;
        self.focus.focus(window, cx);
    }

    pub fn write_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pages.open(Page::Changes, &mut self.app);
        self.message_input.update(cx, |input, cx| input.focus(window, cx));
    }

    /// Tab leaves an input field as well.
    pub fn move_focus(&mut self, direction: Direction, window: &mut Window, cx: &mut Context<Self>) {
        if self.app.dialog != Dialog::None || self.palette.is_some() {
            return;
        }
        if self.focus.is_focused(window) {
            self.pages.move_focus(direction, &mut self.app);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        } else if self.focus.is_focused(window) {
            self.press(KeyCode::Esc, window, cx);
        } else {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    /// Leaves one thing after the other, until only the history is left.
    pub fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.app.is_busy() {
            self.app.cancel();
        } else if self.selection.take().is_some() || self.compare_base.take().is_some() {
            // One step is enough.
        } else if self.pages.current() != Page::History {
            self.open_page(Page::History, window, cx);
        } else if self.app.focus != Panel::History {
            self.app.focus = Panel::History;
        } else {
            self.app.search("");
        }
    }

    pub fn open_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        match page {
            Page::Statistics => self.pages.open_statistics(&mut self.app),
            _ => self.pages.open(page, &mut self.app),
        }
        self.focus.focus(window, cx);
        self.after_input(window, cx);
    }

    pub fn show_commit(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.pages.show_commit(id, &mut self.app);
        self.focus_panel(Panel::History, window, cx);
        self.after_input(window, cx);
    }

    pub fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.app.dialog = Dialog::None;
        self.after_input(window, cx);
    }
}

fn scroll_by(scroll: &gpui::ScrollHandle, distance: f32) {
    let offset = scroll.offset();
    let furthest = -scroll.max_offset().y;
    scroll.set_offset(point(offset.x, (offset.y + px(distance)).max(furthest).min(px(0.0))));
}

fn movement_of(code: KeyCode) -> Option<Movement> {
    match code {
        KeyCode::Up | KeyCode::Char('k') => Some(Movement::Up),
        KeyCode::Down | KeyCode::Char('j') => Some(Movement::Down),
        KeyCode::PageUp => Some(Movement::PageUp),
        KeyCode::PageDown => Some(Movement::PageDown),
        KeyCode::Home | KeyCode::Char('g') => Some(Movement::First),
        KeyCode::End | KeyCode::Char('G') => Some(Movement::Last),
        _ => None,
    }
}

fn key_of(movement: Movement) -> KeyCode {
    match movement {
        Movement::Up => KeyCode::Up,
        Movement::Down => KeyCode::Down,
        Movement::PageUp => KeyCode::PageUp,
        Movement::PageDown => KeyCode::PageDown,
        Movement::First => KeyCode::Home,
        Movement::Last => KeyCode::End,
    }
}
