//! The window as a whole: a slim strip at the top, and one page below it.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, Stateful, Window, div, list, px};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::scroll::ScrollableElement;
use gpui_component::{ActiveTheme, Sizable};

use super::components::{heading, icon_button, key_label, loading, placeholder, small_text, spinner, tip};
use super::details::run;
use super::icons::{self, icon};
use super::keys;
use super::palette::Command;
use super::rows::shortened;
use super::sheet::Item;
use super::theme::{BODY_SIZE, BUTTON_RADIUS, Palette, SMALL_SIZE, TITLE_SIZE};
use super::view::{Height, MainView, Width};
use crate::app::NoticeKind;
use crate::app::history::Paging;
use crate::app::page::{Direction, Page};
use crate::text::{printable, printable_path};

const STRIP_HEIGHT: f32 = 56.0;
const COMMANDS_SHORTCUT: &str = if cfg!(target_os = "macos") { "⌘K" } else { "Ctrl+K" };

impl MainView {
    /// The scrolling list of a page, of which only the visible items are built.
    pub fn render_sheet(&self, cx: &Context<Self>) -> Div {
        let state = self.sheet().state.clone();
        let render_item = cx.processor(|view: &mut Self, index: usize, _, cx| {
            // The list may still ask for an item that is gone.
            let item = view.sheet().items.get(index).copied();
            // Every item starts as wide as the list, whatever is in it.
            div().w_full().children(item.map(|item| view.render_item(item, cx))).into_any_element()
        });
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(list(state.clone(), render_item).size_full())
            .vertical_scrollbar(&state)
    }

    fn render_item(&self, item: Item, cx: &Context<Self>) -> AnyElement {
        match item {
            Item::Uncommitted => self.render_uncommitted_row(cx),
            Item::Day { day, first_commit } => self.render_day(day, first_commit, cx),
            Item::Commit(index) => self.render_commit_row(index, cx),
            Item::Stash(index) => self.render_stash_row(index, cx),
            Item::Details => self.render_details(cx),
            Item::GroupTitle(group) => self.render_group_title(group, cx),
            Item::File(index) => self.render_file_row(index, cx),
            Item::Waiting => self.render_waiting(cx),
            Item::NoFiles => self.render_no_files(cx),
            Item::Note => self.render_note(cx),
            Item::Line(index) => self.render_line(index, cx),
            Item::Pair { old, new } => self.render_pair(old, new, cx),
            Item::FileEnd => self.render_file_end(cx),
            Item::SheetEnd(commit) => self.render_sheet_end(commit, cx),
            Item::MoreCommits => self.render_more_commits(cx),
            // The notice may cover the lower edge.
            Item::PageEnd => div().h(px(64.0)).into_any_element(),
        }
    }

    fn render_strip(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let is_wide = self.width == Width::Wide;
        // The branch says nothing about the other pages, whose titles need the room more.
        let needs_branch = is_wide || matches!(self.pages.current(), Page::History | Page::Changes);
        div()
            .flex_none()
            .h(px(STRIP_HEIGHT))
            .px_4()
            .gap_3()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(palette.border)
            .child(self.render_place(cx))
            .children(needs_branch.then(|| self.render_branch(cx)))
            .child(div().flex_1())
            .child(self.render_command_field(cx))
            .children(self.render_draft_button(cx))
            .when(is_wide, |strip| strip.child(self.render_strip_buttons(cx)))
    }

    /// The name of the repository, or of the page and the way back from it.
    fn render_place(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let root = self.app.repository_root();
        let place = div().min_w_0().flex().items_center().gap_2();
        let title = match self.pages.current() {
            Page::History => {
                let name = printable_path(root.file_name().unwrap_or_default().as_ref());
                let name = heading(name, TITLE_SIZE, cx).id("repository").tooltip(tip(printable_path(root)));
                return place.child(name);
            }
            Page::Changes => "Draft".to_owned(),
            Page::Stashes => "Stashes".to_owned(),
            Page::Compare => "Compare".to_owned(),
            Page::Statistics => "Statistics".to_owned(),
            Page::Blame => {
                let target = self.app.reports.blame_target.as_ref();
                target.map(|target| printable_path(&target.path)).unwrap_or_default()
            }
        };
        let back = icon_button("back", icons::BACK, "Back to the timeline (Esc)", &palette)
            .on_click(run(Command::Open(Page::History), cx));
        let title_text = heading(title.clone(), TITLE_SIZE, cx).id("page-title").tooltip(tip(title));
        place.child(back).child(title_text)
    }

