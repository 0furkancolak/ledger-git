//! Changes that were put away for later.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, MouseButton, div, px};

use super::components::{labelled_button, loading, placeholder, small_text};
use super::details::run;
use super::icons::{self, icon};
use super::palette::Command;
use super::rows::shortened;
use super::theme::Palette;
use super::timeline::time_text;
use super::view::MainView;
use crate::app::Panel;
use crate::text::printable;

const STASH_ROW: f32 = 56.0;

impl MainView {
    pub fn render_stashes(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let page = div().size_full().flex().flex_col();
        if !self.app.snapshot.stashes.is_empty() {
            return page.child(self.render_sheet(cx));
        }
        if !self.app.has_looked() {
            return page.child(loading("stashes-loading", &palette));
        }
        let explanation = "A stash puts all uncommitted changes away, so you can bring them back later.";
        let has_changes = self.app.snapshot.tree.change_count() > 0;
        let stash = has_changes.then(|| {
            labelled_button("stash-now", icons::STASH, "Stash all changes", &palette)
                .on_click(run(Command::AskStashMessage, cx))
        });
        let empty = placeholder(icons::STASH, "No stashes", explanation, &palette);
        page.child(empty.children(stash.map(|stash| div().pt_3().child(stash))))
    }

    pub fn render_stash_row(&self, index: usize, cx: &Context<Self>) -> AnyElement {
        let Some(stash) = self.app.snapshot.stashes.get(index) else { return div().into_any_element() };
        let palette = Palette::of(cx);
        let is_selected = self.pages.stash_position() == index;
        let hover = palette.hover();
        let time = time_text(stash.timestamp, "");
        div()
            .id(("stash", index))
            .h(px(STASH_ROW))
            .px(px(24.0))
            .gap_4()
            .flex()
            .items_center()
            .cursor_pointer()
            .map(|row| match is_selected {
                true => row.bg(palette.selection(self.app.focus == Panel::History)),
                false => row.hover(move |style| style.bg(hover)),
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, _, window, cx| view.click_stash(index, window, cx)),
            )
            .child(icon(icons::STASH, 18.0, palette.accent))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(shortened(&printable(&stash.description))),
                    )
                    .child(small_text(format!("{} {time}", printable(&stash.name)), &palette)),
            )
            .into_any_element()
    }
}
