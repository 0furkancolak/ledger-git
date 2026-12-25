use super::*;

#[test]
fn details_are_shared_by_all_lines_of_a_commit() {
    let output = b"aa1 1 1 1\nauthor Ada\nauthor-time 100\nsummary First\nfilename f\n\tone\n\
                   bb2 2 2 1\nauthor Can\nauthor-time bad\nsummary Second\nfilename f\n\tauthor Eve\n\
                   aa1 3 3\n\t\xff\t\n";
    let blame = parse(output).unwrap();
    let authors: Vec<_> = blame.origins.iter().map(|origin| origin.author.as_str()).collect();
    assert_eq!(authors, ["Ada", "Can"]);
    assert_eq!(blame.origins[1].timestamp, None);
    let lines: Vec<_> = blame.lines.iter().map(|line| (line.origin, line.text.as_str())).collect();
    assert_eq!(lines, [(0, "one"), (1, "author Eve"), (0, "\u{fffd}    ")]);
}

#[test]
fn a_cut_record_is_an_error() {
    assert!(parse(b"aa1 1 1 1\nauthor Ada\n").is_err());
    assert!(parse(b"\tcontent without a header\n").is_err());
    assert_eq!(parse(b"").unwrap(), Blame::default());
}
