//! The state of the window: its input fields, its scroll positions, and the loop that keeps
//! everything up to date.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Context, Entity, FocusHandle, KeyDownEvent, Pixels, ScrollHandle, ScrollStrategy, Subscription, Window,
    point, px,
};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use ratatui::crossterm::event::KeyCode;

use super::diff::DIFF_ROW;
use super::history::COMMIT_ROW;
use super::keys::{self, terminal_key};
use super::rows::{LIST_ROW, RowList};
use super::theme;
use crate::app::files::{FileEntry, FileOrder};
use crate::app::page::{Direction, Page, Pages};
use crate::app::{App, Dialog, Panel};

/// How soon a finished git command shows up.
const BUSY_WAIT: Duration = Duration::from_millis(16);
/// How soon a routine look at the repository or a termination signal is noticed.
const IDLE_WAIT: Duration = Duration::from_millis(80);

const WIDTH_FOR_SIDEBAR: f32 = 940.0;
const LOW_WINDOW: f32 = 560.0;
const SIDEWAYS_STEP: f32 = 64.0;
const OVERLAY_STEP: f32 = 40.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Width {
    Wide,
    /// Without the sidebar, and with the details below the history.
    Narrow,
}

impl Width {
    pub fn of(width: Pixels) -> Self {
        if f32::from(width) >= WIDTH_FOR_SIDEBAR { Self::Wide } else { Self::Narrow }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Height {
    Normal,
    Low,
}

impl Height {
    pub fn of(height: Pixels) -> Self {
        if f32::from(height) >= LOW_WINDOW { Self::Normal } else { Self::Low }
    }
}

pub struct MainView {
    pub app: App,
    pub pages: Pages,
    pub history_list: RowList,
    pub files_list: RowList,
    pub diff_list: RowList,
    pub sidebar_list: RowList,
    pub choice_list: RowList,
    pub message_scroll: ScrollHandle,
    pub overlay_scroll: ScrollHandle,
    pub graph_width: f32,
    pub search_input: Entity<InputState>,
    pub message_input: Entity<TextareaState>,
    /// Has the keyboard whenever no text is being written.
    pub focus: FocusHandle,
    shown: Shown,
    stop_requested: Arc<AtomicBool>,
    _subscriptions: Vec<Subscription>,
}

/// What the scroll positions and input fields were last adjusted to.
#[derive(Default, PartialEq)]
struct Shown {
    page: Page,
    commit_row: usize,
    file: Option<FileEntry>,
    file_row: usize,
    prepared_message: Option<String>,
    has_dialog: bool,
}

impl MainView {
    pub fn new(
        mut app: App,
        stop_requested: Arc<AtomicBool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        app.file_order = FileOrder::ByState;
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search message, author or id"));
        let message_input = cx.new(|cx| TextareaState::new(window, cx).placeholder("Commit message"));
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        theme::follow_system(window, cx);
        let subscriptions = vec![
            cx.subscribe_in(&search_input, window, Self::on_search_event),
            cx.subscribe_in(&message_input, window, Self::on_message_event),
            cx.observe_window_appearance(window, |_, window, cx| {
                theme::follow_system(window, cx);
                cx.notify();
            }),
            // On macOS quitting ends the process without dropping anything.
            cx.on_app_quit(|view, _| {
                view.app.shut_down();
                std::future::ready(())
            }),
        ];
        Self::keep_up_to_date(window, cx);
        Self {
            app,
            pages: Pages::default(),
            history_list: RowList::new(COMMIT_ROW),
            files_list: RowList::new(LIST_ROW),
            diff_list: RowList::new(DIFF_ROW),
            sidebar_list: RowList::new(LIST_ROW),
            choice_list: RowList::new(LIST_ROW),
            message_scroll: ScrollHandle::new(),
            overlay_scroll: ScrollHandle::new(),
            graph_width: 0.0,
            search_input,
            message_input,
            focus,
            shown: Shown::default(),
            stop_requested,
            _subscriptions: subscriptions,
        }
    }

    /// Git runs on other threads. This only collects results, so the window never waits.
    fn keep_up_to_date(window: &Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |view, cx| {
            let mut wait = Duration::ZERO;
            loop {
                cx.background_executor().timer(wait).await;
                let updated = view.update_in(cx, |view, window, cx| {
                    if view.stop_requested.load(Ordering::Relaxed) {
                        cx.quit();
                    }
                    if view.app.advance() {
                        view.adjust(window, cx);
                    }
                    if view.app.is_busy() { BUSY_WAIT } else { IDLE_WAIT }
                });
                match updated {
                    Ok(next_wait) => wait = next_wait,
                    // The window is gone.
                    Err(_) => return,
                }
            }
        })
        .detach();
    }

    /// Called after everything the user does.
    pub fn after_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.app.should_quit() {
            cx.quit();
            return;
        }
        self.app.advance();
        self.adjust(window, cx);
    }

