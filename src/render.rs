//! Rendering: draw any [`Polytope`] as a depth-shaded wireframe on ratatui's `Canvas`.

use crate::geometry::{Rotation, project_vertex};
use crate::polytopes::Polytope;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::canvas::{Canvas, Line as CanvasLine, Points};
use ratatui::widgets::{Block, Borders};

/// Camera distance for the 4D -> 3D projection (larger = less perspective distortion).
const CAMERA_4D: f64 = 4.0;
/// Camera distance for the 3D -> 2D projection.
const CAMERA_3D: f64 = 5.0;
/// Half-extent of the world-space viewport used to fit the shape on screen.
const WORLD_HALF: f64 = 6.0;

/// Render `poly` (rotated by `rot`) into `area`, shaded by depth so nearer edges are brighter.
pub fn draw_polytope(frame: &mut Frame, area: Rect, poly: &Polytope, rot: &Rotation) {
    // Project every vertex to the screen; keep the depth for shading.
    let points: Vec<(f64, f64, f64)> = poly
        .vertices
        .iter()
        .map(|v| project_vertex(*v, rot, CAMERA_4D, CAMERA_3D))
        .collect();

    // Depth range across the vertices, used to map depth -> brightness.
    let min_depth = points.iter().map(|p| p.2).fold(f64::INFINITY, f64::min);
    let max_depth = points.iter().map(|p| p.2).fold(f64::NEG_INFINITY, f64::max);

    let dim = if poly.is_3d() { "3D" } else { "4D" };
    let block = Block::default().borders(Borders::ALL).title(format!(
        " {}  ·  {}   ↑↓: speed   [ ]: shape   1-7: jump   q: quit ",
        poly.name, dim
    ));

    // Fit the shape to the inner area (inside the border) while preserving aspect ratio so it is
    // not stretched on non-square terminals.
    let inner = block.inner(area);
    let aspect = (inner.width as f64).max(1.0) / (inner.height as f64).max(1.0);
    let (x_bounds, y_bounds) = if aspect >= 1.0 {
        (
            [-WORLD_HALF * aspect, WORLD_HALF * aspect],
            [-WORLD_HALF, WORLD_HALF],
        )
    } else {
        (
            [-WORLD_HALF, WORLD_HALF],
            [-WORLD_HALF / aspect, WORLD_HALF / aspect],
        )
    };

    let canvas = Canvas::default()
        .x_bounds(x_bounds)
        .y_bounds(y_bounds)
        .block(block)
        .paint(|ctx| {
            // Edges, shaded by their midpoint depth.
            for (a, b) in &poly.edges {
                let (x1, y1, z1) = points[*a];
                let (x2, y2, z2) = points[*b];
                let color = shade((z1 + z2) / 2.0, min_depth, max_depth);
                ctx.draw(&CanvasLine::new(x1, y1, x2, y2, color));
            }
            // Vertices as bright dots on top of the edges.
            let vertex_pts: Vec<(f64, f64)> = points.iter().map(|p| (p.0, p.1)).collect();
            ctx.draw(&Points::new(&vertex_pts, Color::White));
        });

    frame.render_widget(canvas, area);
}

/// Map a depth value to a cyan shade; nearer points are brighter.
fn shade(depth: f64, min_depth: f64, max_depth: f64) -> Color {
    let t = if max_depth > min_depth {
        (depth - min_depth) / (max_depth - min_depth)
    } else {
        0.5
    };
    let v = (90.0 + 165.0 * t.clamp(0.0, 1.0)) as u8;
    Color::Rgb(0, v, v)
}
