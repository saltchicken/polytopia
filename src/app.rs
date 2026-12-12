//! Application state and the TUI event loop.

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::DefaultTerminal;

use crate::geometry::{Plane, Rotation};
use crate::polytopes::{PickerRow, Polytope};
use crate::render;

/// Frame interval for the animation loop (~60 fps).
const TICK: Duration = Duration::from_millis(16);
/// Global speed multiplier bounds (adjusted with ↑/↓).
const MIN_SCALE: f64 = 0.1;
const MAX_SCALE: f64 = 5.0;
/// Zoom bounds (adjusted with +/-): >1 magnifies the polytope, <1 shrinks it.
const MIN_ZOOM: f64 = 0.5;
const MAX_ZOOM: f64 = 4.0;

/// All the mutable state the TUI needs between frames.
struct App {
    polytopes: Vec<Polytope>,
    index: usize,
    /// The two planes we animate (chosen by the current polytope's dimension).
    planes: [Plane; 2],
    /// Current angle (radians) for each animated plane.
    angles: [f64; 2],
    /// Base spin speed (rad/s) for each animated plane.
    speeds: [f64; 2],
    /// Global speed multiplier applied to `speeds` (↑/↓).
    scale: f64,
    /// Whether the polytope-picker overlay is open.
    picker_open: bool,
    /// Cursor position over the picker's selectable items (headers are skipped).
    picker_cursor: usize,
    /// The picker rows (grouped by dimension), computed once at startup.
    picker_rows: Vec<PickerRow>,
    /// Whether the window chrome (border + hotkey-hint title) is shown. Off by default;
    /// toggled live with `b`.
    show_chrome: bool,
    /// Whether the animation is frozen (toggled live with `space`).
    paused: bool,
    /// Zoom level applied to the viewport (>1 magnifies). Adjusted with `+`/`-`.
    zoom: f64,
    running: bool,
}

impl App {
    fn new() -> Self {
        let polytopes = Polytope::all();
        let picker_rows = Polytope::picker_rows(&polytopes);
        let mut app = Self {
            polytopes,
            index: 0,
            planes: [Plane::YZ, Plane::XZ],
            angles: [0.0; 2],
            speeds: [0.6, 1.0],
            scale: 1.0,
            picker_open: false,
            picker_cursor: 0,
            picker_rows,
            show_chrome: false,
            paused: false,
            zoom: 1.0,
            running: true,
        };
        app.reset_spin();
        app
    }

    /// The currently selected polytope.
    fn current(&self) -> &Polytope {
        &self.polytopes[self.index]
    }

    /// Pick the animated planes and reset angles/speeds for the current polytope's dimension.
    fn reset_spin(&mut self) {
        if self.current().is_3d() {
            // Rotate around the X and Y axes == rotate in the YZ and XZ planes.
            self.planes = [Plane::YZ, Plane::XZ];
            self.speeds = [0.6, 1.0];
        } else {
            // Classic 4D tumble: spin in the XW plane plus a 3D YZ spin.
            self.planes = [Plane::XW, Plane::YZ];
            self.speeds = [0.8, 1.2];
        }
        self.angles = [0.0; 2];
    }

    /// The combined rotation to apply this frame.
    fn rotation(&self) -> Rotation {
        Rotation {
            steps: vec![
                (self.planes[0], self.angles[0]),
                (self.planes[1], self.angles[1]),
            ],
        }
    }

    /// Advance the animation by `dt` seconds (frame-rate independent).
    fn advance(&mut self, dt: f64) {
        for i in 0..2 {
            self.angles[i] += self.speeds[i] * self.scale * dt;
        }
    }

    /// Cycle to the next/previous polytope (wrapping) and reset the spin.
    fn step(&mut self, delta: isize) {
        let n = self.polytopes.len();
        self.index = (self.index as isize + delta).rem_euclid(n as isize) as usize;
        self.reset_spin();
    }

