//! The colours, fonts and sizes of the window, in a light and a dark version.

use gpui::{App, Hsla, Window, px, rgb};
use gpui_component::{ActiveTheme, Theme, ThemeMode};

use crate::git::ChangeKind;
use crate::git::diff::LineKind;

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
}

impl Palette {
    fn light() -> Self {
        Self {
            ground: rgb(0xF7F8FA).into(),
            surface: rgb(0xFFFFFF).into(),
            border: rgb(0xE4E7EC).into(),
            text: rgb(0x1A1D23).into(),
            secondary: rgb(0x667085).into(),
            accent: rgb(0x3B6FF5).into(),
            on_accent: rgb(0xFFFFFF).into(),
            success: rgb(0x16A34A).into(),
            warning: rgb(0xD97706).into(),
            error: rgb(0xDC2626).into(),
        }
    }

    fn dark() -> Self {
        Self {
            ground: rgb(0x15171C).into(),
            surface: rgb(0x1D2027).into(),
            border: rgb(0x2C313B).into(),
            text: rgb(0xE8EAED).into(),
            secondary: rgb(0x98A1B0).into(),
            accent: rgb(0x6C93FF).into(),
            on_accent: rgb(0x15171C).into(),
            success: rgb(0x4ADE80).into(),
            warning: rgb(0xFBBF24).into(),
            error: rgb(0xF87171).into(),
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

    /// Lines of the graph that are next to each other get colours that are easy to tell apart.
    pub fn of_graph_line(&self, number: usize) -> Hsla {
        let violet = rgb(0x9B6CF0).into();
        let teal = rgb(0x17A2A2).into();
        let colors = [self.accent, violet, self.success, self.warning, teal, self.error];
        colors[number % colors.len()]
    }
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

fn interface_font(cx: &App) -> Option<&'static str> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let installed = cx.text_system().all_font_names();
    LINUX_FONTS.into_iter().find(|font| installed.iter().any(|name| name == font))
}
