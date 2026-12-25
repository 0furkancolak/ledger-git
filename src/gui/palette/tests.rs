use super::*;

fn entry(title: &str) -> Entry {
    Entry::new(icons::BRANCH, title, "", Command::Reload)
}

fn found(titles: &[&str], text: &str) -> Vec<String> {
    let entries = titles.iter().map(|title| entry(title)).collect();
    let mut titles: Vec<_> = matching(entries, text).into_iter().map(|entry| entry.title).collect();
    // The last one always offers to search the commits instead.
    assert_eq!(titles.pop(), Some(format!("Search commits for “{text}”")));
    titles
}

#[test]
fn letters_are_enough_and_the_best_match_comes_first() {
    let titles = ["Read everything again", "Stash all changes", "Switch to özellik/arama"];
    assert_eq!(found(&titles, "stash"), ["Stash all changes"]);
    assert_eq!(found(&titles, "SAC"), ["Stash all changes"]);
    assert_eq!(found(&titles, "özar"), ["Switch to özellik/arama"]);
    assert_eq!(found(&titles, "xyz"), [""; 0]);
    let titles = ["Show main", "Go to the timeline", "Switch to main"];
    assert_eq!(found(&titles, "main"), ["Show main", "Switch to main"]);
}

#[test]
fn nothing_typed_lists_everything_in_order() {
    let titles: Vec<_> = matching(vec![entry("b"), entry("a")], " ").into_iter().map(|e| e.title).collect();
    assert_eq!(titles, ["b", "a"]);
}
