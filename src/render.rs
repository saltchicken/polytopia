//! Rendering: draw any [`Polytope`] as a depth-shaded wireframe on ratatui's `Canvas`.

use crate::geometry::{Rotation, project_vertex};
use crate::polytopes::{PickerRow, Polytope};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::canvas::{Canvas, Line as CanvasLine, Points};
use ratatui::widgets::{Block, Borders, Paragraph};

/// Camera distance for the 4D -> 3D projection (larger = less perspective distortion).
const CAMERA_4D: f64 = 4.0;
/// Camera distance for the 3D -> 2D projection.
const CAMERA_3D: f64 = 5.0;
/// Half-extent of the world-space viewport used to fit the polytope on screen.
const WORLD_HALF: f64 = 3.0;

/// Render `poly` (rotated by `rot`) into `area`, shaded by depth so nearer edges are brighter.
/// When `chrome` is true the window border and the hotkey-hint title are drawn; otherwise the
/// polytope fills the whole area with no surrounding chrome.
pub fn draw_polytope(frame: &mut Frame, area: Rect, poly: &Polytope, rot: &Rotation, chrome: bool) {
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
    let block = if chrome {
        Block::default().borders(Borders::ALL).title(format!(
            " {}  ·  {}   ↑↓: speed   [ ]: cycle   /: pick   b: border   q: quit ",
            poly.name, dim
        ))
    } else {
        Block::default()
    };

    // Fit the polytope to the inner area (inside the border) while preserving aspect ratio so it is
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

/// Render the polytope-picker overlay: all polytopes grouped by dimension, with the current
/// polytope marked and the cursor highlighted. Drawn on top of the scene as a centered modal.
pub fn draw_picker(
    frame: &mut Frame,
    area: Rect,
    polytopes: &[Polytope],
    rows: &[PickerRow],
    cursor: usize,
    current_index: usize,
) {
    // Build the display lines, tracking which selectable item each row is.
    //
    // Every span pins an explicit foreground *and* background. Relying on ratatui's default
    // (`Color::Reset`) would make a cell fall back to the terminal's ambient color — which, in
    // these rows, is being set by the cyan wireframe drawn behind the modal — so the text would
    // appear tinted by the polytope. An explicit `bg(Color::Black)` also keeps the modal opaque.
    let mut item_seen = 0usize;
    let mut lines: Vec<Line> = Vec::with_capacity(rows.len() + 1);
    for row in rows {
        match row {
            PickerRow::Header(label) => {
                lines.push(Line::from(Span::styled(
                    format!("  {label}"),
                    Style::default().bold().fg(Color::DarkGray).bg(Color::Black),
                )));
            }
            PickerRow::Item(i) => {
                let is_cursor = item_seen == cursor;
                let is_current = *i == current_index;
                let name = polytopes[*i].name;

                // Neutral, self-contained base style: explicit fg + opaque black bg.
                let mut style = Style::default().fg(Color::Gray).bg(Color::Black);
                if is_current {
                    style = style.fg(Color::Cyan);
                }
                if is_cursor {
                    style = style.bold().fg(Color::White).bg(Color::DarkGray);
                }

                let arrow = if is_cursor { "❯" } else { " " };
                let marker = if is_current { "● " } else { "  " };
                lines.push(Line::from(Span::styled(
                    format!("{arrow} {marker}{name}"),
                    style,
                )));
                item_seen += 1;
            }
        }
    }
    lines.push(Line::from(Span::styled(
        "  ↑/↓ move · Enter select · Esc close",
        Style::default().fg(Color::DarkGray).bg(Color::Black),
    )));

    // Size the block to its content and center it over the scene.
    let width = lines.iter().map(Line::width).max().unwrap_or(20);
    let height = lines.len();

    let block_w = (width as u16 + 4).min(area.width);
    let block_h = (height as u16 + 2).min(area.height); // +2 for the top/bottom borders.
    let x = area.x + (area.width.saturating_sub(block_w)) / 2;
    let y = area.y + (area.height.saturating_sub(block_h)) / 2;
    let rect = Rect::new(x, y, block_w, block_h);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Choose polytope ")
        .style(Style::default().fg(Color::Gray).bg(Color::Black));

    // Fill the modal area with a solid, fully-specified background so the rotating polytope drawn
    // behind it neither shows through nor tints the text. A `Block` only restyles the cells
    // already there; it does not clear their glyphs, so we explicitly overwrite them with blank
    // cells that pin both an opaque black background and a concrete foreground (no `Color::Reset`).
    {
        let buf = frame.buffer_mut();
        for y in rect.y..rect.y + rect.height {
            buf.set_string(
                rect.x,
                y,
                " ".repeat(rect.width as usize),
                Style::default().fg(Color::White).bg(Color::Black),
            );
        }
    }
    frame.render_widget(Paragraph::new(lines).block(block), rect);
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
