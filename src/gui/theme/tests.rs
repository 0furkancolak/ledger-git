use gpui::Rgba;

use super::*;

/// The least that is comfortable to read, by the guidelines for accessible web pages.
const READABLE: f32 = 4.5;
const TOKENS: [Token; 6] =
    [Token::Comment, Token::Text, Token::Number, Token::Keyword, Token::Type, Token::Function];

fn luminance(color: Hsla) -> f32 {
    let linear = |part: f32| if part <= 0.03928 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) };
    let color = Rgba::from(color);
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

#[track_caller]
fn assert_readable(text: Hsla, behind: Hsla) {
    let (text_light, behind_light) = (luminance(text), luminance(behind));
    let contrast = (text_light.max(behind_light) + 0.05) / (text_light.min(behind_light) + 0.05);
    assert!(contrast >= READABLE, "{:?} on {:?}: {contrast}", Rgba::from(text), Rgba::from(behind));
}

#[test]
fn text_is_readable_on_every_surface() {
    for palette in [Palette::light(), Palette::dark()] {
        for behind in [palette.window, palette.panel, palette.hover] {
            for text in [palette.text, palette.muted, palette.accent, palette.error, palette.warning] {
                assert_readable(text, behind);
            }
        }
        assert_readable(palette.on_accent, palette.accent);
    }
}

#[test]
fn code_is_readable_on_changed_lines_and_words() {
    for palette in [Palette::light(), Palette::dark()] {
        for kind in [LineKind::Added, LineKind::Removed, LineKind::ConflictMarker] {
            let line = palette.panel.blend(palette.of_line(kind).background.unwrap());
            let words = line.blend(palette.of_changed_words(kind));
            for behind in [palette.panel, line, words] {
                TOKENS.iter().for_each(|token| assert_readable(palette.of_token(*token), behind));
                assert_readable(palette.text, behind);
                assert_readable(palette.of_line(kind).marker, behind);
            }
        }
    }
}
