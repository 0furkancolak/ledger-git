//! The lines of a diff, in one or two columns, with colours for the language and for the words
//! that changed.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, HighlightStyle, MouseButton, MouseDownEvent, MouseMoveEvent, Stateful,
    StyledText, combine_highlights, div, px,
};
use gpui_component::{ActiveTheme, Sizable};

use super::components::{loading, small_button, small_text, tip};
use super::icons::{self, icon};
use super::rows::shortened;
use super::selection::{LineSelection, Side};
use super::theme::{Palette, SMALL_SIZE};
use super::view::{MainView, Width};
use crate::app::Panel;
use crate::git::ChangeKind;
use crate::git::diff::{Comparison, Diff, DiffLine, LineKind, changed_parts};
use crate::syntax::Span;

const LINE_HEIGHT: f32 = 20.0;
const HUNK_ROW: f32 = 32.0;
const NUMBER_WIDTH: f32 = 40.0;
const MARKER_WIDTH: f32 = 20.0;
const WAITING_HEIGHT: f32 = 96.0;

impl MainView {
    /// The base of everything inside an opened file.
    fn in_file(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        div().mx_4().border_x_1().border_color(palette.border).bg(palette.surface)
    }

    pub fn render_file_end(&self, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        div()
            .px_4()
            .pb_3()
            .child(
                div()
                    .h(px(8.0))
                    .border_1()
                    .border_t_0()
                    .border_color(palette.border)
                    .bg(palette.surface)
                    .rounded_b(px(6.0)),
            )
            .into_any_element()
    }

    pub fn render_waiting(&self, cx: &Context<Self>) -> AnyElement {
        self.in_file(cx)
            .h(px(WAITING_HEIGHT))
            .flex()
            .child(loading("waiting", &Palette::of(cx)))
            .into_any_element()
    }

    pub fn render_no_files(&self, cx: &Context<Self>) -> AnyElement {
        let text = small_text("No files differ.", &Palette::of(cx));
        div().px(px(24.0)).py_3().child(text).into_any_element()
    }

    pub fn render_note(&self, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let note = self.app.diff.content.as_ref().and_then(Diff::as_note).unwrap_or_default();
        self.in_file(cx)
            .px_4()
            .py_3()
            .flex()
            .items_center()
            .gap_2()
            .child(icon(icons::INFO, 14.0, palette.secondary))
            .child(small_text(shortened(note), &palette))
            .into_any_element()
    }

    /// A line that has the whole width.
    pub fn render_line(&self, index: usize, cx: &Context<Self>) -> AnyElement {
        let Some((diff, line)) = self.diff_line(index) else { return div().into_any_element() };
        if line.kind == LineKind::Hunk {
            return self.render_hunk_title(diff, index, line, cx);
        }
        let palette = Palette::of(cx);
        let numbers = diff.numbers.get(index).copied().unwrap_or_default();
        // Without room for both numbers, the one that the line has.
        let (first, second) = match self.width {
            Width::Wide => (Some(number(numbers.old, &palette)), numbers.new),
            Width::Narrow => (None, numbers.new.or(numbers.old)),
        };
        self.in_file(cx)
            .child(
                self.selectable(("line", index), index, Side::Both, cx)
                    .children(first)
                    .child(number(second, &palette))
                    .child(self.render_marker(index, line, cx))
                    .child(self.render_text(diff, index, line, cx)),
            )
            .into_any_element()
    }

    /// The old line on the left, and what it became on the right.
    pub fn render_pair(&self, old: Option<usize>, new: Option<usize>, cx: &Context<Self>) -> AnyElement {
        let border = Palette::of(cx).border;
        self.in_file(cx)
            .flex()
            .child(self.render_side(old, Side::Old, cx).border_r_1().border_color(border))
            .child(self.render_side(new, Side::New, cx))
            .into_any_element()
    }

