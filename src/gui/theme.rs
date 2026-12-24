//! Colours that depend on what is shown, on top of the light and dark themes.

use gpui::{App, Hsla, Window};
use gpui_component::{ActiveTheme, Theme, ThemeMode};

use crate::git::ChangeKind;
use crate::git::diff::LineKind;

/// How strongly a changed line is tinted behind its text.
const LINE_TINT: f32 = 0.12;

pub struct LineColors {
    pub text: Hsla,
    pub background: Option<Hsla>,
}

pub fn line_colors(kind: LineKind, cx: &App) -> LineColors {
    let theme = cx.theme();
    let tinted = |color: Hsla| LineColors { text: color, background: Some(color.opacity(LINE_TINT)) };
    match kind {
        LineKind::Added => tinted(theme.green),
        LineKind::Removed => tinted(theme.red),
        LineKind::Hunk => tinted(theme.blue),
        LineKind::Context => LineColors { text: theme.foreground, background: None },
        LineKind::Header | LineKind::Note => LineColors { text: theme.muted_foreground, background: None },
    }
}

pub fn change_color(kind: ChangeKind, cx: &App) -> Hsla {
    let theme = cx.theme();
    match kind {
        ChangeKind::Added | ChangeKind::Untracked => theme.green,
        ChangeKind::Modified | ChangeKind::SubmoduleContent => theme.yellow,
        ChangeKind::Deleted | ChangeKind::Conflicted => theme.red,
        ChangeKind::Renamed | ChangeKind::Copied => theme.blue,
        ChangeKind::TypeChanged => theme.magenta,
    }
}

/// Neighbouring numbers get colours that are easy to tell apart.
pub fn graph_color(number: usize, cx: &App) -> Hsla {
    let theme = cx.theme();
    let colors = [theme.blue, theme.magenta, theme.green, theme.yellow, theme.cyan, theme.red];
    colors[number % colors.len()]
}

pub fn toggle(window: &mut Window, cx: &mut App) {
    let other = if cx.theme().is_dark() { ThemeMode::Light } else { ThemeMode::Dark };
    Theme::change(other, Some(window), cx);
}
