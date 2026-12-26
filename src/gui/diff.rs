//! The diff of the selected file, in one or two columns, with colours for the language and for
//! the words that changed.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, HighlightStyle, MouseButton, MouseDownEvent, MouseMoveEvent, Stateful,
    StyledText, combine_highlights, div, list, px,
};
use gpui_component::ActiveTheme;
use gpui_component::scroll::ScrollableElement;

use super::components::{caption, icon_button, loading, panel_header, small_button, tip};
use super::details::run;
use super::diff_rows::DiffRow;
use super::files::kind_in_words;
use super::icons::{self, icon};
use super::palette::Command;
use super::rows::shortened;
use super::selection::{LineSelection, Side};
use super::theme::{Palette, SMALL_SIZE};
use super::view::{MainView, Width};
use crate::app::Panel;
use crate::app::files::FileEntry;
use crate::app::reports::BlameTarget;
use crate::git::diff::{Comparison, Diff, DiffLine, LineKind, changed_parts};
use crate::git::{ChangeKind, Conflict};
use crate::syntax::Span;
use crate::text::printable_path;

const LINE_HEIGHT: f32 = 20.0;
const HUNK_ROW: f32 = 28.0;
const NUMBER_WIDTH: f32 = 44.0;
const MARKER_WIDTH: f32 = 20.0;
/// How strongly lines that were marked with the mouse are tinted.
const MARKED_TINT: f32 = 0.2;

impl MainView {
    pub fn render_diff_panel(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let panel = div().flex_1().min_w_0().h_full().flex().flex_col();
        let Some(entry) = self.app.files.selected() else { return panel };
        let content = match &self.app.diff.content {
            None => loading("diff-loading", &palette),
            Some(diff) => match diff.as_note() {
                Some(note) => caption(shortened(note), &palette).p(px(12.0)).into_any_element(),
                None => self.render_rows(cx).into_any_element(),
            },
        };
        panel
            .child(self.render_diff_header(entry, cx))
            .children(entry.change.conflict.map(|conflict| render_conflict(conflict, &palette)))
            .child(content)
    }

    /// Only the visible rows are built.
    fn render_rows(&self, cx: &Context<Self>) -> Div {
        let state = self.diff_rows.state.clone();
        let render_row = cx.processor(|view: &mut Self, index: usize, _, cx| {
            // The list may still ask for a row that is gone.
            let row = view.diff_rows.rows.get(index).copied();
            let content = row.map(|row| match row {
                DiffRow::Line(line) => view.render_line(line, cx),
                DiffRow::Pair { old, new } => view.render_pair(old, new, cx),
            });
            div().w_full().children(content).into_any_element()
        });
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(list(state.clone(), render_row).size_full())
            .vertical_scrollbar(&state)
    }

    /// Which file it is, what happened to it, and how much.
    fn render_diff_header(&self, entry: &FileEntry, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let change = &entry.change;
        let path = printable_path(&change.path);
        let origin = change.original_path.as_ref().map(|path| format!(" from {}", printable_path(path)));
        let word = format!("{}{}", kind_in_words(change.kind), origin.unwrap_or_default());
        let count = |kind| {
            let lines = self.app.diff.content.iter().flat_map(|diff| &diff.lines);
            lines.filter(|line| line.kind == kind).count()
        };
        let counts = format!("+{} -{}", count(LineKind::Added), count(LineKind::Removed));
        let mono = cx.theme().mono_font_family.clone();
        let name = div()
            .id("diff-path")
            .min_w_0()
            .truncate()
            .text_size(px(SMALL_SIZE))
            .font_family(mono.clone())
            .child(path.clone())
            .tooltip(tip(path));
        panel_header(&palette)
            .pr(px(4.0))
            .child(name)
            .child(caption(word, &palette).min_w_0().text_color(match change.kind {
                ChangeKind::Conflicted => palette.error,
                _ => palette.muted,
            }))
            .child(caption(counts, &palette).flex_none().font_family(mono))
            .child(div().flex_1())
            .children((self.room.width == Width::Wide).then(|| self.render_file_actions(entry, cx)))
    }

