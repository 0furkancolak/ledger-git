//! The history as a timeline: days, bands for the branches, and the authors on them.

use std::time::{SystemTime, UNIX_EPOCH};

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, MouseButton, MouseDownEvent, SharedString, div, px};
use gpui_component::ActiveTheme;

use super::calendar::Day;
use super::components::{badge, heading, small_text, spinner, tip};
use super::graph::{Bands, Scale};
use super::icons::{self, icon};
use super::palette::Command;
use super::people::avatar;
use super::ref_labels::{RefKind, RefLabel, ref_labels};
use super::rows::shortened;
use super::theme::{BUTTON_RADIUS, Palette, SECTION_SIZE, SMALL_SIZE};
use super::view::{MainView, Width};
use crate::app::Panel;
use crate::app::history::Paging;
use crate::app::page::Page;
use crate::git::branches::BranchKind;
use crate::git::history::Commit;
use crate::relative_time::relative_time;
use crate::text::printable;

/// Two lines: what was done, then who did it and when.
pub const COMMIT_ROW: f32 = 52.0;
const DAY_ROW: f32 = 40.0;
const SHEET_END: f32 = 24.0;
/// Between the bands and the text.
const TEXT_GAP: f32 = 12.0;
const MARGIN: f32 = 16.0;
/// Further branches and tags are only counted.
const MOST_LABELS: usize = 3;
const WIDEST_LABEL: f32 = 170.0;
/// Rows from the top of the window on that decide how wide the graph is.
const MEASURED_ROWS: usize = 24;

impl MainView {
    /// The base of every row of the timeline, with the bands on its left.
    fn on_timeline(&self, height: f32, bands: Option<Bands>, palette: &Palette) -> Div {
        let scale = Scale::of(self.width);
        let graph = bands.map(|bands| bands.draw(MARGIN, self.graph_width, scale, palette));
        div()
            .relative()
            .w_full()
            .h(px(height))
            .pl(px(MARGIN + self.graph_width + TEXT_GAP))
            .pr(px(MARGIN))
            .flex()
            .items_center()
            .children(graph)
    }

    pub fn render_day(&self, day: Day, first_commit: usize, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let commits = &self.app.history.commits;
        let today = commits
            .get(first_commit)
            .and_then(|commit| Day::local_today(&commit.date, commit.timestamp?, seconds_since_1970()?));
        let above = first_commit.checked_sub(1).and_then(|index| self.app.history.graph.rows.get(index));
        self.on_timeline(DAY_ROW, above.map(Bands::after), &palette)
            .items_end()
            .pb_2()
            .gap_3()
            .child(heading(day.name(today), SECTION_SIZE, cx).flex_none().text_color(palette.secondary))
            .child(div().flex_1().mb(px(8.0)).h(px(1.0)).bg(palette.border))
            .into_any_element()
    }

