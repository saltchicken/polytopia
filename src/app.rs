//! Application state and the TUI event loop.

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::DefaultTerminal;

use crate::geometry::{Plane, Rotation};
use crate::polytopes::Polytope;
use crate::render;

/// Frame interval for the animation loop (~60 fps).
const TICK: Duration = Duration::from_millis(16);
/// Global speed multiplier bounds (adjusted with ↑/↓).
const MIN_SCALE: f64 = 0.1;
const MAX_SCALE: f64 = 5.0;

/// All the mutable state the TUI needs between frames.
struct App {
    polytopes: Vec<Polytope>,
    index: usize,
    /// The two planes we animate (chosen by the current shape's dimension).
    planes: [Plane; 2],
    /// Current angle (radians) for each animated plane.
    angles: [f64; 2],
    /// Base spin speed (rad/s) for each animated plane.
    speeds: [f64; 2],
    /// Global speed multiplier applied to `speeds` (↑/↓).
    scale: f64,
    running: bool,
}

impl App {
    fn new() -> Self {
        let mut app = Self {
            polytopes: Polytope::all(),
            index: 0,
            planes: [Plane::YZ, Plane::XZ],
            angles: [0.0; 2],
            speeds: [0.6, 1.0],
            scale: 1.0,
            running: true,
        };
        app.reset_spin();
        app
    }

    /// The currently selected polytope.
    fn current(&self) -> &Polytope {
        &self.polytopes[self.index]
    }

    /// Pick the animated planes and reset angles/speeds for the current shape's dimension.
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

    /// Cycle to the next/previous shape (wrapping) and reset the spin.
    fn step(&mut self, delta: isize) {
        let n = self.polytopes.len();
        self.index = (self.index as isize + delta).rem_euclid(n as isize) as usize;
        self.reset_spin();
    }

    /// Jump directly to a shape by 1-based position.
    fn jump(&mut self, one_based: usize) {
        if one_based >= 1 && one_based <= self.polytopes.len() {
            self.index = one_based - 1;
            self.reset_spin();
        }
    }

    /// Handle a single key press.
    fn on_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => self.running = false,
            KeyCode::Up => self.scale = (self.scale * 1.2).min(MAX_SCALE),
            KeyCode::Down => self.scale = (self.scale / 1.2).max(MIN_SCALE),
            KeyCode::Char(']') => self.step(1),
            KeyCode::Char('[') => self.step(-1),
            KeyCode::Char(c) if c.is_ascii_digit() => {
                let d = (c as u8 - b'0') as usize;
                if d != 0 {
                    self.jump(d);
                }
            }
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
        terminal.draw(|frame| render::draw_polytope(frame, frame.area(), app.current(), &rot))?;

        if event::poll(TICK)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => app.on_key(key.code),
                _ => {}
            }
        }

        // Advance the animation based on elapsed time so speed is frame-rate independent.
        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f64();
        last_tick = now;
        app.advance(dt);
    }

    Ok(())
}
