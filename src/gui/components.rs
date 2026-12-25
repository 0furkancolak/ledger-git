//! Small parts that several panels are made of.

use std::f32::consts::TAU;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, AnyView, App, Div, FontWeight, Hsla, SharedString, Window, div, px,
    radians,
};
use gpui_component::Sizable;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::tooltip::Tooltip;

use super::icons::{self, icon};
use super::theme::{Palette, SECTION_SIZE, SMALL_SIZE, serif_font};

const BADGE_HEIGHT: f32 = 18.0;
const TURN: Duration = Duration::from_millis(1000);
/// Most git commands are done before anything shows, so the window does not flicker.
const FADE_IN: Duration = Duration::from_millis(700);

/// Shows the text after resting on an element, for example what was cut off.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let text = text.into();
    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
}

pub fn section_title(text: impl Into<SharedString>) -> Div {
    div().text_size(px(SECTION_SIZE)).font_weight(FontWeight::SEMIBOLD).truncate().child(text.into())
}

/// A heading in the serif font, as in a printed book.
pub fn heading(text: impl Into<SharedString>, size: f32, cx: &App) -> Div {
    div()
        .font_family(serif_font(cx))
        .text_size(px(size))
        .font_weight(FontWeight::SEMIBOLD)
        .truncate()
        .child(text.into())
}

pub fn small_text(text: impl Into<SharedString>, palette: &Palette) -> Div {
    div().text_size(px(SMALL_SIZE)).text_color(palette.secondary).truncate().child(text.into())
}

/// A button that shows only an icon, explained by its tooltip.
pub fn icon_button(id: &'static str, path: &'static str, tooltip: &'static str, palette: &Palette) -> Button {
    Button::new(id).ghost().icon(icon(path, 16.0, palette.secondary)).tooltip(tooltip)
}

/// A small label with an icon, so it does not depend on its colour alone.
pub fn badge(path: &'static str, text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1()
        .min_w_0()
        .h(px(BADGE_HEIGHT))
        .px(px(6.0))
        .rounded(px(BADGE_HEIGHT / 2.0))
        .bg(Palette::tinted(color))
        .text_color(color)
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .child(icon(path, 11.0, color))
        .child(div().min_w_0().truncate().child(text.into()))
}

pub fn key_label(text: impl Into<SharedString>, palette: &Palette) -> Div {
    div()
        .flex_none()
        .px(px(5.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(palette.border)
        .bg(palette.ground)
        .text_size(px(11.0))
        .text_color(palette.secondary)
        .child(text.into())
}

/// A button with an icon and a label.
pub fn labelled_button(
    id: impl Into<gpui::ElementId>,
    path: &'static str,
    label: &'static str,
    palette: &Palette,
) -> Button {
    Button::new(id).small().icon(icon(path, 14.0, palette.secondary)).label(label)
}

/// Fills a panel that has nothing to list: what is the case, and what can be done.
pub fn placeholder(
    path: &'static str,
    title: impl Into<SharedString>,
    explanation: impl Into<SharedString>,
    palette: &Palette,
) -> Div {
    centered().child(icon(path, 28.0, palette.secondary)).child(section_title(title).pt_1()).child(
        div()
            .max_w(px(320.0))
            .text_center()
            .text_size(px(SMALL_SIZE))
            .text_color(palette.secondary)
            .child(explanation.into()),
    )
}

fn centered() -> Div {
    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .p_4()
        .gap_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .overflow_hidden()
}

pub fn loading(id: &'static str, palette: &Palette) -> AnyElement {
    let content = centered().child(spinner(20.0, palette)).child(small_text("Loading…", palette));
    content
        .with_animation(id, Animation::new(FADE_IN), |content, progress| content.opacity(progress.powi(3)))
        .into_any_element()
}

pub fn spinner(size: f32, palette: &Palette) -> AnyElement {
    icon(icons::LOADING, size, palette.secondary)
        .with_animation("spinner", Animation::new(TURN).repeat(), |icon, progress| {
            icon.rotate(radians(progress * TAU))
        })
        .into_any_element()
}

pub fn small_button(id: impl Into<gpui::ElementId>, label: &'static str) -> Button {
    Button::new(id).small().label(label)
}
