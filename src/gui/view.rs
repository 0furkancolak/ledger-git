//! The state of the window: its input fields, its scroll positions, and the loop that keeps
//! everything up to date.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{Context, Entity, FocusHandle, Pixels, ScrollHandle, Subscription, Window, point, px};
use gpui_component::input::{InputEvent, InputState, TextareaState};

use super::palette_view::OpenPalette;
use super::rows::RowList;
use super::selection::LineSelection;
use super::sheet::{self, DiffLayout, Item, Sheet, Unfolded};
use super::theme;
use crate::app::files::{FileEntry, FileOrder};
use crate::app::page::{Page, Pages};
use crate::app::{App, Dialog};
use crate::git::history::Commit;

/// How soon a finished git command shows up.
const BUSY_WAIT: Duration = Duration::from_millis(16);
/// How soon a routine look at the repository or a termination signal is noticed.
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

impl Width {
    pub fn of(width: Pixels) -> Self {
        if f32::from(width) >= WIDE_WINDOW { Self::Wide } else { Self::Narrow }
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

/// One scroll position for each page that is made of items.
pub struct Sheets {
    draft: Sheet,
    timeline: Sheet,
    stashes: Sheet,
    comparison: Sheet,
}

impl Sheets {
    fn new() -> Self {
        Self { draft: Sheet::new(), timeline: Sheet::new(), stashes: Sheet::new(), comparison: Sheet::new() }
    }

    pub fn of(&self, page: Page) -> &Sheet {
        match page {
            Page::Changes => &self.draft,
            Page::Stashes => &self.stashes,
            Page::Compare => &self.comparison,
            Page::History | Page::Blame | Page::Statistics => &self.timeline,
        }
    }

    fn of_mut(&mut self, page: Page) -> Option<&mut Sheet> {
        match page {
            Page::Changes => Some(&mut self.draft),
            Page::History => Some(&mut self.timeline),
            Page::Stashes => Some(&mut self.stashes),
            Page::Compare => Some(&mut self.comparison),
            Page::Blame | Page::Statistics => None,
        }
    }
}

pub struct MainView {
    pub app: App,
    pub pages: Pages,
    pub sheets: Sheets,
    pub unfolded: Unfolded,
    /// Used when there is enough room.
    pub preferred_layout: DiffLayout,
    pub width: Width,
    pub graph_width: f32,
    pub blame_list: RowList,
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
    shown: Shown,
    notice_since: Instant,
    stop_requested: Arc<AtomicBool>,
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
    pub fn new(
        mut app: App,
        stop_requested: Arc<AtomicBool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        app.file_order = FileOrder::ByState;
        let mut pages = Pages::default();
        pages.open(Page::History, &mut app);
        let message_input =
            cx.new(|cx| TextareaState::new(window, cx).placeholder("What does this change do, and why?"));
        let palette_input = cx.new(|cx| InputState::new(window, cx));
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        theme::follow_system(window, cx);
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
            sheets: Sheets::new(),
            unfolded: Unfolded { commit: false, file: true },
            preferred_layout: DiffLayout::SideBySide,
            width: Width::of(window.viewport_size().width),
            graph_width: 0.0,
            blame_list: RowList::new(),
            page_scroll: ScrollHandle::new(),
            overlay_scroll: ScrollHandle::new(),
            message_input,
            palette_input,
            palette: None,
            selection: None,
            is_selecting: false,
            compare_base: None,
            focus,
            shown: Shown::default(),
            notice_since: Instant::now(),
            stop_requested,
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
                    if view.stop_requested.load(Ordering::Relaxed) {
                        cx.quit();
                    }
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
    pub fn diff_layout(&self) -> DiffLayout {
        match self.width {
            Width::Wide => self.preferred_layout,
            Width::Narrow => DiffLayout::OneColumn,
        }
    }

    /// A diff changes its columns together with the width of the window.
    pub fn set_width(&mut self, width: Width) {
        if width != self.width {
            self.width = width;
            self.selection = None;
            self.update_items();
            // Heights that were measured before are wrong now.
            self.sheet().state.remeasure();
        }
    }

    pub fn sheet(&self) -> &Sheet {
        self.sheets.of(self.pages.current())
    }

    pub fn update_items(&mut self) {
        let items = sheet::items(&self.app, &self.pages, self.unfolded, self.diff_layout());
        if let Some(sheet) = self.sheets.of_mut(self.pages.current()) {
            sheet.update(items);
        }
    }

    /// Brings the scroll positions and input fields in line with the state.
    pub fn adjust(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pages.settle(&mut self.app);
        self.update_items();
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
        if now.page == self.shown.page {
            self.follow_selection(&now);
        }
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
        let sheet = self.sheet();
        if now.page == Page::History && now.commit_row != self.shown.commit_row {
            sheet.reveal(now.commit_row.checked_sub(1).map_or(Item::Uncommitted, Item::Commit));
        } else if now.page == Page::Stashes && now.stash != self.shown.stash {
            sheet.reveal(Item::Stash(now.stash));
        } else if now.file.is_some() && self.shown.file.is_some() && now.file != self.shown.file {
            sheet.reveal(Item::File(self.app.files.cursor.selected()));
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
