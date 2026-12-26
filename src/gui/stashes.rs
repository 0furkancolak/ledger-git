//! Changes that were put away for later.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, MouseButton, div, px, relative};
use gpui_component::ActiveTheme;
use gpui_component::button::ButtonVariants;

use super::commits::time_text;
use super::components::{caption, loading, panel_header, placeholder, text_button};
use super::details::run;
use super::palette::Command;
use super::rows::{self, shortened};
use super::theme::Palette;
use super::view::MainView;
use crate::app::Panel;
use crate::text::printable;

const NAME_WIDTH: f32 = 88.0;
const DATE_WIDTH: f32 = 120.0;
const LIST_SHARE: f32 = 0.3;

impl MainView {
    pub fn render_stashes(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let page = div().flex().flex_col();
        let count = self.app.snapshot.stashes.len();
        if count == 0 {
            return page.child(self.render_no_stashes(cx));
        }
        let list =
            self.lists.stashes.list("stashes", count, cx, |view, index, cx| view.render_stash(index, cx));
        let names = panel_header(&palette)
            .px(px(13.0))
            .child(caption("Name", &palette).flex_none().w(px(NAME_WIDTH)))
            .child(caption("Description", &palette).flex_1())
            .child(caption("Date", &palette).flex_none().w(px(DATE_WIDTH)));
        let list = div()
            .flex_none()
            .h(relative(LIST_SHARE))
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(palette.border)
            .child(names)
            .child(self.lists.stashes.scrollable(list));
        page.child(list).child(self.render_stash_details(cx)).child(self.render_files_and_diff(cx))
    }

    fn render_no_stashes(&self, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        if !self.app.has_looked() {
            return loading("stashes-loading", &palette);
        }
        let has_changes = self.app.snapshot.tree.change_count() > 0;
        let stash = has_changes.then(|| {
            text_button("stash-now", "Stash all changes")
                .primary()
                .on_click(run(Command::AskStashMessage, cx))
        });
        let explanation =
            "A stash puts all uncommitted changes away, new files too. You can bring them back later.";
        placeholder("No stashes", explanation, &palette).children(stash).into_any_element()
    }

    fn render_stash(&self, index: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let stash = self.app.snapshot.stashes.get(index)?;
        let palette = Palette::of(cx);
        let is_selected = self.pages.stash_position() == index;
        let description = shortened(&printable(&stash.description));
        let name = caption(printable(&stash.name), &palette)
            .flex_none()
            .w(px(NAME_WIDTH))
            .font_family(cx.theme().mono_font_family.clone());
        let date = caption(time_text(stash.timestamp, ""), &palette).flex_none().w(px(DATE_WIDTH));
        let row = rows::row(("stash", index), self.highlight(is_selected, Panel::History), &palette)
            .aria_label(description.clone())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, _, window, cx| view.click_stash(index, window, cx)),
            )
            .child(name)
            .child(div().flex_1().min_w_0().truncate().child(description))
            .child(date);
        Some(row.into_any_element())
    }
}
