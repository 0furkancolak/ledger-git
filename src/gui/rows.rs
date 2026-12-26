//! Lists of equally high rows, of which only the visible ones are built.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, Role, ScrollStrategy, SharedString, Stateful, UniformList,
    UniformListScrollHandle, div, point, px, transparent_black, uniform_list,
};
use gpui_component::scroll::ScrollableElement;

use super::theme::Palette;
use super::view::MainView;

pub const ROW_HEIGHT: f32 = 28.0;
/// Laying out one enormous line would hold up the whole window.
const LONGEST_TEXT: usize = 2000;

/// The scroll position of a list.
pub struct RowList {
    pub scroll: UniformListScrollHandle,
}

impl RowList {
    pub fn new() -> Self {
        Self { scroll: UniformListScrollHandle::new() }
    }

    /// Moves by pixels, down for a positive distance.
    pub fn scroll_by(&self, distance: f32) {
        let state = self.scroll.0.borrow();
        let offset = state.base_handle.offset();
        let furthest = -state.base_handle.max_offset().y;
        let y = (offset.y - px(distance)).max(furthest).min(px(0.0));
        state.base_handle.set_offset(point(offset.x, y));
    }

    pub fn scroll_to_start(&self) {
        let mut state = self.scroll.0.borrow_mut();
        state.deferred_scroll_to_item = None;
        state.base_handle.set_offset(point(px(0.0), px(0.0)));
    }

    /// Moves only when the row is not on the screen.
    pub fn reveal(&self, row: usize) {
        self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
    }

    pub fn height(&self) -> f32 {
        self.scroll.0.borrow().base_handle.bounds().size.height.into()
    }

    /// The rows on the screen, as they were drawn last.
    pub fn visible_rows(&self, row_count: usize) -> Range<usize> {
        let top = -f32::from(self.scroll.0.borrow().base_handle.offset().y);
        let first = (top / ROW_HEIGHT) as usize;
        let last = ((top + self.height()) / ROW_HEIGHT).ceil() as usize;
        first.min(row_count)..last.min(row_count)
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

pub fn row(id: impl Into<gpui::ElementId>, highlight: Highlight, palette: &Palette) -> Stateful<Div> {
    let hover = palette.hover;
    div()
        .id(id)
        .role(Role::ListBoxOption)
        .aria_selected(highlight != Highlight::None)
        .w_full()
        .h(px(ROW_HEIGHT))
        .px(px(12.0))
        .gap(px(8.0))
        .flex()
        .items_center()
        .border_1()
        .border_color(if highlight == Highlight::Focused { palette.accent } else { transparent_black() })
        .whitespace_nowrap()
        .cursor_pointer()
        .map(|row| match highlight {
            Highlight::None => row.hover(move |style| style.bg(hover)),
            Highlight::Selected | Highlight::Focused => row.bg(palette.hover),
        })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Highlight {
    None,
    Selected,
    /// Selected in the panel that the keys act on, while the keyboard is in use.
    Focused,
}

pub fn shortened(text: &str) -> SharedString {
    match text.char_indices().nth(LONGEST_TEXT) {
        Some((end, _)) => format!("{}…", &text[..end]).into(),
        None => text.to_owned().into(),
    }
}
