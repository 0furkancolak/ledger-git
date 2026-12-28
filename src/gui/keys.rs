//! The menus and shortcuts of the window. Its other keys are translated into those of the
//! terminal, so both do the same.

use gpui::{Action, KeyBinding, Keystroke, Menu, MenuItem, actions};
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

use super::palette::Command;
use super::update_bar::{CHECKS_LABEL, ChangeUpdateChecks, LOOK_LABEL, LookForUpdate};
use crate::app::page::Page;

#[cfg(test)]
mod tests;

const APP_NAME: &str = "ledger-git";

/// The part of the window whose keys are handled here.
pub const CONTEXT: &str = "Ledger";

/// The field of the command palette, whose arrow keys move through the list below it.
pub const PALETTE_INPUT: &str = "Palette > Input";

actions!(ledger, [Quit, NextPanel, PreviousPanel, Leave, Commit, Commands, Copy, NextEntry, PreviousEntry]);

/// Does what the entry in the list of commands does.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = ledger, no_json)]
pub struct Run(pub Command);

/// Cmd on macOS, Ctrl elsewhere.
macro_rules! shortcut {
    ($key:literal) => {
        if cfg!(target_os = "macos") { concat!("cmd-", $key) } else { concat!("ctrl-", $key) }
    };
}

/// The menu bar of macOS. The list of commands has all of this and more.
pub fn menus() -> Vec<Menu> {
    let item = |label: &'static str, command| MenuItem::action(label, Run(command));
    vec![
        Menu::new(APP_NAME).items([
            MenuItem::action(LOOK_LABEL, LookForUpdate),
            MenuItem::action(CHECKS_LABEL, ChangeUpdateChecks),
            MenuItem::separator(),
            MenuItem::action("Quit ledger-git", Quit),
        ]),
        Menu::new("Repository").items([
            item("Fetch from the remotes", Command::Fetch),
            item("Read everything again", Command::Reload),
            item("All branches or only the current one", Command::ToggleScope),
        ]),
        Menu::new("Commit").items([
            item("Write a commit message", Command::WriteMessage),
            MenuItem::action("Commit", Commit),
            MenuItem::separator(),
            item("Stage all changes", Command::StageAll),
            item("Unstage all changes", Command::UnstageAll),
            item("Stash all changes", Command::AskStashMessage),
        ]),
        Menu::new("View").items([
            item("Changes", Command::Open(Page::Changes)),
            item("History", Command::Open(Page::History)),
            item("Stashes", Command::Open(Page::Stashes)),
            item("Statistics", Command::Open(Page::Statistics)),
            MenuItem::separator(),
            MenuItem::action("Search or run a command", Commands),
            item("Search and filter commits", Command::Search),
            MenuItem::action("Copy the marked lines", Copy),
            MenuItem::separator(),
            item("One or two diff columns", Command::ToggleDiffLayout),
            item("Light or dark", Command::ToggleTheme),
            item("Keyboard shortcuts", Command::ShowShortcuts),
        ]),
    ]
}

pub fn bindings() -> Vec<KeyBinding> {
    let context = Some(CONTEXT);
    let run = |shortcut, command| KeyBinding::new(shortcut, Run(command), context);
    vec![
        // The menu bar shows the first keys of an action.
        KeyBinding::new(shortcut!("q"), Quit, None),
        KeyBinding::new(shortcut!("w"), Quit, None),
        run(shortcut!("1"), Command::Open(Page::Changes)),
        run(shortcut!("2"), Command::Open(Page::History)),
        run(shortcut!("3"), Command::Open(Page::Stashes)),
        run(shortcut!("4"), Command::Open(Page::Statistics)),
        run(shortcut!("f"), Command::Search),
        run(shortcut!("r"), Command::Reload),
        run(shortcut!("t"), Command::ToggleTheme),
        KeyBinding::new(shortcut!("s"), Commit, context),
        KeyBinding::new(shortcut!("k"), Commands, context),
        // An input field uses this key itself.
        KeyBinding::new(shortcut!("c"), Copy, Some("Ledger && !Input")),
        KeyBinding::new("tab", NextPanel, context),
        KeyBinding::new("shift-tab", PreviousPanel, context),
        KeyBinding::new("escape", Leave, context),
        KeyBinding::new("up", PreviousEntry, Some(PALETTE_INPUT)),
        KeyBinding::new("down", NextEntry, Some(PALETTE_INPUT)),
        KeyBinding::new("escape", Leave, Some(PALETTE_INPUT)),
    ]
}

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
