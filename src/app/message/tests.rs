use super::*;

fn editor_with(text: &str) -> MessageEditor {
    let mut editor = MessageEditor::default();
    editor.paste(text);
    editor
}

#[test]
fn edits_multibyte_text_around_the_cursor() {
    let mut editor = editor_with("çığ");
    editor.move_left();
    editor.delete_before();
    editor.insert('ö');
    assert_eq!(editor.text(), "çöğ");
    editor.delete_after();
    assert_eq!(editor.text(), "çö");
    editor.delete_after();
    assert_eq!(editor.text(), "çö");
}

#[test]
fn moving_between_lines_keeps_the_column_where_possible() {
    let mut editor = editor_with("şablon\nab\nuzun satır");
    editor.move_up();
    assert_eq!(editor.cursor_position(), (1, "ab"));
    editor.move_up();
    assert_eq!(editor.cursor_position(), (0, "şa"));
    editor.move_up();
    assert_eq!(editor.cursor_position(), (0, "şa"));
    editor.move_to_line_end();
    editor.move_down();
    editor.move_down();
    assert_eq!(editor.cursor_position(), (2, "uz"));
    editor.move_down();
    editor.move_to_line_start();
    assert_eq!(editor.cursor_position(), (2, ""));
}

#[test]
fn the_edges_of_the_text_are_safe() {
    let mut editor = MessageEditor::default();
    editor.delete_before();
    editor.move_left();
    editor.move_right();
    editor.move_up();
    editor.move_down();
    assert_eq!(editor.cursor_position(), (0, ""));
}

#[test]
fn pasting_normalizes_line_breaks_and_drops_control_characters() {
    assert_eq!(editor_with("a\r\nb\rc\x1b\0\td").text(), "a\nb\nc\td");
}