    fn render_branch(&self, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let name = printable(self.app.branch_label());
        let distance = self.app.snapshot.tree.distance.as_ref();
        let counts = distance.filter(|distance| distance.ahead + distance.behind > 0);
        let explanation = match distance {
            Some(distance) => format!(
                "On {name}. Commits ahead of its remote branch: {}, behind: {}.\nSwitch to another branch (B)",
                distance.ahead, distance.behind
            ),
            None => format!("On {name}, which follows no remote branch.\nSwitch to another branch (B)"),
        };
        let hover = palette.hover();
        div()
            .id("current-branch")
            .flex_initial()
            .h(px(28.0))
            .px_3()
            .gap_2()
            .min_w(px(64.0))
            .max_w(px(260.0))
            .flex()
            .items_center()
            .rounded_full()
            .border_1()
            .border_color(palette.border)
            .bg(palette.surface)
            .hover(move |style| style.bg(hover))
            .cursor_pointer()
            .child(icon(icons::BRANCH, 14.0, palette.accent))
            .child(div().min_w_0().truncate().child(name))
            .children(counts.map(|counts| {
                small_text(format!("↑{} ↓{}", counts.ahead, counts.behind), &palette).flex_none()
            }))
            .on_click(cx.listener(|view, _, window, cx| view.open_commands("Switch to ", window, cx)))
            .tooltip(tip(explanation))
    }

    /// Looks like a field, and opens the command palette.
    fn render_command_field(&self, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let accent = palette.accent;
        let is_wide = self.width == Width::Wide;
        div()
            .id("command-field")
            .flex_none()
            .h(px(32.0))
            .px_3()
            .gap_2()
            .when(is_wide, |field| field.w(px(260.0)))
            .flex()
            .items_center()
            .rounded(px(BUTTON_RADIUS))
            .border_1()
            .border_color(palette.border)
            .bg(palette.surface)
            .hover(move |style| style.border_color(accent))
            .cursor_pointer()
            .child(icon(icons::SEARCH, 14.0, palette.secondary))
            .when(is_wide, |field| field.child(small_text("Search or run a command", &palette).flex_1()))
            .child(key_label(COMMANDS_SHORTCUT, &palette))
            .on_click(cx.listener(|view, _, window, cx| view.open_commands("", window, cx)))
    }

    fn render_draft_button(&self, cx: &Context<Self>) -> Option<Button> {
        if self.pages.current() == Page::Changes {
            return None;
        }
        let count = self.app.snapshot.tree.change_count();
        let label = if count == 0 { "Draft".to_owned() } else { format!("Draft ({count})") };
        let palette = Palette::of(cx);
        let color = if count == 0 { palette.secondary } else { palette.on_accent };
        let button = Button::new("draft")
            .icon(icon(icons::DRAFT, 14.0, color))
            .label(label)
            .tooltip("Write the next commit (C)")
            .on_click(run(Command::Open(Page::Changes), cx));
        Some(if count == 0 { button } else { button.primary() })
    }

    fn render_strip_buttons(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let theme_icon = if cx.theme().is_dark() { icons::LIGHT } else { icons::DARK };
        div()
            .flex_none()
            .flex()
            .gap_1()
            .child(
                icon_button("fetch", icons::FETCH, "Fetch from the remotes (F)", &palette)
                    .on_click(run(Command::Fetch, cx)),
            )
            .child(
                icon_button("theme", theme_icon, "Light or dark (T)", &palette)
                    .on_click(run(Command::ToggleTheme, cx)),
            )
    }

