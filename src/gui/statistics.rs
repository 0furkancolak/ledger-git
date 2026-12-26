//! Numbers about the current branch: its last year, day by day, and its authors.

use std::collections::BTreeMap;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, px, relative};
use gpui_component::scroll::ScrollableElement;

use super::calendar::Day;
use super::components::{caption, loading, placeholder, problem, tip, title};
use super::theme::Palette;
use super::view::MainView;
use crate::app::reports::Report;
use crate::git::statistics::Statistics;
use crate::text::printable;

const WEEKS: i64 = 53;
const DAYS_PER_WEEK: i64 = 7;
const CELL: f32 = 12.0;
const CELL_GAP: f32 = 3.0;
const MOST_AUTHORS: usize = 10;
const AUTHOR_WIDTH: f32 = 200.0;
/// The authors are as wide as the year above them.
const WIDEST_BARS: f32 = 792.0;
/// From a day without commits to the busiest ones.
const SHADES: [f32; 5] = [0.0, 0.3, 0.5, 0.75, 1.0];

impl MainView {
    pub fn render_statistics(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let page = div().relative().flex().flex_col();
        match &self.app.reports.statistics {
            Report::NotRequested | Report::Reading => page.child(loading("statistics-loading", &palette)),
            Report::Failed(reason) => {
                page.child(problem("The statistics could not be read", printable(reason), &palette))
            }
            Report::Ready(statistics) if statistics.commit_count == 0 => {
                page.child(placeholder("No commits yet", "Statistics start with the first commit.", &palette))
            }
            Report::Ready(statistics) => page
                .child(
                    div()
                        .id("statistics")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.page_scroll)
                        .child(render_totals(statistics, &palette))
                        .child(render_year(&statistics.commits_per_day, &palette))
                        .child(render_authors(statistics, &palette)),
                )
                .vertical_scrollbar(&self.page_scroll),
        }
    }
}

fn render_totals(statistics: &Statistics, palette: &Palette) -> Div {
    let total = |count: usize, label: &'static str| {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(caption(label, palette))
            .child(title(count.to_string()))
    };
    section(palette)
        .flex_row()
        .flex_wrap()
        .gap(px(32.0))
        .child(total(statistics.commit_count, "Commits on this branch"))
        .child(total(statistics.authors.len(), "Authors"))
        .child(total(statistics.tracked_file_count, "Tracked files"))
        .child(total(statistics.commits_per_day.len(), "Days with commits"))
}

fn section(palette: &Palette) -> Div {
    div().p(px(16.0)).gap(px(12.0)).flex().flex_col().border_b_1().border_color(palette.border)
}

fn section_title(text: &'static str) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(text)
}

/// One column for each week, one row for each day of it. The last column ends with the last commit.
fn render_year(commits_per_day: &BTreeMap<i64, usize>, palette: &Palette) -> Div {
    let last = Day(commits_per_day.keys().next_back().copied().unwrap_or_default());
    let last_monday = last.0 - last.weekday();
    let first_monday = last_monday - (WEEKS - 1) * DAYS_PER_WEEK;
    let commits_in_year: usize = commits_per_day.range(first_monday..).map(|(_, count)| count).sum();
    let busiest = commits_per_day.range(first_monday..).map(|(_, count)| *count).max().unwrap_or(1);
    let cell = |day: Day| {
        let count = commits_per_day.get(&day.0).copied().unwrap_or(0);
        let label = match count {
            1 => format!("1 commit, {}", day.name()),
            _ => format!("{count} commits, {}", day.name()),
        };
        let color = match shade(count, busiest) {
            0 => palette.hover,
            shade => palette.accent.opacity(SHADES[shade]),
        };
        div()
            .id(("day", day.0 as u64))
            .size(px(CELL))
            .rounded(px(2.0))
            .when(day <= last, |cell| cell.bg(color).tooltip(tip(label)))
    };
    let week = |week: i64| {
        let monday = first_monday + week * DAYS_PER_WEEK;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(CELL_GAP))
            .child(month_label(Day(monday), palette))
            .children((0..DAYS_PER_WEEK).map(|day| cell(Day(monday + day))))
    };
    let commits = if commits_in_year == 1 { "commit" } else { "commits" };
    let summary = format!("{commits_in_year} {commits} in the 53 weeks up to {}", last.name());
    section(palette)
        .child(section_title("Commits per day"))
        // Where there is not enough room, the oldest weeks are cut off.
        .child(
            div()
                .max_w(px(WIDEST_BARS))
                .flex()
                .justify_end()
                .overflow_hidden()
                .gap(px(CELL_GAP))
                .children((0..WEEKS).map(week)),
        )
        .child(caption(summary, palette).whitespace_normal())
}

/// Above the week in which a month begins.
fn month_label(monday: Day, palette: &Palette) -> Div {
    let last_day = Day(monday.0 + DAYS_PER_WEEK - 1).date();
    let begins = last_day.day <= DAYS_PER_WEEK;
    let name: SharedString = last_day.month_name().get(..3).unwrap_or_default().into();
    div()
        .relative()
        .h(px(16.0))
        .w(px(CELL))
        .children(begins.then(|| caption(name, palette).absolute().left_0().w(px(32.0))))
}

fn shade(count: usize, busiest: usize) -> usize {
    let steps = SHADES.len() - 1;
    (count * steps).div_ceil(busiest.max(1)).min(steps)
}

fn render_authors(statistics: &Statistics, palette: &Palette) -> Div {
    let most = statistics.authors.first().map_or(1, |(_, count)| (*count).max(1));
    let author = |(name, count): &(String, usize)| -> AnyElement {
        let share = *count as f32 / most as f32;
        div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .h(px(24.0))
            .max_w(px(WIDEST_BARS))
            .child(div().flex_none().w(px(AUTHOR_WIDTH)).truncate().child(printable(name)))
            .child(
                div().flex_1().child(div().h(px(8.0)).w(relative(share)).min_w(px(2.0)).bg(palette.accent)),
            )
            .child(caption(count.to_string(), palette).flex_none().w(px(56.0)).text_right())
            .into_any_element()
    };
    let omitted = statistics.authors.len().saturating_sub(MOST_AUTHORS);
    let more = (omitted > 0).then(|| caption(format!("and {omitted} more"), palette));
    section(palette)
        .border_b_0()
        .child(section_title("Commits per author"))
        .children(statistics.authors.iter().take(MOST_AUTHORS).map(author))
        .children(more)
}