    /// The first row leads to the draft.
    pub fn render_uncommitted_row(&self, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let scale = Scale::of(self.width);
        let count = self.app.snapshot.tree.change_count();
        let (title, hint, color) = match count {
            0 => ("Nothing to commit".to_owned(), "All changes are in the history", palette.secondary),
            1 => ("1 uncommitted change".to_owned(), "Open the draft of the next commit", palette.accent),
            _ => {
                (format!("{count} uncommitted changes"), "Open the draft of the next commit", palette.accent)
            }
        };
        let hover = palette.hover();
        let mark = div()
            .absolute()
            .left(px(MARGIN + scale.center_of(0) - scale.avatar / 2.0))
            .size(px(scale.avatar))
            .rounded_full()
            .border_2()
            .border_dashed()
            .border_color(color)
            .flex()
            .items_center()
            .justify_center()
            .child(icon(icons::DRAFT, 12.0, color));
        self.on_timeline(COMMIT_ROW, None, &palette)
            .id("uncommitted")
            .mt_2()
            .hover(move |style| style.bg(hover))
            .cursor_pointer()
            .on_click(cx.listener(|view, _, window, cx| view.open_page(Page::Changes, window, cx)))
            .child(mark)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_color(color).child(title))
                    .child(small_text(hint, &palette)),
            )
            .into_any_element()
    }

    pub fn render_commit_row(&self, index: usize, cx: &Context<Self>) -> AnyElement {
        let Some(commit) = self.app.history.commits.get(index) else {
            return div().into_any_element();
        };
        let palette = Palette::of(cx);
        let scale = Scale::of(self.width);
        let graph = self.app.history.graph.rows.get(index);
        // A search result has no branches around it.
        let lane = graph.map_or(0, |row| row.lane);
        let author = avatar(&commit.author, scale.avatar, graph.map(|row| palette.ink(row.color)), &palette);
        let is_selected = self.app.history.cursor.selected() == index + 1;
        let is_base = self.compare_base.as_ref().is_some_and(|base| base.id == commit.id);
        let background = match (is_selected, self.app.focus == Panel::History) {
            (true, has_keyboard) => Some(palette.selection(has_keyboard)),
            (false, _) => is_base.then(|| palette.warning.opacity(0.15)),
        };
        let hover = palette.hover();
        self.on_timeline(COMMIT_ROW, graph.map(Bands::of_commit), &palette)
            .id(("commit", index))
            .map(|row| match background {
                Some(background) => row.bg(background),
                None => row.hover(move |style| style.bg(hover)),
            })
            .cursor_pointer()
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
            .child(author.absolute().left(px(MARGIN + scale.center_of(lane) - scale.avatar / 2.0)))
            .child(self.render_commit_text(commit, cx))
            .into_any_element()
    }

    fn render_commit_text(&self, commit: &Commit, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let subject = shortened(&printable(&commit.subject));
        let most_labels = if self.width == Width::Wide { MOST_LABELS } else { 1 };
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
                    .gap_2()
                    .child(
                        div()
                            .id("subject")
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(subject.clone())
                            .tooltip(tip(subject)),
                    )
                    .children(self.render_ref_labels(commit, most_labels, &palette)),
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
                        time_text(commit.timestamp, &commit.date)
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

    pub fn render_sheet_end(&self, commit: usize, cx: &Context<Self>) -> AnyElement {
        let bands = self.app.history.graph.rows.get(commit).map(Bands::after);
        self.on_timeline(SHEET_END, bands, &Palette::of(cx)).into_any_element()
    }

    pub fn render_more_commits(&self, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let row = div().w_full().h(px(COMMIT_ROW)).flex().items_center().justify_center().gap_2();
        if self.app.history.paging == Paging::Stopped {
            let again = super::components::small_button("load-again", "Load again");
            return row
                .child(small_text("Loading more commits was stopped.", &palette))
                .child(again.on_click(cx.listener(|view, _, window, cx| {
                    view.app.reload();
                    view.after_input(window, cx);
                })))
                .into_any_element();
        }
        row.child(spinner(14.0, &palette)).child(small_text("Loading commits…", &palette)).into_any_element()
    }

    /// The search that is in effect, and how to end it.
    pub fn render_filter_strip(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let palette = Palette::of(cx);
        let query = self.app.query()?;
        let count = self.app.history.commits.len();
        let is_reading = self.app.history.paging == Paging::Outdated;
        let result = match (is_reading, count) {
            (true, _) => "Searching…".to_owned(),
            (false, 1) => "1 commit".to_owned(),
            (false, _) => format!("{count} commits"),
        };
        let query = shortened(&printable(query));
        let edit = div()
            .id("edit-search")
            .min_w_0()
            .truncate()
            .font_family(cx.theme().mono_font_family.clone())
            .child(query.clone())
            .tooltip(tip(format!("{query}\nClick to change the search")))
            .cursor_pointer()
            .on_click(cx.listener(|view, _, window, cx| view.open_search(window, cx)));
        let clear =
            super::components::icon_button("clear-search", icons::CLOSE, "Clear the search (Esc)", &palette);
        Some(
            strip(&palette, palette.accent)
                .child(icon(icons::SEARCH, 14.0, palette.accent))
                .child(edit)
                .child(small_text(result, &palette).flex_1())
                .child(clear.on_click(cx.listener(|view, _, window, cx| {
                    view.run_command(Command::ClearSearch, window, cx);
                })))
                .into_any_element(),
        )
    }

    pub fn render_comparison_strip(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let palette = Palette::of(cx);
        let base = self.compare_base.as_ref()?;
        let text = format!("Comparing from {} “{}”.", base.short_id, printable(&base.subject));
        let cancel = super::components::small_button("cancel-comparison", "Cancel");
        Some(
            strip(&palette, palette.warning)
                .child(icon(icons::COMPARE, 14.0, palette.warning))
                .child(div().min_w_0().truncate().child(shortened(&text)))
                .child(small_text("Click the other commit.", &palette).flex_1())
                .child(cancel.on_click(cx.listener(|view, _, _, cx| {
                    view.compare_base = None;
                    cx.notify();
                })))
                .into_any_element(),
        )
    }

    /// The graph is as wide as the rows on the screen need, so the text does not start far away.
    pub fn measure_graph(&mut self) {
        use super::sheet::Item;

        let sheet = self.sheet();
        let first_item = sheet.state.logical_scroll_top().item_ix.saturating_sub(1);
        let on_screen = sheet.items.iter().skip(first_item).take(MEASURED_ROWS);
        let commits = on_screen.filter_map(|item| match item {
            Item::Commit(index) => Some(*index),
            _ => None,
        });
        let (first, last) =
            commits.fold((usize::MAX, 0), |(first, last), index| (first.min(index), last.max(index)));
        let rows = &self.app.history.graph.rows;
        let visible = rows.get(first..=last).unwrap_or_default();
        self.graph_width = Scale::of(self.width).width_of(visible);
        if first <= last {
            self.app.last_visible_commit = last;
        }
    }
}

/// A line above the timeline about the state it is in.
fn strip(palette: &Palette, color: gpui::Hsla) -> Div {
    div()
        .flex_none()
        .mx_4()
        .mt_3()
        .px_3()
        .h(px(40.0))
        .gap_2()
        .flex()
        .items_center()
        .rounded(px(BUTTON_RADIUS))
        .border_1()
        .border_color(color.opacity(0.4))
        .bg(palette.surface.blend(color.opacity(0.08)))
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

fn seconds_since_1970() -> Option<i64> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(now.as_secs()).ok()
}

/// Such as `3 hours ago`, or the date when that says more.
pub fn time_text(timestamp: Option<i64>, date: &str) -> String {
    let relative = timestamp.zip(seconds_since_1970()).and_then(|(then, now)| relative_time(then, now));
    relative.unwrap_or_else(|| date.to_owned())
}
