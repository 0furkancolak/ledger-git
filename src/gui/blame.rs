//! Who wrote each line of a file. Lines from the same commit are one block.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, MouseButton, div, px};
use gpui_component::ActiveTheme;

use super::components::{loading, placeholder, small_text, tip};
use super::diff::code;
use super::icons;
use super::people::{author_color, avatar};
use super::rows::shortened;
use super::theme::{Palette, SMALL_SIZE};
use super::timeline::time_text;
use super::view::{MainView, Width};
use crate::app::Panel;
use crate::app::reports::Report;
use crate::git::blame::{Blame, Origin};
use crate::text::printable;

const BLAME_ROW: f32 = 22.0;
const AVATAR: f32 = 18.0;

impl MainView {
    pub fn render_blame(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let page = div().size_full().flex().flex_col();
        match &self.app.reports.blame {
            Report::NotRequested | Report::Reading => page.child(loading("blame-loading", &palette)),
            Report::Failed(reason) => {
                let reason = printable(reason);
                page.child(placeholder(icons::ALERT, "The authors could not be read", reason, &palette))
            }
            Report::Ready(blame) if blame.lines.is_empty() => {
                page.child(placeholder(icons::FILE, "An empty file", "It has no lines.", &palette))
            }
            Report::Ready(blame) => {
                let render_line = |view: &Self, line, cx: &Context<Self>| view.render_blame_line(line, cx);
                let list = self.blame_list.list("blame", blame.lines.len(), cx, render_line);
                page.pt_2().child(self.blame_list.scrollable(list))
            }
        }
    }

    fn render_blame_line(&self, index: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let Report::Ready(blame) = &self.app.reports.blame else { return None };
        let palette = Palette::of(cx);
        let line = blame.lines.get(index)?;
        let origin = blame.origins.get(line.origin)?;
        let color = author_color(&origin.author, &palette);
        let is_first = starts_block(blame, index);
        let hover = palette.hover();
        let id = origin.id.clone();
        let is_committed = origin.is_committed();
        let explanation = match is_committed {
            true => format!("{}\n{}", printable(&origin.subject), printable(&origin.author)),
            false => "Not committed yet".to_owned(),
        };
        let row = div()
            .id(("blame-line", index))
            .w_full()
            .h(px(BLAME_ROW))
            .flex()
            .items_center()
            .text_size(px(SMALL_SIZE))
            .hover(move |style| style.bg(hover))
            .when(is_first && index > 0, |row| row.border_t_1().border_color(palette.border))
            .child(self.render_blame_origin(origin, is_first, &palette))
            .child(div().flex_none().w(px(3.0)).h_full().bg(color.opacity(0.7)))
            .child(
                div()
                    .flex_none()
                    .w(px(52.0))
                    .pr_3()
                    .text_right()
                    .text_color(palette.secondary)
                    .font_family(cx.theme().mono_font_family.clone())
                    .child((index + 1).to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(code(&line.text, &line.syntax, Vec::new(), &palette)),
            )
            .tooltip(tip(explanation))
            .when(is_committed, |row| {
                row.cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |view, _, window, cx| {
                        view.app.focus = Panel::History;
                        view.show_commit(&id, window, cx);
                    }),
                )
            });
        Some(row.into_any_element())
    }

    fn render_blame_origin(&self, origin: &Origin, is_first: bool, palette: &Palette) -> Div {
        let width = if self.width == Width::Wide { 300.0 } else { 150.0 };
        let column = div().flex_none().w(px(width)).pl_4().pr_3().flex().items_center().gap_2();
        if !is_first {
            return column;
        }
        if !origin.is_committed() {
            return column.child(small_text("Not committed yet", palette));
        }
        let is_wide = self.width == Width::Wide;
        column
            .child(avatar(&origin.author, AVATAR, None, palette))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(shortened(&printable(&origin.subject))),
            )
            .children(is_wide.then(|| small_text(time_text(origin.timestamp, ""), palette).flex_none()))
    }
}

fn starts_block(blame: &Blame, index: usize) -> bool {
    let origin_of = |line: usize| blame.lines.get(line).map(|line| line.origin);
    index.checked_sub(1).is_none_or(|previous| origin_of(previous) != origin_of(index))
}