    fn render_history_page(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let page = div()
            .size_full()
            .flex()
            .flex_col()
            .children(self.render_filter_strip(cx))
            .children(self.render_comparison_strip(cx));
        let history = &self.app.history;
        if !history.commits.is_empty() {
            return page.child(self.render_sheet(cx));
        }
        if history.paging != Paging::AllLoaded {
            return page.child(loading("history-loading", &palette));
        }
        if self.app.query().is_some() {
            let explanation = "Try other words, or a filter such as author:, since: or file:.";
            return page.child(placeholder(icons::NOT_FOUND, "No commit matches", explanation, &palette));
        }
        let explanation = "The timeline starts with the first commit. Write it in the draft.";
        page.child(placeholder(icons::HISTORY, "An empty book", explanation, &palette))
    }

    fn render_page(&self, height: Height, cx: &Context<Self>) -> Div {
        let page = match self.pages.current() {
            Page::Changes => self.render_draft(height, cx),
            Page::History => self.render_history_page(cx),
            Page::Stashes => self.render_stashes(cx),
            Page::Compare => div().size_full().flex().flex_col().child(self.render_sheet(cx)),
            Page::Blame => self.render_blame(cx),
            Page::Statistics => self.render_statistics(cx),
        };
        div().relative().flex_1().min_h_0().child(page).children(self.render_notice(cx))
    }

    /// What is going on or was just done, above the page until it is not news any more.
    fn render_notice(&self, cx: &Context<Self>) -> Option<Div> {
        let palette = Palette::of(cx);
        let is_acting = self.app.is_acting();
        if !is_acting && !self.is_notice_visible() {
            return None;
        }
        let (mark, color) = if self.app.is_busy() {
            (spinner(14.0, &palette), palette.border)
        } else if self.app.notice_kind == NoticeKind::Problem {
            (icon(icons::ALERT, 14.0, palette.error).into_any_element(), palette.error)
        } else {
            (icon(icons::INFO, 14.0, palette.accent).into_any_element(), palette.border)
        };
        let text = if self.app.notice.is_empty() { "Working…" } else { &self.app.notice };
        let cancel = is_acting.then(|| {
            Button::new("cancel").ghost().xsmall().label("Cancel (Esc)").on_click(cx.listener(
                |view, _, window, cx| {
                    view.app.cancel();
                    view.after_input(window, cx);
                },
            ))
        });
        let pill = div()
            .occlude()
            .max_w(px(520.0))
            .min_h(px(36.0))
            .px_4()
            .gap_2()
            .flex()
            .items_center()
            .rounded_full()
            .border_1()
            .border_color(color)
            .bg(palette.surface)
            .shadow_md()
            .text_size(px(SMALL_SIZE))
            .child(mark)
            .child(div().min_w_0().truncate().child(shortened(&printable(text))))
            .children(cancel);
        Some(div().absolute().bottom_4().left_4().right_4().flex().justify_center().child(pill))
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        self.set_width(Width::of(viewport.width));
        self.measure_graph();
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
            .on_action(cx.listener(|view, _: &keys::Search, window, cx| {
                view.close_overlay(window, cx);
                view.open_search(window, cx);
            }))
            .on_action(cx.listener(|view, _: &keys::Commands, window, cx| {
                view.close_overlay(window, cx);
                view.open_commands("", window, cx);
            }))
            .on_action(cx.listener(|view, _: &keys::NextEntry, _, cx| view.select_next_entry(cx)))
            .on_action(cx.listener(|view, _: &keys::PreviousEntry, _, cx| view.select_previous_entry(cx)))
            .on_key_down(cx.listener(Self::on_key_down))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(palette.ground)
            .text_color(palette.text)
            .text_size(px(BODY_SIZE))
            .child(self.render_strip(cx))
            .child(self.render_page(Height::of(viewport.height), cx))
            .children(self.render_overlay(cx))
            .children(self.render_palette(cx))
    }
}
