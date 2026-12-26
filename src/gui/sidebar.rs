//! The branches and tags beside the commits. A click shows the latest commit of one.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, div, px};

use super::components::{caption, tip};
use super::details::run;
use super::icons::{self, icon};
use super::palette::Command;
use super::rows::{self, Highlight, ROW_HEIGHT, shortened};
use super::theme::Palette;
use super::view::MainView;
use crate::git::branches::{BranchKind, Refs};
use crate::text::printable;

#[cfg(test)]
mod tests;

const WIDTH: f32 = 208.0;

/// Numbers are positions in the lists of branches and tags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RefRow {
    Title(&'static str),
    Branch(usize),
    Tag(usize),
}

/// A group without anything in it has no title either.
fn ref_rows(refs: &Refs) -> Vec<RefRow> {
    let branches_of = |kind: BranchKind| {
        let branches = refs.branches.iter().enumerate();
        branches.filter(move |(_, branch)| branch.kind == kind).map(|(index, _)| RefRow::Branch(index))
    };
    let groups = [
        ("Branches", branches_of(BranchKind::Local).collect::<Vec<_>>()),
        ("Remote branches", branches_of(BranchKind::Remote).collect()),
        ("Tags", (0..refs.tags.len()).map(RefRow::Tag).collect()),
    ];
    let used = groups.into_iter().filter(|(_, rows)| !rows.is_empty());
    used.flat_map(|(title, rows)| [vec![RefRow::Title(title)], rows].concat()).collect()
}

impl MainView {
    pub fn has_refs(&self) -> bool {
        let refs = &self.app.snapshot.refs;
        !refs.branches.is_empty() || !refs.tags.is_empty()
    }

    pub fn render_sidebar(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let rows = ref_rows(&self.app.snapshot.refs);
        let list = self
            .lists
            .refs
            .list("refs", rows.len(), cx, move |view, row, cx| view.render_ref(row, *rows.get(row)?, cx));
        div()
            .flex_none()
            .w(px(WIDTH))
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(palette.border)
            .child(self.lists.refs.scrollable(list))
    }

    fn render_ref(&self, row: usize, item: RefRow, cx: &Context<Self>) -> Option<AnyElement> {
        let palette = Palette::of(cx);
        let refs = &self.app.snapshot.refs;
        let (path, name, commit, is_current) = match item {
            RefRow::Title(title) => return Some(render_title(title, &palette)),
            RefRow::Branch(index) => {
                let branch = refs.branches.get(index)?;
                let path = match (branch.is_current, branch.kind) {
                    (true, _) => icons::CHECK,
                    (false, BranchKind::Local) => icons::BRANCH,
                    (false, BranchKind::Remote) => icons::REMOTE,
                };
                (path, &branch.name, &branch.tip, branch.is_current)
            }
            RefRow::Tag(index) => {
                let tag = refs.tags.get(index)?;
                (icons::TAG, &tag.name, &tag.target, false)
            }
        };
        let name = printable(name);
        let explanation = match is_current {
            true => format!("{name}, the current branch.\nClick to show its latest commit"),
            false => format!("{name}\nClick to show its latest commit"),
        };
        let row = rows::row(("ref", row), Highlight::None, &palette)
            .child(icon(path, 14.0, if is_current { palette.text } else { palette.muted }))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(is_current, |name| name.font_weight(FontWeight::SEMIBOLD))
                    .child(shortened(&name)),
            )
            .aria_label(explanation.clone())
            .tooltip(tip(explanation))
            .on_click(run(Command::ShowCommit(commit.clone()), cx));
        Some(row.into_any_element())
    }
}

fn render_title(title: &'static str, palette: &Palette) -> AnyElement {
    let title = caption(title, palette);
    div().h(px(ROW_HEIGHT)).px(px(13.0)).flex().items_center().child(title).into_any_element()
}
