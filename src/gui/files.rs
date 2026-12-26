//! The list of changed files, and beside it the diff of the selected one.

use std::path::Path;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, MouseButton, Role, div, px};
use gpui_component::ActiveTheme;

use super::components::{caption, loading, panel_header, placeholder, small_button, tip};
use super::details::run;
use super::grouped::{Group, GroupedRow};
use super::icons::{self, icon};
use super::palette::Command;
use super::rows::{self, ROW_HEIGHT};
use super::theme::{Palette, RADIUS, SMALL_SIZE};
use super::view::{MainView, Width};
use crate::app::Panel;
use crate::app::files::FileEntry;
use crate::git::diff::Comparison;
use crate::git::{ChangeKind, FileChange};
use crate::text::printable_path;

const LIST_WIDTH: f32 = 280.0;
const NARROW_LIST_WIDTH: f32 = 180.0;
const CHECKBOX_SIZE: f32 = 14.0;

impl MainView {
    /// The files of a commit, stash or comparison.
    pub fn render_files_and_diff(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let row = div().flex_1().min_h_0().w_full().flex();
        let count = self.app.files.entries.len();
        if count == 0 {
            let content = match self.app.are_files_known {
                true => placeholder("No files differ", "This commit changed no files.", &palette)
                    .into_any_element(),
                false => loading("files-loading", &palette),
            };
            return row.child(content);
        }
        let list =
            self.lists.files.list("files", count, cx, |view, index, cx| view.render_file_row(index, cx));
        let width = if self.room.width == Width::Wide { LIST_WIDTH } else { NARROW_LIST_WIDTH };
        let label = if count == 1 { "1 file changed".to_owned() } else { format!("{count} files changed") };
        let files = div()
            .flex_none()
            .w(px(width))
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(palette.border)
            .child(panel_header(&palette).child(caption(label, &palette)))
            .child(self.lists.files.scrollable(list));
        row.child(files).child(self.render_diff_panel(cx))
    }

    /// The uncommitted files, in two groups.
    pub fn render_uncommitted_files(&self, cx: &Context<Self>) -> Div {
        let row_count = self.grouped_files().row_count();
        let list = self.lists.files.list("uncommitted", row_count, cx, |view, row, cx| {
            match view.grouped_files().row_at(row)? {
                GroupedRow::Title(group) => Some(view.render_group_title(group, cx)),
                GroupedRow::Item(index) => view.render_file_row(index, cx),
            }
        });
        self.lists.files.scrollable(list)
    }

    fn render_group_title(&self, group: Group, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let tree = &self.app.snapshot.tree;
        let (title, count, button, command) = match group {
            Group::First => ("Not staged", tree.unstaged.len(), "Stage all", Command::StageAll),
            Group::Second => ("Staged", tree.staged.len(), "Unstage all", Command::UnstageAll),
        };
        let button = (count > 0).then(|| small_button(title, button).on_click(run(command, cx)));
        div()
            .w_full()
            .h(px(ROW_HEIGHT))
            .pl(px(13.0))
            .pr(px(4.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
            .child(caption(count.to_string(), &palette).flex_1())
            .children(button)
            .into_any_element()
    }

    fn render_file_row(&self, index: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let entry = self.app.files.entries.get(index)?;
        let palette = Palette::of(cx);
        let is_selected = self.app.files.cursor.selected() == index;
        let explanation = describe(&entry.change);
        let row = rows::row(("file", index), self.highlight(is_selected, Panel::Files), &palette)
            .aria_label(explanation.clone())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, _, window, cx| view.click_file(index, window, cx)),
            )
            .children(self.render_checkbox(index, entry, cx))
            .child(self.render_kind(entry.change.kind, cx))
            .child(file_name(&entry.change.path, &palette))
            .tooltip(tip(explanation));
        Some(row.into_any_element())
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
        let explanation = if is_staged { "Unstage this file (Space)" } else { "Stage this file (Space)" };
        let checkbox = div()
            .id(("stage", index))
            .role(Role::CheckBox)
            .aria_label(explanation)
            .aria_toggled(is_staged.into())
            .size(px(CHECKBOX_SIZE))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS / 2.0))
            .border_1()
            .border_color(if is_staged { accent } else { palette.muted })
            .bg(if is_staged { accent } else { palette.panel })
            .hover(move |style| style.border_color(accent))
            .when(is_staged, |checkbox| checkbox.child(icon(icons::CHECK, 12.0, palette.on_accent)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |view, _, window, cx| {
                view.app.select_file_row(index);
                view.app.toggle_file();
                view.after_input(window, cx);
            }))
            .tooltip(tip(explanation));
        Some(checkbox.into_any_element())
    }

    /// A letter as git uses it. A conflict needs attention and has a word.
    fn render_kind(&self, kind: ChangeKind, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let cell = div()
            .flex_none()
            .min_w(px(10.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .text_size(px(SMALL_SIZE))
            .text_color(palette.of_change(kind));
        if kind == ChangeKind::Conflicted {
            return cell.child(icon(icons::ALERT, 14.0, palette.error)).child("Conflict");
        }
        cell.font_family(cx.theme().mono_font_family.clone()).child(kind.letter())
    }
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
        .gap(px(8.0))
        .child(div().flex_none().max_w_full().truncate().child(name))
        .child(caption(directory, palette).flex_1().min_w_0())
}

pub fn kind_in_words(kind: ChangeKind) -> &'static str {
    match kind {
        ChangeKind::Added => "Added",
        ChangeKind::Modified => "Modified",
        ChangeKind::Deleted => "Deleted",
        ChangeKind::Renamed => "Renamed",
        ChangeKind::Copied => "Copied",
        ChangeKind::TypeChanged => "Type changed",
        ChangeKind::Untracked => "New, not tracked yet",
        ChangeKind::Conflicted => "Conflict",
        ChangeKind::SubmoduleContent => "Changed inside the submodule",
    }
}

fn describe(change: &FileChange) -> String {
    let origin = change.original_path.as_ref().map(|path| format!(" (from {})", printable_path(path)));
    let word = kind_in_words(change.kind);
    format!("{word}: {}{}", printable_path(&change.path), origin.unwrap_or_default())
}
