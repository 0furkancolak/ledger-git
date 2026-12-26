//! The colours and sizes of the window.

use gpui::{App, Hsla, Window, px, rgb};
use gpui_component::{ActiveTheme, Theme, ThemeMode};

use crate::git::ChangeKind;
use crate::git::diff::LineKind;
use crate::syntax::Token;

#[cfg(test)]
mod tests;

pub const TITLE_SIZE: f32 = 15.0;
pub const BODY_SIZE: f32 = 13.0;
pub const SMALL_SIZE: f32 = 12.0;
pub const RADIUS: f32 = 4.0;
/// The component library writes its text at 0.875 of this size, which gives the body size.
const LIBRARY_FONT_SIZE: f32 = BODY_SIZE / 0.875;

/// How strongly added and removed lines are tinted, and the words in them that differ.
const LINE_TINT: f32 = 0.07;
const WORD_TINT: f32 = 0.12;
/// How much of the text colour a hovered or pressed primary button takes.
const PRESSED_TINT: f32 = 0.15;
/// Where the user interface of the system is not available by name.
const LINUX_FONTS: [&str; 3] = ["Inter", "Noto Sans", "DejaVu Sans"];

const LANE_COLORS: usize = 6;

#[derive(Clone, Copy)]
pub struct Palette {
    /// The bars around the panels.
    pub window: Hsla,
    pub panel: Hsla,
    /// Below the mouse, and the selected row.
    pub hover: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    /// Focus, the primary button, added lines and data in charts.
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub error: Hsla,
    pub warning: Hsla,
    lanes: [Hsla; LANE_COLORS],
}

impl Palette {
    fn light() -> Self {
        Self {
            window: rgb(0xF6F6F6).into(),
            panel: rgb(0xFFFFFF).into(),
            hover: rgb(0xECECEC).into(),
            border: rgb(0xDCDCDC).into(),
            text: rgb(0x171717).into(),
            muted: rgb(0x525252).into(),
            accent: rgb(0x1D4FD7).into(),
            on_accent: rgb(0xFFFFFF).into(),
            error: rgb(0xB42318).into(),
            warning: rgb(0x8A5300).into(),
            lanes: [0x365B9B, 0x7F5210, 0x70449A, 0x1B6270, 0x983D31, 0x525252]
                .map(|color| rgb(color).into()),
        }
    }

    fn dark() -> Self {
        Self {
            window: rgb(0x121212).into(),
            panel: rgb(0x181818).into(),
            hover: rgb(0x242424).into(),
            border: rgb(0x2C2C2C).into(),
            text: rgb(0xEDEDED).into(),
            muted: rgb(0xA3A3A3).into(),
            accent: rgb(0x8AB0FF).into(),
            on_accent: rgb(0x121212).into(),
            error: rgb(0xFF8A80).into(),
            warning: rgb(0xE8B45A).into(),
            lanes: [0x8AA9DC, 0xD3B071, 0xB79AD6, 0x82BCC6, 0xDD9488, 0xA8A8A8]
                .map(|color| rgb(color).into()),
        }
    }

    pub fn of(cx: &App) -> Self {
        if cx.theme().is_dark() { Self::dark() } else { Self::light() }
    }

    /// Added and removed lines also have a `+` or `-`.
    pub fn of_line(&self, kind: LineKind) -> LineColors {
        let tinted = |color: Hsla| LineColors { marker: color, background: Some(color.opacity(LINE_TINT)) };
        match kind {
            LineKind::Added => tinted(self.accent),
            LineKind::Removed => tinted(self.error),
            LineKind::ConflictMarker => tinted(self.warning),
            LineKind::Hunk => LineColors { marker: self.muted, background: Some(self.window) },
            LineKind::Context | LineKind::Header | LineKind::Note => {
                LineColors { marker: self.muted, background: None }
            }
        }
    }

    /// Behind the words that differ, on top of the tint of the line.
    pub fn of_changed_words(&self, kind: LineKind) -> Hsla {
        self.of_line(kind).marker.opacity(WORD_TINT)
    }

    /// Only what needs attention has a colour.
    pub fn of_change(&self, kind: ChangeKind) -> Hsla {
        if kind == ChangeKind::Conflicted { self.error } else { self.muted }
    }

    /// Neighbouring lines of the graph are easy to tell apart.
    pub fn lane(&self, number: usize) -> Hsla {
        self.lanes[number % LANE_COLORS]
    }

    pub fn of_token(&self, token: Token) -> Hsla {
        match token {
            Token::Comment => self.muted,
            Token::Keyword => self.lane(2),
            Token::Type => self.lane(3),
            Token::Function => self.lane(0),
            Token::Text => self.lane(1),
            Token::Number => self.lane(4),
        }
    }
}

pub struct LineColors {
    pub marker: Hsla,
    pub background: Option<Hsla>,
}

pub fn follow_system(window: &mut Window, cx: &mut App) {
    Theme::sync_system_appearance(Some(window), cx);
    apply_palette(cx);
}

pub fn toggle(window: &mut Window, cx: &mut App) {
    let other = if cx.theme().is_dark() { ThemeMode::Light } else { ThemeMode::Dark };
    Theme::change(other, Some(window), cx);
    apply_palette(cx);
}

/// Gives the buttons, input fields and scrollbars of `gpui-component` the same look.
fn apply_palette(cx: &mut App) {
    let palette = Palette::of(cx);
    let font = interface_font(cx);
    Theme::update(cx, |theme| {
        if let Some(font) = font {
            theme.font_family = font.into();
        }
        theme.font_size = px(LIBRARY_FONT_SIZE);
        theme.mono_font_size = px(SMALL_SIZE);
        theme.radius = px(RADIUS);
        theme.radius_lg = px(RADIUS);
        theme.focus_ring = false;
        theme.shadow = false;

        let pressed_accent = palette.accent.blend(palette.text.opacity(PRESSED_TINT));
        let colors = &mut theme.colors;
        colors.background = palette.panel;
        colors.foreground = palette.text;
        colors.border = palette.border;
        colors.input = palette.border;
        colors.ring = palette.accent;
        colors.caret = palette.accent;
        colors.selection = palette.accent.opacity(0.3);
        colors.muted = palette.hover;
        colors.muted_foreground = palette.muted;
        colors.accent = palette.hover;
        colors.accent_foreground = palette.text;
        colors.popover = palette.panel;
        colors.popover_foreground = palette.text;
        colors.secondary_foreground = palette.text;
        colors.secondary_active = palette.hover;
        colors.button_active = palette.hover;
        colors.primary = palette.accent;
        colors.primary_foreground = palette.on_accent;
        colors.button_primary = palette.accent;
        colors.button_primary_foreground = palette.on_accent;
        colors.button_primary_hover = pressed_accent;
        colors.button_primary_active = pressed_accent;
        colors.warning = palette.warning;
        colors.danger = palette.error;
    });
}

fn interface_font(cx: &App) -> Option<&'static str> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let installed = cx.text_system().all_font_names();
    LINUX_FONTS.into_iter().find(|font| installed.iter().any(|name| name == font))
}
