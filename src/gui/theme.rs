//! The colours, fonts and sizes of the window: ink on warm paper, or by lamplight.

use gpui::{App, Global, Hsla, SharedString, Window, px, rgb};
use gpui_component::{ActiveTheme, Theme, ThemeMode};

use crate::git::ChangeKind;
use crate::git::diff::LineKind;
use crate::syntax::Token;

pub const TITLE_SIZE: f32 = 20.0;
pub const SECTION_SIZE: f32 = 14.0;
pub const BODY_SIZE: f32 = 13.0;
pub const SMALL_SIZE: f32 = 12.0;
pub const BUTTON_RADIUS: f32 = 6.0;
pub const CARD_RADIUS: f32 = 10.0;

/// How strongly changed lines, badges and selected rows are tinted.
const TINT: f32 = 0.12;
const WEAK_TINT: f32 = 0.07;
/// Where the user interface of the system is not available by name.
const LINUX_FONTS: [&str; 3] = ["Inter", "Noto Sans", "DejaVu Sans"];
/// For headings, as in a printed book. The first two come with macOS.
const SERIF_FONTS: [&str; 6] =
    ["Iowan Old Style", "Georgia", "Noto Serif", "Source Serif 4", "DejaVu Serif", "Liberation Serif"];

#[derive(Clone, Copy)]
pub struct Palette {
    /// Behind the panels.
    pub ground: Hsla,
    pub surface: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub secondary: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub error: Hsla,
    is_dark: bool,
}

impl Palette {
    fn light() -> Self {
        Self {
            ground: rgb(0xF3ECDD).into(),
            surface: rgb(0xFCF8EF).into(),
            border: rgb(0xE2D7C1).into(),
            text: rgb(0x2A241C).into(),
            secondary: rgb(0x766A58).into(),
            accent: rgb(0xB45309).into(),
            on_accent: rgb(0xFFFBF2).into(),
            success: rgb(0x4B7A24).into(),
            warning: rgb(0xA16207).into(),
            error: rgb(0xB5382B).into(),
            is_dark: false,
        }
    }

    fn dark() -> Self {
        Self {
            ground: rgb(0x191511).into(),
            surface: rgb(0x221D18).into(),
            border: rgb(0x3B332A).into(),
            text: rgb(0xEDE3D3).into(),
            secondary: rgb(0xAA9D89).into(),
            accent: rgb(0xF0A63A).into(),
            on_accent: rgb(0x221D18).into(),
            success: rgb(0xA3C76D).into(),
            warning: rgb(0xE3C15B).into(),
            error: rgb(0xE98A78).into(),
            is_dark: true,
        }
    }

    pub fn of(cx: &App) -> Self {
        if cx.theme().is_dark() { Self::dark() } else { Self::light() }
    }

    /// The selected row, more strongly in the panel that has the keyboard.
    pub fn selection(&self, has_keyboard: bool) -> Hsla {
        self.accent.opacity(if has_keyboard { TINT } else { WEAK_TINT })
    }

    pub fn hover(&self) -> Hsla {
        self.secondary.opacity(WEAK_TINT)
    }

    /// Behind the lines and badges of the given colour.
    pub fn tinted(color: Hsla) -> Hsla {
        color.opacity(TINT)
    }

    pub fn of_line(&self, kind: LineKind) -> LineColors {
        match kind {
            LineKind::Added => {
                LineColors { marker: self.success, background: Some(Self::tinted(self.success)) }
            }
            LineKind::Removed => {
                LineColors { marker: self.error, background: Some(Self::tinted(self.error)) }
            }
            LineKind::Hunk => LineColors { marker: self.secondary, background: Some(self.ground) },
            LineKind::ConflictMarker => {
                LineColors { marker: self.warning, background: Some(self.warning.opacity(2.0 * TINT)) }
            }
            LineKind::Context | LineKind::Header | LineKind::Note => {
                LineColors { marker: self.secondary, background: None }
            }
        }
    }

