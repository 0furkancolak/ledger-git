use gpui::Modifiers;

use super::*;

fn translated(key: &str, typed: Option<&str>, modifiers: Modifiers) -> Option<KeyCode> {
    let key_char = typed.map(str::to_owned);
    terminal_key(&Keystroke { modifiers, key: key.to_owned(), key_char })
}

#[test]
fn named_keys_and_characters_are_translated() {
    assert_eq!(translated("pagedown", None, Modifiers::none()), Some(KeyCode::PageDown));
    assert_eq!(translated("space", Some(" "), Modifiers::none()), Some(KeyCode::Char(' ')));
    assert_eq!(translated("g", Some("G"), Modifiers::shift()), Some(KeyCode::Char('G')));
}

#[test]
fn the_typed_character_counts_and_not_the_key_it_is_printed_on() {
    // A slash on a Turkish keyboard.
    assert_eq!(translated("7", Some("/"), Modifiers::shift()), Some(KeyCode::Char('/')));
}

#[test]
fn shortcuts_and_keys_without_a_character_do_nothing() {
    assert_eq!(translated("c", None, Modifiers::control()), None);
    assert_eq!(translated("q", None, Modifiers::command()), None);
    assert_eq!(translated("f5", None, Modifiers::none()), None);
}

/// Two entries for one shortcut would leave one of them without any effect.
#[test]
fn every_shortcut_has_one_meaning_in_its_place() {
    let bindings = bindings();
    let keys = |binding: &KeyBinding| format!("{:?} {:?}", binding.keystrokes(), binding.predicate());
    for (index, binding) in bindings.iter().enumerate() {
        assert!(bindings[..index].iter().all(|other| keys(other) != keys(binding)), "{}", keys(binding));
    }
}
