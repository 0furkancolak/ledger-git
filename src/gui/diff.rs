//! The diff of the selected file, with a button on every hunk that can be staged.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{AnyElement, Context, ListHorizontalSizingBehavior, MouseButton, div, px, uniform_list};
use gpui_component::button::Button;
use gpui_component::scroll::ScrollableElement;
use gpui_component::{ActiveTheme, Sizable};

use super::rows::{ROW_HEIGHT, hint, shortened};
use super::theme;
use super::view::MainView;
use crate::app::Panel;
use crate::git::diff::{Comparison, Diff};
use crate::text::printable_path;

impl MainView {
    pub fn render_diff(&self, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.app.files.selected();
        let title = selected.map_or("Diff".to_owned(), |entry| printable_path(&entry.change.path));
        let content = match &self.app.diff.content {
            Some(diff) => self.render_diff_lines(diff, cx),
            None if selected.is_some() => hint("Loading…", cx),
            None => hint("No file selected", cx),
        };
        self.panel(Panel::Diff, title, cx).child(content).into_any_element()
    }

    fn render_diff_lines(&self, diff: &Diff, cx: &mut Context<Self>) -> AnyElement {
        let list = uniform_list(
            "diff",
            diff.lines.len(),
            cx.processor(|view, range: Range<usize>, _, cx| {
                range.filter_map(|row| view.render_diff_line(row, cx)).collect::<Vec<_>>()
            }),
        )
        .size_full()
        .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
        .with_width_from_item(Some(diff.longest_line))
        .track_scroll(&self.diff_scroll);
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .font_family(cx.theme().mono_font_family.clone())
            .child(list)
            .vertical_scrollbar(&self.diff_scroll)
            .horizontal_scrollbar(&self.diff_scroll)
            .into_any_element()
    }

    fn render_diff_line(&self, row: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let diff = self.app.diff.content.as_ref()?;
        let line = diff.lines.get(row)?;
        let hunk = diff.hunk_at(row);
        let is_first_line = hunk.is_some_and(|hunk| diff.hunks[hunk].first_line == row);
        let is_selected = hunk.is_some() && hunk == self.app.diff.selected_hunk();
        let colors = theme::line_colors(line.kind, cx);
        let marker = if is_selected { cx.theme().primary } else { cx.theme().transparent };
        let element = div()
            .id(row)
            .h(px(ROW_HEIGHT))
            .min_w_full()
            .flex()
            .items_center()
            .gap_2()
            .pl_2()
            .pr_4()
            .whitespace_nowrap()
            .border_l_2()
            .border_color(marker)
            .text_color(colors.text)
            .when_some(colors.background, |line, background| line.bg(background))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, _, window, cx| {
                    view.focus_panel(Panel::Diff, window, cx);
                    if let Some(hunk) = hunk {
                        view.app.diff.select_hunk(hunk);
                    }
                    view.after_input(window, cx);
                }),
            )
            .when_some(hunk.filter(|_| is_first_line), |line, hunk| {
                line.children(self.render_hunk_button(hunk, cx))
            })
            .child(shortened(&line.text));
        Some(element.into_any_element())
    }

    fn render_hunk_button(&self, hunk: usize, cx: &Context<Self>) -> Option<Button> {
        let label = match self.app.selected_comparison()? {
            Comparison::IndexToWorkTree => "Stage",
            Comparison::HeadToIndex => "Unstage",
            Comparison::Commit { .. } => return None,
        };
        let button = Button::new(("hunk", hunk)).xsmall().label(label);
        Some(button.on_click(cx.listener(move |view, _, window, cx| {
            view.app.diff.select_hunk(hunk);
            view.app.toggle_hunk();
            view.after_input(window, cx);
        })))
    }
}
