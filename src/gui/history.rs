//! The commit list with its graph.

use std::time::{SystemTime, UNIX_EPOCH};

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, MouseButton, SharedString, div, px};
use gpui_component::ActiveTheme;

use super::components::{
    badge, loading, panel_header, placeholder, section_title, segment, segments, small_button, small_text,
    tip,
};
use super::ref_labels::{RefKind, RefLabel, ref_labels};
use super::rows::shortened;
use super::sidebar::open_page;
use super::theme::{Palette, SMALL_SIZE};
use super::view::MainView;
use super::{graph, icons};
use crate::app::history::Paging;
use crate::app::page::Page;
use crate::app::{Panel, Scope};
use crate::git::branches::BranchKind;
use crate::git::history::Commit;
use crate::relative_time::relative_time;
use crate::text::printable;

/// Two lines: what was done, then who did it and when.
pub const COMMIT_ROW: f32 = 48.0;
/// Further branches and tags are only counted.
const MOST_LABELS: usize = 2;
const WIDEST_LABEL: f32 = 150.0;

impl MainView {
    pub fn render_history(&self, cx: &Context<Self>) -> AnyElement {
        let history = &self.app.history;
        let palette = Palette::of(cx);
        let is_loading = !self.app.has_looked() || history.paging == Paging::Outdated;
        let content = if !history.commits.is_empty() {
            let list = self.history_list.list("history", history.commits.len(), cx, |view, index, cx| {
                view.render_commit_row(index, cx)
            });
            self.history_list.scrollable(list).into_any_element()
        } else if is_loading {
            loading("loading-history", &palette)
        } else {
            self.render_empty_history(cx)
        };
        self.panel(Panel::History, cx).child(self.render_history_header(cx)).child(content).into_any_element()
    }

    fn render_history_header(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let title = self.app.query().map_or("Commits".to_owned(), |query| format!("“{}”", printable(query)));
        let scope = |id, label, tooltip, scope| {
            segment(id, self.app.scope == scope, &palette).child(label).tooltip(tip(tooltip)).on_click(
                cx.listener(move |view, _, window, cx| {
                    view.app.set_scope(scope);
                    view.after_input(window, cx);
                }),
            )
        };
        panel_header(&palette)
            .child(section_title(title).min_w_0())
            .child(small_text(self.commit_count(), &palette).flex_1().min_w(px(40.0)))
            .when(self.app.history.paging == Paging::Stopped, |header| {
                header.child(small_button("continue", "Load again").on_click(cx.listener(
                    |view, _, window, cx| {
                        view.app.reload();
                        view.after_input(window, cx);
                    },
                )))
            })
            .child(
                segments(&palette)
                    .child(scope("all-branches", "All", "Commits of all branches (A)", Scope::AllBranches))
                    .child(scope(
                        "current-branch",
                        "Current",
                        "Commits of the current branch only (A)",
                        Scope::CurrentBranch,
                    )),
            )
    }

    fn commit_count(&self) -> String {
        let count = self.app.history.commits.len();
        let kind = if self.app.query().is_some() { " found" } else { "" };
        let more = if self.app.history.paging == Paging::AllLoaded { "" } else { "+" };
        format!("{count}{more}{kind}")
    }

    fn render_empty_history(&self, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let (content, button) = if self.app.query().is_some() {
            let clear = small_button("clear-search", "Clear search");
            let explanation = "No message, author or commit id contains this text.";
            (
                placeholder(icons::NOT_FOUND, "No commits found", explanation, &palette),
                clear.on_click(cx.listener(|view, _, window, cx| view.clear_search(window, cx))),
            )
        } else {
            let show = small_button("show-changes", "Show changes");
            let explanation = "Stage your files and write the first commit.";
            (
                placeholder(icons::COMMIT, "No commits yet", explanation, &palette),
                show.on_click(cx.listener(open_page(Page::Changes))),
            )
        };
        content.child(div().pt_2().child(button)).into_any_element()
    }

