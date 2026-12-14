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

/// A nested polytope drawn inside the primary (outer) polytope. Each nested layer has its own
/// rotation and relative scale so multiple shapes can be stacked concentrically.
pub struct NestedPolytope<'a> {
    pub poly: &'a Polytope,
    pub rot: &'a Rotation,
    pub scale: f64,
}

/// Which polytope slot the picker overlay is selecting for: the outer shape, or one of the
/// nested layers (by index).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerTarget {
    Outer,
    Nested(usize),
}

impl PickerTarget {
    /// True when this target is a nested layer (as opposed to the outer polytope).
    pub fn is_nested(&self) -> bool {
        matches!(self, Self::Nested(_))
    }
}

/// Base hue direction for a polytope layer. Layer 0 is the outer shape; layers 1.. are the nested
/// shapes, each in a distinct color so concentric wireframes stay visually separable.
fn base_hue(layer: usize) -> (f64, f64, f64) {
    match layer {
        0 => (0.0, 1.0, 1.0),   // cyan (outer)
        1 => (1.0, 0.68, 0.12), // amber
        2 => (1.0, 0.35, 0.75), // magenta
        _ => (0.35, 1.0, 0.45), // green
    }
}

/// A projected wireframe primitive tagged with its 3D depth for back-to-front painter's ordering.
#[derive(Debug, Clone, Copy)]
enum DrawPrimitive {
    Edge {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        depth: f64,
        color: Color,
    },
    Vertex {
        x: f64,
        y: f64,
        depth: f64,
        color: Color,
    },
}

impl DrawPrimitive {
    fn depth(&self) -> f64 {
        match *self {
            Self::Edge { depth, .. } | Self::Vertex { depth, .. } => depth,
        }
    }

    fn kind_order(&self) -> u8 {
        match self {
            Self::Edge { .. } => 0,
            Self::Vertex { .. } => 1,
        }
    }
}

/// Project `poly` (scaled by `scale` and rotated by `rot`) into depth-shaded wireframe primitives.
fn push_polytope_primitives(
    out: &mut Vec<DrawPrimitive>,
    poly: &Polytope,
    rot: &Rotation,
    scale: f64,
    layer: usize,
) {
    let points: Vec<(f64, f64, f64)> = poly
        .vertices
        .iter()
        .map(|v| project_vertex(v.scale(scale), rot, CAMERA_4D, CAMERA_3D))
        .collect();

    let min_depth = points.iter().map(|p| p.2).fold(f64::INFINITY, f64::min);
    let max_depth = points.iter().map(|p| p.2).fold(f64::NEG_INFINITY, f64::max);

    for &(a, b) in &poly.edges {
        let (x1, y1, z1) = points[a];
        let (x2, y2, z2) = points[b];
        let depth = (z1 + z2) / 2.0;
        let color = shade(depth, min_depth, max_depth, layer);
        out.push(DrawPrimitive::Edge {
            x1,
            y1,
            x2,
            y2,
            depth,
            color,
        });
    }

    for &(x, y, z) in &points {
        let color = shade(z, min_depth, max_depth, layer);
        out.push(DrawPrimitive::Vertex {
            x,
            y,
            depth: z,
            color,
        });
    }
}

