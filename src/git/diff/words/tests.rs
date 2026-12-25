use super::*;

#[track_caller]
fn assert_changed(old: &str, new: &str, expected_old: &[&str], expected_new: &[&str]) {
    let (old_parts, new_parts) = changed_parts(old, new);
    let texts = |text: &str, parts: Vec<Range<usize>>| -> Vec<String> {
        parts.into_iter().map(|part| text[part].to_owned()).collect()
    };
    assert_eq!(texts(old, old_parts), expected_old);
    assert_eq!(texts(new, new_parts), expected_new);
}

#[test]
fn only_the_changed_words_are_marked() {
    assert_changed("let süre = 14;", "let süre = 21;", &["14"], &["21"]);
    assert_changed("call(a, b)", "call(a, b, c)", &[], &[", c"]);
    assert_changed("same", "same", &[], &[]);
}

#[test]
fn rewritten_lines_are_not_marked() {
    assert_changed("sayi + 2", "// Hafta sonu", &[], &[]);
    assert_changed("", "new", &[], &[]);
}

#[test]
fn enormous_lines_are_not_compared() {
    let old = "a ".repeat(100_000);
    let new = format!("{old}b");
    assert_changed(&old, &new, &[], &[]);
}
