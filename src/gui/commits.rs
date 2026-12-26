//! The history: branches and tags on the left, the commits, and below them what the selected
//! one changed.

use std::time::{SystemTime, UNIX_EPOCH};

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, FontWeight, MouseButton, MouseDownEvent, SharedString, div, px, relative,
};
use gpui_component::ActiveTheme;

use super::components::{
    caption, icon_button, loading, panel_header, placeholder, small_button, spinner, tip,
};
use super::graph;
use super::icons::{self, icon};
use super::palette::Command;
use super::ref_labels::{RefKind, RefLabel, ref_labels};
use super::rows::{self, ROW_HEIGHT, shortened};
use super::theme::{Palette, RADIUS, SMALL_SIZE};
use super::view::{MainView, Width};
use crate::app::Panel;
use crate::app::history::Paging;
use crate::git::branches::BranchKind;
use crate::git::history::Commit;
use crate::relative_time::relative_time;
use crate::text::printable;

/// Further branches and tags are only counted.
const MOST_LABELS: usize = 3;
const WIDEST_LABEL: f32 = 170.0;
const AUTHOR_WIDTH: f32 = 140.0;
const DATE_WIDTH: f32 = 120.0;
const ID_WIDTH: f32 = 72.0;
/// Of the height of the page. The diff below needs more room.
const LIST_SHARE: f32 = 0.42;

impl MainView {
    pub fn render_history(&self, cx: &Context<Self>) -> Div {
        let sidebar = (self.room.width == Width::Wide && self.has_refs()).then(|| self.render_sidebar(cx));
        let main = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .children(self.render_search_bar(cx))
            .children(self.render_comparison_bar(cx))
            .children(self.render_commits(cx));
        div().flex().children(sidebar).child(main)
    }

    fn render_commits(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let palette = Palette::of(cx);
        let history = &self.app.history;
        if !history.commits.is_empty() {
            let is_complete = history.paging == Paging::AllLoaded;
            let row_count = history.commits.len() + usize::from(!is_complete);
            let list =
                self.lists.commits.list("commits", row_count, cx, |view, row, cx| view.render_row(row, cx));
            let list = div()
                .flex_none()
                .h(relative(LIST_SHARE))
                .flex()
                .flex_col()
                .border_b_1()
                .border_color(palette.border)
                .child(self.render_column_names(&palette))
                .child(self.lists.commits.scrollable(list));
            return vec![
                list.into_any_element(),
                self.render_commit_details(cx).into_any_element(),
                self.render_files_and_diff(cx).into_any_element(),
            ];
        }
        if history.paging != Paging::AllLoaded || !self.app.has_looked() {
            return vec![loading("history-loading", &palette)];
        }
        let (heading, explanation) = match self.app.query() {
            Some(_) => {
                ("No commit matches", "Try other words, or a filter such as author:, since: or file:.")
            }
            None => {
                ("No commits yet", "The history starts with the first commit. Write it under Changes (1).")
            }
        };
        vec![placeholder(heading, explanation, &palette).into_any_element()]
    }

    fn render_column_names(&self, palette: &Palette) -> Div {
        let is_wide = self.room.width == Width::Wide;
        let name = |name: &'static str, width: f32| caption(name, palette).flex_none().w(px(width));
        let has_graph = !self.app.history.graph.rows.is_empty();
        // The rows have a border of one pixel, for the focus.
        panel_header(palette)
            .px(px(13.0))
            .children(has_graph.then(|| div().flex_none().w(px(self.graph_width))))
            .child(caption("Subject", palette).flex_1())
            .children(is_wide.then(|| name("Author", AUTHOR_WIDTH)))
            .child(name("Date", DATE_WIDTH))
            .children(is_wide.then(|| name("Id", ID_WIDTH)))
    }

    /// A commit, or below the last one that has been read, what happens to the others.
    fn render_row(&self, row: usize, cx: &Context<Self>) -> Option<AnyElement> {
        match self.app.history.commits.get(row) {
            Some(commit) => Some(self.render_commit(row, commit, cx)),
            None => Some(self.render_more_commits(cx)),
        }
    }

