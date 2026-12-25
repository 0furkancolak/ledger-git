//! Draws the branches as bands that run down the timeline, one row at a time.

use gpui::prelude::*;
use gpui::{AnyElement, Bounds, Hsla, PathBuilder, Pixels, Point, Window, canvas, point, px};

use super::theme::Palette;
use super::view::Width;
use crate::app::graph::{Edge, GraphRow};

const BAND_WIDTH: f32 = 4.0;
/// Further lanes are cut off, so there is always room for the text.
const MOST_LANES: usize = 9;

/// How large everything is, depending on the room there is.
#[derive(Clone, Copy)]
pub struct Scale {
    pub lane: f32,
    pub avatar: f32,
}

impl Scale {
    pub fn of(width: Width) -> Self {
        match width {
            Width::Wide => Self { lane: 30.0, avatar: 26.0 },
            Width::Narrow => Self { lane: 24.0, avatar: 22.0 },
        }
    }

    pub fn center_of(self, lane: usize) -> f32 {
        (lane.min(MOST_LANES - 1) as f32 + 0.5) * self.lane
    }

    /// The room the given rows need next to their text.
    pub fn width_of(self, rows: &[GraphRow]) -> f32 {
        let last_lane = |row: &GraphRow| {
            let edges = row.above.iter().chain(&row.below).map(|edge| edge.from.max(edge.to));
            edges.chain([row.lane]).max().unwrap_or(0)
        };
        let lanes = rows.iter().map(|row| last_lane(row) + 1).max().unwrap_or(1);
        lanes.min(MOST_LANES) as f32 * self.lane
    }
}

/// The bands of one row. They reach over its whole height, whatever that turns out to be.
#[derive(Clone, Default)]
pub struct Bands {
    above: Vec<Edge>,
    below: Vec<Edge>,
}

impl Bands {
    pub fn of_commit(row: &GraphRow) -> Self {
        Self { above: row.above.clone(), below: row.below.clone() }
    }

    /// For something between two commits: what leaves the upper one goes straight on.
    pub fn after(row: &GraphRow) -> Self {
        let mut leaving = row.below.clone();
        // Where lines join, the one that was there before keeps its colour.
        leaving.sort_by_key(|edge| (edge.to, edge.from != edge.to));
        leaving.dedup_by_key(|edge| edge.to);
        let straight: Vec<Edge> = leaving.iter().map(|edge| Edge { from: edge.to, ..*edge }).collect();
        Self { above: straight.clone(), below: straight }
    }

    pub fn draw(self, left: f32, width: f32, scale: Scale, palette: &Palette) -> AnyElement {
        let colored = |edges: Vec<Edge>| -> Vec<(Edge, Hsla)> {
            edges.into_iter().map(|edge| (edge, palette.ink(edge.color))).collect()
        };
        let (above, below) = (colored(self.above), colored(self.below));
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let middle = bounds.size.height / 2.0;
                for (edge, color) in above {
                    draw_edge(edge, color, scale, &bounds, px(0.0)..middle, window);
                }
                for (edge, color) in below {
                    draw_edge(edge, color, scale, &bounds, middle..bounds.size.height, window);
                }
            },
        )
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(left))
        .w(px(width))
        .overflow_hidden()
        .into_any_element()
    }
}

fn draw_edge(
    edge: Edge,
    color: Hsla,
    scale: Scale,
    bounds: &Bounds<Pixels>,
    rows: std::ops::Range<Pixels>,
    window: &mut Window,
) {
    if edge.from.max(edge.to) >= MOST_LANES {
        return;
    }
    let position = |lane, y| -> Point<Pixels> { bounds.origin + point(px(scale.center_of(lane)), y) };
    let bend = (rows.start + rows.end) / 2.0;
    let mut path = PathBuilder::stroke(px(BAND_WIDTH));
    path.move_to(position(edge.from, rows.start));
    path.cubic_bezier_to(position(edge.to, rows.end), position(edge.from, bend), position(edge.to, bend));
    // A line without any length has no path.
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
