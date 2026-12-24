//! The window as a whole: its layout, its input fields, and the loop that keeps it up to date.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, Entity, FocusHandle, KeyDownEvent, MouseButton, ScrollHandle, ScrollStrategy,
    SharedString, Subscription, UniformListScrollHandle, Window, div, point, px, relative,
};
use gpui_component::button::Button;
use gpui_component::input::{Input, InputEvent, InputState, TextareaState};
use gpui_component::{ActiveTheme, Selectable, Sizable, Theme};
use ratatui::crossterm::event::KeyCode;

use super::keys::{self, terminal_event};
use super::rows::{self, visible};
use super::theme;
use crate::app::files::FileEntry;
use crate::app::history::WORKING_TREE_ROW;
use crate::app::{App, Dialog, Panel, Scope};
use crate::text::{printable, printable_path};

/// How soon a finished git command shows up.
const BUSY_WAIT: Duration = Duration::from_millis(16);
/// How soon a routine look at the repository or a termination signal is noticed.
const IDLE_WAIT: Duration = Duration::from_millis(80);

/// Below this width the branches are only listed in an overlay.
const WIDTH_FOR_SIDEBAR: f32 = 900.0;
const SIDEWAYS_STEP: f32 = 64.0;
const OVERLAY_STEP: f32 = 40.0;

pub struct MainView {
    pub app: App,
    pub history_scroll: UniformListScrollHandle,
    pub files_scroll: UniformListScrollHandle,
    pub diff_scroll: UniformListScrollHandle,
    pub branches_scroll: UniformListScrollHandle,
    pub overlay_list_scroll: UniformListScrollHandle,
    pub overlay_scroll: ScrollHandle,
    pub graph_width: f32,
    pub search_input: Entity<InputState>,
    pub message_input: Entity<TextareaState>,
    /// Has the keyboard whenever no text is being written.
    focus: FocusHandle,
    shown: Shown,
    stop_requested: Arc<AtomicBool>,
    _subscriptions: Vec<Subscription>,
}

/// What the scroll positions and input fields were last adjusted to.
#[derive(Default, PartialEq)]
struct Shown {
    commit_row: usize,
    file: Option<FileEntry>,
    file_row: usize,
    prepared_message: Option<String>,
    has_dialog: bool,
}

impl MainView {
    pub fn new(
        app: App,
        stop_requested: Arc<AtomicBool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search message, author or id"));
        let message_input = cx.new(|cx| TextareaState::new(window, cx).placeholder("Commit message"));
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Theme::sync_system_appearance(Some(window), cx);
        let subscriptions = vec![
            cx.subscribe_in(&search_input, window, Self::on_search_event),
            cx.subscribe_in(&message_input, window, Self::on_message_event),
            cx.observe_window_appearance(window, |_, window, cx| {
                Theme::sync_system_appearance(Some(window), cx);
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
            history_scroll: UniformListScrollHandle::new(),
            files_scroll: UniformListScrollHandle::new(),
            diff_scroll: UniformListScrollHandle::new(),
            branches_scroll: UniformListScrollHandle::new(),
            overlay_list_scroll: UniformListScrollHandle::new(),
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
        let now = Shown {
            commit_row: self.app.history.cursor.selected(),
            file: self.app.files.selected().cloned(),
            file_row: self.app.files.cursor.selected(),
            prepared_message: self.app.snapshot.tree.prepared_message.clone(),
            has_dialog: self.app.dialog != Dialog::None,
        };
        if now.commit_row != self.shown.commit_row {
            rows::reveal(&self.history_scroll, now.commit_row);
        }
        if now.file_row != self.shown.file_row {
            rows::reveal(&self.files_scroll, now.file_row);
        }
        if now.file != self.shown.file {
            rows::scroll_to_start(&self.diff_scroll);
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
            self.overlay_list_scroll.scroll_to_item(cursor.selected(), ScrollStrategy::Center);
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
        let is_message_visible =
            self.app.dialog == Dialog::None && self.app.history.cursor.selected() == WORKING_TREE_ROW;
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
        self.app.select_commit_row(WORKING_TREE_ROW);
        self.message_input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn write_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // Otherwise it is text for an input field.
        if self.focus.is_focused(window)
            && let Some(event) = terminal_event(&event.keystroke)
        {
            self.handle_key(event.as_key_press_event().map(|key| key.code), window, cx);
            cx.stop_propagation();
        }
    }

    fn handle_key(&mut self, code: Option<KeyCode>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(code) = code else { return };
        let was_searching = self.app.query().is_some();
        match (&self.app.dialog, code) {
            (Dialog::None, KeyCode::Char('c')) => self.write_message(window, cx),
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
            self.search_input.update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.after_input(window, cx);
    }

    /// Tells the shared state what the window has scrolled to, lets it handle the key, and
    /// follows it.
    fn pass_on(&mut self, code: KeyCode) {
        let history_height = visible(&self.history_scroll).count;
        self.app.history.cursor.visible_rows(history_height, self.app.history.row_count());
        let files_height = visible(&self.files_scroll).count;
        self.app.files.cursor.visible_rows(files_height, self.app.files.entries.len());
        let diff = visible(&self.diff_scroll);
        self.app.diff.scroll.show_from(diff.first);
        let before = self.app.diff.first_visible_line(diff.count);

        self.app.handle_event(&keys::event(code));

        let after = self.app.diff.first_visible_line(diff.count);
        if after != before {
            self.diff_scroll.scroll_to_item_strict(after, ScrollStrategy::Top);
        }
    }

    fn scroll_sideways(&self, distance: f32) {
        let state = self.diff_scroll.0.borrow();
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
    fn move_to_panel(&mut self, code: KeyCode, window: &mut Window, cx: &mut Context<Self>) {
        if self.focus.is_focused(window) {
            self.handle_key(Some(code), window, cx);
        } else {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to_panel(KeyCode::Esc, window, cx);
    }

    /// A panel with a title that shows whether it has the keyboard.
    pub fn panel(&self, panel: Panel, title: impl Into<SharedString>, cx: &Context<Self>) -> Div {
        div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, _, _, cx| {
                    view.app.focus = panel;
                    cx.notify();
                }),
            )
            .child(self.panel_title(title.into(), self.app.focus == panel, cx))
    }

    pub fn panel_title(&self, title: SharedString, is_focused: bool, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let color = if is_focused { theme.primary } else { theme.muted_foreground };
        div()
            .flex_none()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.title_bar)
            .text_color(color)
            .font_weight(gpui::FontWeight::BOLD)
            .truncate()
            .child(title)
            .into_any_element()
    }

    fn render_toolbar(&self, has_sidebar: bool, cx: &Context<Self>) -> AnyElement {
        let app = &self.app;
        let directory = printable_path(app.repository_root().file_name().unwrap_or_default().as_ref());
        let is_dark = cx.theme().is_dark();
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .p_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(format!("{directory} ({})", printable(app.branch_label()))),
            )
            .child(div().w(relative(0.3)).child(Input::new(&self.search_input).small().cleanable(true)))
            .child(
                Button::new("scope")
                    .small()
                    .label("All branches")
                    .selected(app.scope == Scope::AllBranches)
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.handle_key(Some(KeyCode::Char('a')), window, cx);
                    })),
            )
            .when(!has_sidebar, |toolbar| {
                let button = Button::new("branches").small().label("Branches");
                toolbar.child(button.on_click(cx.listener(|view, _, window, cx| {
                    view.handle_key(Some(KeyCode::Char('b')), window, cx);
                })))
            })
            .child(Button::new("theme").small().label(if is_dark { "Light" } else { "Dark" }).on_click(
                cx.listener(|_, _, window, cx| {
                    theme::toggle(window, cx);
                    cx.notify();
                }),
            ))
            .child(Button::new("help").small().label("?").on_click(cx.listener(|view, _, window, cx| {
                view.handle_key(Some(KeyCode::Char('?')), window, cx);
            })))
            .into_any_element()
    }

