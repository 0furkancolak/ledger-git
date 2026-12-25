//! Translates the keys of the window into those of the terminal, so both do the same.

use gpui::{Keystroke, actions};
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

#[cfg(test)]
mod tests;

/// The part of the window whose keys are handled here.
pub const CONTEXT: &str = "Ledger";

/// The field of the command palette, whose arrow keys move through the list below it.
pub const PALETTE_INPUT: &str = "Palette > Input";

actions!(
    ledger,
    [Quit, NextPanel, PreviousPanel, Leave, Commit, Search, Commands, Copy, NextEntry, PreviousEntry]
);

/// `None` for keys without a meaning here, such as shortcuts of the window system.
pub fn terminal_key(keystroke: &Keystroke) -> Option<KeyCode> {
    let modifiers = &keystroke.modifiers;
    if modifiers.control || modifiers.platform || modifiers.alt || modifiers.function {
        return None;
    }
    Some(match keystroke.key.as_str() {
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "enter" => KeyCode::Enter,
        "escape" => KeyCode::Esc,
        "space" => KeyCode::Char(' '),
        // What was typed depends on the keyboard layout: `/` needs Shift on some.
        key => KeyCode::Char(only_character(keystroke.key_char.as_deref().unwrap_or(key))?),
    })
}

pub fn event(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn only_character(text: &str) -> Option<char> {
    let mut characters = text.chars();
    let first = characters.next()?;
    characters.next().is_none().then_some(first)
}