    /// Brings the scroll positions and input fields in line with the state.
    fn adjust(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pages.settle(&mut self.app);
        let now = Shown {
            page: self.pages.current(),
            commit_row: self.app.history.cursor.selected(),
            file: self.app.files.selected().cloned(),
            file_row: self.selected_file_row(),
            prepared_message: self.app.snapshot.tree.prepared_message.clone(),
            has_dialog: self.app.dialog != Dialog::None,
        };
        if now.commit_row != self.shown.commit_row {
            // The first row of the state has no row in this list.
            self.history_list.reveal(now.commit_row.saturating_sub(1));
            self.message_scroll.set_offset(point(px(0.0), px(0.0)));
        }
        if now.page != self.shown.page {
            self.files_list.scroll_to_start();
        }
        if now.file_row != self.shown.file_row {
            self.files_list.reveal(now.file_row);
        }
        if now.file != self.shown.file {
            self.diff_list.scroll_to_start();
        }
        if now.prepared_message != self.shown.prepared_message {
            self.app.suggest_message();
        }
        if now.has_dialog && !self.shown.has_dialog {
            // Its keys go to the main view.
            self.focus.focus(window, cx);
            self.show_overlay_from_the_right_end();
        }
        self.shown = now;
        if let Dialog::Branches(cursor) = &self.app.dialog {
            self.choice_list.scroll.scroll_to_item(cursor.selected(), ScrollStrategy::Center);
        }
        self.show_message(window, cx);
        cx.notify();
    }

    /// Hooks usually explain themselves in their last lines.
    fn show_overlay_from_the_right_end(&self) {
        self.overlay_scroll.set_offset(point(px(0.0), px(0.0)));
        if matches!(self.app.dialog, Dialog::Error { .. }) {
            self.overlay_scroll.scroll_to_bottom();
        }
    }

    /// The state decides about the text, for example after a commit.
    fn show_message(&self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.app.message.text();
        if self.message_input.read(cx).value() != text {
            let text = text.to_owned();
            self.message_input.update(cx, |input, cx| input.set_value(text, window, cx));
        }
    }

