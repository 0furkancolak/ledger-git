//! Lists of equally high rows, of which only the visible ones are built.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, ScrollStrategy, SharedString, Stateful, UniformList, UniformListScrollHandle,
    div, point, px, uniform_list,
};
use gpui_component::scroll::ScrollableElement;

use super::theme::{BUTTON_RADIUS, Palette};
use super::view::MainView;

/// The height of a file or branch.
pub const LIST_ROW: f32 = 32.0;
/// Laying out one enormous line would hold up the whole window.
const LONGEST_TEXT: usize = 2000;

/// The scroll position of a list.
pub struct RowList {
    pub scroll: UniformListScrollHandle,
    row_height: f32,
}

/// The rows that are on the screen, as far as the last frame knows.
pub struct Visible {
    pub first: usize,
    pub count: usize,
}

impl RowList {
    pub fn new(row_height: f32) -> Self {
        Self { scroll: UniformListScrollHandle::new(), row_height }
    }

    pub fn visible(&self) -> Visible {
        let state = self.scroll.0.borrow();
        let rows = |pixels: gpui::Pixels| (f32::from(pixels) / self.row_height).max(0.0);
        Visible {
            first: rows(-state.base_handle.offset().y).round() as usize,
            count: rows(state.base_handle.bounds().size.height) as usize,
        }
    }

    /// Moves only as far as needed to show the row.
    pub fn reveal(&self, row: usize) {
        let visible = self.visible();
        if row < visible.first {
            self.scroll.scroll_to_item_strict(row, ScrollStrategy::Top);
        } else if row >= visible.first + visible.count {
            self.scroll.scroll_to_item_strict(row, ScrollStrategy::Bottom);
        }
    }

    pub fn scroll_to_start(&self) {
        let mut state = self.scroll.0.borrow_mut();
        state.deferred_scroll_to_item = None;
        state.base_handle.set_offset(point(px(0.0), px(0.0)));
    }

    /// Builds the rows that `render_row` returns an element for.
    pub fn list(
        &self,
        id: &'static str,
        row_count: usize,
        cx: &Context<MainView>,
        render_row: impl Fn(&MainView, usize, &Context<MainView>) -> Option<AnyElement> + 'static,
    ) -> UniformList {
        let render_rows = cx.processor(move |view, range: Range<usize>, _, cx| {
            range.filter_map(|row| render_row(view, row, cx)).collect::<Vec<_>>()
        });
        uniform_list(id, row_count, render_rows).size_full().track_scroll(&self.scroll)
    }

    /// Fills the rest of a panel with the list.
    pub fn scrollable(&self, list: UniformList) -> Div {
        div().relative().flex_1().min_h_0().child(list).vertical_scrollbar(&self.scroll)
    }
}

/// The inside of a row with rounded corners. `in_list` puts it into its list.
pub fn row(id: impl Into<gpui::ElementId>, highlight: Highlight, palette: &Palette) -> Stateful<Div> {
    let hover = palette.hover();
    div()
        .id(id)
        .size_full()
        .px_2()
        .gap_2()
        .flex()
        .items_center()
        .rounded(px(BUTTON_RADIUS))
        .whitespace_nowrap()
        .map(|row| match highlight {
            Highlight::None => row.hover(move |style| style.bg(hover)),
            Highlight::Selected => row.bg(palette.selection(false)),
            Highlight::SelectedWithKeyboard => row.bg(palette.selection(true)),
        })
}

pub fn in_list(row: Stateful<Div>) -> AnyElement {
    div().w_full().h(px(LIST_ROW)).px_2().py(px(1.0)).child(row).into_any_element()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Highlight {
    None,
    Selected,
    /// In the panel that the keys act on.
    SelectedWithKeyboard,
}

impl Highlight {
    pub fn new(is_selected: bool, has_keyboard: bool) -> Self {
        match (is_selected, has_keyboard) {
            (false, _) => Self::None,
            (true, false) => Self::Selected,
            (true, true) => Self::SelectedWithKeyboard,
        }
    }
}

pub fn shortened(text: &str) -> SharedString {
    match text.char_indices().nth(LONGEST_TEXT) {
        Some((end, _)) => format!("{}…", &text[..end]).into(),
        None => text.to_owned().into(),
    }
}
