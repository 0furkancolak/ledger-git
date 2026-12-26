//! Who wrote each line of a file. Lines from the same commit are one block.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, MouseButton, div, px};
use gpui_component::ActiveTheme;

use super::commits::time_text;
use super::components::{caption, loading, placeholder, problem, tip};
use super::diff::code;
use super::rows::shortened;
use super::theme::{Palette, SMALL_SIZE};
use super::view::{MainView, Width};
use crate::app::Panel;
use crate::app::reports::Report;
use crate::git::blame::{Blame, Origin};
use crate::text::{printable, printable_path};

const LINE_HEIGHT: f32 = 20.0;
const NUMBER_WIDTH: f32 = 52.0;
const ORIGIN_WIDTH: f32 = 380.0;
const NARROW_ORIGIN_WIDTH: f32 = 160.0;
const AUTHOR_WIDTH: f32 = 96.0;
const DATE_WIDTH: f32 = 80.0;

impl MainView {
    pub fn render_blame(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let target = self.app.reports.blame_target.as_ref();
        let path = target.map(|target| printable_path(&target.path)).unwrap_or_default();
        let page = div().flex().flex_col().child(self.render_back_bar(format!("Who wrote {path}"), cx));
        match &self.app.reports.blame {
            Report::NotRequested | Report::Reading => page.child(loading("blame-loading", &palette)),
            Report::Failed(reason) => {
                page.child(problem("The authors could not be read", printable(reason), &palette))
            }
            Report::Ready(blame) if blame.lines.is_empty() => {
                page.child(placeholder("An empty file", "It has no lines.", &palette))
            }
            Report::Ready(blame) => {
                let render_line = |view: &Self, line, cx: &Context<Self>| view.render_blame_line(line, cx);
                let list = self.lists.blame.list("blame", blame.lines.len(), cx, render_line);
                page.child(self.lists.blame.scrollable(list))
            }
        }
    }

    fn render_blame_line(&self, index: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let Report::Ready(blame) = &self.app.reports.blame else { return None };
        let palette = Palette::of(cx);
        let mono = cx.theme().mono_font_family.clone();
        let line = blame.lines.get(index)?;
        let origin = blame.origins.get(line.origin)?;
        let is_first = starts_block(blame, index);
        let hover = palette.hover;
        let id = origin.id.clone();
        let is_committed = origin.is_committed();
        let explanation = match is_committed {
            true => format!(
                "{}\n{}\nClick to show this commit",
                printable(&origin.subject),
                printable(&origin.author)
            ),
            false => "Not committed yet".to_owned(),
        };
        let number = caption((index + 1).to_string(), &palette)
            .flex_none()
            .w(px(NUMBER_WIDTH))
            .pr(px(12.0))
            .text_right()
            .font_family(mono.clone());
        let text = div().flex_1().min_w_0().truncate().font_family(mono).child(code(
            &line.text,
            &line.syntax,
            Vec::new(),
            &palette,
        ));
        let row = div()
            .id(("blame-line", index))
            .w_full()
            .h(px(LINE_HEIGHT))
            .flex()
            .items_center()
            .text_size(px(SMALL_SIZE))
            .hover(move |style| style.bg(hover))
            .when(is_first && index > 0, |row| row.border_t_1().border_color(palette.border))
            .child(self.render_blame_origin(origin, is_first, &palette))
            .child(number)
            .child(text)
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

    /// Lines from the same commit are one block, which is explained in its first line.
    fn render_blame_origin(&self, origin: &Origin, is_first: bool, palette: &Palette) -> Div {
        let is_wide = self.room.width == Width::Wide;
        let width = if is_wide { ORIGIN_WIDTH } else { NARROW_ORIGIN_WIDTH };
        let column = div()
            .flex_none()
            .w(px(width))
            .h_full()
            .px(px(12.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .border_r_1()
            .border_color(palette.border);
        if !is_first {
            return column;
        }
        if !origin.is_committed() {
            return column.child(caption("Not committed yet", palette));
        }
        let fact = |text: String, width: f32| caption(text, palette).flex_none().w(px(width));
        column
            .child(div().flex_1().min_w_0().truncate().child(shortened(&printable(&origin.subject))))
            .children(is_wide.then(|| fact(printable(&origin.author), AUTHOR_WIDTH)))
            .children(is_wide.then(|| fact(time_text(origin.timestamp, ""), DATE_WIDTH)))
    }
}

fn starts_block(blame: &Blame, index: usize) -> bool {
    let origin_of = |line: usize| blame.lines.get(line).map(|line| line.origin);
    index.checked_sub(1).is_none_or(|previous| origin_of(previous) != origin_of(index))
}
