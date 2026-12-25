//! Lays out the lines that connect commits with their parents.

use std::collections::HashSet;

use crate::git::history::Commit;

#[cfg(test)]
mod tests;

/// A line across half a row, between two lanes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub color: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphRow {
    pub lane: usize,
    pub color: usize,
    /// From the upper border of the row to its middle.
    pub above: Vec<Edge>,
    /// From the middle to the lower border.
    pub below: Vec<Edge>,
}

#[derive(Default)]
pub struct Graph {
    pub rows: Vec<GraphRow>,
    lanes: Vec<Option<Lane>>,
    shown: HashSet<String>,
    next_color: usize,
}

/// A line on its way down to a commit that is not listed yet.
struct Lane {
    destination: String,
    color: usize,
}

impl Graph {
    pub fn extend(&mut self, commits: &[Commit]) {
        for commit in commits {
            self.add(commit);
        }
    }

    fn add(&mut self, commit: &Commit) {
        let arriving = self.lanes_to(&commit.id);
        let lane = arriving.first().copied().unwrap_or_else(|| self.free_lane());
        let color = match self.lanes.get(lane).and_then(Option::as_ref) {
            Some(arriving) => arriving.color,
            None => self.new_color(),
        };
        let edge_above = |(index, line): (usize, &Lane)| {
            let to = if line.destination == commit.id { lane } else { index };
            Edge { from: index, to, color: line.color }
        };
        let above = self.occupied_lanes().map(edge_above).collect();

        for index in arriving {
            self.lanes[index] = None;
        }
        let passing = |(index, line): (usize, &Lane)| Edge { from: index, to: index, color: line.color };
        let mut below: Vec<Edge> = self.occupied_lanes().map(passing).collect();
        self.shown.insert(commit.id.clone());
        for (position, parent) in commit.parents.iter().enumerate() {
            // Wrong commit dates can list a parent before its child. No line can go back up.
            if !self.shown.contains(parent) {
                let parent_color = if position == 0 { color } else { self.new_color() };
                below.push(self.connect(lane, parent, parent_color));
            }
        }
        while self.lanes.last().is_some_and(Option::is_none) {
            self.lanes.pop();
        }
        self.rows.push(GraphRow { lane, color, above, below });
    }

    /// Joins a line that already leads to the parent, or starts a new one.
    fn connect(&mut self, from: usize, parent: &str, color: usize) -> Edge {
        if let Some(&to) = self.lanes_to(parent).first() {
            return Edge { from, to, color };
        }
        let is_own_lane_free = self.lanes.get(from).is_none_or(Option::is_none);
        let to = if is_own_lane_free { from } else { self.free_lane() };
        if to >= self.lanes.len() {
            self.lanes.resize_with(to + 1, || None);
        }
        self.lanes[to] = Some(Lane { destination: parent.to_owned(), color });
        Edge { from, to, color }
    }

    fn occupied_lanes(&self) -> impl Iterator<Item = (usize, &Lane)> {
        self.lanes.iter().enumerate().filter_map(|(index, lane)| Some((index, lane.as_ref()?)))
    }

    fn lanes_to(&self, id: &str) -> Vec<usize> {
        self.occupied_lanes().filter(|(_, lane)| lane.destination == id).map(|(index, _)| index).collect()
    }

    fn free_lane(&self) -> usize {
        self.lanes.iter().position(Option::is_none).unwrap_or(self.lanes.len())
    }

    fn new_color(&mut self) -> usize {
        self.next_color += 1;
        self.next_color - 1
    }
}
