//! Where everything is in the window, depending on its size.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, MouseButton, Stateful, Window, div, px, relative};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Input;
use gpui_component::{ActiveTheme, Sizable};
use ratatui::crossterm::event::KeyCode;

use super::components::{icon_button, key_label, small_text, spinner, tip};
use super::icons::{self, icon};
use super::keys;
use super::rows::shortened;
use super::theme::{self, BODY_SIZE, BUTTON_RADIUS, Palette, TITLE_SIZE};
use super::view::{Height, MainView, Width};
use super::{files, theme::SMALL_SIZE};
use crate::app::page::{Direction, Page};
use crate::app::{FAILED, Panel};
use crate::text::{printable, printable_path};

const TOOLBAR_HEIGHT: f32 = 52.0;
const STATUS_HEIGHT: f32 = 28.0;
const FILES_WIDTH: f32 = 300.0;
const NARROW_FILES_WIDTH: f32 = 230.0;
const SEARCH_WIDTH: f32 = 300.0;

impl MainView {
    /// The base of a panel, which gets the keyboard when it is clicked.
    pub fn panel(&self, panel: Panel, cx: &Context<Self>) -> Div {
        div().size_full().min_w_0().min_h_0().flex().flex_col().overflow_hidden().on_mouse_down(
            MouseButton::Left,
            cx.listener(move |view, _, _, cx| {
                view.app.focus = panel;
                cx.notify();
            }),
        )
    }

    fn render_toolbar(&self, width: Width, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        div()
            .flex_none()
            .h(px(TOOLBAR_HEIGHT))
            .px_4()
            .gap_3()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(palette.border)
            .bg(palette.surface)
            .map(|toolbar| match width {
                Width::Wide => toolbar.child(self.render_repository_name(&palette)),
                Width::Narrow => toolbar.child(self.render_page_segments(cx)),
            })
            .child(self.render_current_branch(cx))
            .when(width == Width::Wide, |toolbar| toolbar.child(div().flex_1()))
            .child(self.render_search(width, &palette))
            .child(self.render_toolbar_buttons(cx))
    }

    fn render_repository_name(&self, palette: &Palette) -> Div {
        let root = self.app.repository_root();
        let name = printable_path(root.file_name().unwrap_or_default().as_ref());
        div()
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .child(icon(icons::REPOSITORY, 20.0, palette.accent))
            .child(
                div()
                    .id("repository")
                    .min_w_0()
                    .truncate()
                    .text_size(px(TITLE_SIZE))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(name)
                    .tooltip(tip(printable_path(root))),
            )
    }

    fn render_current_branch(&self, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let name = printable(self.app.branch_label());
        let hover = palette.ground;
        div()
            .id("current-branch-button")
            .h(px(30.0))
            .px(px(10.0))
            .gap(px(6.0))
            .min_w(px(60.0))
            .max_w(px(220.0))
            .flex()
            .items_center()
            .rounded(px(BUTTON_RADIUS))
            .border_1()
            .border_color(palette.border)
            .hover(move |style| style.bg(hover))
            .child(icon(icons::BRANCH, 14.0, palette.secondary))
            .child(div().min_w_0().truncate().child(name.clone()))
            .on_click(cx.listener(|view, _, window, cx| view.press(KeyCode::Char('b'), window, cx)))
            .tooltip(tip(format!("On {name}. Switch to another branch (B)")))
    }

    fn render_search(&self, width: Width, palette: &Palette) -> Div {
        let shortcut = if cfg!(target_os = "macos") { "⌘F" } else { "Ctrl+F" };
        let input = Input::new(&self.search_input)
            .cleanable(true)
            .text_size(px(BODY_SIZE))
            .prefix(icon(icons::SEARCH, 14.0, palette.secondary))
            .when(width == Width::Wide, |input| input.suffix(key_label(shortcut, palette)));
        match width {
            Width::Wide => div().flex_none().w(px(SEARCH_WIDTH)).child(input),
            Width::Narrow => div().flex_1().min_w(px(80.0)).child(input),
        }
    }

    fn render_toolbar_buttons(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let press = |code| cx.listener(move |view: &mut Self, _, window, cx| view.press(code, window, cx));
        let theme_icon = if cx.theme().is_dark() { icons::LIGHT } else { icons::DARK };
        let theme_button = icon_button("theme", theme_icon, "Switch between light and dark", &palette);
        div()
            .flex_none()
            .flex()
            .gap_1()
            .child(
                icon_button("reload", icons::RELOAD, "Read everything again (R)", &palette)
                    .on_click(press(KeyCode::Char('r'))),
            )
            .child(theme_button.on_click(cx.listener(|_, _, window, cx| {
                theme::toggle(window, cx);
                cx.notify();
            })))
            .child(
                icon_button("help", icons::KEYBOARD, "Keyboard shortcuts (?)", &palette)
                    .on_click(press(KeyCode::Char('?'))),
            )
    }

