//! The window as a whole: a bar at the top, one page, and a line about the state at the bottom.

use std::path::Path;

use gpui::prelude::*;
use gpui::{ClickEvent, Context, Div, FontWeight, Role, SharedString, Stateful, Window, div, px};
use gpui_component::ActiveTheme;

use super::components::{
    Choice, SMALL_BAR_HEIGHT, caption, choice, drag_area, icon_button, key_label, panel_header, small_button,
    spinner, tip, title, title_bar,
};
use super::details::run;
use super::icons::{self, icon};
use super::keys;
use super::palette::Command;
use super::rows::shortened;
use super::theme::{BODY_SIZE, Palette, RADIUS, SMALL_SIZE};
use super::update_bar;
use super::view::{MainView, Width};
use crate::app::history::Paging;
use crate::app::page::{Direction, Page};
use crate::app::{NoticeKind, Scope};
use crate::text::{printable, printable_path};

const COMMANDS_SHORTCUT: &str = if cfg!(target_os = "macos") { "⌘K" } else { "Ctrl+K" };
/// The branch label in a repository whose HEAD is a commit.
pub const DETACHED: &str = "detached";

impl MainView {
    fn render_toolbar(&self, window: &Window, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let bar = title_bar(window, &palette);
        match self.room.width {
            Width::Wide => bar
                .child(self.render_name(&palette))
                .child(self.render_branch(cx))
                .children(self.render_pages(cx))
                .child(drag_area())
                .child(self.render_command_field(cx))
                .child(
                    icon_button("fetch", icons::FETCH, "Fetch from the remotes (F)", &palette)
                        .on_click(run(Command::Fetch, cx)),
                ),
            Width::Narrow => {
                bar.child(self.render_branch(cx)).children(self.render_pages(cx)).child(drag_area()).child(
                    icon_button("commands", icons::SEARCH, "Search or run a command", &palette)
                        .on_click(cx.listener(|view, _, window, cx| view.open_commands("", window, cx))),
                )
            }
        }
    }

    fn render_name(&self, palette: &Palette) -> Stateful<Div> {
        let root = self.app.repository_root();
        let name = printable_path(root.file_name().unwrap_or_default().as_ref());
        div()
            .id("repository")
            .min_w(px(40.0))
            .max_w(px(220.0))
            .truncate()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(palette.text)
            .child(name)
            .tooltip(tip(printable_path(root)))
    }

    fn render_branch(&self, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let (hover, focus) = (palette.hover, palette.accent);
        let is_detached = self.app.branch_label() == DETACHED;
        let (path, color, name) = match is_detached {
            true => (icons::ALERT, palette.warning, "No branch (detached)".to_owned()),
            false => (icons::BRANCH, palette.text, printable(self.app.branch_label())),
        };
        let distance = self.app.snapshot.tree.distance.as_ref();
        let counts = distance.filter(|distance| distance.ahead + distance.behind > 0);
        let explanation = match distance {
            _ if is_detached => "You are on a commit and not on a branch. New commits belong to no branch \
                 until you create one here.\nSwitch to a branch (B)"
                .to_owned(),
            Some(distance) => format!(
                "On {name}. Commits ahead of its remote branch: {}, behind: {}.\nSwitch to another branch (B)",
                distance.ahead, distance.behind
            ),
            None => format!("On {name}, which follows no remote branch.\nSwitch to another branch (B)"),
        };
        div()
            .id("current-branch")
            .flex_initial()
            .h(px(28.0))
            .px(px(8.0))
            .gap(px(4.0))
            .min_w(px(56.0))
            .max_w(px(260.0))
            .flex()
            .items_center()
            .rounded(px(RADIUS))
            .text_color(color)
            .hover(move |style| style.bg(hover))
            .focus_visible(move |style| style.border_1().border_color(focus))
            .cursor_pointer()
            .child(icon(path, 16.0, color))
            .child(div().min_w_0().truncate().child(name.clone()))
            .children(
                counts.map(|counts| {
                    caption(format!("↑{} ↓{}", counts.ahead, counts.behind), &palette).flex_none()
                }),
            )
            .role(Role::Button)
            .aria_label(format!("Branch {name}"))
            .on_click(cx.listener(|view, _, window, cx| view.open_commands("Switch to ", window, cx)))
            .tooltip(tip(explanation))
    }

