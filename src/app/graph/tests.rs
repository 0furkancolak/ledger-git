use super::*;

fn commit(id: &str, parents: &[&str]) -> Commit {
    Commit {
        id: id.to_owned(),
        short_id: id.to_owned(),
        parents: parents.iter().map(|parent| (*parent).to_owned()).collect(),
        author: String::new(),
        date: String::new(),
        timestamp: None,
        refs: String::new(),
        subject: String::new(),
    }
}

fn layout(commits: &[(&str, &[&str])]) -> Vec<GraphRow> {
    let mut graph = Graph::default();
    let commits: Vec<_> = commits.iter().map(|(id, parents)| commit(id, parents)).collect();
    graph.extend(&commits);
    graph.rows
}

fn paths(edges: &[Edge]) -> Vec<(usize, usize)> {
    edges.iter().map(|edge| (edge.from, edge.to)).collect()
}

#[test]
fn a_straight_history_stays_in_one_lane() {
    let rows = layout(&[("c", &["b"]), ("b", &["a"]), ("a", &[])]);
    assert!(rows.iter().all(|row| row.lane == 0 && row.color == rows[0].color));
    assert!(rows[0].above.is_empty());
    assert_eq!(paths(&rows[1].above), [(0, 0)]);
    assert!(rows[2].below.is_empty());
}

#[test]
fn a_merge_opens_a_lane_that_closes_at_the_common_parent() {
    let rows = layout(&[("m", &["a", "s"]), ("s", &["base"]), ("a", &["base"]), ("base", &[])]);
    assert_eq!(paths(&rows[0].below), [(0, 0), (0, 1)]);
    assert_eq!((rows[1].lane, rows[2].lane), (1, 0));
    // `s` already leads to `base`, so `a` joins that line.
    assert_eq!(paths(&rows[2].below), [(1, 1), (0, 1)]);
    assert_eq!((rows[3].lane, paths(&rows[3].above)), (1, vec![(1, 1)]));
}

#[test]
fn a_second_branch_tip_gets_its_own_lane_and_colour() {
    let rows = layout(&[("x", &["base"]), ("y", &["base"]), ("base", &[])]);
    assert_eq!((rows[0].lane, rows[1].lane), (0, 1));
    assert_ne!(rows[0].color, rows[1].color);
    assert_eq!(paths(&rows[1].below), [(0, 0), (1, 0)]);
}

#[test]
fn a_parent_listed_too_early_does_not_leave_an_endless_line() {
    let rows = layout(&[("parent", &[]), ("child", &["parent"]), ("other", &[])]);
    assert!(rows[1].below.is_empty());
    assert!(rows[2].above.is_empty());
}

#[test]
fn pages_continue_where_the_last_one_ended() {
    let commits = [commit("m", &["a", "s"]), commit("s", &["base"]), commit("a", &["base"])];
    let mut in_pages = Graph::default();
    in_pages.extend(&commits[..1]);
    in_pages.extend(&commits[1..]);
    let mut at_once = Graph::default();
    at_once.extend(&commits);
    assert_eq!(in_pages.rows, at_once.rows);
}
