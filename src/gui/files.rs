//! The changed files: grouped by whether they are staged, or as one commit changed them.

use std::path::Path;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, MouseButton, div, px};

use super::components::{loading, panel_header, placeholder, section_title, small_button, tip};
use super::grouped::{Group, GroupedRow, GroupedRows};
use super::icons::{self, icon};
use super::rows::{self, Highlight, LIST_ROW};
use super::sidebar::{open_page, title_row};
use super::theme::{Palette, SMALL_SIZE};
use super::view::MainView;
use crate::app::Panel;
use crate::app::files::FileEntry;
use crate::app::page::Page;
use crate::git::diff::Comparison;
use crate::git::{ChangeKind, FileChange};
use crate::text::printable_path;

const CHECKBOX_SIZE: f32 = 16.0;

impl MainView {
    pub fn grouped_files(&self) -> GroupedRows {
        let tree = &self.app.snapshot.tree;
        GroupedRows::new(tree.unstaged.len(), tree.staged.len())
    }

    /// The row of the selected file in the list on the screen.
    pub fn selected_file_row(&self) -> usize {
        let index = self.app.files.cursor.selected();
        match self.pages.current() {
            // Together with the first file, its title comes into view.
            Page::Changes if index == 0 => 0,
            Page::Changes => self.grouped_files().row_of(index),
            Page::History => index,
        }
    }

    pub fn render_uncommitted_files(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let panel = self.panel(Panel::Files, cx);
        if !self.app.has_looked() {
            return panel.child(loading("loading-files", &palette));
        }
        if self.app.files.entries.is_empty() {
            let clean = placeholder(
                icons::CLEAN,
                "No uncommitted changes",
                "Files you edit show up here by themselves.",
                &palette,
            );
            let button = small_button("show-history", "Show history");
            return panel.child(
                clean.child(div().pt_2().child(button.on_click(cx.listener(open_page(Page::History))))),
            );
        }
        let grouped = self.grouped_files();
        let list = self.files_list.list("files", grouped.row_count(), cx, move |view, row, cx| {
            let title = |text, group| title_row(text, grouped.item_count(group), &Palette::of(cx));
            Some(match grouped.row_at(row)? {
                GroupedRow::Title(Group::First) => title("Not staged", Group::First),
                GroupedRow::Title(Group::Second) => title("Staged", Group::Second),
                GroupedRow::Item(index) => view.render_file_row(index, cx)?,
            })
        });
        panel.child(self.files_list.scrollable(list))
    }

    pub fn render_committed_files(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let count = self.app.files.entries.len();
        let list = self.files_list.list("files", count, cx, |view, row, cx| view.render_file_row(row, cx));
        self.panel(Panel::Files, cx)
            .child(title_row("Changed files", count, &palette))
            .child(self.files_list.scrollable(list))
    }

    fn render_file_row(&self, index: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let entry = self.app.files.entries.get(index)?;
        let palette = Palette::of(cx);
        let is_selected = self.app.files.cursor.selected() == index;
        let highlight = Highlight::new(is_selected, self.app.focus == Panel::Files);
        let row = rows::row(("file", index), highlight, &palette)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, _, window, cx| {
                    view.focus_panel(Panel::Files, window, cx);
                    view.app.select_file_row(index);
                    view.after_input(window, cx);
                }),
            )
            .children(self.render_checkbox(index, entry, cx))
            .child(change_letter(entry.change.kind, &palette))
            .child(file_name(&entry.change.path, &palette))
            .tooltip(tip(describe(&entry.change)));
        Some(rows::in_list(row))
    }

    /// Files of a commit have none.
    fn render_checkbox(&self, index: usize, entry: &FileEntry, cx: &Context<Self>) -> Option<AnyElement> {
        let is_staged = match entry.comparison {
            Comparison::IndexToWorkTree => false,
            Comparison::HeadToIndex => true,
            Comparison::Commit { .. } => return None,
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
            .on_click(cx.listener(|view, _, window, cx| {
                // Pressing the button has already selected the row.
                view.app.toggle_file();
                view.after_input(window, cx);
            }))
            .tooltip(tip(if is_staged { "Unstage this file (Space)" } else { "Stage this file (Space)" }));
        Some(checkbox.into_any_element())
    }

    /// Names the file whose diff is below, and stages it as a whole.
    pub fn render_file_header(&self, entry: &FileEntry, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let path = printable_path(&entry.change.path);
        let action = match entry.comparison {
            Comparison::IndexToWorkTree => Some("Stage file"),
            Comparison::HeadToIndex => Some("Unstage file"),
            Comparison::Commit { .. } => None,
        };
        let button = action.map(|label| {
            small_button("toggle-file", label).on_click(cx.listener(|view, _, window, cx| {
                view.app.toggle_file();
                view.after_input(window, cx);
            }))
        });
        panel_header(&palette)
            .child(change_letter(entry.change.kind, &palette))
            .child(
                div()
                    .id("file-path")
                    .flex_1()
                    .min_w_0()
                    .tooltip(tip(describe(&entry.change)))
                    .child(section_title(path)),
            )
            .children(button)
            .into_any_element()
    }
}

fn change_letter(kind: ChangeKind, palette: &Palette) -> Div {
    let color = palette.of_change(kind);
    div()
        .flex_none()
        .size(px(18.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.0))
        .bg(Palette::tinted(color))
        .text_color(color)
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(kind.letter())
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

/// How much room a few files need, so a commit with one file leaves the rest to the diff.
pub fn height_for(file_count: usize) -> f32 {
    const MOST_ROWS: usize = 5;
    (file_count.clamp(1, MOST_ROWS) + 1) as f32 * LIST_ROW + 8.0
}
