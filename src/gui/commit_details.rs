//! What the selected commit says about itself.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, div, px};
use gpui_component::ActiveTheme;

use super::components::{small_text, tip};
use super::history::time_text;
use super::icons::{self, icon};
use super::overlay::text_lines;
use super::theme::{Palette, SECTION_SIZE, SMALL_SIZE};
use super::view::{MainView, Width};
use crate::git::history::Commit;
use crate::text::printable;

const HIGHEST_MESSAGE: f32 = 112.0;
const ALL_LABELS: usize = 20;

impl MainView {
    pub fn render_commit_details(&self, commit: &Commit, width: Width, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let subject = printable(&commit.subject);
        let is_wide = width == Width::Wide;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(palette.border)
            .child(
                div()
                    .id("commit-subject")
                    .text_size(px(SECTION_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(is_wide, |subject| subject.line_clamp(2))
                    .when(!is_wide, |subject| subject.truncate())
                    .child(subject.clone())
                    .tooltip(tip(subject)),
            )
            .children(self.message_body().filter(|_| is_wide).map(|body| self.render_message_body(body)))
            .child(self.render_origin(commit, cx))
            .into_any_element()
    }

    /// The message without its first line.
    fn message_body(&self) -> Option<&str> {
        let (_, body) = self.app.commit_message.as_ref()?.split_once('\n')?;
        Some(body.trim_matches('\n')).filter(|body| !body.is_empty())
    }

    fn render_message_body(&self, body: &str) -> AnyElement {
        div()
            .id("commit-message")
            .max_h(px(HIGHEST_MESSAGE))
            .overflow_y_scroll()
            .track_scroll(&self.message_scroll)
            .children(text_lines(body))
            .into_any_element()
    }

    /// Who wrote it, when, under which id, and what points to it.
    fn render_origin(&self, commit: &Commit, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let fact = |path, text| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .min_w_0()
                .child(icon(path, 12.0, palette.secondary))
                .child(small_text(text, &palette))
        };
        let mono = cx.theme().mono_font_family.clone();
        let time = div()
            .id("commit-time")
            .tooltip(tip(commit.date.clone()))
            .child(fact(icons::CLOCK, time_text(commit)));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_3()
            .gap_y_1()
            .text_size(px(SMALL_SIZE))
            .child(fact(icons::USER, printable(&commit.author)))
            .child(time)
            .child(
                div()
                    .id("commit-id")
                    .tooltip(tip(commit.id.clone()))
                    .child(fact(icons::COMMIT, commit.short_id.clone()).font_family(mono)),
            )
            .children(self.render_ref_labels(commit, ALL_LABELS, &palette))
    }
}
