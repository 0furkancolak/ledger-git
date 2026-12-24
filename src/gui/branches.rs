//! The branch list at the side, and as a window for the keyboard and for narrow windows.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{AnyElement, Context, MouseButton, SharedString, div, px, uniform_list};
use gpui_component::ActiveTheme;
use gpui_component::Sizable;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::scroll::ScrollableElement;

use super::rows::{self, hint};
use super::view::MainView;
use crate::app::Dialog;
use crate::app::cursor::Cursor;
use crate::git::branches::{Branch, BranchKind};
use crate::text::printable;

const SIDEBAR_WIDTH: f32 = 210.0;
const MOST_OVERLAY_ROWS: usize = 16;

impl MainView {
    pub fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let branches = &self.app.snapshot.refs.branches;
        let list = uniform_list(
            "branches",
            branches.len(),
            cx.processor(|view, range: Range<usize>, _, cx| {
                let branches = &view.app.snapshot.refs.branches;
                let visible = range.filter_map(|row| Some((row, branches.get(row)?)));
                visible.map(|(row, branch)| view.render_sidebar_row(row, branch, cx)).collect::<Vec<_>>()
            }),
        )
        .size_full()
        .track_scroll(&self.branches_scroll);
        let theme = cx.theme();
        div()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.border)
            .child(self.panel_title("Branches".into(), false, cx))
            .when(branches.is_empty(), |sidebar| sidebar.child(hint("There are no branches yet", cx)))
            .child(div().relative().flex_1().min_h_0().child(list).vertical_scrollbar(&self.branches_scroll))
            .into_any_element()
    }

    fn render_sidebar_row(&self, row: usize, branch: &Branch, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let group = SharedString::from(format!("branch-{row}"));
        let color = if branch.kind == BranchKind::Local { theme.foreground } else { theme.muted_foreground };
        let hover = theme.accent;
        let can_switch = branch.kind == BranchKind::Local && !branch.is_current;
        rows::row(row)
            .group(group.clone())
            .text_color(color)
            .hover(move |style| style.bg(hover))
            .when(branch.is_current, |row| row.font_weight(gpui::FontWeight::BOLD))
            .child(branch_mark(branch))
            .child(div().flex_1().min_w_0().truncate().child(printable(&branch.name)))
            .when(can_switch, |row_element| {
                let branch = branch.clone();
                let button = Button::new(("switch", row)).xsmall().primary().label("Switch").on_click(
                    cx.listener(move |view, _, window, cx| {
                        view.app.switch_to(&branch);
                        view.after_input(window, cx);
                    }),
                );
                row_element.child(div().invisible().group_hover(group, |style| style.visible()).child(button))
            })
            .into_any_element()
    }

    pub fn render_branch_overlay(&self, cursor: Cursor, cx: &mut Context<Self>) -> AnyElement {
        let row_count = self.app.snapshot.refs.local_branches().count();
        if row_count == 0 {
            return hint("There are no branches yet", cx);
        }
        uniform_list(
            "branch-overlay",
            row_count,
            cx.processor(move |view, range: Range<usize>, _, cx| {
                let branches = view.app.snapshot.refs.local_branches().enumerate();
                let visible = branches.skip(range.start).take(range.len());
                visible.map(|(row, branch)| overlay_row(row, branch, cursor, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.overlay_list_scroll)
        .h(px(row_count.min(MOST_OVERLAY_ROWS) as f32 * rows::ROW_HEIGHT))
        .min_h_0()
        .into_any_element()
    }
}

fn overlay_row(row: usize, branch: &Branch, cursor: Cursor, cx: &Context<MainView>) -> AnyElement {
    let target = branch.clone();
    let element = rows::row(row).cursor_pointer().on_mouse_down(
        MouseButton::Left,
        cx.listener(move |view, _, window, cx| {
            view.app.dialog = Dialog::None;
            view.app.switch_to(&target);
            view.after_input(window, cx);
        }),
    );
    rows::mark_selected(element, cursor.selected() == row, true, cx)
        .child(branch_mark(branch))
        .child(div().flex_1().min_w_0().truncate().child(printable(&branch.name)))
        .into_any_element()
}

fn branch_mark(branch: &Branch) -> AnyElement {
    div().w(px(10.0)).flex_none().child(if branch.is_current { "●" } else { "" }).into_any_element()
}
