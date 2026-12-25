use super::*;

const HUNK: &str = "@@ -10,3 +12,4 @@ fn x\n same\n-old\n+new\n+more\n end\n";

fn selected(hunk: &str, lines: &[usize], direction: Direction) -> Option<String> {
    let patch = select(hunk.as_bytes(), LineChoice::Only(lines), direction)?;
    Some(String::from_utf8(patch).unwrap())
}

#[test]
fn lines_that_are_not_chosen_keep_the_state_of_the_index() {
    let staged = selected(HUNK, &[4], Direction::Stage);
    assert_eq!(staged.as_deref(), Some("@@ -10,3 +10,4 @@\n same\n old\n+more\n end\n"));
    let unstaged = selected(HUNK, &[4], Direction::Unstage);
    assert_eq!(unstaged.as_deref(), Some("@@ -12,3 +12,4 @@\n same\n new\n+more\n end\n"));
}

#[test]
fn a_whole_hunk_is_moved_to_where_it_is_in_the_index() {
    let patch = select(HUNK.as_bytes(), LineChoice::All, Direction::Stage).unwrap();
    assert!(patch.starts_with(b"@@ -10,3 +10,4 @@\n"));
    let without_context = select(b"@@ -5,0 +9,1 @@\n+x\n", LineChoice::All, Direction::Stage).unwrap();
    assert_eq!(without_context, b"@@ -5,0 +6,1 @@\n+x\n");
}

#[test]
fn a_choice_without_changes_is_refused() {
    assert_eq!(selected(HUNK, &[], Direction::Stage), None);
    assert_eq!(selected(HUNK, &[1], Direction::Stage), None);
}

#[test]
fn a_line_without_a_line_break_must_stay_the_last_one() {
    let hunk = "@@ -1 +1,2 @@\n-a\n\\ No newline at end of file\n+a\n+b\n";
    assert_eq!(selected(hunk, &[4], Direction::Stage), None);
    let whole = "@@ -1,1 +1,2 @@\n-a\n\\ No newline at end of file\n+a\n+b\n";
    assert_eq!(selected(hunk, &[1, 3, 4], Direction::Stage).as_deref(), Some(whole));
}