    fn render_changes_page(&self, width: Width, height: Height, cx: &Context<Self>) -> Div {
        let files_width = if width == Width::Wide { FILES_WIDTH } else { NARROW_FILES_WIDTH };
        let border = Palette::of(cx).border;
        div()
            .size_full()
            .flex()
            .child(
                div()
                    .flex_none()
                    .w(px(files_width))
                    .h_full()
                    .border_r_1()
                    .border_color(border)
                    .child(self.render_uncommitted_files(cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(div().flex_1().min_h_0().child(self.render_diff(cx)))
                    .child(self.render_commit_editor(height, cx)),
            )
    }

    fn render_history_page(&self, width: Width, cx: &Context<Self>) -> Div {
        let border = Palette::of(cx).border;
        let page = div().size_full().flex();
        let Some(commit) = self.app.history.selected_commit() else {
            return page.child(self.render_history(cx));
        };
        let details = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .border_color(border)
            .child(self.render_commit_details(commit, width, cx));
        let list = div().flex_none().child(self.render_history(cx));
        let diff = div().flex_1().min_w_0().min_h_0().child(self.render_diff(cx));
        let files = div().flex_none().border_color(border).child(self.render_committed_files(cx));
        match width {
            Width::Wide => {
                let files_height = files::height_for(self.app.files.entries.len());
                page.child(list.w(relative(0.44)).h_full()).child(
                    details.h_full().border_l_1().child(files.h(px(files_height)).border_b_1()).child(diff),
                )
            }
            Width::Narrow => {
                let body = div().flex_1().min_h_0().flex();
                let files = files.w(px(NARROW_FILES_WIDTH)).h_full().border_r_1();
                page.flex_col()
                    .child(list.h(relative(0.42)).w_full())
                    .child(details.w_full().border_t_1().child(body.child(files).child(diff.h_full())))
            }
        }
    }

    fn render_status_bar(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let mark = if self.app.is_busy() {
            spinner(12.0, &palette)
        } else if self.app.notice == FAILED {
            icon(icons::ALERT, 12.0, palette.error).into_any_element()
        } else {
            icon(icons::INFO, 12.0, palette.secondary).into_any_element()
        };
        let notice = match self.app.notice.as_str() {
            "" if self.app.is_busy() => "Working…",
            "" => "Ready",
            notice => notice,
        };
        let cancel = self.app.is_acting().then(|| {
            Button::new("cancel").ghost().xsmall().label("Cancel (Esc)").on_click(cx.listener(
                |view, _, window, cx| {
                    view.app.cancel();
                    view.after_input(window, cx);
                },
            ))
        });
        div()
            .flex_none()
            .h(px(STATUS_HEIGHT))
            .px_4()
            .gap(px(6.0))
            .flex()
            .items_center()
            .border_t_1()
            .border_color(palette.border)
            .text_size(px(SMALL_SIZE))
            .child(mark)
            .child(small_text(shortened(&printable(notice)), &palette).flex_1().min_w_0())
            .children(cancel)
    }

    fn render_page(&self, width: Width, height: Height, cx: &Context<Self>) -> AnyElement {
        let page = match self.pages.current() {
            Page::Changes => self.render_changes_page(width, height, cx),
            Page::History => self.render_history_page(width, cx),
        };
        let surface = Palette::of(cx).surface;
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .when(width == Width::Wide, |body| body.child(self.render_sidebar(cx)))
            .child(div().flex_1().min_w_0().h_full().bg(surface).child(page))
            .into_any_element()
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.measure_graph();
        let viewport = window.viewport_size();
        let (width, height) = (Width::of(viewport.width), Height::of(viewport.height));
        let palette = Palette::of(cx);
        div()
            .id("main")
            .key_context(keys::CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|view, _: &keys::NextPanel, window, cx| {
                view.move_focus(Direction::Next, window, cx);
            }))
            .on_action(cx.listener(|view, _: &keys::PreviousPanel, window, cx| {
                view.move_focus(Direction::Previous, window, cx);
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
            .bg(palette.ground)
            .text_color(palette.text)
            .text_size(px(BODY_SIZE))
            .child(self.render_toolbar(width, cx))
            .child(self.render_page(width, height, cx))
            .child(self.render_status_bar(cx))
            .children(self.render_overlay(cx))
    }
}