    fn render_pages(&self, cx: &Context<Self>) -> [Stateful<Div>; 4] {
        let palette = Palette::of(cx);
        let page = |id, name: &str, count: usize, key: char, page: Page| {
            let label = if count == 0 { name.to_owned() } else { format!("{name} {count}") };
            let is_open = match self.pages.current() {
                // These are opened from the history and lead back to it.
                Page::Compare | Page::Blame => page == Page::History,
                current => page == current,
            };
            let state = if is_open { Choice::Chosen } else { Choice::Other };
            choice(id, SharedString::from(label), state, &palette)
                .on_click(run(Command::Open(page), cx))
                .tooltip(tip(format!("{name} ({key})")))
        };
        let snapshot = &self.app.snapshot;
        [
            page("page-changes", "Changes", snapshot.tree.change_count(), '1', Page::Changes),
            page("page-history", "History", 0, '2', Page::History),
            page("page-stashes", "Stashes", snapshot.stashes.len(), '3', Page::Stashes),
            page("page-statistics", "Statistics", 0, '4', Page::Statistics),
        ]
    }

    /// Looks like a field, and opens the list of commands.
    fn render_command_field(&self, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let accent = palette.accent;
        div()
            .id("command-field")
            .flex_none()
            .w(px(260.0))
            .h(px(24.0))
            .px(px(8.0))
            .gap(px(8.0))
            .flex()
            .items_center()
            .rounded(px(RADIUS))
            .border_1()
            .border_color(palette.border)
            .bg(palette.panel)
            .hover(move |style| style.border_color(accent))
            .cursor_pointer()
            .child(icon(icons::SEARCH, 14.0, palette.muted))
            .child(caption("Search or run a command", &palette).flex_1())
            .child(key_label(COMMANDS_SHORTCUT, &palette))
            .role(Role::Button)
            .aria_label("Search or run a command")
            .on_click(cx.listener(|view, _, window, cx| view.open_commands("", window, cx)))
    }

    /// The way back from a page that was opened out of the history.
    pub fn render_back_bar(&self, heading: impl Into<SharedString>, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let back = icon_button("back", icons::BACK, "Back to the history (Esc)", &palette);
        panel_header(&palette)
            .h(px(36.0))
            .pl(px(4.0))
            .child(back.on_click(run(Command::Open(Page::History), cx)))
            .child(title(heading))
    }

    fn render_page(&self, cx: &Context<Self>) -> Div {
        let page = match self.pages.current() {
            Page::Changes => self.render_changes(cx),
            Page::History => self.render_history(cx),
            Page::Stashes => self.render_stashes(cx),
            Page::Compare => self.render_comparison(cx),
            Page::Blame => self.render_blame(cx),
            Page::Statistics => self.render_statistics(cx),
        };
        let panel = Palette::of(cx).panel;
        div().flex_1().min_h_0().w_full().bg(panel).child(page.size_full())
    }

    fn render_status_bar(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let path = short_path(self.app.repository_root());
        let path = div()
            .flex_initial()
            .min_w_0()
            .truncate()
            .font_family(cx.theme().mono_font_family.clone())
            .child(path);
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .h(px(SMALL_BAR_HEIGHT))
            .px(px(12.0))
            .border_t_1()
            .border_color(palette.border)
            .text_size(px(SMALL_SIZE))
            .text_color(palette.muted)
            .child(path)
            .child(self.render_notice(cx).unwrap_or_else(|| div().flex_none().child(self.summary())))
    }