    pub fn of_change(&self, kind: ChangeKind) -> Hsla {
        match kind {
            ChangeKind::Added | ChangeKind::Untracked => self.success,
            ChangeKind::Modified | ChangeKind::SubmoduleContent | ChangeKind::TypeChanged => self.warning,
            ChangeKind::Deleted | ChangeKind::Conflicted => self.error,
            ChangeKind::Renamed | ChangeKind::Copied => self.accent,
        }
    }

    /// Inks for the lines of the graph and for authors. Neighbours are easy to tell apart.
    pub fn ink(&self, number: usize) -> Hsla {
        let colors = match self.is_dark {
            false => [0xC2630F, 0x2F6F73, 0x7B4B94, 0x5B7F2B, 0xA8374A, 0x3F5C9A],
            true => [0xF0A63A, 0x6CB8B5, 0xBE92D4, 0xA3C76D, 0xE57F8B, 0x8FA8E0],
        };
        rgb(colors[number % colors.len()]).into()
    }

    pub fn of_token(&self, token: Token) -> Hsla {
        match token {
            Token::Comment => self.secondary,
            Token::Text => self.ink(3),
            Token::Number => self.ink(4),
            Token::Keyword => self.ink(2),
            Token::Type => self.ink(1),
            Token::Function => self.ink(5),
        }
    }

    /// Behind the words that differ, on top of the tint of the line.
    pub fn of_changed_words(&self, kind: LineKind) -> Hsla {
        self.of_line(kind).marker.opacity(2.0 * TINT)
    }
}

struct SerifFont(SharedString);

impl Global for SerifFont {}

pub fn serif_font(cx: &App) -> SharedString {
    cx.global::<SerifFont>().0.clone()
}

pub struct LineColors {
    /// Also tells added from removed lines, together with the `+` or `-`.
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
    choose_serif_font(cx);
    Theme::update(cx, |theme| {
        if let Some(font) = font {
            theme.font_family = font.into();
        }
        // The unit of all spacing. The texts have sizes of their own.
        theme.font_size = px(16.0);
        theme.mono_font_size = px(SMALL_SIZE);
        theme.radius = px(BUTTON_RADIUS);
        theme.radius_lg = px(CARD_RADIUS);
        theme.shadow = false;

        let colors = &mut theme.colors;
        colors.background = palette.surface;
        colors.foreground = palette.text;
        colors.border = palette.border;
        colors.input = palette.border;
        colors.ring = palette.accent;
        colors.caret = palette.accent;
        colors.selection = palette.accent.opacity(0.25);
        colors.muted = palette.ground;
        colors.muted_foreground = palette.secondary;
        colors.accent = palette.ground;
        colors.accent_foreground = palette.text;
        colors.popover = palette.surface;
        colors.popover_foreground = palette.text;
        colors.primary = palette.accent;
        colors.primary_foreground = palette.on_accent;

        colors.button = palette.surface;
        colors.button_hover = palette.ground;
        colors.button_active = palette.border;
        colors.button_foreground = palette.text;
        colors.button_primary = palette.accent;
        colors.button_primary_hover = palette.accent.opacity(0.9);
        colors.button_primary_active = palette.accent.opacity(0.8);
        colors.button_primary_foreground = palette.on_accent;
        colors.secondary = palette.surface;
        colors.secondary_hover = palette.ground;
        colors.secondary_active = palette.border;
        colors.secondary_foreground = palette.text;

        colors.scrollbar = theme.transparent;
        colors.scrollbar_thumb = palette.secondary.opacity(0.4);
        colors.scrollbar_thumb_hover = palette.secondary.opacity(0.7);
    });
}

/// Falls back to the font of the interface.
fn choose_serif_font(cx: &mut App) {
    if cx.has_global::<SerifFont>() {
        return;
    }
    let serif = first_installed(&SERIF_FONTS, cx).map(SharedString::from);
    let font = serif.unwrap_or_else(|| cx.theme().font_family.clone());
    cx.set_global(SerifFont(font));
}

fn interface_font(cx: &App) -> Option<&'static str> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    first_installed(&LINUX_FONTS, cx)
}

fn first_installed(fonts: &[&'static str], cx: &App) -> Option<&'static str> {
    let installed = cx.text_system().all_font_names();
    fonts.iter().copied().find(|font| installed.iter().any(|name| name == font))
}
