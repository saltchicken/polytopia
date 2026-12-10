//! tesseract — a terminal TUI that renders a rotating 3D cube.
//!
//! The cube is drawn as a wireframe using ratatui's [`Canvas`] widget: its 8 vertices are
//! rotated in 3D, perspective-projected onto the screen plane, and shaded by depth so nearer
//! edges appear brighter. Arrow keys adjust the spin speed; `q` or `Esc` quits.

mod cube;

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::canvas::{Canvas, Line as CanvasLine, Points};
use ratatui::widgets::{Block, Borders};

/// Camera distance from the cube center (larger = less perspective distortion).
const CAMERA_DISTANCE: f64 = 5.0;
/// Half-extent of the world-space viewport used to fit the cube on screen.
const WORLD_HALF: f64 = 4.0;
/// Frame interval for the animation loop (~60 fps).
const TICK: Duration = Duration::from_millis(16);
/// Maximum magnitude (rad/s) the spin speed can be nudged to with the arrow keys.
const MAX_SPEED: f64 = 4.0;

fn main() -> io::Result<()> {
    let terminal = ratatui::init();
    let result = run(terminal);
    ratatui::restore();
    result
}

/// Run the TUI event loop until the user quits.
fn run(mut terminal: ratatui::DefaultTerminal) -> io::Result<()> {
    // Initial tilt so the cube reads as 3D on the very first frame.
    let mut angle_x: f64 = 0.5;
    let mut angle_y: f64 = 0.0;
    // Spin speeds in radians per second (adjustable with the arrow keys).
    let mut speed_x: f64 = 0.6;
    let mut speed_y: f64 = 1.0;
    let mut last_tick = Instant::now();

    loop {
        terminal.draw(|frame| draw_cube(frame, frame.area(), angle_x, angle_y))?;

        if event::poll(TICK)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                    KeyCode::Up => speed_y = (speed_y + 0.3).min(MAX_SPEED),
                    KeyCode::Down => speed_y = (speed_y - 0.3).max(-MAX_SPEED),
                    KeyCode::Left => speed_x = (speed_x - 0.3).max(-MAX_SPEED),
                    KeyCode::Right => speed_x = (speed_x + 0.3).min(MAX_SPEED),
                    _ => {}
                },
                _ => {}
            }
        }

        // Advance the animation based on elapsed time so speed is frame-rate independent.
        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f64();
        last_tick = now;
        angle_x += speed_x * dt;
        angle_y += speed_y * dt;
    }
}

/// Render the cube wireframe into `area`, shaded by depth.
fn draw_cube(frame: &mut Frame, area: Rect, angle_x: f64, angle_y: f64) {
    let points = cube::project_cube(angle_x, angle_y, 0.0, CAMERA_DISTANCE);

    // Depth range across the vertices, used to map depth -> brightness.
    let min_depth = points.iter().map(|p| p.2).fold(f64::INFINITY, f64::min);
    let max_depth = points.iter().map(|p| p.2).fold(f64::NEG_INFINITY, f64::max);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" tesseract · rotating cube   ↑↓: Y-spin  ←→: X-spin  q: quit ");

    // Fit the cube to the inner area (inside the border) while preserving its aspect ratio so it
    // is not stretched on non-square terminals.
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
            for (a, b) in cube::EDGES {
                let (x1, y1, z1) = points[a];
                let (x2, y2, z2) = points[b];
                let color = shade((z1 + z2) / 2.0, min_depth, max_depth);
                ctx.draw(&CanvasLine::new(x1, y1, x2, y2, color));
            }
            // Vertices as bright dots on top of the edges.
            let mut vertex_pts = [(0.0_f64, 0.0); 8];
            for (i, p) in points.iter().enumerate() {
                vertex_pts[i] = (p.0, p.1);
            }
            ctx.draw(&Points::new(&vertex_pts, Color::White));
        });

    frame.render_widget(canvas, area);
}

/// Map a rotated depth value to a cyan shade; nearer points are brighter.
fn shade(depth: f64, min_depth: f64, max_depth: f64) -> Color {
    let t = if max_depth > min_depth {
        (depth - min_depth) / (max_depth - min_depth)
    } else {
        0.5
    };
    let v = (90.0 + 165.0 * t.clamp(0.0, 1.0)) as u8;
    Color::Rgb(0, v, v)
}
