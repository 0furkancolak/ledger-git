//! The year of the current branch at a glance.

use std::collections::BTreeMap;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, px, relative};
use gpui_component::scroll::ScrollableElement;

use super::calendar::Day;
use super::components::{heading, loading, placeholder, small_text, tip};
use super::icons;
use super::people::{author_color, avatar};
use super::theme::{CARD_RADIUS, Palette, SECTION_SIZE};
use super::view::MainView;
use crate::app::reports::Report;
use crate::git::statistics::Statistics;
use crate::text::printable;

const WEEKS: i64 = 53;
const DAYS_PER_WEEK: i64 = 7;
const CELL: f32 = 12.0;
const CELL_GAP: f32 = 3.0;
const MOST_AUTHORS: usize = 10;
const WIDEST_PAGE: f32 = 900.0;
/// From a day without commits to the busiest ones.
const SHADES: [f32; 5] = [0.0, 0.3, 0.5, 0.75, 1.0];

impl MainView {
    pub fn render_statistics(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let page = div().relative().size_full().flex().flex_col();
        match &self.app.reports.statistics {
            Report::NotRequested | Report::Reading => page.child(loading("statistics-loading", &palette)),
            Report::Failed(reason) => {
                let reason = printable(reason);
                page.child(placeholder(icons::ALERT, "The statistics could not be read", reason, &palette))
            }
            Report::Ready(statistics) if statistics.commit_count == 0 => page.child(placeholder(
                icons::STATISTICS,
                "Nothing to count yet",
                "Statistics start with the first commit.",
                &palette,
            )),
            Report::Ready(statistics) => {
                let content = div()
                    .w_full()
                    .max_w(px(WIDEST_PAGE))
                    .p(px(24.0))
                    .gap_4()
                    .flex()
                    .flex_col()
                    .child(self.render_totals(statistics, cx))
                    .child(render_year(&statistics.commits_per_day, cx))
                    .child(render_authors(statistics, cx));
                page.child(
                    div()
                        .id("statistics")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.page_scroll)
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(content.flex_none()),
                )
                .vertical_scrollbar(&self.page_scroll)
            }
        }
    }

    fn render_totals(&self, statistics: &Statistics, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let total = |count: usize, label: &'static str| {
            div()
                .flex_1()
                .min_w(px(110.0))
                .child(heading(count.to_string(), 30.0, cx).line_height(px(40.0)).text_color(palette.accent))
                .child(small_text(label, &palette))
        };
        card(&palette)
            .flex_row()
            .flex_wrap()
            .child(total(statistics.commit_count, "commits on this branch"))
            .child(total(statistics.authors.len(), "authors"))
            .child(total(statistics.tracked_file_count, "tracked files"))
            .child(total(statistics.commits_per_day.len(), "days with commits"))
    }
}

fn card(palette: &Palette) -> Div {
    div()
        .p_4()
        .gap_3()
        .flex()
        .flex_col()
        .rounded(px(CARD_RADIUS))
        .border_1()
        .border_color(palette.border)
        .bg(palette.surface)
}

/// One column for each week, one row for each day of it. The last column ends with the last commit.
fn render_year(commits_per_day: &BTreeMap<i64, usize>, cx: &Context<MainView>) -> Div {
    let palette = Palette::of(cx);
    let last = Day(commits_per_day.keys().next_back().copied().unwrap_or_default());
    let last_monday = last.0 - last.weekday();
    let first_monday = last_monday - (WEEKS - 1) * DAYS_PER_WEEK;
    let commits_in_year: usize = commits_per_day.range(first_monday..).map(|(_, count)| count).sum();
    let busiest = commits_per_day.range(first_monday..).map(|(_, count)| *count).max().unwrap_or(1);
    let cell = |day: Day| {
        let count = commits_per_day.get(&day.0).copied().unwrap_or(0);
        let label = match count {
            1 => format!("1 commit, {}", day.name(None)),
            _ => format!("{count} commits, {}", day.name(None)),
        };
        let color = match shade(count, busiest) {
            0 => palette.border.opacity(0.6),
            shade => palette.accent.opacity(SHADES[shade]),
        };
        div()
            .id(("day", day.0 as u64))
            .size(px(CELL))
            .rounded(px(3.0))
            .when(day <= last, |cell| cell.bg(color).tooltip(tip(label)))
    };
    let week = |week: i64| {
        let monday = first_monday + week * DAYS_PER_WEEK;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(CELL_GAP))
            .child(month_label(Day(monday), &palette))
            .children((0..DAYS_PER_WEEK).map(|day| cell(Day(monday + day))))
    };
    let summary = format!("{commits_in_year} commits in the 53 weeks up to {}", last.name(None));
    card(&palette)
        .child(heading("Commits per day", SECTION_SIZE + 1.0, cx))
        // Where there is not enough room, the oldest weeks are cut off.
        .child(div().flex().justify_end().overflow_hidden().gap(px(CELL_GAP)).children((0..WEEKS).map(week)))
        .child(small_text(summary, &palette).whitespace_normal())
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
        .children(begins.then(|| small_text(name, palette).absolute().left_0().w(px(32.0))))
}

fn shade(count: usize, busiest: usize) -> usize {
    let steps = SHADES.len() - 1;
    (count * steps).div_ceil(busiest.max(1)).min(steps)
}

fn render_authors(statistics: &Statistics, cx: &Context<MainView>) -> Div {
    let palette = Palette::of(cx);
    let most = statistics.authors.first().map_or(1, |(_, count)| (*count).max(1));
    let author = |(name, count): &(String, usize)| -> AnyElement {
        let share = *count as f32 / most as f32;
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(avatar(name, 26.0, None, &palette))
            .child(div().w(relative(0.3)).truncate().font_weight(FontWeight::MEDIUM).child(printable(name)))
            .child(
                div().flex_1().child(
                    div()
                        .h(px(8.0))
                        .w(relative(share))
                        .min_w(px(4.0))
                        .rounded_full()
                        .bg(author_color(name, &palette)),
                ),
            )
            .child(small_text(count.to_string(), &palette).flex_none().w(px(56.0)).text_right())
            .into_any_element()
    };
    let omitted = statistics.authors.len().saturating_sub(MOST_AUTHORS);
    let more = (omitted > 0).then(|| small_text(format!("and {omitted} more"), &palette));
    card(&palette)
        .child(heading("Authors", SECTION_SIZE + 1.0, cx))
        .children(statistics.authors.iter().take(MOST_AUTHORS).map(author))
        .children(more)
}
