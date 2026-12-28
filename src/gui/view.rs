//! The state of the window: its input fields, its scroll positions, and the loop that keeps
//! everything up to date.

use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{Context, Entity, FocusHandle, Pixels, ScrollHandle, Size, Subscription, Window, point, px};
use gpui_component::input::{InputEvent, InputState, TextareaState};

use super::diff_rows::{self, DiffLayout, DiffRows};
use super::grouped::GroupedRows;
use super::layout::update_look;
use super::palette_view::OpenPalette;
use super::rows::{Highlight, RowList};
use super::selection::LineSelection;
use super::theme;
use super::update_bar::UpdateBar;
use crate::app::files::{FileEntry, FileOrder};
use crate::app::page::{Page, Pages};
use crate::app::{App, Dialog, Panel};
use crate::git::history::Commit;

/// How soon a finished git command shows up.
const BUSY_WAIT: Duration = Duration::from_millis(16);
/// How soon a routine look at the repository is noticed.
const IDLE_WAIT: Duration = Duration::from_millis(80);
const NOTICE_TIME: Duration = Duration::from_secs(4);

const WIDE_WINDOW: f32 = 940.0;
const LOW_WINDOW: f32 = 560.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Width {
    Wide,
    /// The diff has one column, and less important things are left out.
    Narrow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Height {
    Normal,
    /// Only the first line of a commit message is shown.
    Low,
}

/// How much room there is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Room {
    pub width: Width,
    pub height: Height,
}

impl Room {
    fn of(size: Size<Pixels>) -> Self {
        let width = if f32::from(size.width) >= WIDE_WINDOW { Width::Wide } else { Width::Narrow };
        let height = if f32::from(size.height) >= LOW_WINDOW { Height::Normal } else { Height::Low };
        Self { width, height }
    }
}

/// The scroll positions of the lists.
pub struct Lists {
    pub refs: RowList,
    pub commits: RowList,
    pub stashes: RowList,
    pub files: RowList,
    pub blame: RowList,
}

impl Lists {
    fn new() -> Self {
        Self {
            refs: RowList::new(),
            commits: RowList::new(),
            stashes: RowList::new(),
            files: RowList::new(),
            blame: RowList::new(),
        }
    }
}

pub struct MainView {
    pub app: App,
    pub pages: Pages,
    pub lists: Lists,
    pub diff_rows: DiffRows,
    /// Used when there is enough room.
    pub preferred_layout: DiffLayout,
    pub room: Room,
    pub graph_width: f32,
    pub page_scroll: ScrollHandle,
    pub overlay_scroll: ScrollHandle,
    pub message_input: Entity<TextareaState>,
    pub palette_input: Entity<InputState>,
    pub palette: Option<OpenPalette>,
    pub selection: Option<LineSelection>,
    pub is_selecting: bool,
    /// The next commit that is clicked is compared with this one.
    pub compare_base: Option<Commit>,
    /// Has the keyboard whenever no text is being written.
    pub focus: FocusHandle,
    /// Someone who uses the mouse does not need to know which panel the keys act on.
    pub is_focus_visible: bool,
    pub updates: Entity<UpdateBar>,
    shown: Shown,
    notice_since: Instant,
    _subscriptions: Vec<Subscription>,
}

/// What the scroll positions and input fields were last adjusted to.
#[derive(Default, PartialEq)]
struct Shown {
    page: Page,
    commit_row: usize,
    stash: usize,
    file: Option<FileEntry>,
    diff_version: usize,
    prepared_message: Option<String>,
    has_dialog: bool,
    notice_number: usize,
}

impl MainView {
    pub fn new(mut app: App, window: &mut Window, cx: &mut Context<Self>) -> Self {
        app.file_order = FileOrder::ByState;
        let mut pages = Pages::default();
        pages.open(Page::History, &mut app);
        let message_input = cx.new(|cx| TextareaState::new(window, cx).placeholder("Commit message"));
        let palette_input = cx.new(|cx| InputState::new(window, cx));
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        theme::follow_system(window, cx);
        let updates = cx.new(|cx| UpdateBar::new(update_look(cx), focus.clone(), cx));
        let subscriptions = vec![
            cx.subscribe_in(&palette_input, window, Self::on_palette_event),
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
            pages,
            lists: Lists::new(),
            diff_rows: DiffRows::new(),
            preferred_layout: DiffLayout::OneColumn,
            room: Room::of(window.viewport_size()),
            graph_width: 0.0,
            page_scroll: ScrollHandle::new(),
            overlay_scroll: ScrollHandle::new(),
            message_input,
            palette_input,
            palette: None,
            selection: None,
            is_selecting: false,
            compare_base: None,
            focus,
            is_focus_visible: false,
            updates,
            shown: Shown::default(),
            notice_since: Instant::now(),
            _subscriptions: subscriptions,
        }
    }

