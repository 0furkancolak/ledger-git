//! The uncommitted changes: the files, the message for the next commit, and the selected diff.

use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, div, px};
use gpui_component::Disableable;
use gpui_component::button::ButtonVariants;
use gpui_component::input::Textarea;

use super::components::{caption, loading, placeholder, text_button};
use super::layout::DETACHED;
use super::theme::{BODY_SIZE, Palette};
use super::view::{Height, MainView, Width};
use crate::text::printable;

const LIST_WIDTH: f32 = 340.0;
const NARROW_LIST_WIDTH: f32 = 248.0;
const MESSAGE_HEIGHT: f32 = 112.0;
/// In a low window the files need the room more.
const LOW_MESSAGE_HEIGHT: f32 = 48.0;

impl MainView {
    pub fn render_changes(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let width = if self.room.width == Width::Wide { LIST_WIDTH } else { NARROW_LIST_WIDTH };
        let list = div()
            .flex_none()
            .w(px(width))
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(palette.border)
            .child(self.render_uncommitted_files(cx))
            .child(self.render_message(cx));
        let has_changes = self.app.snapshot.tree.change_count() > 0;
        let diff = match (has_changes, self.app.has_looked()) {
            (true, _) => self.render_diff_panel(cx).into_any_element(),
            (false, false) => loading("changes-loading", &palette),
            (false, true) => placeholder(
                "Nothing to commit",
                "Your files are the same as in the last commit. Files that you change show up here by \
                 themselves.",
                &palette,
            )
            .into_any_element(),
        };
        div().flex().child(list).child(diff)
    }

    fn render_message(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let message_height = match self.room.height {
            Height::Normal => MESSAGE_HEIGHT,
            Height::Low => LOW_MESSAGE_HEIGHT,
        };
        let title = match self.app.branch_label() {
            DETACHED => "Commit without a branch".to_owned(),
            branch => format!("Commit on {}", printable(branch)),
        };
        div()
            .flex_none()
            .p(px(12.0))
            .gap(px(8.0))
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(palette.border)
            .child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(title))
            .child(
                Textarea::new(&self.message_input)
                    .h(px(message_height))
                    .text_size(px(BODY_SIZE))
                    .aria_label("Commit message")
                    .readonly(self.app.is_acting()),
            )
            .child(self.render_commit_line(cx))
    }

    fn render_commit_line(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let staged_count = self.app.snapshot.tree.staged.len();
        let files = if staged_count == 1 { "file" } else { "files" };
        let has_message = !self.app.message.text().trim().is_empty();
        let hint = match (staged_count, has_message) {
            (0, _) => "Nothing is staged yet.".to_owned(),
            (_, false) => format!("{staged_count} {files} staged. A message is missing."),
            (_, true) => format!("{staged_count} {files} staged"),
        };
        let shortcut = if cfg!(target_os = "macos") {
            "Commit what is staged (⌘S)"
        } else {
            "Commit what is staged (Ctrl+S)"
        };
        let button = text_button("commit", "Commit")
            .primary()
            .tooltip(shortcut)
            .loading(self.app.is_acting())
            .disabled(!self.app.can_commit() || !has_message)
            .on_click(cx.listener(|view, _, window, cx| view.commit(window, cx)));
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(caption(hint, &palette).flex_1().min_w_0())
            .child(button)
    }
}
