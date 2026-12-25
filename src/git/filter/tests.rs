use super::*;

#[test]
fn all_parts_are_recognised() {
    let filter =
        Filter::parse(r#"fix  the author:"Ada Deneme" bug since:2026-01-31 until:2w file:"a b.rs" code:x()"#);
    let expected = Filter {
        text: "fix the bug".to_owned(),
        author: Some("Ada Deneme".to_owned()),
        since: Some(Moment::Date("2026-01-31".to_owned())),
        until: Some(Moment::DaysAgo(14)),
        path: Some("a b.rs".to_owned()),
        content: Some("x()".to_owned()),
    };
    assert_eq!(filter, Ok(expected));
}

#[test]
fn other_prefixes_are_text() {
    let filter = Filter::parse("feat: https://example.invalid").unwrap();
    assert_eq!(filter.text, "feat: https://example.invalid");
    assert!(filter.has_only_text());
}

#[test]
fn unusable_parts_are_explained() {
    assert_eq!(Filter::parse("author:"), Err(FilterError::MissingValue("author")));
    assert_eq!(Filter::parse("file:a file:b"), Err(FilterError::Repeated("file")));
    assert_eq!(Filter::parse("author:\"Ada"), Err(FilterError::OpenQuote));
    for date in ["banana", "2026-13-01", "2026-1-1", "2026-01-32", "9999999999w", "-1d", "é-01-01"] {
        assert_eq!(Filter::parse(&format!("since:{date}")), Err(FilterError::UnusableDate(date.to_owned())));
    }
}

#[test]
fn the_query_for_a_file_leads_back_to_it() {
    for path in ["src/main.rs", "a b.rs"] {
        assert_eq!(Filter::parse(&query_for_file(path)).unwrap().path.as_deref(), Some(path));
    }
}