    /// Git runs on other threads. This only collects results, so the window never waits.
    fn keep_up_to_date(window: &Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |view, cx| {
            let mut wait = Duration::ZERO;
            let mut was_notice_visible = false;
            loop {
                cx.background_executor().timer(wait).await;
                let updated = view.update_in(cx, |view, window, cx| {
                    if view.app.advance() {
                        view.adjust(window, cx);
                    }
                    let is_notice_visible = view.is_notice_visible();
                    if is_notice_visible != was_notice_visible {
                        cx.notify();
                    }
                    was_notice_visible = is_notice_visible;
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

    /// A notice disappears by itself. About a failure, there is a dialog that says more.
    pub fn is_notice_visible(&self) -> bool {
        let is_recent = self.notice_since.elapsed() < NOTICE_TIME;
        !self.app.notice.is_empty() && is_recent && self.app.dialog == Dialog::None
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

    /// The layout of the diff that the window has room for.
    fn diff_layout(&self) -> DiffLayout {
        match self.room.width {
            Width::Wide => self.preferred_layout,
            Width::Narrow => DiffLayout::OneColumn,
        }
    }

    /// Adapts to the size of the window, before it is drawn.
    pub fn fit_into(&mut self, window: &Window) {
        let room = Room::of(window.viewport_size());
        if room != self.room {
            self.room = room;
            self.selection = None;
            self.update_diff_rows();
        }
        self.is_focus_visible = window.last_input_was_keyboard() && self.focus.is_focused(window);
        self.measure_graph();
    }

    pub fn update_diff_rows(&mut self) {
        let rows = diff_rows::rows_of(self.app.diff.content.as_ref(), self.diff_layout());
        self.diff_rows.update(rows);
    }

    pub fn highlight(&self, is_selected: bool, panel: Panel) -> Highlight {
        match is_selected {
            false => Highlight::None,
            true if self.is_focus_visible && self.app.focus == panel => Highlight::Focused,
            true => Highlight::Selected,
        }
    }

    /// The rows of the uncommitted files, with a title above each group.
    pub fn grouped_files(&self) -> GroupedRows {
        let tree = &self.app.snapshot.tree;
        GroupedRows::new(tree.unstaged.len(), tree.staged.len())
    }

    /// Brings the scroll positions and input fields in line with the state.
    pub fn adjust(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pages.settle(&mut self.app);
        self.update_diff_rows();
        let now = Shown {
            page: self.pages.current(),
            commit_row: self.app.history.cursor.selected(),
            stash: self.pages.stash_position(),
            file: self.app.files.selected().cloned(),
            diff_version: self.app.diff.version,
            prepared_message: self.app.snapshot.tree.prepared_message.clone(),
            has_dialog: self.app.dialog != Dialog::None,
            notice_number: self.app.notice_number,
        };
        if now.diff_version != self.shown.diff_version || now.file != self.shown.file {
            // The same positions now hold other lines.
            self.selection = None;
        }
        self.follow_selection(&now);
        if now.prepared_message != self.shown.prepared_message {
            self.app.suggest_message();
        }
        if now.has_dialog && !self.shown.has_dialog {
            // Its keys go to the main view.
            self.focus.focus(window, cx);
            self.show_overlay_from_the_right_end();
        }
        if now.notice_number != self.shown.notice_number {
            self.notice_since = Instant::now();
        }
        self.shown = now;
        self.show_message(window, cx);
        cx.notify();
    }

    fn follow_selection(&self, now: &Shown) {
        if now.commit_row != self.shown.commit_row {
            // The first row of the state stands for the uncommitted changes.
            self.lists.commits.reveal(now.commit_row.saturating_sub(1));
        }
        if now.stash != self.shown.stash {
            self.lists.stashes.reveal(now.stash);
        }
        if now.file != self.shown.file {
            let file = self.app.files.cursor.selected();
            let row = if now.page == Page::Changes { self.grouped_files().row_of(file) } else { file };
            self.lists.files.reveal(row);
            self.diff_rows.scroll_to_start();
        }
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

    pub fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_covered = self.app.dialog != Dialog::None || self.palette.is_some();
        // A shortcut must not commit with a message that is out of sight.
        if is_covered || self.pages.current() != Page::Changes {
            return;
        }
        if self.app.commit() {
            self.focus.focus(window, cx);
        }
        self.after_input(window, cx);
    }
}
