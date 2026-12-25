//! Authors as small circles with their initials.

use gpui::prelude::*;
use gpui::{Div, FontWeight, Hsla, div, px};

use super::theme::Palette;
use crate::text::printable;

#[cfg(test)]
mod tests;

const MOST_INITIALS: usize = 2;

/// The first letters of the first and the last name.
pub fn initials(name: &str) -> String {
    let words: Vec<&str> =
        name.split(|c: char| c.is_whitespace() || c == '.').filter(|w| !w.is_empty()).collect();
    let chosen = match words.as_slice() {
        [first, .., last] => vec![*first, *last],
        words => words.to_vec(),
    };
    let letters = chosen.iter().filter_map(|word| word.chars().find(|c| c.is_alphanumeric()));
    letters.flat_map(char::to_uppercase).take(MOST_INITIALS).collect()
}

/// The same person has the same colour everywhere.
fn ink_number(name: &str) -> usize {
    name.bytes().fold(7, |sum: usize, byte| sum.wrapping_mul(31).wrapping_add(byte.into()))
}

pub fn author_color(name: &str, palette: &Palette) -> Hsla {
    palette.ink(ink_number(name))
}

/// `ring` is the colour of the branch, or that of the author where there is no branch.
pub fn avatar(name: &str, size: f32, ring: Option<Hsla>, palette: &Palette) -> Div {
    let color = author_color(name, palette);
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .border_2()
        .border_color(ring.unwrap_or(color))
        // Hides the band behind it.
        .bg(palette.surface.blend(Palette::tinted(color)))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(size * 0.38))
        .line_height(px(size * 0.5))
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .child(printable(&initials(name)))
}
