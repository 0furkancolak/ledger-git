//! What an opened commit, stash or comparison says about itself, and what can be done with it.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, div, px};
use gpui_component::ActiveTheme;
use gpui_component::button::{Button, ButtonVariants};

use super::components::{labelled_button, small_text, tip};
use super::icons::{self, icon};
use super::overlay::text_lines;
use super::palette::Command;
use super::people::avatar;
use super::theme::{Palette, SMALL_SIZE};
use super::timeline::time_text;
use super::view::MainView;
use crate::app::page::Page;
use crate::git::history::Commit;
use crate::text::printable;

const ALL_LABELS: usize = 20;

impl MainView {
    pub fn render_details(&self, cx: &Context<Self>) -> AnyElement {
        match self.pages.current() {
            Page::Stashes => self.render_stash_details(cx),
            Page::Compare => self.render_comparison_header(cx),
            _ => match self.app.history.selected_commit() {
                Some(commit) => self.render_commit_details(commit, cx),
                None => div().into_any_element(),
            },
        }
    }

    fn render_commit_details(&self, commit: &Commit, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        details_card(&palette)
            .children(self.message_body().map(|body| div().max_w(px(760.0)).children(text_lines(body))))
            .child(self.render_origin(commit, cx))
            .child(self.render_commit_actions(commit, cx))
            .into_any_element()
    }

    /// The message without its first line, which is in the row above.
    fn message_body(&self) -> Option<&str> {
        let (_, body) = self.app.commit_message.as_ref()?.split_once('\n')?;
        Some(body.trim_matches('\n')).filter(|body| !body.is_empty())
    }

    /// Who wrote it, when, under which id, and what points to it.
    fn render_origin(&self, commit: &Commit, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let mono = cx.theme().mono_font_family.clone();
        let fact = |path, text: String| {
            let mark = icon(path, 12.0, palette.secondary);
            div().flex().items_center().gap_1().min_w_0().child(mark).child(small_text(text, &palette))
        };
        let changed = match (self.app.are_files_known, self.app.files.entries.len()) {
            (false, _) => "Reading…".to_owned(),
            (true, 1) => "1 file changed".to_owned(),
            (true, count) => format!("{count} files changed"),
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_4()
            .gap_y_1()
            .text_size(px(SMALL_SIZE))
            .child(fact(icons::USER, printable(&commit.author)))
            .child(fact(icons::CLOCK, commit.date.clone()))
            .child(
                div()
                    .id("commit-id")
                    .tooltip(tip(commit.id.clone()))
                    .child(fact(icons::COMMIT, commit.short_id.clone()).font_family(mono)),
            )
            .child(fact(icons::FILE, changed))
            .children(self.render_ref_labels(commit, ALL_LABELS, &palette))
    }

    fn render_commit_actions(&self, commit: &Commit, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let id = || commit.id.clone();
        let action = |name, path, label, command| {
            labelled_button(name, path, label, &palette).on_click(run(command, cx))
        };
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(action("new-branch", icons::NEW_BRANCH, "Branch", Command::AskBranchName { commit: id() }))
            .child(action("new-tag", icons::TAG, "Tag", Command::AskTagName { commit: id() }))
            .child(action("compare", icons::COMPARE, "Compare", Command::CompareFromHere))
            .child(action("copy-id", icons::COPY, "Copy id", Command::CopyId(id())))
    }

    fn render_stash_details(&self, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let Some(stash) = self.pages.selected_stash(&self.app) else { return div().into_any_element() };
        let apply = Button::new("apply-stash")
            .primary()
            .label("Apply")
            .on_click(run(Command::ApplyStash(stash.id.clone()), cx));
        details_card(&palette)
            .flex_row()
            .items_center()
            .child(
                small_text("Applying brings these changes back and keeps the stash.", &palette)
                    .flex_1()
                    .whitespace_normal(),
            )
            .child(apply)
            .into_any_element()
    }

    fn render_comparison_header(&self, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let Some((from, to)) = self.pages.compared() else { return div().into_any_element() };
        let side = |label: &'static str, commit: &Commit| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap_3()
                .child(avatar(&commit.author, 32.0, None, &palette))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(small_text(label, &palette))
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .child(printable(&commit.subject)),
                        )
                        .child(small_text(
                            format!("{}, {}", commit.short_id, time_text(commit.timestamp, &commit.date)),
                            &palette,
                        )),
                )
        };
        div()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .child(div().flex().gap_4().child(side("From", from)).child(side("To", to)))
            .into_any_element()
    }
}

/// The opened part of the timeline is like a sheet laid into the book.
fn details_card(palette: &Palette) -> Div {
    div()
        .mx_4()
        .mb_2()
        .p_4()
        .gap_3()
        .flex()
        .flex_col()
        .rounded_b(px(super::theme::CARD_RADIUS))
        .bg(palette.surface)
        .border_1()
        .border_color(palette.border)
}

/// Runs a command when a button is clicked.
pub fn run(
    command: Command,
    cx: &Context<MainView>,
) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static {
    cx.listener(move |view, _, window, cx| view.run_command(command.clone(), window, cx))
}