    /// Number of selectable polytopes in the picker (rows that are [`PickerRow::Item`]).
    fn picker_item_count(&self) -> usize {
        self.picker_rows
            .iter()
            .filter(|r| matches!(r, PickerRow::Item(_)))
            .count()
    }

    /// Map a cursor position (over selectable items only) to the polytope index it points at.
    fn picker_polytope_at(&self, cursor: usize) -> Option<usize> {
        let mut seen = 0usize;
        for row in &self.picker_rows {
            if let PickerRow::Item(i) = row {
                if seen == cursor {
                    return Some(*i);
                }
                seen += 1;
            }
        }
        None
    }

    /// Open the picker with the cursor resting on the currently selected polytope.
    fn open_picker(&mut self) {
        let mut seen = 0usize;
        for row in &self.picker_rows {
            if let PickerRow::Item(i) = row {
                if *i == self.index {
                    self.picker_cursor = seen;
                    break;
                }
                seen += 1;
            }
        }
        self.picker_open = true;
    }

    /// Move the picker cursor by `delta` (wrapping over selectable items).
    fn move_picker(&mut self, delta: isize) {
        let n = self.picker_item_count();
        if n == 0 {
            return;
        }
        self.picker_cursor = (self.picker_cursor as isize + delta).rem_euclid(n as isize) as usize;
    }

    /// Confirm the picker: select the polytope under the cursor and close.
    fn confirm_picker(&mut self) {
        if let Some(i) = self.picker_polytope_at(self.picker_cursor) {
            self.index = i;
            self.reset_spin();
        }
        self.picker_open = false;
    }

    /// Handle a single key press.
    fn on_key(&mut self, code: KeyCode) {
        if self.picker_open {
            self.on_picker_key(code);
            return;
        }
        match code {
            KeyCode::Char('q') | KeyCode::Esc => self.running = false,
            KeyCode::Up => self.scale = (self.scale * 1.2).min(MAX_SCALE),
            KeyCode::Down => self.scale = (self.scale / 1.2).max(MIN_SCALE),
            KeyCode::Char('+') | KeyCode::Char('=') => self.zoom = (self.zoom * 1.2).min(MAX_ZOOM),
            KeyCode::Char('-') | KeyCode::Char('_') => self.zoom = (self.zoom / 1.2).max(MIN_ZOOM),
            KeyCode::Char(']') => self.step(1),
            KeyCode::Char('[') => self.step(-1),
            KeyCode::Char('/') | KeyCode::Tab => self.open_picker(),
            KeyCode::Char(' ') => self.paused = !self.paused,
            KeyCode::Char('b') => self.show_chrome = !self.show_chrome,
            _ => {}
        }
    }

    /// Handle a key press while the picker overlay is open.
    fn on_picker_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => self.picker_open = false,
            KeyCode::Up | KeyCode::Char('k') => self.move_picker(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_picker(1),
            KeyCode::Enter => self.confirm_picker(),
            _ => {}
        }
    }
}

/// Run the TUI event loop until the user quits.
pub fn run(mut terminal: DefaultTerminal) -> io::Result<()> {
    let mut app = App::new();
    let mut last_tick = Instant::now();

    while app.running {
        let rot = app.rotation();
        terminal.draw(|frame| {
            let area = frame.area();
            render::draw_polytope(
                frame,
                area,
                app.current(),
                &rot,
                app.show_chrome,
                app.zoom,
                app.paused,
            );
            if app.picker_open {
                render::draw_picker(
                    frame,
                    area,
                    &app.polytopes,
                    &app.picker_rows,
                    app.picker_cursor,
                    app.index,
                );
            }
        })?;

        if event::poll(TICK)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => app.on_key(key.code),
                _ => {}
            }
        }

        // Advance the animation based on elapsed time so speed is frame-rate independent.
        // Skipped while paused so the shape holds still (the frame is still redrawn each tick,
        // so toggling chrome or resizing stays responsive).
        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f64();
        last_tick = now;
        if !app.paused {
            app.advance(dt);
        }
    }

    Ok(())
}