    fn render_commit_row(&self, index: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let commit = self.app.history.commits.get(index)?;
        let palette = Palette::of(cx);
        // The first row of the state stands for the uncommitted changes, which have their own page.
        let row = index + 1;
        let is_selected = self.app.history.cursor.selected() == row;
        let has_keyboard = self.app.focus == Panel::History;
        let hover = palette.hover();
        let graph = self.app.history.graph.rows.get(index);
        let element = div()
            .id(index)
            .w_full()
            .h(px(COMMIT_ROW))
            .pl_3()
            .pr_4()
            .gap_2()
            .flex()
            .items_center()
            .when(is_selected, |row| row.bg(palette.selection(has_keyboard)))
            .when(!is_selected, |row| row.hover(move |style| style.bg(hover)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, _, window, cx| {
                    view.focus_panel(Panel::History, window, cx);
                    view.app.select_commit_row(row);
                    view.after_input(window, cx);
                }),
            )
            .children(graph.map(|row| graph::draw(row.clone(), self.graph_width, &palette)))
            .child(self.render_commit_text(commit, cx));
        Some(element.into_any_element())
    }

    fn render_commit_text(&self, commit: &Commit, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let subject = shortened(&printable(&commit.subject));
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id("subject")
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(subject.clone())
                            .tooltip(tip(subject)),
                    )
                    .children(self.render_ref_labels(commit, MOST_LABELS, &palette)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(SMALL_SIZE))
                    .text_color(palette.secondary)
                    .child(div().flex_1().min_w_0().truncate().child(format!(
                        "{}, {}",
                        printable(&commit.author),
                        time_text(commit)
                    )))
                    .child(
                        div()
                            .flex_none()
                            .font_family(cx.theme().mono_font_family.clone())
                            .child(commit.short_id.clone()),
                    ),
            )
    }

    pub fn render_ref_labels(&self, commit: &Commit, most: usize, palette: &Palette) -> Vec<AnyElement> {
        let branches = &self.app.snapshot.refs.branches;
        let is_remote = |name: &str| {
            branches.iter().any(|branch| branch.kind == BranchKind::Remote && branch.name == name)
        };
        let labels = ref_labels(&commit.refs, is_remote);
        let omitted: Vec<String> = labels.iter().skip(most).map(|label| printable(&label.name)).collect();
        let more = (!omitted.is_empty()).then(|| {
            let count = small_text(format!("+{}", omitted.len()), palette);
            count.id("more-refs").flex_none().tooltip(tip(omitted.join(", "))).into_any_element()
        });
        labels.iter().take(most).map(|label| label_badge(label, palette)).chain(more).collect()
    }

    /// The graph is as wide as the rows on the screen need, so the text does not start far away.
    pub fn measure_graph(&mut self) {
        let rows = &self.app.history.graph.rows;
        let visible = self.history_list.visible();
        let start = visible.first.saturating_sub(1).min(rows.len());
        let end = (start + visible.count + 3).min(rows.len());
        self.graph_width = graph::width(&rows[start..end]);
        self.app.last_visible_commit = visible.first + visible.count;
    }
}

fn label_badge(label: &RefLabel, palette: &Palette) -> AnyElement {
    let (path, color) = match label.kind {
        RefKind::Current => (icons::CHECK, palette.accent),
        RefKind::Branch => (icons::BRANCH, palette.success),
        RefKind::RemoteBranch => (icons::REMOTE, palette.secondary),
        RefKind::Tag => (icons::TAG, palette.warning),
    };
    let name = SharedString::from(printable(&label.name));
    badge(path, name.clone(), color)
        .max_w(px(WIDEST_LABEL))
        .flex_none()
        .id(name.clone())
        .tooltip(tip(name))
        .into_any_element()
}

/// Such as `3 hours ago`, or the date when that says more.
pub fn time_text(commit: &Commit) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok();
    let now = now.and_then(|now| i64::try_from(now.as_secs()).ok());
    let relative = commit.timestamp.zip(now).and_then(|(then, now)| relative_time(then, now));
    relative.unwrap_or_else(|| commit.date.clone())
}
