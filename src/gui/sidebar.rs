//! The pages and the branches, at the side of a wide window.

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, FontWeight, SharedString, Stateful, Window, div, px};

use super::components::{segment, segments, small_button, small_text, tip};
use super::grouped::{Group, GroupedRow, GroupedRows};
use super::icons::{self, icon};
use super::rows::{self, Highlight, LIST_ROW};
use super::theme::{BUTTON_RADIUS, Palette, SMALL_SIZE};
use super::view::MainView;
use crate::app::page::Page;
use crate::git::branches::Branch;
use crate::text::printable;

const WIDTH: f32 = 220.0;

struct PageLink {
    page: Page,
    id: &'static str,
    label: &'static str,
    icon: &'static str,
}

const PAGE_LINKS: [PageLink; 2] = [
    PageLink { page: Page::Changes, id: "changes", label: "Changes", icon: icons::DIFF },
    PageLink { page: Page::History, id: "history", label: "History", icon: icons::HISTORY },
];

impl MainView {
    pub fn render_sidebar(&self, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let refs = &self.app.snapshot.refs;
        let local_count = refs.local_branches().count();
        let grouped = GroupedRows::new(local_count, refs.branches.len() - local_count);
        // Without remote branches the list ends before their title.
        let row_count =
            if grouped.item_count(Group::Second) == 0 { local_count + 1 } else { grouped.row_count() };
        let list = self.sidebar_list.list("branches", row_count, cx, move |view, row, cx| {
            Some(match grouped.row_at(row)? {
                GroupedRow::Title(Group::First) => title_row("Branches", local_count, &Palette::of(cx)),
                GroupedRow::Title(Group::Second) => {
                    title_row("Remote branches", grouped.item_count(Group::Second), &Palette::of(cx))
                }
                GroupedRow::Item(index) => {
                    view.render_branch_row(index, view.app.snapshot.refs.branches.get(index)?, cx)
                }
            })
        });
        div()
            .w(px(WIDTH))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(palette.border)
            .child(
                div()
                    .flex_none()
                    .p_2()
                    .gap(px(2.0))
                    .flex()
                    .flex_col()
                    .children(PAGE_LINKS.map(|link| self.render_page_link(&link, cx))),
            )
            .child(self.sidebar_list.scrollable(list))
            .into_any_element()
    }

    fn render_page_link(&self, link: &PageLink, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let is_open = self.pages.current() == link.page;
        let color = if is_open { palette.accent } else { palette.text };
        let hover = palette.hover();
        div()
            .id(link.id)
            .h(px(36.0))
            .px(px(10.0))
            .gap(px(10.0))
            .flex()
            .items_center()
            .rounded(px(BUTTON_RADIUS))
            .text_color(color)
            .font_weight(FontWeight::MEDIUM)
            .when(is_open, |element| element.bg(palette.selection(true)))
            .when(!is_open, |element| element.hover(move |style| style.bg(hover)))
            .child(icon(link.icon, 16.0, if is_open { palette.accent } else { palette.secondary }))
            .child(div().flex_1().child(link.label))
            .children(self.page_count(link.page).map(|count| div().text_size(px(SMALL_SIZE)).child(count)))
            .on_click(cx.listener(open_page(link.page)))
    }

    /// The same links in the toolbar, for a window without room for the sidebar.
    pub fn render_page_segments(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        segments(&palette).children(PAGE_LINKS.map(|link| {
            segment(link.id, self.pages.current() == link.page, &palette)
                .child(link.label)
                .children(self.page_count(link.page))
                .on_click(cx.listener(open_page(link.page)))
        }))
    }

    fn page_count(&self, page: Page) -> Option<SharedString> {
        let count = self.app.snapshot.tree.change_count();
        (page == Page::Changes && count > 0).then(|| count.to_string().into())
    }

    fn render_branch_row(&self, index: usize, branch: &Branch, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let group = SharedString::from(format!("branch-{index}"));
        let is_local = index < self.app.snapshot.refs.local_branches().count();
        let name = printable(&branch.name);
        let (path, color) = match (branch.is_current, is_local) {
            (true, _) => (icons::CHECK, palette.accent),
            (false, true) => (icons::BRANCH, palette.secondary),
            (false, false) => (icons::REMOTE, palette.secondary),
        };
        let switch = (is_local && !branch.is_current).then(|| {
            let branch = branch.clone();
            let button = small_button(("switch", index), "Switch").on_click(cx.listener(
                move |view, _, window, cx| {
                    view.app.switch_to(&branch);
                    view.after_input(window, cx);
                },
            ));
            // Changing `display` on hover makes gpui paint what it has not laid out, and panic.
            div()
                .absolute()
                .right_1()
                .rounded(px(BUTTON_RADIUS))
                .bg(palette.ground)
                .invisible()
                .group_hover(group.clone(), |style| style.visible())
                .child(button)
        });
        let row = rows::row(("branch", index), Highlight::None, &palette)
            .group(group)
            .relative()
            .child(icon(path, 14.0, color))
            .child(div().flex_1().min_w_0().truncate().child(name.clone()))
            .when(branch.is_current, |row| row.font_weight(FontWeight::SEMIBOLD))
            .when(!is_local, |row| row.text_color(palette.secondary))
            .children(switch)
            .tooltip(tip(if branch.is_current { format!("{name} (current branch)") } else { name }));
        rows::in_list(row)
    }
}

pub fn title_row(title: &'static str, count: usize, palette: &Palette) -> AnyElement {
    div()
        .h(px(LIST_ROW))
        .px_4()
        .pb_1()
        .gap_2()
        .flex()
        .items_end()
        .child(small_text(title, palette).font_weight(FontWeight::SEMIBOLD))
        .child(small_text(count.to_string(), palette))
        .into_any_element()
}

pub fn open_page(page: Page) -> impl Fn(&mut MainView, &ClickEvent, &mut Window, &mut Context<MainView>) {
    move |view, _, window, cx| view.open_page(page, window, cx)
}
