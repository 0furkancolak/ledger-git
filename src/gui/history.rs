//! The commit list with its graph.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{AnyElement, Context, MouseButton, div, px, uniform_list};
use gpui_component::ActiveTheme;
use gpui_component::scroll::ScrollableElement;

use super::rows::{self, ROW_HEIGHT, mark_selected, shortened};
use super::view::MainView;
use super::{graph, theme};
use crate::app::Panel;
use crate::app::history::{Paging, WORKING_TREE_ROW};
use crate::git::history::Commit;
use crate::text::printable;

const ID_WIDTH: f32 = 72.0;
/// Below this width the author and the date make room for the subject.
const WIDTH_FOR_DETAILS: f32 = 760.0;
const AUTHOR_WIDTH: f32 = 150.0;
const DATE_WIDTH: f32 = 130.0;

impl MainView {
    pub fn render_history(&self, has_room: bool, cx: &mut Context<Self>) -> AnyElement {
        let row_count = self.app.history.row_count();
        let list = uniform_list(
            "history",
            row_count,
            cx.processor(move |view, range: Range<usize>, _, cx| {
                range.map(|row| view.render_history_row(row, has_room, cx)).collect::<Vec<_>>()
            }),
        )
        .size_full()
        .track_scroll(&self.history_scroll);

        self.panel(Panel::History, self.history_title(), cx)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(list)
                    .vertical_scrollbar(&self.history_scroll),
            )
            .into_any_element()
    }

    fn history_title(&self) -> String {
        let history = &self.app.history;
        let suffix = match history.paging {
            Paging::MoreToLoad | Paging::Outdated => "+",
            Paging::AllLoaded => "",
            Paging::Stopped => "+ (stopped, r reloads)",
        };
        let count = history.commits.len();
        let kind = if self.app.query().is_some() { "Matching commits" } else { "Commits" };
        format!("{kind} ({count}{suffix})")
    }

    fn render_history_row(&self, row: usize, has_room: bool, cx: &mut Context<Self>) -> AnyElement {
        let is_selected = self.app.history.cursor.selected() == row;
        let element = rows::row(row).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |view, _, window, cx| {
                view.focus_panel(Panel::History, window, cx);
                view.app.select_commit_row(row);
                view.after_input(window, cx);
            }),
        );
        let element = mark_selected(element, is_selected, self.app.focus == Panel::History, cx);
        let commit_index = row.checked_sub(WORKING_TREE_ROW + 1);
        match commit_index.and_then(|index| Some((index, self.app.history.commits.get(index)?))) {
            None => {
                let count = self.app.snapshot.tree.change_count();
                element.font_weight(gpui::FontWeight::BOLD).child(format!("Uncommitted changes ({count})"))
            }
            Some((index, commit)) => element
                .children(self.render_graph_row(index, cx))
                .children(commit_cells(commit, has_room, cx)),
        }
        .into_any_element()
    }

    fn render_graph_row(&self, index: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let row = self.app.history.graph.rows.get(index)?;
        Some(graph::draw(row.clone(), self.graph_width, cx))
    }

    pub fn has_room_for_details(width: f32) -> bool {
        width >= WIDTH_FOR_DETAILS
    }

    /// The graph is as wide as the rows on the screen need, so the text does not start far away.
    pub fn measure_graph(&mut self) {
        let rows = &self.app.history.graph.rows;
        let visible = rows::visible(&self.history_scroll);
        let start = visible.first.saturating_sub(1).min(rows.len());
        let end = (start + visible.count + 2).min(rows.len());
        self.graph_width = graph::width(&rows[start..end]);
        self.app.last_visible_commit = visible.first + visible.count;
    }
}

fn commit_cells(commit: &Commit, has_room: bool, cx: &Context<MainView>) -> Vec<AnyElement> {
    let theme_colors = cx.theme();
    let muted = theme_colors.muted_foreground;
    let mut cells = vec![
        div()
            .w(px(ID_WIDTH))
            .flex_none()
            .overflow_hidden()
            .text_color(theme_colors.yellow)
            .child(commit.short_id.clone())
            .into_any_element(),
    ];
    if !commit.refs.is_empty() {
        let color = theme::graph_color(2, cx);
        cells.push(
            div()
                .flex_none()
                .max_w(gpui::relative(0.4))
                .h(px(ROW_HEIGHT - 6.0))
                .px_1()
                .rounded(px(3.0))
                .border_1()
                .border_color(color)
                .text_color(color)
                .flex()
                .items_center()
                .text_xs()
                .child(div().min_w_0().truncate().child(printable(&commit.refs)))
                .into_any_element(),
        );
    }
    let subject = shortened(&printable(&commit.subject));
    cells.push(div().flex_1().min_w_0().truncate().child(subject).into_any_element());
    if has_room {
        let detail = |width, text: String| {
            div().w(px(width)).flex_none().truncate().text_color(muted).child(text).into_any_element()
        };
        cells.push(detail(AUTHOR_WIDTH, printable(&commit.author)));
        cells.push(detail(DATE_WIDTH, commit.date.clone()));
    }
    cells
}
