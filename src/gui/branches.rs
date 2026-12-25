//! The list to pick another branch from, for the keyboard and for narrow windows.

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, MouseButton, div, px};

use super::components::{placeholder, small_text};
use super::icons::{self, icon};
use super::rows::{self, Highlight, LIST_ROW};
use super::theme::Palette;
use super::view::MainView;
use crate::app::Dialog;
use crate::app::cursor::Cursor;
use crate::text::printable;

const MOST_ROWS: usize = 12;

impl MainView {
    pub fn render_branch_choice(&self, cursor: Cursor, cx: &Context<Self>) -> AnyElement {
        let count = self.app.snapshot.refs.local_branches().count();
        if count == 0 {
            let explanation = "The first commit creates one.";
            return placeholder(icons::BRANCH, "No branches yet", explanation, &Palette::of(cx))
                .into_any_element();
        }
        let list = self
            .choice_list
            .list("branch-choice", count, cx, move |view, row, cx| view.render_choice(row, cursor, cx));
        self.choice_list
            .scrollable(list)
            .flex_initial()
            .h(px(count.min(MOST_ROWS) as f32 * LIST_ROW))
            .into_any_element()
    }

    fn render_choice(&self, row: usize, cursor: Cursor, cx: &Context<Self>) -> Option<AnyElement> {
        let branch = self.app.snapshot.refs.local_branches().nth(row)?;
        let palette = Palette::of(cx);
        let (path, color) = if branch.is_current {
            (icons::CHECK, palette.accent)
        } else {
            (icons::BRANCH, palette.secondary)
        };
        let target = branch.clone();
        let element = rows::row(row, Highlight::new(cursor.selected() == row, true), &palette)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, _, window, cx| {
                    view.app.dialog = Dialog::None;
                    view.app.switch_to(&target);
                    view.after_input(window, cx);
                }),
            )
            .child(icon(path, 14.0, color))
            .child(div().flex_1().min_w_0().truncate().child(printable(&branch.name)))
            .when(branch.is_current, |row| {
                row.font_weight(FontWeight::SEMIBOLD).child(small_text("current", &palette))
            });
        Some(rows::in_list(element))
    }
}