    /// Where the listed commits come from.
    fn summary(&self) -> String {
        let count = self.app.history.commits.len();
        let commits = match (self.app.history.paging, count) {
            (Paging::AllLoaded, 1) => "1 commit".to_owned(),
            (Paging::AllLoaded, _) => format!("{count} commits"),
            _ => format!("the latest {count} commits"),
        };
        match self.app.scope {
            Scope::AllBranches => format!("All branches, {commits}"),
            Scope::CurrentBranch => format!("Current branch, {commits}"),
        }
    }

    /// What is going on or was just done, until it is not news any more.
    fn render_notice(&self, cx: &Context<Self>) -> Option<Div> {
        let palette = Palette::of(cx);
        let is_acting = self.app.is_acting();
        if !is_acting && !self.is_notice_visible() {
            return None;
        }
        let is_problem = self.app.notice_kind == NoticeKind::Problem;
        let mark = match (is_acting, is_problem) {
            (true, _) => Some(spinner(&palette)),
            (false, true) => Some(icon(icons::ALERT, 14.0, palette.error).into_any_element()),
            (false, false) => None,
        };
        let text = if self.app.notice.is_empty() { "Working…" } else { &self.app.notice };
        let cancel = is_acting.then(|| {
            small_button("cancel", "Cancel (Esc)").on_click(cx.listener(
                |view, _: &ClickEvent, window, cx| {
                    view.app.cancel();
                    view.after_input(window, cx);
                },
            ))
        });
        let color = if is_problem && !is_acting { palette.error } else { palette.text };
        let text = shortened(&printable(text));
        let notice = div().id("notice").min_w_0().truncate().child(text.clone()).tooltip(tip(text));
        Some(
            div()
                .flex_initial()
                .min_w(px(120.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_color(color)
                .children(mark)
                .child(notice)
                .children(cancel),
        )
    }
}

/// With `~` in place of the home directory.
fn short_path(path: &Path) -> String {
    let below_home = std::env::home_dir().and_then(|home| path.strip_prefix(home).ok());
    below_home.map_or_else(|| printable_path(path), |rest| printable_path(&Path::new("~").join(rest)))
}

/// The colours for the bar about updates.
pub fn update_look(cx: &gpui::App) -> update_bar::Look {
    let palette = Palette::of(cx);
    update_bar::Look {
        background: palette.window,
        border: palette.border,
        text: palette.text,
        accent: palette.accent,
        accent_text: palette.on_accent,
        hover: palette.hover,
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.fit_into(window);
        let look = update_look(cx);
        self.updates.update(cx, |bar, _| bar.set_look(look));
        let palette = Palette::of(cx);
        div()
            .id("main")
            .key_context(keys::CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|view, _: &keys::NextPanel, window, cx| {
                view.move_focus(Direction::Next, window, cx);
            }))
            .on_action(cx.listener(|view, _: &keys::PreviousPanel, window, cx| {
                view.move_focus(Direction::Previous, window, cx);
            }))
            .on_action(cx.listener(|view, _: &keys::Leave, window, cx| view.leave(window, cx)))
            .on_action(cx.listener(|view, _: &keys::Commit, window, cx| view.commit(window, cx)))
            .on_action(cx.listener(|view, _: &keys::Copy, window, cx| view.copy(window, cx)))
            .on_action(cx.listener(|view, _: &keys::Commands, window, cx| {
                view.close_overlay(window, cx);
                view.open_commands("", window, cx);
            }))
            .on_action(cx.listener(|view, keys::Run(command): &keys::Run, window, cx| {
                view.close_overlay(window, cx);
                view.run_command(command.clone(), window, cx);
            }))
            .on_action(cx.listener(|view, _: &keys::NextEntry, _, cx| view.select_next_entry(cx)))
            .on_action(cx.listener(|view, _: &keys::PreviousEntry, _, cx| view.select_previous_entry(cx)))
            .on_key_down(cx.listener(Self::on_key_down))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(palette.window)
            .text_color(palette.text)
            .text_size(px(BODY_SIZE))
            .child(self.render_toolbar(window, cx))
            .child(self.render_page(cx))
            .child(self.updates.clone())
            .child(self.render_status_bar(cx))
            .children(self.render_overlay(cx))
            .children(self.render_palette(cx))
    }
}
