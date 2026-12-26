//! What the selected commit, stash or comparison says about itself, and what can be done with it.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, px};
use gpui_component::ActiveTheme;
use gpui_component::button::ButtonVariants;

use super::commits::time_text;
use super::components::{caption, small_button, text_button, tip, title};
use super::overlay::text_lines;
use super::palette::Command;
use super::rows::shortened;
use super::theme::{Palette, SMALL_SIZE};
use super::view::{Height, MainView, Width};
use crate::git::history::Commit;
use crate::text::printable;

/// Longer messages scroll.
const BODY_HEIGHT: f32 = 60.0;

impl MainView {
    pub fn render_commit_details(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let Some(commit) = self.app.history.selected_commit() else { return details_bar(&palette) };
        let subject = shortened(&printable(&commit.subject));
        let heading = title(subject.clone()).id("commit-title").flex_1().min_w_0().tooltip(tip(subject));
        let actions = (self.room.width == Width::Wide).then(|| self.render_commit_actions(commit, cx));
        let body = self.message_body().filter(|_| self.room.height == Height::Normal);
        details_bar(&palette)
            .child(div().flex().items_center().gap(px(12.0)).child(heading).children(actions))
            .child(self.render_origin(commit, cx))
            .children(body.map(|body| {
                div()
                    .id("message-body")
                    .pt(px(4.0))
                    .max_h(px(BODY_HEIGHT))
                    .overflow_y_scroll()
                    .children(text_lines(body))
            }))
    }

    /// The message without its first line, which is the title.
    fn message_body(&self) -> Option<&str> {
        let (_, body) = self.app.commit_message.as_ref()?.split_once('\n')?;
        Some(body.trim_matches('\n')).filter(|body| !body.is_empty())
    }

    /// Who wrote it, when, and under which id.
    fn render_origin(&self, commit: &Commit, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let id = caption(commit.short_id.clone(), &palette)
            .id("commit-id")
            .flex_none()
            .font_family(cx.theme().mono_font_family.clone())
            .tooltip(tip(commit.id.clone()));
        div()
            .flex()
            .items_center()
            .gap(px(16.0))
            .child(caption(printable(&commit.author), &palette))
            .child(caption(commit.date.clone(), &palette).flex_none())
            .child(id)
    }

    fn render_commit_actions(&self, commit: &Commit, cx: &Context<Self>) -> Div {
        let id = || commit.id.clone();
        let action = |name: &'static str, label: &'static str, command| {
            small_button(name, label).on_click(run(command, cx))
        };
        div()
            .flex_none()
            .flex()
            .gap(px(4.0))
            .child(
                action("new-branch", "New branch", Command::AskBranchName { commit: id() })
                    .tooltip("Create a branch at this commit and switch to it"),
            )
            .child(
                action("new-tag", "New tag", Command::AskTagName { commit: id() })
                    .tooltip("Give this commit a name"),
            )
            .child(
                action("compare", "Compare", Command::CompareFromHere)
                    .tooltip("Show what differs between this commit and another one"),
            )
            .child(action("copy-id", "Copy id", Command::CopyId(id())))
    }

    pub fn render_stash_details(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let Some(stash) = self.pages.selected_stash(&self.app) else { return details_bar(&palette) };
        let apply = text_button("apply-stash", "Apply")
            .primary()
            .on_click(run(Command::ApplyStash(stash.id.clone()), cx));
        let text = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(title(shortened(&printable(&stash.description))))
            .child(caption(
                "Applying brings these changes back into your files and keeps the stash.",
                &palette,
            ));
        details_bar(&palette).child(div().flex().items_center().gap(px(12.0)).child(text).child(apply))
    }

    /// Two commits against each other, on a page of their own.
    pub fn render_comparison(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let sides = self.pages.compared().map(|(from, to)| {
            let mono = cx.theme().mono_font_family.clone();
            details_bar(&palette)
                .child(render_side("From", from, mono.clone(), &palette))
                .child(render_side("To", to, mono, &palette))
        });
        div()
            .flex()
            .flex_col()
            .child(self.render_back_bar("Differences between two commits", cx))
            .children(sides)
            .child(self.render_files_and_diff(cx))
    }
}

fn render_side(label: &'static str, commit: &Commit, mono: SharedString, palette: &Palette) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .h(px(20.0))
        .child(caption(label, palette).flex_none().w(px(32.0)))
        .child(caption(commit.short_id.clone(), palette).flex_none().font_family(mono))
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(shortened(&printable(&commit.subject))),
        )
        .child(caption(printable(&commit.author), palette).flex_none())
        .child(caption(time_text(commit.timestamp, &commit.date), palette).flex_none())
        .into_any_element()
}

fn details_bar(palette: &Palette) -> Div {
    div()
        .flex_none()
        .px(px(12.0))
        .py(px(8.0))
        .gap(px(4.0))
        .flex()
        .flex_col()
        .border_b_1()
        .border_color(palette.border)
        .line_height(px(SMALL_SIZE + 6.0))
}

/// Runs a command when a button is clicked.
pub fn run(
    command: Command,
    cx: &Context<MainView>,
) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static {
    cx.listener(move |view, _, window, cx| view.run_command(command.clone(), window, cx))
}
