//! Rendering: draw any [`Polytope`] as a depth-shaded wireframe on ratatui's `Canvas`.

use crate::geometry::{Rotation, project_vertex};
use crate::polytopes::{PickerTab, Polytope};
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
/// Terminal character cells are taller than they are wide (roughly 2:1 height:width). The
/// world-space bounds compensate for this so one world unit maps to the same number of pixels on
/// both axes and the polytope renders with its true proportions. Tune if your terminal's cell
/// aspect ratio differs noticeably from 2:1.
const CELL_ASPECT: f64 = 2.0;

/// Render `poly` (rotated by `rot`) into `area`, shaded by depth so nearer edges are brighter.
/// When `chrome` is true the window border and the hotkey-hint title are drawn; otherwise the
/// polytope fills the whole area with no surrounding chrome. `zoom` scales the viewport (>1
/// magnifies, <1 shrinks), and when `paused` a small "PAUSED" badge is drawn over the scene.
pub fn draw_polytope(
    frame: &mut Frame,
    area: Rect,
    poly: &Polytope,
    rot: &Rotation,
    chrome: bool,
    zoom: f64,
    paused: bool,
) {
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
            " {}  ·  {}   ↑↓: speed   +/-: zoom   [ ]: cycle   /: pick   space: pause   b: border   q: quit ",
            poly.name, dim
        ))
    } else {
        Block::default()
    };

    // Fit the polytope to the inner area (inside the border) with a true 1:1 aspect ratio so it
    // keeps its proportions on any terminal shape and is never stretched. The bounds compensate
    // for both the window's dimensions and the ~2:1 cell aspect ratio. Zoom scales the viewport
    // half-extent: >1 magnifies.
    let inner = block.inner(area);
    let world_half = WORLD_HALF / zoom;
    let (x_bounds, y_bounds) = viewport_bounds(inner.width, inner.height, world_half);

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
            // Vertices as dots on top of the edges, shaded by their own depth so they
            // match the surrounding edge color instead of a distinct white.
            for (x, y, z) in &points {
                let color = shade(*z, min_depth, max_depth);
                ctx.draw(&Points::new(&[(*x, *y)], color));
            }
        });

    frame.render_widget(canvas, area);

    if paused {
        draw_paused_badge(frame, inner);
    }
}

/// Compute the world-space x/y bounds for a `width`×`height` cell area given a viewport half-extent,
/// preserving a true 1:1 aspect ratio so the polytope is never stretched on non-square terminals.
///
/// The window's *visual* aspect ratio is `(width / height) / CELL_ASPECT`, because each character
/// cell is ~2× taller than wide. Whichever axis is the limiting dimension keeps the full half-extent;
/// the other is scaled to match so one world unit maps to the same number of pixels on both axes.
fn viewport_bounds(width: u16, height: u16, world_half: f64) -> ([f64; 2], [f64; 2]) {
    let w = (width as f64).max(1.0);
    let h = (height as f64).max(1.0);
    let aspect = w / (h * CELL_ASPECT);
    if aspect >= 1.0 {
        // Wider than the visual-square ratio: height is the limiting dimension; widen x to match.
        (
            [-world_half * aspect, world_half * aspect],
            [-world_half, world_half],
        )
    } else {
        // Taller than the visual-square ratio: width is the limiting dimension; lengthen y to match.
        (
            [-world_half, world_half],
            [-world_half / aspect, world_half / aspect],
        )
    }
}

/// Draw a small "PAUSED" indicator near the top-center of `area`, readable over the wireframe.
fn draw_paused_badge(frame: &mut Frame, area: Rect) {
    let style = Style::default().bold().fg(Color::Black).bg(Color::Yellow);
    let line = Line::from(Span::styled(" ⏸ PAUSED ", style));
    let width = (line.width() as u16).min(area.width);
    if width == 0 || area.height == 0 {
        return;
    }
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    frame
        .buffer_mut()
        .set_stringn(x, area.y, " ⏸ PAUSED ", width as usize, style);
}

