//! Small parts that several panels are made of.

use std::f32::consts::TAU;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, AnyView, App, Div, ElementId, FontWeight, MouseButton, Role,
    SharedString, Stateful, Window, div, px, radians, transparent_black,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::tooltip::Tooltip;

use super::icons::{self, icon};
use super::theme::{Palette, RADIUS, SMALL_SIZE, TITLE_SIZE};

/// Bars with buttons.
pub const BAR_HEIGHT: f32 = 40.0;
/// Bars above and below a panel.
pub const SMALL_BAR_HEIGHT: f32 = 28.0;
const CONTROL_HEIGHT: f32 = 28.0;
const SMALL_CONTROL_HEIGHT: f32 = 24.0;
/// For the buttons that macOS draws into the transparent title bar.
const WINDOW_BUTTONS_WIDTH: f32 = 84.0;
const TURN: Duration = Duration::from_millis(1000);
/// Most git commands are done before anything shows, so the window does not flicker.
const LOADING_DELAY: Duration = Duration::from_millis(400);

/// Shows the text after resting on an element, for example what was cut off.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let text = text.into();
    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
}

pub fn title(text: impl Into<SharedString>) -> Div {
    div().text_size(px(TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).truncate().child(text.into())
}

/// Small text that names or explains something.
pub fn caption(text: impl Into<SharedString>, palette: &Palette) -> Div {
    div().text_size(px(SMALL_SIZE)).text_color(palette.muted).truncate().child(text.into())
}

/// A quiet button. `primary` makes it the main action of a view.
pub fn text_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id).ghost().label(label).h(px(CONTROL_HEIGHT)).px(px(8.0))
}

/// A quiet button for a bar above a panel.
pub fn small_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    text_button(id, label).h(px(SMALL_CONTROL_HEIGHT)).text_size(px(SMALL_SIZE))
}

/// A button that shows only an icon, explained by its tooltip.
pub fn icon_button(id: &'static str, path: &'static str, tooltip: &'static str, palette: &Palette) -> Button {
    Button::new(id)
        .ghost()
        .icon(icon(path, 16.0, palette.text))
        .size(px(CONTROL_HEIGHT))
        .tooltip(tooltip)
        .accessibility_label(tooltip)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Chosen,
    Other,
}

/// One of several pages beside each other.
pub fn choice(id: &'static str, label: SharedString, state: Choice, palette: &Palette) -> Stateful<Div> {
    let is_chosen = state == Choice::Chosen;
    let (hover, focus) = (palette.hover, palette.accent);
    div()
        .id(id)
        .role(Role::Tab)
        .aria_label(label.clone())
        .aria_selected(is_chosen)
        .flex()
        .flex_none()
        .items_center()
        .h(px(SMALL_CONTROL_HEIGHT))
        .px(px(8.0))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(transparent_black())
        .cursor_pointer()
        .focus_visible(move |style| style.border_color(focus))
        .child(label)
        .map(|choice| match state {
            Choice::Chosen => choice.bg(palette.hover).font_weight(FontWeight::SEMIBOLD),
            Choice::Other => choice.text_color(palette.muted).hover(move |style| style.bg(hover)),
        })
}

pub fn key_label(text: impl Into<SharedString>, palette: &Palette) -> Div {
    caption(text, palette).flex_none()
}

/// The top of the window, which also moves it.
pub fn title_bar(window: &Window, palette: &Palette) -> Div {
    let has_window_buttons = cfg!(target_os = "macos") && !window.is_fullscreen();
    let left = if has_window_buttons { WINDOW_BUTTONS_WIDTH } else { 12.0 };
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.0))
        .h(px(BAR_HEIGHT))
        .pl(px(left))
        .pr(px(8.0))
        .border_b_1()
        .border_color(palette.border)
}

/// Free space in the title bar, for moving the window.
pub fn drag_area() -> Div {
    div().h_full().flex_1().min_w(px(16.0)).when(cfg!(target_os = "macos"), |area| {
        area.on_mouse_down(MouseButton::Left, |event, window, _| {
            if event.click_count > 1 {
                window.titlebar_double_click();
            } else {
                window.start_window_move();
            }
        })
    })
}

/// The line above a list or a text that says what it is.
pub fn panel_header(palette: &Palette) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(SMALL_BAR_HEIGHT))
        .px(px(12.0))
        .border_b_1()
        .border_color(palette.border)
        .bg(palette.panel)
}

/// Fills a panel that has nothing to list: what is the case, and what can be done.
pub fn placeholder(
    heading: impl Into<SharedString>,
    explanation: impl Into<SharedString>,
    palette: &Palette,
) -> Div {
    centered()
        .child(title(heading))
        .child(div().max_w(px(420.0)).text_center().text_color(palette.muted).child(explanation.into()))
}

/// A placeholder for something that did not work.
pub fn problem(heading: &'static str, reason: impl Into<SharedString>, palette: &Palette) -> Div {
    let heading = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_color(palette.error)
        .child(icon(icons::ALERT, 16.0, palette.error))
        .child(title(heading));
    centered()
        .child(heading)
        .child(div().max_w(px(420.0)).text_center().text_color(palette.muted).child(reason.into()))
}

fn centered() -> Div {
    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .p(px(16.0))
        .gap(px(8.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .overflow_hidden()
}

pub fn loading(id: &'static str, palette: &Palette) -> AnyElement {
    let line = div().flex().items_center().gap(px(8.0)).child(spinner(palette)).child("Reading…");
    centered()
        .text_color(palette.muted)
        .child(line)
        .with_animation(id, Animation::new(LOADING_DELAY), |content, progress| {
            content.opacity(if progress < 1.0 { 0.0 } else { 1.0 })
        })
        .into_any_element()
}

pub fn spinner(palette: &Palette) -> AnyElement {
    icon(icons::LOADING, 14.0, palette.muted)
        .with_animation("spinner", Animation::new(TURN).repeat(), |icon, progress| {
            icon.rotate(radians(progress * TAU))
        })
        .into_any_element()
}
