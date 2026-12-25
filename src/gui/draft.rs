//! The draft of the next commit: a sheet to write on, above the changes it is about.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, div, px};
use gpui_component::Disableable;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Textarea;

use super::components::{heading, key_label, loading, placeholder, small_text};
use super::icons;
use super::theme::{BODY_SIZE, CARD_RADIUS, Palette, TITLE_SIZE};
use super::view::{Height, MainView};
use crate::text::printable;

/// About as wide as a line should be to be read easily.
const WIDEST_SHEET: f32 = 760.0;
const MESSAGE_HEIGHT: f32 = 96.0;
/// In a low window the changes need the room more.
const LOW_MESSAGE_HEIGHT: f32 = 44.0;

impl MainView {
    pub fn render_draft(&self, height: Height, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let page = div().size_full().flex().flex_col();
        if self.app.snapshot.tree.change_count() == 0 && !self.app.has_looked() {
            return page.child(loading("draft-loading", &palette));
        }
        let page = page.child(self.render_message_sheet(height, cx));
        if self.app.snapshot.tree.change_count() == 0 {
            let explanation = "There is nothing to commit. Changes to your files show up here by themselves.";
            return page.child(placeholder(icons::CLEAN, "A clean page", explanation, &palette));
        }
        page.child(self.render_sheet(cx))
    }

    fn render_message_sheet(&self, height: Height, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let (message_height, margin) = match height {
            Height::Normal => (MESSAGE_HEIGHT, 24.0),
            Height::Low => (LOW_MESSAGE_HEIGHT, 8.0),
        };
        let title = format!("Next commit on {}", printable(self.app.branch_label()));
        let sheet = div()
            .w_full()
            .max_w(px(WIDEST_SHEET))
            .p_4()
            .gap_3()
            .flex()
            .flex_col()
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(palette.border)
            .bg(palette.surface)
            .when(height == Height::Normal, |sheet| sheet.child(heading(title, TITLE_SIZE, cx)))
            .child(
                Textarea::new(&self.message_input)
                    .h(px(message_height))
                    .text_size(px(BODY_SIZE))
                    .readonly(self.app.is_acting()),
            )
            .child(self.render_commit_line(cx));
        div().flex_none().px_4().pt(px(margin)).pb_2().flex().justify_center().child(sheet)
    }

    fn render_commit_line(&self, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let staged_count = self.app.snapshot.tree.staged.len();
        let files = if staged_count == 1 { "file" } else { "files" };
        let has_message = !self.app.message.text().trim().is_empty();
        let hint = match (staged_count, has_message) {
            (0, _) => "Stage a file, a hunk or a line to commit it.".to_owned(),
            (_, false) => format!("{staged_count} {files} staged. Write a message to commit."),
            (_, true) => format!("{staged_count} {files} staged"),
        };
        let shortcut = if cfg!(target_os = "macos") { "⌘S" } else { "Ctrl+S" };
        let button = Button::new("commit")
            .primary()
            .label("Commit")
            .loading(self.app.is_acting())
            .disabled(!self.app.can_commit() || !has_message)
            .on_click(cx.listener(|view, _, window, cx| view.commit(window, cx)));
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(small_text(hint, &palette).flex_1().min_w_0())
            .child(key_label(shortcut, &palette))
            .child(button)
            .into_any_element()
    }
}
