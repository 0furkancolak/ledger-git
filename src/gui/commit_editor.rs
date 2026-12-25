//! Where the message of the next commit is written.

use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px};
use gpui_component::Disableable;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Textarea;

use super::components::{key_label, small_text};
use super::theme::{BODY_SIZE, Palette};
use super::view::{Height, MainView};

const MESSAGE_HEIGHT: f32 = 88.0;
/// In a low window the diff needs the room more.
const LOW_MESSAGE_HEIGHT: f32 = 44.0;

impl MainView {
    pub fn render_commit_editor(&self, height: Height, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let staged_count = self.app.snapshot.tree.staged.len();
        let files = if staged_count == 1 { "file" } else { "files" };
        let has_message = !self.app.message.text().trim().is_empty();
        let hint = match (staged_count, has_message) {
            (0, _) => "Stage a file or a hunk to commit it.".to_owned(),
            (_, false) => format!("{staged_count} {files} staged. Write a message to commit."),
            (_, true) => format!("{staged_count} {files} staged"),
        };
        let message_height = match height {
            Height::Normal => MESSAGE_HEIGHT,
            Height::Low => LOW_MESSAGE_HEIGHT,
        };
        let shortcut = if cfg!(target_os = "macos") { "⌘S" } else { "Ctrl+S" };
        let button = Button::new("commit")
            .primary()
            .label("Commit")
            .loading(self.app.is_acting())
            .disabled(!self.app.can_commit() || !has_message)
            .on_click(cx.listener(|view, _, window, cx| view.commit(window, cx)));
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_t_1()
            .border_color(palette.border)
            .child(
                Textarea::new(&self.message_input)
                    .h(px(message_height))
                    .text_size(px(BODY_SIZE))
                    .readonly(self.app.is_acting()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(small_text(hint, &palette).flex_1().min_w_0())
                    .child(key_label(shortcut, &palette))
                    .child(button),
            )
            .into_any_element()
    }
}
