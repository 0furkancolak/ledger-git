//! Draws the commit graph next to the history, one row at a time.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Hsla, PathBuilder, Pixels, Point, Window, canvas, fill, point, px, size,
};

use super::rows::ROW_HEIGHT;
use super::theme;
use crate::app::graph::{Edge, GraphRow};

const LANE_WIDTH: f32 = 12.0;
const LINE_WIDTH: f32 = 1.5;
const DOT_SIZE: f32 = 8.0;
/// Further lanes are cut off, so there is always room for the text.
const MOST_LANES: usize = 12;

/// How many lanes have to fit next to the text of the given rows.
pub fn width(rows: &[GraphRow]) -> f32 {
    let last_lane = |row: &GraphRow| {
        let edges = row.above.iter().chain(&row.below).map(|edge| edge.from.max(edge.to));
        edges.chain([row.lane]).max().unwrap_or(0)
    };
    let lanes = rows.iter().map(|row| last_lane(row) + 1).max().unwrap_or(0);
    lanes.min(MOST_LANES) as f32 * LANE_WIDTH
}

pub fn draw(row: GraphRow, width: f32, cx: &App) -> AnyElement {
    let colored = |edges: &[Edge]| -> Vec<(Edge, Hsla)> {
        edges.iter().map(|edge| (*edge, theme::graph_color(edge.color, cx))).collect()
    };
    let (above, below) = (colored(&row.above), colored(&row.below));
    let dot_color = theme::graph_color(row.color, cx);
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let middle = bounds.size.height / 2.0;
            for (edge, color) in above {
                draw_edge(edge, color, &bounds, px(0.0), middle, window);
            }
            for (edge, color) in below {
                draw_edge(edge, color, &bounds, middle, bounds.size.height, window);
            }
            draw_dot(position(&bounds, row.lane, middle), dot_color, window);
        },
    )
    .w(px(width))
    .h(px(ROW_HEIGHT))
    .flex_none()
    .overflow_hidden()
    .into_any_element()
}

fn position(bounds: &Bounds<Pixels>, lane: usize, height: Pixels) -> Point<Pixels> {
    bounds.origin + point(px((lane as f32 + 0.5) * LANE_WIDTH), height)
}

fn draw_edge(
    edge: Edge,
    color: Hsla,
    bounds: &Bounds<Pixels>,
    top: Pixels,
    bottom: Pixels,
    window: &mut Window,
) {
    if edge.from.max(edge.to) >= MOST_LANES {
        return;
    }
    let start = position(bounds, edge.from, top);
    let end = position(bounds, edge.to, bottom);
    let middle = (top + bottom) / 2.0;
    let mut path = PathBuilder::stroke(px(LINE_WIDTH));
    path.move_to(start);
    let bend = |lane| position(bounds, lane, middle);
    path.cubic_bezier_to(end, bend(edge.from), bend(edge.to));
    // A line without any length has no path.
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn draw_dot(center: Point<Pixels>, color: Hsla, window: &mut Window) {
    let half = px(DOT_SIZE / 2.0);
    let bounds = Bounds::new(center - point(half, half), size(px(DOT_SIZE), px(DOT_SIZE)));
    window.paint_quad(fill(bounds, color).corner_radii(half));
}
