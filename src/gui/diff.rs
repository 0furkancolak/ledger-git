//! The diff of the selected file, with a button on every hunk that can be staged.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, ListHorizontalSizingBehavior, MouseButton, div, px};
use gpui_component::button::Button;
use gpui_component::scroll::ScrollableElement;
use gpui_component::{ActiveTheme, Sizable};

use super::components::{loading, placeholder, small_button};
use super::icons;
use super::rows::shortened;
use super::theme::{Palette, SMALL_SIZE};
use super::view::MainView;
use crate::app::Panel;
use crate::git::diff::{Comparison, Diff, DiffLine, LineKind, LineNumbers};

pub const DIFF_ROW: f32 = 22.0;
const NUMBER_WIDTH: f32 = 44.0;
const MARKER_WIDTH: f32 = 20.0;

impl MainView {
    pub fn render_diff(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let selected = self.app.files.selected();
        let content = match &self.app.diff.content {
            _ if selected.is_none() => {
                placeholder(icons::FILE, "No file selected", "Select a file to see its changes.", &palette)
                    .into_any_element()
            }
            None => loading("loading-diff", &palette),
            Some(diff) => match diff.as_note() {
                Some(note) => self.render_note(note, cx),
                None => self.render_diff_lines(diff, cx),
            },
        };
        self.panel(Panel::Diff, cx)
            .children(selected.map(|entry| self.render_file_header(entry, cx)))
            .child(content)
    }

    fn render_note(&self, note: &str, cx: &Context<Self>) -> AnyElement {
        let reload = Button::new("reload-diff").small().label("Reload").on_click(cx.listener(
            |view, _, window, cx| {
                view.app.reload();
                view.after_input(window, cx);
            },
        ));
        placeholder(icons::INFO, "Nothing to compare", shortened(note), &Palette::of(cx))
            .child(div().pt_2().child(reload))
            .into_any_element()
    }

    fn render_diff_lines(&self, diff: &Diff, cx: &Context<Self>) -> AnyElement {
        let start = diff.content_start;
        let list = self
            .diff_list
            .list("diff", diff.lines.len() - start, cx, move |view, row, cx| {
                view.render_diff_line(start + row, cx)
            })
            .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
            .with_width_from_item(Some(diff.longest_content_line.saturating_sub(start)));
        self.diff_list
            .scrollable(list)
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(px(SMALL_SIZE))
            .horizontal_scrollbar(&self.diff_list.scroll)
            .into_any_element()
    }

    fn render_diff_line(&self, index: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let diff = self.app.diff.content.as_ref()?;
        let line = diff.lines.get(index)?;
        let numbers = diff.numbers.get(index).copied().unwrap_or_default();
        let hunk = diff.hunk_at(index);
        let palette = Palette::of(cx);
        let is_selected = hunk.is_some() && hunk == self.app.diff.selected_hunk();
        let selection_mark = match (is_selected, self.app.focus == Panel::Diff) {
            (true, true) => palette.accent,
            (true, false) => palette.border,
            (false, _) => cx.theme().transparent,
        };
        let element = div()
            .id(index)
            .h(px(DIFF_ROW))
            .min_w_full()
            .flex()
            .items_center()
            .pr_4()
            .whitespace_nowrap()
            .border_l_2()
            .border_color(selection_mark)
            .when_some(palette.of_line(line.kind).background, |line, background| line.bg(background))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, _, window, cx| {
                    view.focus_panel(Panel::Diff, window, cx);
                    if let Some(hunk) = hunk {
                        view.app.diff.select_hunk(hunk);
                    }
                    view.after_input(window, cx);
                }),
            );
        let element = match (line.kind, hunk) {
            (LineKind::Hunk, Some(hunk)) => element
                .gap_2()
                .pl_2()
                .children(self.render_hunk_button(hunk, cx))
                .child(div().text_color(palette.secondary).child(shortened(&line.text))),
            _ => element.children(line_cells(line, numbers, &palette)),
        };
        Some(element.into_any_element())
    }

    fn render_hunk_button(&self, hunk: usize, cx: &Context<Self>) -> Option<Button> {
        let label = match self.app.selected_comparison()? {
            Comparison::IndexToWorkTree => "Stage hunk",
            Comparison::HeadToIndex => "Unstage hunk",
            Comparison::Commit { .. } => return None,
        };
        let button = small_button(("hunk", hunk), label).xsmall().font_family(cx.theme().font_family.clone());
        Some(button.on_click(cx.listener(move |view, _, window, cx| {
            view.app.diff.select_hunk(hunk);
            view.app.toggle_hunk();
            view.after_input(window, cx);
        })))
    }
}

/// Both line numbers, the marker, and the text.
fn line_cells(line: &DiffLine, numbers: LineNumbers, palette: &Palette) -> [Div; 4] {
    let (marker, text) = split_marker(line);
    let number = |number: Option<usize>| {
        div()
            .flex_none()
            .w(px(NUMBER_WIDTH))
            .pr_2()
            .text_right()
            .text_color(palette.secondary.opacity(0.8))
            .child(number.map(|number| number.to_string()).unwrap_or_default())
    };
    let is_content = !matches!(line.kind, LineKind::Header | LineKind::Note);
    [
        number(numbers.old),
        number(numbers.new),
        div()
            .flex_none()
            .w(px(MARKER_WIDTH))
            .text_center()
            .text_color(palette.of_line(line.kind).marker)
            .child(marker),
        div().text_color(if is_content { palette.text } else { palette.secondary }).child(shortened(text)),
    ]
}

/// The marker gets a column of its own. The second marker of a conflict stays in the text.
fn split_marker(line: &DiffLine) -> (&'static str, &str) {
    let (marker, prefix) = match line.kind {
        LineKind::Added => ("+", '+'),
        LineKind::Removed => ("-", '-'),
        LineKind::Context => ("", ' '),
        LineKind::Hunk | LineKind::Header | LineKind::Note => return ("", &line.text),
    };
    (marker, line.text.strip_prefix(prefix).unwrap_or(&line.text))
}
