//! The changed files, with the commit message above them or the editor for a new one below.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{AnyElement, Context, MouseButton, div, px, relative, uniform_list};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Textarea;
use gpui_component::scroll::ScrollableElement;
use gpui_component::{ActiveTheme, Disableable, Sizable};

use super::overlay::text_lines;
use super::rows::{self, mark_selected};
use super::theme;
use super::view::MainView;
use crate::app::Panel;
use crate::app::files::FileEntry;
use crate::app::history::WORKING_TREE_ROW;
use crate::git::diff::Comparison;
use crate::git::history::Commit;
use crate::text::{printable, printable_path};

const CHECKBOX_SIZE: f32 = 14.0;
const MESSAGE_HEIGHT: f32 = 96.0;
/// In a low window the file list and the button need the room more.
const LOW_MESSAGE_HEIGHT: f32 = 44.0;
const LOW_WINDOW: f32 = 560.0;

impl MainView {
    pub fn render_files(&self, window_height: f32, cx: &mut Context<Self>) -> AnyElement {
        let title = format!("Files ({})", self.app.files.entries.len());
        let is_working_tree = self.app.history.cursor.selected() == WORKING_TREE_ROW;
        let commit = self.app.history.selected_commit();
        self.panel(Panel::Files, title, cx)
            .children(commit.map(|commit| self.render_commit_details(commit, cx)))
            .child(self.render_file_list(cx))
            .when(is_working_tree, |panel| panel.child(self.render_commit_editor(window_height, cx)))
            .into_any_element()
    }

    fn render_commit_details(&self, commit: &Commit, cx: &Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let message = self.app.commit_message.as_deref().unwrap_or("Loading…");
        div()
            .id("commit-details")
            .flex_none()
            .max_h(relative(0.5))
            .overflow_y_scroll()
            .p_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().text_color(muted).truncate().child(commit.id.clone()))
            .child(div().text_color(muted).child(format!("{}, {}", printable(&commit.author), commit.date)))
            .child(div().pt_1().children(text_lines(message)))
            .into_any_element()
    }

    fn render_file_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let row_count = self.app.files.entries.len();
        let list = uniform_list(
            "files",
            row_count,
            cx.processor(|view, range: Range<usize>, _, cx| {
                let entries = &view.app.files.entries;
                let visible = range.filter_map(|row| Some((row, entries.get(row)?)));
                visible.map(|(row, entry)| view.render_file_row(row, entry, cx)).collect::<Vec<_>>()
            }),
        )
        .size_full()
        .track_scroll(&self.files_scroll);
        div()
            .relative()
            .flex_1()
            .min_h(px(rows::ROW_HEIGHT))
            .child(list)
            .vertical_scrollbar(&self.files_scroll)
            .into_any_element()
    }

    fn render_file_row(&self, row: usize, entry: &FileEntry, cx: &Context<Self>) -> AnyElement {
        let is_selected = self.app.files.cursor.selected() == row;
        let element = rows::row(row).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |view, _, window, cx| {
                view.focus_panel(Panel::Files, window, cx);
                view.app.select_file_row(row);
                view.after_input(window, cx);
            }),
        );
        let mut path = printable_path(&entry.change.path);
        if let Some(original) = &entry.change.original_path {
            path.push_str(&format!(" (from {})", printable_path(original)));
        }
        mark_selected(element, is_selected, self.app.focus == Panel::Files, cx)
            .children(self.render_checkbox(row, entry, cx))
            .child(
                div()
                    .flex_none()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(theme::change_color(entry.change.kind, cx))
                    .child(entry.change.kind.letter()),
            )
            .child(div().flex_1().min_w_0().truncate().child(path))
            .into_any_element()
    }

    /// Files of a commit have none.
    fn render_checkbox(&self, row: usize, entry: &FileEntry, cx: &Context<Self>) -> Option<AnyElement> {
        let is_staged = match entry.comparison {
            Comparison::IndexToWorkTree => false,
            Comparison::HeadToIndex => true,
            Comparison::Commit { .. } => return None,
        };
        let theme = cx.theme();
        let (background, border) = if is_staged {
            (theme.primary, theme.primary)
        } else {
            (theme.background, theme.muted_foreground)
        };
        Some(
            div()
                .id(("stage", row))
                .size(px(CHECKBOX_SIZE))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(3.0))
                .border_1()
                .border_color(border)
                .bg(background)
                .text_xs()
                .text_color(theme.primary_foreground)
                .when(is_staged, |checkbox| checkbox.child("✓"))
                .on_click(cx.listener(|view, _, window, cx| {
                    // Pressing the button has already selected the row.
                    view.app.toggle_file();
                    view.after_input(window, cx);
                }))
                .into_any_element(),
        )
    }

    fn render_commit_editor(&self, window_height: f32, cx: &Context<Self>) -> AnyElement {
        let staged_count = self.app.snapshot.tree.staged.len();
        let unit = if staged_count == 1 { "file" } else { "files" };
        let can_commit = self.app.can_commit() && !self.app.message.text().trim().is_empty();
        let is_low = window_height < LOW_WINDOW;
        let message_height = if is_low { LOW_MESSAGE_HEIGHT } else { MESSAGE_HEIGHT };
        let shortcut = if cfg!(target_os = "macos") { "⌘S" } else { "Ctrl+S" };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(Textarea::new(&self.message_input).h(px(message_height)).readonly(self.app.is_acting()))
            .child(
                Button::new("commit")
                    .primary()
                    .small()
                    .label(format!("Commit {staged_count} {unit} ({shortcut})"))
                    .disabled(!can_commit)
                    .on_click(cx.listener(|view, _, window, cx| view.commit(window, cx))),
            )
            .into_any_element()
    }
}