    fn render_side(&self, index: Option<usize>, side: Side, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let half = |half: Stateful<Div>| half.flex_1().w_0().min_w_0();
        let Some((index, (diff, line))) = index.and_then(|index| Some((index, self.diff_line(index)?)))
        else {
            return half(div().id("no-line").bg(palette.ground.opacity(0.6)));
        };
        let numbers = diff.numbers.get(index).copied().unwrap_or_default();
        let (id, own_number) = match side {
            Side::Old => ("old", numbers.old),
            Side::New | Side::Both => ("new", numbers.new),
        };
        half(self.selectable((id, index), index, side, cx))
            .child(number(own_number, &palette))
            .child(self.render_marker(index, line, cx))
            .child(self.render_text(diff, index, line, cx))
    }

    fn diff_line(&self, index: usize) -> Option<(&Diff, &DiffLine)> {
        let diff = self.app.diff.content.as_ref()?;
        Some((diff, diff.lines.get(index)?))
    }

    /// Lines are marked by clicking or dragging over them.
    fn selectable(
        &self,
        id: (&'static str, usize),
        index: usize,
        side: Side,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let kind = self.diff_line(index).map_or(LineKind::Context, |(_, line)| line.kind);
        let is_marked = self.selection.as_ref().is_some_and(|selection| selection.contains(index, side));
        let background = match is_marked {
            true => Some(palette.accent.opacity(0.24)),
            false => palette.of_line(kind).background,
        };
        div()
            .id(id)
            .min_h(px(LINE_HEIGHT))
            .flex()
            .items_start()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(px(SMALL_SIZE))
            .line_height(px(LINE_HEIGHT))
            .when_some(background, |line, background| line.bg(background))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                    view.start_selection(index, side, event.modifiers.shift);
                    view.focus_panel(Panel::Diff, window, cx);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |view, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    view.is_selecting = false;
                } else if let Some(selection) = view.selection.as_mut().filter(|_| view.is_selecting) {
                    selection.extend_to(index);
                    cx.notify();
                }
            }))
    }

    fn start_selection(&mut self, index: usize, side: Side, extends: bool) {
        if let Some(hunk) = self.app.diff.content.as_ref().and_then(|diff| diff.hunk_at(index)) {
            self.app.diff.select_hunk(hunk);
        }
        let only_this_line = Some(LineSelection::starting_at(index, side));
        match &mut self.selection {
            Some(selection) if extends && selection.side == side => selection.extend_to(index),
            // A second click takes the mark away.
            selection if *selection == only_this_line => *selection = None,
            selection => *selection = only_this_line,
        }
        self.is_selecting = true;
    }

    /// The marker of an uncommitted change is a button that stages or unstages this line.
    fn render_marker(&self, index: usize, line: &DiffLine, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let marker = match line.kind {
            LineKind::Added => "+",
            LineKind::Removed => "-",
            _ => "",
        };
        let cell = div()
            .id(("marker", index))
            .flex_none()
            .w(px(MARKER_WIDTH))
            .text_center()
            .text_color(palette.of_line(line.kind).marker)
            .child(marker);
        let explanation = match self.selected_divisible_comparison() {
            Some(Comparison::IndexToWorkTree) if !marker.is_empty() => "Stage this line",
            Some(Comparison::HeadToIndex) if !marker.is_empty() => "Unstage this line",
            _ => return cell,
        };
        let hover = palette.accent.opacity(0.4);
        cell.cursor_pointer()
            .hover(move |style| style.bg(hover))
            .tooltip(tip(explanation))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |view, _, window, cx| {
                view.app.toggle_lines(&[index]);
                view.after_input(window, cx);
            }))
    }

    /// Whether single lines of the selected file can be staged or unstaged.
    pub fn selected_divisible_comparison(&self) -> Option<&Comparison> {
        let entry = self.app.files.selected()?;
        let is_divisible =
            matches!(entry.change.kind, ChangeKind::Modified | ChangeKind::Renamed | ChangeKind::Copied);
        let is_uncommitted =
            matches!(entry.comparison, Comparison::IndexToWorkTree | Comparison::HeadToIndex);
        (is_divisible && is_uncommitted).then_some(&entry.comparison)
    }

    fn render_text(&self, diff: &Diff, index: usize, line: &DiffLine, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let is_code = !matches!(line.kind, LineKind::Header | LineKind::Note);
        let spans = diff.syntax.get(index).map(Vec::as_slice).unwrap_or_default();
        let changed = HighlightStyle {
            background_color: Some(palette.of_changed_words(line.kind)),
            ..HighlightStyle::default()
        };
        let words = changed_words(diff, index).into_iter().map(|range| (range, changed)).collect();
        div()
            .flex_1()
            .min_w_0()
            .pr_3()
            .text_color(if is_code { palette.text } else { palette.secondary })
            .child(code(diff.content(index), spans, words, &palette))
    }

    fn render_hunk_title(
        &self,
        diff: &Diff,
        index: usize,
        line: &DiffLine,
        cx: &Context<Self>,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let hunk = diff.hunk_at(index);
        let is_selected = hunk.is_some() && hunk == self.app.diff.selected_hunk();
        let has_keyboard = self.app.focus == Panel::Diff;
        let color = if is_selected && has_keyboard { palette.accent } else { palette.border };
        self.in_file(cx)
            .h(px(HUNK_ROW))
            .px_3()
            .flex()
            .items_center()
            .gap_3()
            .border_y_1()
            .bg(palette.ground)
            .child(div().w(px(3.0)).h(px(14.0)).rounded(px(2.0)).bg(color))
            .child(
                small_text(shortened(&line.text), &palette)
                    .flex_1()
                    .font_family(cx.theme().mono_font_family.clone()),
            )
            .children(hunk.and_then(|hunk| self.render_hunk_button(hunk, cx)))
            .into_any_element()
    }

    fn render_hunk_button(&self, hunk: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let label = match self.app.selected_comparison()? {
            Comparison::IndexToWorkTree => "Stage hunk",
            Comparison::HeadToIndex => "Unstage hunk",
            Comparison::Commit { .. } | Comparison::Between { .. } => return None,
        };
        let button =
            small_button(("hunk", hunk), label).xsmall().on_click(cx.listener(move |view, _, window, cx| {
                view.app.diff.select_hunk(hunk);
                view.app.toggle_hunk();
                view.after_input(window, cx);
            }));
        Some(button.into_any_element())
    }
}

