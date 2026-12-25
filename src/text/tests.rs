use super::*;

#[test]
fn ordinary_text_is_unchanged() {
    assert_eq!(printable("Çağrı 日本 a b"), "Çağrı 日本 a b");
}

#[test]
fn escape_sequences_and_line_breaks_become_visible() {
    assert_eq!(printable("a\nb\x1b[31m"), "a\\nb\\u{1b}[31m");
    assert_eq!(printable("a\u{202e}b"), "a\\u{202e}b");
}

#[test]
fn lines_are_expanded_and_cut() {
    assert_eq!(printable_line(b"\tx"), "    x");
    let long = printable_line(&vec![b'a'; LINE_LIMIT + 1]);
    assert_eq!(long.chars().count(), LINE_LIMIT + 1);
    assert!(long.ends_with('…'));
}
