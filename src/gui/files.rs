//! Rows with changed files, below which their diffs open.

use std::path::Path;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, MouseButton, div, px};
use gpui_component::Sizable;
use gpui_component::button::{Button, ButtonVariants};

use super::components::{heading, small_button, small_text, tip};
use super::details::run;
use super::grouped::Group;
use super::icons::{self, icon};
use super::palette::Command;
use super::rows::{Highlight, LIST_ROW};
use super::theme::{BUTTON_RADIUS, Palette, SECTION_SIZE, SMALL_SIZE};
use super::view::MainView;
use crate::app::Panel;
use crate::app::files::FileEntry;
use crate::app::reports::BlameTarget;
use crate::git::diff::Comparison;
use crate::git::{ChangeKind, FileChange};
use crate::text::printable_path;

const CHECKBOX_SIZE: f32 = 16.0;

impl MainView {
    pub fn render_group_title(&self, group: Group, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let tree = &self.app.snapshot.tree;
        let (title, count, button, command) = match group {
            Group::First => ("Not staged", tree.unstaged.len(), "Stage all", Command::StageAll),
            Group::Second => ("Staged", tree.staged.len(), "Unstage all", Command::UnstageAll),
        };
        let button = (count > 0).then(|| small_button(title, button).on_click(run(command, cx)));
        div()
            .h(px(48.0))
            .px(px(24.0))
            .pt_3()
            .flex()
            .items_center()
            .gap_2()
            .child(heading(title, SECTION_SIZE + 1.0, cx))
            .child(small_text(count.to_string(), &palette).flex_1())
            .children(button)
            .into_any_element()
    }

    pub fn render_file_row(&self, index: usize, cx: &Context<Self>) -> AnyElement {
        let Some(entry) = self.app.files.entries.get(index) else { return div().into_any_element() };
        let palette = Palette::of(cx);
        let is_selected = self.app.files.cursor.selected() == index;
        let highlight = Highlight::new(is_selected, self.app.focus == Panel::Files);
        let is_open = is_selected && self.unfolded.file;
        let arrow = if is_open { icons::EXPANDED } else { icons::COLLAPSED };
        let row = super::rows::row(("file", index), highlight, &palette)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, _, window, cx| view.click_file(index, window, cx)),
            )
            .child(icon(arrow, 14.0, palette.secondary))
            .children(self.render_checkbox(index, entry, cx))
            .child(change_letter(entry.change.kind, &palette))
            .child(file_name(&entry.change.path, &palette))
            .children(is_open.then(|| self.render_file_actions(entry, cx)))
            .tooltip(tip(describe(&entry.change)));
        div().w_full().h(px(LIST_ROW + 2.0)).px_4().py(px(1.0)).child(row).into_any_element()
    }

    fn render_file_actions(&self, entry: &FileEntry, cx: &Context<Self>) -> Div {
        let change = &entry.change;
        let revision = match &entry.comparison {
            Comparison::Commit { id } => Some(id.clone()),
            Comparison::Between { to, .. } => Some(to.clone()),
            Comparison::IndexToWorkTree | Comparison::HeadToIndex => None,
        };
        let has_past = change.kind != ChangeKind::Untracked;
        let action = |id, label, command| {
            // Otherwise the row below the button would close the file.
            let button = Button::new(id).ghost().xsmall().label(label).on_click(run(command, cx));
            div().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(button)
        };
        let blame = Command::Blame(BlameTarget { path: change.path.clone(), revision });
        div()
            .flex_none()
            .flex()
            .gap_1()
            .when(has_past, |actions| {
                actions.child(action("file-history", "History", Command::FileHistory(change.path.clone())))
            })
            .when(has_past && change.kind != ChangeKind::Deleted, |actions| {
                actions.child(action("file-blame", "Blame", blame))
            })
    }

    /// Files of a commit have none.
    fn render_checkbox(&self, index: usize, entry: &FileEntry, cx: &Context<Self>) -> Option<AnyElement> {
        let is_staged = match entry.comparison {
            Comparison::IndexToWorkTree => false,
            Comparison::HeadToIndex => true,
            Comparison::Commit { .. } | Comparison::Between { .. } => return None,
        };
        let palette = Palette::of(cx);
        let accent = palette.accent;
        let checkbox = div()
            .id(("stage", index))
            .size(px(CHECKBOX_SIZE))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.0))
            .border_1()
            .border_color(if is_staged { accent } else { palette.secondary.opacity(0.6) })
            .bg(if is_staged { accent } else { palette.surface })
            .hover(move |style| style.border_color(accent))
            .when(is_staged, |checkbox| checkbox.child(icon(icons::CHECK, 12.0, palette.on_accent)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |view, _, window, cx| {
                view.app.select_file_row(index);
                view.app.toggle_file();
                view.after_input(window, cx);
            }))
            .tooltip(tip(if is_staged { "Unstage this file (Space)" } else { "Stage this file (Space)" }));
        Some(checkbox.into_any_element())
    }
}

fn change_letter(kind: ChangeKind, palette: &Palette) -> Div {
    let color = palette.of_change(kind);
    let label = if kind == ChangeKind::Conflicted { "Conflict" } else { kind.letter() };
    div()
        .flex_none()
        .min_w(px(18.0))
        .h(px(18.0))
        .px_1()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(BUTTON_RADIUS - 2.0))
        .bg(Palette::tinted(color))
        .text_color(color)
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label)
}

/// The name first, because the end of a long path is what gets cut off.
fn file_name(path: &Path, palette: &Palette) -> Div {
    let name = path.file_name().map_or_else(|| printable_path(path), |name| printable_path(name.as_ref()));
    let directory = path.parent().map(printable_path).unwrap_or_default();
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_baseline()
        .gap_2()
        .child(div().flex_none().max_w_full().truncate().child(name))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(SMALL_SIZE))
                .text_color(palette.secondary)
                .child(directory),
        )
}

fn describe(change: &FileChange) -> String {
    let word = match change.kind {
        ChangeKind::Added => "Added",
        ChangeKind::Modified => "Modified",
        ChangeKind::Deleted => "Deleted",
        ChangeKind::Renamed => "Renamed",
        ChangeKind::Copied => "Copied",
        ChangeKind::TypeChanged => "Type changed",
        ChangeKind::Untracked => "New, not tracked yet",
        ChangeKind::Conflicted => "In conflict",
        ChangeKind::SubmoduleContent => "Changed inside the submodule",
    };
    let origin = change.original_path.as_ref().map(|path| format!(" (from {})", printable_path(path)));
    format!("{word}: {}{}", printable_path(&change.path), origin.unwrap_or_default())
}