/// Render the polytope-picker overlay as a tabbed modal: a row of section tabs across the top,
/// then only the active tab's polytopes below. The current polytope is marked and the cursor
/// highlighted. Drawn on top of the scene as a centered modal.
pub fn draw_picker(
    frame: &mut Frame,
    area: Rect,
    polytopes: &[Polytope],
    tabs: &[PickerTab],
    active_tab: usize,
    cursor: usize,
    current_index: usize,
) {
    // Build the display lines.
    //
    // Every span pins an explicit foreground *and* background. Relying on ratatui's default
    // (`Color::Reset`) would make a cell fall back to the terminal's ambient color — which, in
    // these rows, is being set by the cyan wireframe drawn behind the modal — so the text would
    // appear tinted by the polytope. An explicit `bg(Color::Black)` also keeps the modal opaque.
    let mut lines: Vec<Line> = Vec::with_capacity(tabs.len() + 4);

    // Tab bar: one span per section (using the short labels so it fits narrow terminals),
    // active tab highlighted, separated by " | ".
    let mut tab_spans: Vec<Span> =
        Vec::with_capacity(tabs.len().saturating_mul(2).saturating_sub(1));
    for (i, tab) in tabs.iter().enumerate() {
        if i > 0 {
            tab_spans.push(Span::styled(
                " | ",
                Style::default().fg(Color::DarkGray).bg(Color::Black),
            ));
        }
        let style = if i == active_tab {
            Style::default().bold().fg(Color::White).bg(Color::Cyan)
        } else {
            Style::default().fg(Color::Gray).bg(Color::Black)
        };
        tab_spans.push(Span::styled(format!(" {} ", tab.short), style));
    }
    lines.push(Line::from(tab_spans));
    lines.push(Line::default()); // spacer between the tab bar and the list.

    // Only the active tab's items are shown in this view, under its full section label.
    if let Some(tab) = tabs.get(active_tab) {
        lines.push(Line::from(Span::styled(
            format!("  {}", tab.label),
            Style::default().bold().fg(Color::DarkGray).bg(Color::Black),
        )));
        for (pos, &i) in tab.items.iter().enumerate() {
            let is_cursor = pos == cursor;
            let is_current = i == current_index;
            let name = polytopes[i].name;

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
        }
    }

    lines.push(Line::from(Span::styled(
        "  ←/→ or h/l or Tab: tabs · ↑/↓ move · Enter select · Esc close",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visually_square_window_is_symmetric() {
        // A window 2× as wide as tall (in cells) is visually square, so both axes get the full
        // half-extent.
        let (xb, yb) = viewport_bounds(80, 40, 3.0);
        assert_eq!(xb, [-3.0, 3.0]);
        assert_eq!(yb, [-3.0, 3.0]);
    }

    #[test]
    fn zoom_in_shrinks_viewport() {
        // A smaller world_half (zoomed in) yields a tighter viewport on both axes.
        let (_, yb_far) = viewport_bounds(80, 40, 3.0);
        let (_, yb_near) = viewport_bounds(80, 40, 1.5);
        assert!(yb_near[0] > yb_far[0] && yb_near[1] < yb_far[1]);
    }

    #[test]
    fn wide_window_widens_x() {
        // A window wider than the visual-square ratio widens x so pixels-per-world-unit match.
        let (xb, yb) = viewport_bounds(160, 40, 3.0);
        assert_eq!(yb, [-3.0, 3.0]);
        assert_eq!(xb, [-6.0, 6.0]); // aspect = 160 / (40 * 2) = 2.0
    }

    #[test]
    fn tall_window_lengthens_y() {
        // A window taller than the visual-square ratio lengthens y to keep a true 1:1 shape.
        let (xb, yb) = viewport_bounds(40, 40, 3.0);
        assert_eq!(xb, [-3.0, 3.0]);
        assert_eq!(yb, [-6.0, 6.0]); // aspect = 40 / (40 * 2) = 0.5 -> y scaled by 1/0.5 = 2
    }

    #[test]
    fn pixels_per_world_unit_are_equal() {
        // The core invariant: for any window, one world unit maps to the same number of pixels on
        // both axes (accounting for the ~2:1 cell aspect ratio), so the polytope is never stretched.
        let (xb, yb) = viewport_bounds(100, 30, 3.0);
        let x_range = xb[1] - xb[0];
        let y_range = yb[1] - yb[0];
        let lhs = 100.0 / x_range;
        let rhs = (30.0 * CELL_ASPECT) / y_range;
        assert!((lhs - rhs).abs() < 1e-9);
    }

    #[test]
    fn degenerate_size_is_clamped() {
        // Zero width/height must not divide by zero and must yield finite bounds.
        let (xb, yb) = viewport_bounds(0, 0, 3.0);
        assert!(xb[0].is_finite() && xb[1].is_finite());
        assert!(yb[0].is_finite() && yb[1].is_finite());
    }
}
