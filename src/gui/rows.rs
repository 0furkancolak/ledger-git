//! Lists of equally high rows, of which only the visible ones are built.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Div, ScrollStrategy, SharedString, Stateful, UniformListScrollHandle, div, point, px,
};
use gpui_component::ActiveTheme;

pub const ROW_HEIGHT: f32 = 24.0;
/// Laying out one enormous line would hold up the whole window.
const LONGEST_TEXT: usize = 2000;

/// The rows that are on the screen, as far as the last frame knows.
pub struct Visible {
    pub first: usize,
    pub count: usize,
}

pub fn visible(handle: &UniformListScrollHandle) -> Visible {
    let state = handle.0.borrow();
    let rows = |pixels: gpui::Pixels| (f32::from(pixels) / ROW_HEIGHT).max(0.0);
    Visible {
        first: rows(-state.base_handle.offset().y).round() as usize,
        count: rows(state.base_handle.bounds().size.height) as usize,
    }
}

/// Moves only as far as needed to show the row.
pub fn reveal(handle: &UniformListScrollHandle, row: usize) {
    let visible = visible(handle);
    if row < visible.first {
        handle.scroll_to_item_strict(row, ScrollStrategy::Top);
    } else if row >= visible.first + visible.count {
        handle.scroll_to_item_strict(row, ScrollStrategy::Bottom);
    }
}

pub fn scroll_to_start(handle: &UniformListScrollHandle) {
    let mut state = handle.0.borrow_mut();
    state.deferred_scroll_to_item = None;
    state.base_handle.set_offset(point(px(0.0), px(0.0)));
}

pub fn row(id: impl Into<gpui::ElementId>) -> Stateful<Div> {
    div().id(id).h(px(ROW_HEIGHT)).w_full().px_2().gap_2().flex().items_center().whitespace_nowrap()
}

/// Marks the selected row; more strongly in the panel that has the keyboard.
pub fn mark_selected(row: Stateful<Div>, is_selected: bool, is_focused: bool, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    match (is_selected, is_focused) {
        (true, true) => row.bg(theme.selection),
        (true, false) => row.bg(theme.accent),
        (false, _) => {
            let hover = theme.accent.opacity(0.5);
            row.hover(move |style| style.bg(hover))
        }
    }
}

pub fn shortened(text: &str) -> SharedString {
    match text.char_indices().nth(LONGEST_TEXT) {
        Some((end, _)) => format!("{}…", &text[..end]).into(),
        None => text.to_owned().into(),
    }
}

pub fn hint(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div().p_2().text_color(cx.theme().muted_foreground).child(text.into()).into_any_element()
}