/// Text in the colours of its language. `marks` are drawn on top of them.
pub fn code(
    text: &str,
    spans: &[Span],
    marks: Vec<(Range<usize>, HighlightStyle)>,
    palette: &Palette,
) -> StyledText {
    let shown = shortened(text);
    // What was cut off has no colours either.
    let is_shown = |range: &Range<usize>| {
        text.get(range.clone()).is_some_and(|part| shown.get(range.clone()) == Some(part))
    };
    let tokens = spans.iter().filter(|span| is_shown(&span.range));
    let colors = tokens.map(|span| (span.range.clone(), HighlightStyle::color(palette.of_token(span.token))));
    let marks = marks.into_iter().filter(|(range, _)| is_shown(range));
    let highlights: Vec<_> = combine_highlights(colors, marks).collect();
    StyledText::new(shown).with_highlights(highlights)
}

/// What differs from the line on the other side.
fn changed_words(diff: &Diff, index: usize) -> Vec<Range<usize>> {
    let Some(other) = diff.counterparts.get(index).copied().flatten() else { return Vec::new() };
    match diff.lines[index].kind {
        LineKind::Removed => changed_parts(diff.content(index), diff.content(other)).0,
        _ => changed_parts(diff.content(other), diff.content(index)).1,
    }
}

fn number(number: Option<usize>, palette: &Palette) -> Div {
    div()
        .flex_none()
        .w(px(NUMBER_WIDTH))
        .pr_2()
        .text_right()
        .text_color(palette.secondary.opacity(0.7))
        .child(number.map(|number| number.to_string()).unwrap_or_default())
}