    fn on_message_event(
        &mut self,
        input: &Entity<TextareaState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                self.app.message.set_text(&input.read(cx).value());
                cx.notify();
            }
            InputEvent::PressEnter { secondary: true, .. } => self.commit(window, cx),
            _ => {}
        }
    }

    fn on_search_event(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = input.read(cx).value();
        match event {
            InputEvent::PressEnter { .. } => {
                self.app.search(&query);
                self.pages.open(Page::History, &mut self.app);
                self.focus_panel(Panel::History, window, cx);
                self.after_input(window, cx);
            }
            // The button that empties the field ends the search as well.
            InputEvent::Change if query.is_empty() => {
                self.app.search("");
                self.after_input(window, cx);
            }
            _ => {}
        }
    }

    pub fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_message_visible = self.app.dialog == Dialog::None && self.pages.current() == Page::Changes;
        // A shortcut must not commit with a message that is out of sight.
        if !is_message_visible {
            return;
        }
        if self.app.commit() {
            self.focus.focus(window, cx);
        }
        self.after_input(window, cx);
    }

    pub fn focus_panel(&mut self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) {
        self.app.focus = panel;
        self.focus.focus(window, cx);
    }

    fn write_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pages.open(Page::Changes, &mut self.app);
        self.message_input.update(cx, |input, cx| input.focus(window, cx));
    }

    pub fn write_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_input.update(cx, |input, cx| input.focus(window, cx));
    }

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
        let was_searching = self.app.query().is_some();
        match (&self.app.dialog, code) {
            (Dialog::None, KeyCode::Char('c')) => self.write_message(window, cx),
            (Dialog::None, KeyCode::Char('1')) => self.pages.open(Page::Changes, &mut self.app),
            (Dialog::None, KeyCode::Char('2')) => self.pages.open(Page::History, &mut self.app),
            (Dialog::None, KeyCode::Char('/')) => self.write_search(window, cx),
            (Dialog::None, KeyCode::Left) => self.scroll_sideways(SIDEWAYS_STEP),
            (Dialog::None, KeyCode::Right) => self.scroll_sideways(-SIDEWAYS_STEP),
            (Dialog::Error { .. } | Dialog::Help(_) | Dialog::CommitDetails(_), KeyCode::Up) => {
                self.scroll_overlay(OVERLAY_STEP);
            }
            (Dialog::Error { .. } | Dialog::Help(_) | Dialog::CommitDetails(_), KeyCode::Down) => {
                self.scroll_overlay(-OVERLAY_STEP);
            }
            _ => self.pass_on(code),
        }
        if was_searching && self.app.query().is_none() {
            self.clear_search(window, cx);
        } else {
            self.after_input(window, cx);
        }
    }

    /// Tells the shared state what the window has scrolled to, lets it handle the key, and
    /// follows it.
    fn pass_on(&mut self, code: KeyCode) {
        let history_height = self.history_list.visible().count;
        self.app.history.cursor.visible_rows(history_height, self.app.history.row_count());
        let files_height = self.files_list.visible().count;
        self.app.files.cursor.visible_rows(files_height, self.app.files.entries.len());
        let diff = self.diff_list.visible();
        let hidden_lines = self.app.diff.content.as_ref().map_or(0, |diff| diff.content_start);
        self.app.diff.scroll.show_from(hidden_lines + diff.first);
        let before = self.app.diff.first_visible_line(diff.count);

        self.app.handle_event(&keys::event(code));

        let after = self.app.diff.first_visible_line(diff.count);
        if after != before {
            let row = after.saturating_sub(hidden_lines);
            self.diff_list.scroll.scroll_to_item_strict(row, ScrollStrategy::Top);
        }
    }

    fn scroll_sideways(&self, distance: f32) {
        let state = self.diff_list.scroll.0.borrow();
        let offset = state.base_handle.offset();
        let furthest = -state.base_handle.max_offset().x;
        let x = (offset.x + px(distance)).max(furthest).min(px(0.0));
        state.base_handle.set_offset(point(x, offset.y));
    }

    fn scroll_overlay(&self, distance: f32) {
        let offset = self.overlay_scroll.offset();
        let furthest = -self.overlay_scroll.max_offset().y;
        let y = (offset.y + px(distance)).max(furthest).min(px(0.0));
        self.overlay_scroll.set_offset(point(offset.x, y));
    }

    /// Tab leaves an input field as well.
    pub fn move_focus(&mut self, direction: Direction, window: &mut Window, cx: &mut Context<Self>) {
        if self.app.dialog != Dialog::None {
            return;
        }
        if self.focus.is_focused(window) {
            self.pages.move_focus(direction, &mut self.app);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.focus.is_focused(window) {
            self.press(KeyCode::Esc, window, cx);
        } else {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    pub fn open_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.pages.open(page, &mut self.app);
        self.focus.focus(window, cx);
        self.after_input(window, cx);
    }

    pub fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.app.dialog = Dialog::None;
        self.after_input(window, cx);
    }

    pub fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.app.search("");
        self.search_input.update(cx, |input, cx| input.set_value("", window, cx));
        self.after_input(window, cx);
    }
}
