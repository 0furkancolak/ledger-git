use super::*;

fn tokens<'a>(highlighter: &mut Highlighter, line: &'a str) -> Vec<(&'a str, Token)> {
    highlighter.highlight(line).into_iter().map(|span| (&line[span.range], span.token)).collect()
}

fn highlighter(file: &str) -> Highlighter {
    Highlighter::new(language_of(Path::new(file)).unwrap())
}

#[test]
fn the_parts_of_a_line_are_told_apart() {
    let mut rust = highlighter("a.rs");
    let expected = [
        ("let", Token::Keyword),
        ("Vec", Token::Type),
        ("adım", Token::Function),
        ("\"ç \\\" // x\"", Token::Text),
        ("12", Token::Number),
        ("// son", Token::Comment),
    ];
    assert_eq!(tokens(&mut rust, "let x: Vec = adım(\"ç \\\" // x\", 12); // son"), expected);
}

#[test]
fn a_comment_can_go_on_for_several_lines() {
    let mut rust = highlighter("a.rs");
    assert_eq!(tokens(&mut rust, "a /* b"), [("/* b", Token::Comment)]);
    assert_eq!(tokens(&mut rust, "let"), [("let", Token::Comment)]);
    assert_eq!(tokens(&mut rust, "c */ let"), [("c */", Token::Comment), ("let", Token::Keyword)]);
}

#[test]
fn single_quotes_are_not_always_strings() {
    let mut rust = highlighter("a.rs");
    assert_eq!(tokens(&mut rust, "&'a str, 'b', '\\n'"), [("'b'", Token::Text), ("'\\n'", Token::Text)]);
    assert_eq!(tokens(&mut highlighter("a.yml"), "it's true"), [("true", Token::Keyword)]);
}

#[test]
fn files_are_recognised_by_name() {
    assert!(language_of(Path::new("dir/Makefile")).is_some());
    assert!(language_of(Path::new("A.PY")).is_some());
    assert!(language_of(Path::new("notes.txt")).is_none());
}