    fn render_commit(&self, index: usize, commit: &Commit, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let is_wide = self.room.width == Width::Wide;
        // The first row of the state stands for the uncommitted changes.
        let is_selected = self.app.history.cursor.selected() == index + 1;
        let graph = self.app.history.graph.rows.get(index);
        let subject = shortened(&printable(&commit.subject));
        let most_labels = if is_wide { MOST_LABELS } else { 1 };
        let text = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div().id("subject").min_w_0().truncate().child(subject.clone()).tooltip(tip(subject.clone())),
            )
            .children(self.render_ref_labels(commit, most_labels, &palette));
        let column = |text: String, width: f32| caption(text, &palette).flex_none().w(px(width));
        let mono = cx.theme().mono_font_family.clone();
        rows::row(("commit", index), self.highlight(is_selected, Panel::History), &palette)
            .aria_label(subject)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                    let wants_comparison = event.modifiers.shift || view.compare_base.is_some();
                    let commit = view.app.history.commits.get(index).cloned();
                    match commit.filter(|_| wants_comparison) {
                        Some(commit) => view.compare_with(commit, window, cx),
                        None => view.click_commit(index, window, cx),
                    }
                }),
            )
            .children(graph.map(|row| graph::render_graph(row, self.graph_width, &palette)))
            .child(text)
            .children(is_wide.then(|| column(printable(&commit.author), AUTHOR_WIDTH)))
            .child(column(time_text(commit.timestamp, &commit.date), DATE_WIDTH))
            .children(is_wide.then(|| column(commit.short_id.clone(), ID_WIDTH).font_family(mono)))
            .into_any_element()
    }

    fn render_ref_labels(&self, commit: &Commit, most: usize, palette: &Palette) -> Vec<AnyElement> {
        let branches = &self.app.snapshot.refs.branches;
        let is_remote = |name: &str| {
            branches.iter().any(|branch| branch.kind == BranchKind::Remote && branch.name == name)
        };
        let labels = ref_labels(&commit.refs, is_remote);
        let omitted: Vec<String> = labels.iter().skip(most).map(|label| printable(&label.name)).collect();
        let more = (!omitted.is_empty()).then(|| {
            let count = caption(format!("+{}", omitted.len()), palette);
            count.id("more-refs").flex_none().tooltip(tip(omitted.join(", "))).into_any_element()
        });
        labels.iter().take(most).map(|label| render_ref_label(label, palette)).chain(more).collect()
    }

    fn render_more_commits(&self, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let row = div().w_full().h(px(ROW_HEIGHT)).px(px(13.0)).flex().items_center().gap(px(8.0));
        if self.app.history.paging == Paging::Stopped {
            let again = small_button("load-again", "Read them again");
            return row
                .child(caption("Reading more commits was stopped.", &palette))
                .child(again.on_click(cx.listener(|view, _, window, cx| {
                    view.app.reload();
                    view.after_input(window, cx);
                })))
                .into_any_element();
        }
        row.child(spinner(&palette)).child(caption("Reading more commits…", &palette)).into_any_element()
    }

    /// The search that is in effect, and how to end it.
    fn render_search_bar(&self, cx: &Context<Self>) -> Option<Div> {
        let palette = Palette::of(cx);
        let query = shortened(&printable(self.app.query()?));
        let count = self.app.history.commits.len();
        let result = match (self.app.history.paging, count) {
            (Paging::Outdated, _) => "Searching…".to_owned(),
            (_, 1) => "1 commit".to_owned(),
            _ => format!("{count} commits"),
        };
        let edit = div()
            .id("edit-search")
            .min_w_0()
            .truncate()
            .text_size(px(SMALL_SIZE))
            .font_family(cx.theme().mono_font_family.clone())
            .child(query.clone())
            .tooltip(tip(format!("{query}\nClick to change the search")))
            .cursor_pointer()
            .on_click(cx.listener(|view, _, window, cx| view.open_search(window, cx)));
        let clear = icon_button("clear-search", icons::CLOSE, "Clear the search (Esc)", &palette);
        Some(
            panel_header(&palette)
                .h(px(36.0))
                .child(icon(icons::SEARCH, 14.0, palette.muted))
                .child(edit)
                .child(caption(result, &palette).flex_1())
                .child(clear.on_click(cx.listener(|view, _, window, cx| {
                    view.run_command(Command::ClearSearch, window, cx);
                }))),
        )
    }

    fn render_comparison_bar(&self, cx: &Context<Self>) -> Option<Div> {
        let palette = Palette::of(cx);
        let base = self.compare_base.as_ref()?;
        let text = format!("Compare {} “{}” with:", base.short_id, printable(&base.subject));
        let cancel = small_button("cancel-comparison", "Cancel");
        Some(
            panel_header(&palette)
                .h(px(36.0))
                .child(icon(icons::COMPARE, 14.0, palette.text))
                .child(div().min_w_0().truncate().child(shortened(&text)))
                .child(caption("click the other commit", &palette).flex_1())
                .child(cancel.on_click(cx.listener(|view, _, _, cx| {
                    view.compare_base = None;
                    cx.notify();
                }))),
        )
    }

    /// The graph is as wide as the rows on the screen need, so the text does not start far away.
    pub fn measure_graph(&mut self) {
        let rows = &self.app.history.graph.rows;
        let visible = self.lists.commits.visible_rows(self.app.history.commits.len());
        self.graph_width = graph::width_of(rows.get(visible.clone()).unwrap_or_default());
        self.app.last_visible_commit = visible.end;
    }
}

fn render_ref_label(label: &RefLabel, palette: &Palette) -> AnyElement {
    let path = match label.kind {
        RefKind::Current => icons::CHECK,
        RefKind::Branch => icons::BRANCH,
        RefKind::RemoteBranch => icons::REMOTE,
        RefKind::Tag => icons::TAG,
    };
    let name = SharedString::from(printable(&label.name));
    div()
        .id(name.clone())
        .flex_none()
        .max_w(px(WIDEST_LABEL))
        .h(px(18.0))
        .px(px(4.0))
        .gap(px(4.0))
        .flex()
        .items_center()
        .rounded(px(RADIUS))
        .border_1()
        .border_color(palette.border)
        .bg(palette.panel)
        .text_size(px(SMALL_SIZE))
        .text_color(palette.muted)
        .when(label.kind == RefKind::Current, |badge| {
            badge.text_color(palette.text).font_weight(FontWeight::SEMIBOLD)
        })
        .child(icon(path, 12.0, palette.muted))
        .child(div().min_w_0().truncate().child(name.clone()))
        .tooltip(tip(name))
        .into_any_element()
}

fn seconds_since_1970() -> Option<i64> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(now.as_secs()).ok()
}

/// Such as `3 hours ago`, or the date when that says more.
pub fn time_text(timestamp: Option<i64>, date: &str) -> String {
    let relative = timestamp.zip(seconds_since_1970()).and_then(|(then, now)| relative_time(then, now));
    relative.unwrap_or_else(|| date.to_owned())
}