    fn render_status_bar(&self, cx: &Context<Self>) -> AnyElement {
        let activity = if self.app.is_busy() { "Working… " } else { "" };
        div()
            .flex_none()
            .px_2()
            .py_1()
            .border_t_1()
            .border_color(cx.theme().border)
            .text_color(cx.theme().muted_foreground)
            .truncate()
            .child(format!("{activity}{}", rows::shortened(&printable(&self.app.notice))))
            .into_any_element()
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.measure_graph();
        let viewport = window.viewport_size();
        let (width, height) = (f32::from(viewport.width), f32::from(viewport.height));
        let has_sidebar = width >= WIDTH_FOR_SIDEBAR;
        let border = cx.theme().border;
        let lower_half = div()
            .flex_1()
            .min_h_0()
            .flex()
            .border_t_1()
            .border_color(border)
            .child(
                div()
                    .w(relative(0.36))
                    .h_full()
                    .border_r_1()
                    .border_color(border)
                    .child(self.render_files(height, cx)),
            )
            .child(div().flex_1().min_w_0().h_full().child(self.render_diff(cx)));
        let main = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(relative(0.42))
                    .flex_none()
                    .child(self.render_history(Self::has_room_for_details(width), cx)),
            )
            .child(lower_half);
        div()
            .id("main")
            .key_context(keys::CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|view, _: &keys::NextPanel, window, cx| {
                view.move_to_panel(KeyCode::Tab, window, cx);
            }))
            .on_action(cx.listener(|view, _: &keys::PreviousPanel, window, cx| {
                view.move_to_panel(KeyCode::BackTab, window, cx);
            }))
            .on_action(cx.listener(|view, _: &keys::Leave, window, cx| view.leave(window, cx)))
            .on_action(cx.listener(|view, _: &keys::Commit, window, cx| view.commit(window, cx)))
            .on_action(cx.listener(|view, _: &keys::Search, window, cx| view.write_search(window, cx)))
            .on_key_down(cx.listener(Self::on_key_down))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_size(px(13.0))
            .child(self.render_toolbar(has_sidebar, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(has_sidebar, |body| body.child(self.render_sidebar(cx)))
                    .child(main),
            )
            .child(self.render_status_bar(cx))
            .children(self.render_overlay(cx))
    }
}