    fn render_file_actions(&self, entry: &FileEntry, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let change = &entry.change;
        let revision = match &entry.comparison {
            Comparison::Commit { id } => Some(id.clone()),
            Comparison::Between { to, .. } => Some(to.clone()),
            Comparison::IndexToWorkTree | Comparison::HeadToIndex => None,
        };
        let has_past = change.kind != ChangeKind::Untracked;
        let blame = Command::Blame(BlameTarget { path: change.path.clone(), revision });
        let history = Command::FileHistory(change.path.clone());
        let columns = icon_button("columns", icons::COLUMNS, "One or two columns (V)", &palette)
            .size(px(24.0))
            .on_click(run(Command::ToggleDiffLayout, cx));
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.0))
            .when(has_past, |actions| {
                let button = small_button("file-history", "File history");
                actions.child(button.tooltip("The commits that changed this file").on_click(run(history, cx)))
            })
            .when(has_past && change.kind != ChangeKind::Deleted, |actions| {
                let button = small_button("file-blame", "Blame");
                actions.child(button.tooltip("Who wrote each line of this file").on_click(run(blame, cx)))
            })
            .child(columns)
    }

    /// A line that has the whole width.
    fn render_line(&self, index: usize, cx: &Context<Self>) -> AnyElement {
        let Some((diff, line)) = self.diff_line(index) else { return div().into_any_element() };
        if line.kind == LineKind::Hunk {
            return self.render_hunk_title(diff, index, line, cx);
        }
        let palette = Palette::of(cx);
        let numbers = diff.numbers.get(index).copied().unwrap_or_default();
        // Without room for both numbers, the one that the line has.
        let (first, second) = match self.room.width {
            Width::Wide => (Some(number(numbers.old, &palette)), numbers.new),
            Width::Narrow => (None, numbers.new.or(numbers.old)),
        };
        self.selectable(("line", index), index, Side::Both, cx)
            .children(first)
            .child(number(second, &palette))
            .child(self.render_marker(index, line, cx))
            .child(self.render_text(diff, index, line, cx))
            .into_any_element()
    }

    /// The old line on the left, and what it became on the right.
    fn render_pair(&self, old: Option<usize>, new: Option<usize>, cx: &Context<Self>) -> AnyElement {
        let border = Palette::of(cx).border;
        div()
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
            return half(div().id("no-line").bg(palette.window));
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
            true => Some(palette.accent.opacity(MARKED_TINT)),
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
        let hover = palette.accent.opacity(MARKED_TINT);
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
    fn selected_divisible_comparison(&self) -> Option<&Comparison> {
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
            .pr(px(12.0))
            .text_color(if is_code { palette.text } else { palette.muted })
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
        let has_focus = is_selected && self.is_focus_visible && self.app.focus == Panel::Diff;
        div()
            .h(px(HUNK_ROW))
            .pl(px(12.0))
            .pr(px(4.0))
            .flex()
            .items_center()
            .gap(px(12.0))
            .border_b_1()
            // The first one is right below the border of the header.
            .when(hunk != Some(0) || has_focus, |title| title.border_t_1())
            .border_color(if has_focus { palette.accent } else { palette.border })
            .bg(palette.window)
            .child(
                caption(shortened(&line.text), &palette)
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
        let button = small_button(("hunk", hunk), label).on_click(cx.listener(move |view, _, window, cx| {
            view.app.diff.select_hunk(hunk);
            view.app.toggle_hunk();
            view.after_input(window, cx);
        }));
        Some(button.into_any_element())
    }
}

/// The word, the reason, and what can be done about it.
fn render_conflict(conflict: Conflict, palette: &Palette) -> Div {
    let reason = format!("Conflict: {}.", conflict.reason());
    let advice = "Edit the file until it is right, then stage it. Staging marks the conflict as solved.";
    div()
        .flex_none()
        .flex()
        .items_start()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(8.0))
        .border_b_1()
        .border_color(palette.border)
        .child(icon(icons::ALERT, 16.0, palette.error).mt(px(2.0)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().text_color(palette.error).child(reason))
                .child(div().text_color(palette.muted).child(advice)),
        )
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
        .pr(px(8.0))
        .text_right()
        .text_color(palette.muted)
        .child(number.map(|number| number.to_string()).unwrap_or_default())
}
