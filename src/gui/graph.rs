//! Draws the lines that connect the commits, one row at a time.

use gpui::prelude::*;
use gpui::{Bounds, Div, Hsla, PathBuilder, Pixels, Point, Window, canvas, div, point, px};

use super::rows::ROW_HEIGHT;
use super::theme::Palette;
use crate::app::graph::{Edge, GraphRow};

const LANE_WIDTH: f32 = 14.0;
const LINE_WIDTH: f32 = 1.5;
const DOT_SIZE: f32 = 8.0;
/// Further lanes are cut off, so there is always room for the text.
const MOST_LANES: usize = 9;

fn center_of(lane: usize) -> f32 {
    (lane.min(MOST_LANES - 1) as f32 + 0.5) * LANE_WIDTH
}

/// The room the given rows need next to their text.
pub fn width_of(rows: &[GraphRow]) -> f32 {
    let last_lane = |row: &GraphRow| {
        let edges = row.above.iter().chain(&row.below).map(|edge| edge.from.max(edge.to));
        edges.chain([row.lane]).max().unwrap_or(0)
    };
    let lanes = rows.iter().map(|row| last_lane(row) + 1).max().unwrap_or(1);
    lanes.min(MOST_LANES) as f32 * LANE_WIDTH
}

pub fn render_graph(row: &GraphRow, width: f32, palette: &Palette) -> Div {
    let colored = |edges: &[Edge]| -> Vec<(Edge, Hsla)> {
        edges.iter().map(|edge| (*edge, palette.lane(edge.color))).collect()
    };
    let (above, below) = (colored(&row.above), colored(&row.below));
    let lines = canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let middle = bounds.size.height / 2.0;
            for (edge, color) in above {
                draw_edge(edge, color, &bounds, px(0.0)..middle, window);
            }
            for (edge, color) in below {
                draw_edge(edge, color, &bounds, middle..bounds.size.height, window);
            }
        },
    );
    let dot = div()
        .absolute()
        .left(px(center_of(row.lane) - DOT_SIZE / 2.0))
        .size(px(DOT_SIZE))
        .rounded_full()
        .bg(palette.lane(row.color));
    div()
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .w(px(width))
        // The lines continue across the border of the row.
        .h(px(ROW_HEIGHT))
        .child(lines.absolute().size_full())
        .child(dot)
}

fn draw_edge(
    edge: Edge,
    color: Hsla,
    bounds: &Bounds<Pixels>,
    rows: std::ops::Range<Pixels>,
    window: &mut Window,
) {
    if edge.from.max(edge.to) >= MOST_LANES {
        return;
    }
    let position = |lane, y| -> Point<Pixels> { bounds.origin + point(px(center_of(lane)), y) };
    let bend = (rows.start + rows.end) / 2.0;
    let mut path = PathBuilder::stroke(px(LINE_WIDTH));
    path.move_to(position(edge.from, rows.start));
    path.cubic_bezier_to(position(edge.to, rows.end), position(edge.from, bend), position(edge.to, bend));
    // A line without any length has no path.
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
