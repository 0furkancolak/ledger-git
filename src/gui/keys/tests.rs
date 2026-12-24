use gpui::Modifiers;

use super::*;

fn translated(key: &str, typed: Option<&str>, modifiers: Modifiers) -> Option<Event> {
    let key_char = typed.map(str::to_owned);
    terminal_event(&Keystroke { modifiers, key: key.to_owned(), key_char })
}

#[test]
fn named_keys_and_characters_are_translated() {
    assert_eq!(translated("pagedown", None, Modifiers::none()), Some(event(KeyCode::PageDown)));
    assert_eq!(translated("space", Some(" "), Modifiers::none()), Some(event(KeyCode::Char(' '))));
    assert_eq!(translated("g", Some("G"), Modifiers::shift()), Some(event(KeyCode::Char('G'))));
}

#[test]
fn the_typed_character_counts_and_not_the_key_it_is_printed_on() {
    // A slash on a Turkish keyboard.
    assert_eq!(translated("7", Some("/"), Modifiers::shift()), Some(event(KeyCode::Char('/'))));
}

#[test]
fn shortcuts_and_keys_without_a_character_do_nothing() {
    assert_eq!(translated("c", None, Modifiers::control()), None);
    assert_eq!(translated("q", None, Modifiers::command()), None);
    assert_eq!(translated("f5", None, Modifiers::none()), None);
}