/// Build the combined, back-to-front sorted list of primitives for the outer polytope and any
/// number of nested layers.
fn build_draw_list(
    poly: &Polytope,
    rot: &Rotation,
    nested: &[NestedPolytope<'_>],
) -> Vec<DrawPrimitive> {
    let mut primitives = Vec::new();
    push_polytope_primitives(&mut primitives, poly, rot, 1.0, 0);
    for (i, n) in nested.iter().enumerate() {
        push_polytope_primitives(&mut primitives, n.poly, n.rot, n.scale, i + 1);
    }
    primitives.sort_by(|a, b| {
        a.depth()
            .total_cmp(&b.depth())
            .then_with(|| a.kind_order().cmp(&b.kind_order()))
    });
    primitives
}

/// Render `poly` (rotated by `rot`) into `area`, shaded by depth so nearer edges are brighter.
/// Any nested layers in `nested` are also rendered inside `poly`, each in a contrasting palette,
/// sorted back-to-front with the outer wireframe so near outer edges pass in front of the inner
/// shapes.
///
/// The polytope fills the whole `area` (no surrounding border); hotkey help is shown in a
/// separate modal (see [`draw_help`]). `zoom` scales the viewport (>1 magnifies, <1 shrinks), and
/// when `paused` a small "PAUSED" badge is drawn over the scene.
pub fn draw_polytope(
    frame: &mut Frame,
    area: Rect,
    poly: &Polytope,
    rot: &Rotation,
    nested: &[NestedPolytope<'_>],
    zoom: f64,
    paused: bool,
) {
    let primitives = build_draw_list(poly, rot, nested);

    // Fit the polytope to the area with a true 1:1 aspect ratio so it keeps its proportions on any
    // terminal shape and is never stretched. The bounds compensate for both the window's
    // dimensions and the ~2:1 cell aspect ratio. Zoom scales the viewport half-extent: >1 magnifies.
    let inner_area = area;
    let world_half = WORLD_HALF / zoom;
    let (x_bounds, y_bounds) = viewport_bounds(inner_area.width, inner_area.height, world_half);

    let canvas = Canvas::default()
        .x_bounds(x_bounds)
        .y_bounds(y_bounds)
        .block(Block::default())
        .paint(|ctx| {
            for item in &primitives {
                match *item {
                    DrawPrimitive::Edge {
                        x1,
                        y1,
                        x2,
                        y2,
                        color,
                        ..
                    } => ctx.draw(&CanvasLine::new(x1, y1, x2, y2, color)),
                    DrawPrimitive::Vertex { x, y, color, .. } => {
                        ctx.draw(&Points::new(&[(x, y)], color))
                    }
                }
            }
        });

    frame.render_widget(canvas, area);

    if paused {
        draw_paused_badge(frame, inner_area);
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

/// A solid, fully-bright color for a layer's base hue (used to tint the active-layer badge so it
/// matches the concentric wireframe it refers to).
fn layer_badge_color(layer: usize) -> Color {
    let (r, g, b) = base_hue(layer);
    Color::Rgb((255.0 * r) as u8, (255.0 * g) as u8, (255.0 * b) as u8)
}

/// Draw a small "layer N / M" indicator in the top-left of `area`, colored to match the active
/// nested layer's wireframe hue so it is obvious which concentric layer the editing keys (`;`/`'`,
/// `{`/`}`, etc.) currently target. Placed at the top-left so it never collides with the
/// top-center PAUSED badge.
///
/// `hue_layer` is the render-layer index (0 = outer, 1+ = nested) that the active slot's wireframe
/// actually uses in `build_draw_list`, computed by the caller via `App::active_hue_layer()`.
pub fn draw_layer_badge(
    frame: &mut Frame,
    area: Rect,
    active: usize,
    total: usize,
    hue_layer: usize,
) {
    if total == 0 || area.height == 0 {
        return;
    }
    let text = format!(" layer {} / {} ", active + 1, total);
    let width = (text.chars().count() as u16).min(area.width);
    if width == 0 {
        return;
    }
    let style = Style::default()
        .bold()
        .fg(layer_badge_color(hue_layer))
        .bg(Color::Black);
    frame
        .buffer_mut()
        .set_stringn(area.x, area.y, &text, width as usize, style);
}

/// Render the polytope-picker overlay: the active section's label at the top, then its
/// polytopes below (other sections are reached by tabbing with ←/→, h/l, or Tab). The current
/// polytope is marked and the cursor highlighted. Drawn on top of the scene as a centered modal.
#[allow(clippy::too_many_arguments)]
pub fn draw_picker(
    frame: &mut Frame,
    area: Rect,
    polytopes: &[Polytope],
    tabs: &[PickerTab],
    active_tab: usize,
    cursor: usize,
    current_index: Option<usize>,
    target: PickerTarget,
) {
    // Build the display lines.
    //
    // Every span pins an explicit foreground *and* background. Relying on ratatui's default
    // (`Color::Reset`) would make a cell fall back to the terminal's ambient color — which, in
    // these rows, is being set by the cyan wireframe drawn behind the modal — so the text would
    // appear tinted by the polytope. An explicit `bg(Color::Black)` also keeps the modal opaque.
    let mut lines: Vec<Line> = Vec::new();
    let current_fg = match target {
        PickerTarget::Outer => Color::Cyan,
        PickerTarget::Nested(_) => Color::Yellow,
    };

    // Only the active section is shown at the top (its full label), followed by its items.
    if let Some(tab) = tabs.get(active_tab) {
        lines.push(Line::from(Span::styled(
            format!("  {}", tab.label),
            Style::default().bold().fg(Color::DarkGray).bg(Color::Black),
        )));
        for (pos, &i) in tab.items.iter().enumerate() {
            let is_cursor = pos == cursor;
            let is_current = current_index == Some(i);
            let name = polytopes[i].name;

            // Neutral, self-contained base style: explicit fg + opaque black bg.
            let mut style = Style::default().fg(Color::Gray).bg(Color::Black);
            if is_current {
                style = style.fg(current_fg);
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

    let hint = if target.is_nested() {
        "  ←/→ or h/l or Tab: tabs · ↑/↓ move · Enter select · x/Bksp clear · Esc close"
    } else {
        "  ←/→ or h/l or Tab: tabs · ↑/↓ move · Enter select · Esc close"
    };
    lines.push(Line::from(Span::styled(
        hint,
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

    let title = match target {
        PickerTarget::Outer => " Choose polytope ".to_string(),
        PickerTarget::Nested(slot) => format!(" Choose nested polytope [layer {}] ", slot + 1),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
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

/// Render a help modal listing every hotkey, centered over the scene. Drawn on top of the
/// rotating polytope as an opaque card (the same technique as [`draw_picker`]) so the wireframe
/// behind it neither shows through nor tints the text.
pub fn draw_help(frame: &mut Frame, area: Rect) {
    let rows: [(&str, &str); 13] = [
        ("↑ / ↓", "spin speed"),
        ("+ / -", "zoom"),
        ("[ / ]", "cycle outer polytope"),
        ("; / '", "switch nested layer"),
        ("{ / }", "cycle active nested polytope"),
        ("< / >", "active nested size"),
        ("/", "pick outer polytope"),
        ("i", "pick active nested polytope"),
        ("I", "toggle active nested on/off"),
        ("x", "clear active nested polytope"),
        ("space", "pause / resume"),
        ("? / h", "show this help"),
        ("q / Esc", "quit"),
    ];

    let key_w = rows
        .iter()
        .map(|(k, _)| k.chars().count())
        .max()
        .unwrap_or(4);
    let mut lines: Vec<Line> = Vec::new();
    for (key, desc) in rows {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:<width$}", key, width = key_w + 2),
                Style::default().fg(Color::Cyan).bg(Color::Black),
            ),
            Span::styled(
                desc.to_string(),
                Style::default().fg(Color::Gray).bg(Color::Black),
            ),
        ]));
    }
    lines.push(Line::from(Span::styled(
        "  ? / h or Esc: close",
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
        .title(" Help ")
        .style(Style::default().fg(Color::Gray).bg(Color::Black));

    // Fill the modal area with a solid, fully-specified background so the rotating polytope drawn
    // behind it neither shows through nor tints the text.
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

/// Map a depth value to a shade of the given layer's base hue; nearer points are brighter.
fn shade(depth: f64, min_depth: f64, max_depth: f64, layer: usize) -> Color {
    let t = if max_depth > min_depth {
        (depth - min_depth) / (max_depth - min_depth)
    } else {
        0.5
    };
    let v = 90.0 + 165.0 * t.clamp(0.0, 1.0);
    let (r, g, b) = base_hue(layer);
    Color::Rgb((v * r) as u8, (v * g) as u8, (v * b) as u8)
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

    #[test]
    fn build_draw_list_includes_all_layers_and_sorts_by_depth() {
        let outer = Polytope::cube();
        let inner_poly = Polytope::tetrahedron();
        let rot = Rotation::identity();
        let nested = [NestedPolytope {
            poly: &inner_poly,
            rot: &rot,
            scale: 0.45,
        }];
        let list = build_draw_list(&outer, &rot, &nested);

        // Total primitives = outer edges + outer vertices + inner edges + inner vertices.
        let expected_len = outer.edges.len()
            + outer.vertices.len()
            + inner_poly.edges.len()
            + inner_poly.vertices.len();
        assert_eq!(list.len(), expected_len);

        // Must be monotonically non-decreasing in depth (back-to-front painter's order).
        for pair in list.windows(2) {
            assert!(
                pair[0].depth() <= pair[1].depth(),
                "primitives not sorted by depth: {} > {}",
                pair[0].depth(),
                pair[1].depth()
            );
        }
    }

    #[test]
    fn nested_polytope_projects_within_outer_extent() {
        let outer = Polytope::cube();
        let inner_poly = Polytope::cube();
        let rot = Rotation::identity();
        let nested = [NestedPolytope {
            poly: &inner_poly,
            rot: &rot,
            scale: 0.45,
        }];
        let outer_only = build_draw_list(&outer, &rot, &[]);
        let with_inner = build_draw_list(&outer, &rot, &nested);

        let max_outer_depth = outer_only
            .iter()
            .map(DrawPrimitive::depth)
            .fold(f64::NEG_INFINITY, f64::max);
        let min_outer_depth = outer_only
            .iter()
            .map(DrawPrimitive::depth)
            .fold(f64::INFINITY, f64::min);

        // Outer front-most primitives must still sit strictly in front of the inner cube, and
        // outer back-most primitives strictly behind it.
        assert!(with_inner.last().unwrap().depth() == max_outer_depth);
        assert!(with_inner.first().unwrap().depth() == min_outer_depth);
    }

    #[test]
    fn layers_produce_distinct_colors() {
        let outer = shade(1.0, 0.0, 1.0, 0);
        let nested = shade(1.0, 0.0, 1.0, 1);
        assert_ne!(outer, nested);
        assert_eq!(outer, Color::Rgb(0, 255, 255));
        // Each layer must be a distinct hue.
        let l2 = shade(1.0, 0.0, 1.0, 2);
        let l3 = shade(1.0, 0.0, 1.0, 3);
        assert_ne!(outer, l2);
        assert_ne!(nested, l2);
        assert_ne!(l2, l3);
    }

    #[test]
    fn draw_polytope_renders_nested_polytope() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        let outer = Polytope::tesseract();
        let inner_poly = Polytope::octahedron();
        let rot = Rotation::identity();
        let nested = [NestedPolytope {
            poly: &inner_poly,
            rot: &rot,
            scale: 0.45,
        }];

        terminal
            .draw(|frame| {
                draw_polytope(frame, frame.area(), &outer, &rot, &nested, 1.0, false);
            })
            .unwrap();

        let buf = terminal.backend().buffer();

        // Both cyan (outer) and amber (inner) foreground colors should appear on the canvas.
        let mut has_cyan = false;
        let mut has_amber = false;
        for y in 0..40 {
            for x in 0..120 {
                if let Color::Rgb(r, g, b) = buf[(x, y)].fg {
                    if r == 0 && g > 0 && g == b {
                        has_cyan = true;
                    } else if r > 0 && g > 0 && b < g {
                        has_amber = true;
                    }
                }
            }
        }
        assert!(has_cyan, "expected cyan outer wireframe cells");
        assert!(has_amber, "expected amber inner wireframe cells");
    }

    #[test]
    fn draw_help_renders_hotkey_list() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).unwrap();

        terminal
            .draw(|frame| {
                draw_help(frame, frame.area());
            })
            .unwrap();

        let buf = terminal.backend().buffer();
        let all_text: String = (0..30)
            .map(|y| (0..100).map(|x| buf[(x, y)].symbol()).collect::<String>())
            .collect();
        assert!(all_text.contains("Help"));
        assert!(all_text.contains("spin speed"));
        assert!(all_text.contains("pick active nested polytope"));
        assert!(all_text.contains("switch nested layer"));
        assert!(all_text.contains("show this help"));
    }

    #[test]
    fn draw_picker_renders_inner_title() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).unwrap();
        let polytopes = Polytope::all();
        let tabs = Polytope::picker_tabs(&polytopes);

        terminal
            .draw(|frame| {
                draw_picker(
                    frame,
                    frame.area(),
                    &polytopes,
                    &tabs,
                    0,
                    0,
                    Some(0),
                    PickerTarget::Nested(0),
                );
            })
            .unwrap();

        let buf = terminal.backend().buffer();
        let all_text: String = (0..30)
            .map(|y| (0..100).map(|x| buf[(x, y)].symbol()).collect::<String>())
            .collect();
        assert!(all_text.contains("Choose nested polytope"));
        assert!(all_text.contains("[layer 1]"));
        assert!(all_text.contains("x/Bksp clear"));
    }

    #[test]
    fn draw_layer_badge_shows_active_layer_and_color() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).unwrap();

        // Active slot index 1 of 3, all slots populated → hue_layer = 2 (magenta).
        terminal
            .draw(|frame| {
                draw_layer_badge(frame, frame.area(), 1, 3, 2);
            })
            .unwrap();

        let buf = terminal.backend().buffer();
        let all_text: String = (0..30)
            .map(|y| (0..100).map(|x| buf[(x, y)].symbol()).collect::<String>())
            .collect();
        assert!(all_text.contains("layer 2 / 3"));

        // The badge is tinted with the wireframe's hue (magenta for hue_layer 2), not amber.
        let mut has_magenta = false;
        for y in 0..30 {
            for x in 0..100 {
                if let Color::Rgb(r, g, b) = buf[(x, y)].fg
                    && r > 0
                    && b > g
                {
                    has_magenta = true;
                }
            }
        }
        assert!(
            has_magenta,
            "expected the active-layer badge to use the wireframe's hue (magenta for layer 2)"
        );
    }
}
