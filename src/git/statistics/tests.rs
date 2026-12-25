use super::*;

#[test]
fn commits_are_counted_by_author_and_day() {
    let statistics = count(b"Can\x000\x00Ada\x0086399\x00Ada\x0086400\x00Bora\x00-1\x00").unwrap();
    assert_eq!(statistics.commit_count, 4);
    let authors: Vec<_> = statistics.authors.iter().map(|(name, count)| (name.as_str(), *count)).collect();
    assert_eq!(authors, [("Ada", 2), ("Bora", 1), ("Can", 1)]);
    let days: Vec<_> = statistics.commits_per_day.into_iter().collect();
    assert_eq!(days, [(-1, 1), (0, 2), (1, 1)]);
}

#[test]
fn an_incomplete_record_is_an_error() {
    assert!(count(b"Can\x00").is_err());
}
