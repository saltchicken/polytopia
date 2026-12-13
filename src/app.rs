//! Application state and the TUI event loop.

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::DefaultTerminal;

use crate::geometry::{Plane, Rotation};
use crate::polytopes::{PickerTab, Polytope};
use crate::render::{self, InnerPolytope, PickerTarget};

/// Frame interval for the animation loop (~60 fps).
const TICK: Duration = Duration::from_millis(16);
/// Global speed multiplier bounds (adjusted with ↑/↓).
const MIN_SCALE: f64 = 0.1;
const MAX_SCALE: f64 = 5.0;
/// Zoom bounds (adjusted with +/-): >1 magnifies the polytope, <1 shrinks it.
const MIN_ZOOM: f64 = 0.5;
const MAX_ZOOM: f64 = 4.0;
/// Relative scale bounds for the optional inner polytope (adjusted with `<`/`>` or `,`/`.`).
const DEFAULT_INNER_SCALE: f64 = 0.45;
const MIN_INNER_SCALE: f64 = 0.20;
const MAX_INNER_SCALE: f64 = 0.85;
const INNER_SCALE_STEP: f64 = 0.05;

/// All the mutable state the TUI needs between frames.
struct App {
    polytopes: Vec<Polytope>,
    index: usize,
    /// Optional polytope rendered inside the primary (outer) polytope.
    inner_index: Option<usize>,
    /// Most recently selected inner polytope, restored when toggling with `I`.
    last_inner: Option<usize>,
    /// Relative radius multiplier for the inner polytope (fraction of outer radius).
    inner_scale: f64,
    /// The two planes we animate (chosen by the current polytope's dimension).
    planes: [Plane; 2],
    /// Current angle (radians) for each animated plane.
    angles: [f64; 2],
    /// Base spin speed (rad/s) for each animated plane.
    speeds: [f64; 2],
    /// Animated planes, angles, and speeds for the inner polytope.
    inner_planes: [Plane; 2],
    inner_angles: [f64; 2],
    inner_speeds: [f64; 2],
    /// Global speed multiplier applied to `speeds` (↑/↓).
    scale: f64,
    /// Whether the polytope-picker overlay is open.
    picker_open: bool,
    /// Which polytope slot (outer or inner) the picker is selecting for.
    picker_target: PickerTarget,
    /// The active picker tab (one per family section).
    picker_tab: usize,
    /// Cursor position over the active tab's selectable items.
    picker_cursor: usize,
    /// The picker tabs (one per family), computed once at startup.
    picker_tabs: Vec<PickerTab>,
    /// Whether the help modal (hotkey list) is open. Toggled live with `?` or `h`.
    help_open: bool,
    /// Whether the animation is frozen (toggled live with `space`).
    paused: bool,
    /// Zoom level applied to the viewport (>1 magnifies). Adjusted with `+`/`-`.
    zoom: f64,
    running: bool,
}

impl App {
    fn new() -> Self {
        let polytopes = Polytope::all();
        let picker_tabs = Polytope::picker_tabs(&polytopes);
        let mut app = Self {
            polytopes,
            index: 0,
            inner_index: None,
            last_inner: None,
            inner_scale: DEFAULT_INNER_SCALE,
            planes: [Plane::YZ, Plane::XZ],
            angles: [0.0; 2],
            speeds: [0.6, 1.0],
            inner_planes: [Plane::YZ, Plane::XZ],
            inner_angles: [0.0; 2],
            inner_speeds: [-0.9, 0.7],
            scale: 1.0,
            picker_open: false,
            picker_target: PickerTarget::Outer,
            picker_tab: 0,
            picker_cursor: 0,
            picker_tabs,
            help_open: false,
            paused: false,
            zoom: 1.0,
            running: true,
        };
        app.reset_spin();
        app
    }

    /// The currently selected outer polytope.
    fn current(&self) -> &Polytope {
        &self.polytopes[self.index]
    }

    /// The currently selected inner polytope, if any.
    fn inner(&self) -> Option<&Polytope> {
        self.inner_index.map(|i| &self.polytopes[i])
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

    /// Pick dimension-appropriate planes and counter-rotating speeds for the inner polytope.
    fn reset_inner_spin(&mut self) {
        let Some(inner) = self.inner() else {
            return;
        };
        if inner.is_3d() {
            self.inner_planes = [Plane::YZ, Plane::XZ];
            self.inner_speeds = [-0.9, 0.7];
        } else {
            self.inner_planes = [Plane::XW, Plane::YZ];
            self.inner_speeds = [-1.0, 0.9];
        }
        self.inner_angles = [0.0; 2];
    }

    /// Set or clear the inner polytope, resetting its spin when enabled.
    fn set_inner(&mut self, index: Option<usize>) {
        self.inner_index = index;
        if let Some(i) = index {
            self.last_inner = Some(i);
            self.reset_inner_spin();
        }
    }

    /// Toggle the inner polytope on/off, remembering the most recent choice.
    fn toggle_inner(&mut self) {
        if self.inner_index.is_some() {
            self.set_inner(None);
        } else {
            let fallback = self.last_inner.unwrap_or(self.index);
            self.set_inner(Some(fallback));
        }
    }

    /// The combined rotation to apply this frame to the outer polytope.
    fn rotation(&self) -> Rotation {
        Rotation {
            steps: vec![
                (self.planes[0], self.angles[0]),
                (self.planes[1], self.angles[1]),
            ],
        }
    }

    /// The combined rotation to apply this frame to the inner polytope.
    fn inner_rotation(&self) -> Rotation {
        Rotation {
            steps: vec![
                (self.inner_planes[0], self.inner_angles[0]),
                (self.inner_planes[1], self.inner_angles[1]),
            ],
        }
    }

    /// Advance the animation by `dt` seconds (frame-rate independent).
    fn advance(&mut self, dt: f64) {
        for i in 0..2 {
            self.angles[i] += self.speeds[i] * self.scale * dt;
            if self.inner_index.is_some() {
                self.inner_angles[i] += self.inner_speeds[i] * self.scale * dt;
            }
        }
    }

    /// Cycle to the next/previous outer polytope (wrapping) and reset the spin.
    fn step(&mut self, delta: isize) {
        let n = self.polytopes.len();
        self.index = (self.index as isize + delta).rem_euclid(n as isize) as usize;
        self.reset_spin();
    }

    /// Cycle the inner polytope through `None -> Some(0) -> ... -> Some(n - 1) -> None`.
    fn step_inner(&mut self, delta: isize) {
        let slots = self.polytopes.len() + 1;
        let current_slot = self.inner_index.map_or(0, |i| i + 1);
        let next_slot = (current_slot as isize + delta).rem_euclid(slots as isize) as usize;
        let next = if next_slot == 0 {
            None
        } else {
            Some(next_slot - 1)
        };
        self.set_inner(next);
    }

    /// Number of selectable items in the active tab.
    fn picker_item_count(&self) -> usize {
        self.picker_tabs
            .get(self.picker_tab)
            .map(|t| t.items.len())
            .unwrap_or(0)
    }

    /// Map a cursor position (within the active tab) to the polytope index it points at.
    fn picker_polytope_at(&self, cursor: usize) -> Option<usize> {
        self.picker_tabs
            .get(self.picker_tab)?
            .items
            .get(cursor)
            .copied()
    }

    /// Open the picker for `target` on the tab containing its active (or fallback) polytope.
    fn open_picker(&mut self, target: PickerTarget) {
        self.picker_target = target;
        let focus = match target {
            PickerTarget::Outer => self.index,
            PickerTarget::Inner => self.inner_index.or(self.last_inner).unwrap_or(self.index),
        };
        for (tab_idx, tab) in self.picker_tabs.iter().enumerate() {
            if let Some(pos) = tab.items.iter().position(|&i| i == focus) {
                self.picker_tab = tab_idx;
                self.picker_cursor = pos;
                break;
            }
        }
        self.picker_open = true;
    }

    /// Move the picker cursor by `delta` (wrapping within the active tab's items).
    fn move_picker(&mut self, delta: isize) {
        let n = self.picker_item_count();
        if n == 0 {
            return;
        }
        self.picker_cursor = (self.picker_cursor as isize + delta).rem_euclid(n as isize) as usize;
    }

    /// Switch to the next/previous tab (wrapping over all tabs), keeping the cursor in range.
    fn switch_tab(&mut self, delta: isize) {
        let n = self.picker_tabs.len();
        if n == 0 {
            return;
        }
        self.picker_tab = (self.picker_tab as isize + delta).rem_euclid(n as isize) as usize;
        let count = self.picker_item_count();
        self.picker_cursor = if count == 0 {
            0
        } else {
            self.picker_cursor % count
        };
    }

    /// Confirm the picker: assign the polytope under the cursor to the target slot and close.
    fn confirm_picker(&mut self) {
        if let Some(i) = self.picker_polytope_at(self.picker_cursor) {
            match self.picker_target {
                PickerTarget::Outer => {
                    self.index = i;
                    self.reset_spin();
                }
                PickerTarget::Inner => self.set_inner(Some(i)),
            }
        }
        self.picker_open = false;
    }

    /// Handle a single key press.
    fn on_key(&mut self, code: KeyCode) {
        if self.help_open {
            match code {
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('h') | KeyCode::Char('q') => {
                    self.help_open = false;
                }
                _ => {}
            }
            return;
        }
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
            KeyCode::Char('>') | KeyCode::Char('.') => {
                self.inner_scale = (self.inner_scale + INNER_SCALE_STEP).min(MAX_INNER_SCALE);
            }
            KeyCode::Char('<') | KeyCode::Char(',') => {
                self.inner_scale = (self.inner_scale - INNER_SCALE_STEP).max(MIN_INNER_SCALE);
            }
            KeyCode::Char(']') => self.step(1),
            KeyCode::Char('[') => self.step(-1),
            KeyCode::Char('}') => self.step_inner(1),
            KeyCode::Char('{') => self.step_inner(-1),
            KeyCode::Char('/') | KeyCode::Tab => self.open_picker(PickerTarget::Outer),
            KeyCode::Char('i') => self.open_picker(PickerTarget::Inner),
            KeyCode::Char('I') => self.toggle_inner(),
            KeyCode::Char('x') | KeyCode::Backspace | KeyCode::Delete => self.set_inner(None),
            KeyCode::Char(' ') => self.paused = !self.paused,
            KeyCode::Char('?') | KeyCode::Char('h') => self.help_open = true,
            _ => {}
        }
    }

    /// Handle a key press while the picker overlay is open.
    fn on_picker_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => self.picker_open = false,
            KeyCode::Up | KeyCode::Char('k') => self.move_picker(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_picker(1),
            KeyCode::Left | KeyCode::Char('h') | KeyCode::BackTab => self.switch_tab(-1),
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => self.switch_tab(1),
            KeyCode::Char('x') | KeyCode::Backspace | KeyCode::Delete
                if self.picker_target == PickerTarget::Inner =>
            {
                self.set_inner(None);
                self.picker_open = false;
            }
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
        let inner_rot = app.inner_rotation();
        let inner = app.inner().map(|poly| InnerPolytope {
            poly,
            rot: &inner_rot,
            scale: app.inner_scale,
        });
        terminal.draw(|frame| {
            let area = frame.area();
            render::draw_polytope(
                frame,
                area,
                app.current(),
                &rot,
                inner.as_ref(),
                app.zoom,
                app.paused,
            );
            if app.help_open {
                render::draw_help(frame, area);
            }
            if app.picker_open {
                let current_index = match app.picker_target {
                    PickerTarget::Outer => Some(app.index),
                    PickerTarget::Inner => app.inner_index,
                };
                render::draw_picker(
                    frame,
                    area,
                    &app.polytopes,
                    &app.picker_tabs,
                    app.picker_tab,
                    app.picker_cursor,
                    current_index,
                    app.picker_target,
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
        // so toggling the help modal or resizing stays responsive).
        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f64();
        last_tick = now;
        if !app.paused {
            app.advance(dt);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_no_inner_polytope() {
        let app = App::new();
        assert_eq!(app.inner_index, None);
        assert!(app.inner().is_none());
        assert!((app.inner_scale - DEFAULT_INNER_SCALE).abs() < 1e-12);
    }

    #[test]
    fn picker_selects_and_clears_inner_polytope() {
        let mut app = App::new();
        // Press 'i' to open the inner picker, move down one item, and confirm.
        app.on_key(KeyCode::Char('i'));
        assert!(app.picker_open);
        assert_eq!(app.picker_target, PickerTarget::Inner);
        app.on_key(KeyCode::Down);
        app.on_key(KeyCode::Enter);
        assert!(!app.picker_open);
        assert_eq!(app.inner_index, Some(1));
        assert_eq!(app.index, 0); // outer polytope unchanged

        // Pressing 'x' inside the inner picker clears the inner polytope and closes it.
        app.on_key(KeyCode::Char('i'));
        assert!(app.picker_open);
        app.on_key(KeyCode::Char('x'));
        assert!(!app.picker_open);
        assert_eq!(app.inner_index, None);
    }

    #[test]
    fn toggle_inner_remembers_last_selection() {
        let mut app = App::new();
        app.set_inner(Some(3));
        assert_eq!(app.inner_index, Some(3));

        // Shift+I turns it off.
        app.on_key(KeyCode::Char('I'));
        assert_eq!(app.inner_index, None);

        // Shift+I again restores the last selected inner polytope.
        app.on_key(KeyCode::Char('I'));
        assert_eq!(app.inner_index, Some(3));

        // 'x' clears it without losing last_inner.
        app.on_key(KeyCode::Char('x'));
        assert_eq!(app.inner_index, None);
        app.on_key(KeyCode::Char('I'));
        assert_eq!(app.inner_index, Some(3));
    }

    #[test]
    fn step_inner_cycles_through_none_and_all_polytopes() {
        let mut app = App::new();
        let n = app.polytopes.len();
        assert_eq!(app.inner_index, None);

        app.on_key(KeyCode::Char('}'));
        assert_eq!(app.inner_index, Some(0));

        // Stepping backwards from Some(0) returns to None, then wraps to Some(n - 1).
        app.on_key(KeyCode::Char('{'));
        assert_eq!(app.inner_index, None);
        app.on_key(KeyCode::Char('{'));
        assert_eq!(app.inner_index, Some(n - 1));

        // Stepping forward from Some(n - 1) returns to None.
        app.on_key(KeyCode::Char('}'));
        assert_eq!(app.inner_index, None);
    }

    #[test]
    fn inner_scale_is_clamped_to_bounds() {
        let mut app = App::new();
        for _ in 0..50 {
            app.on_key(KeyCode::Char('>'));
        }
        assert!((app.inner_scale - MAX_INNER_SCALE).abs() < 1e-12);

        for _ in 0..50 {
            app.on_key(KeyCode::Char('<'));
        }
        assert!((app.inner_scale - MIN_INNER_SCALE).abs() < 1e-12);
    }

    #[test]
    fn help_modal_toggles_and_closes() {
        let mut app = App::new();
        assert!(!app.help_open);

        // `?` opens the help modal.
        app.on_key(KeyCode::Char('?'));
        assert!(app.help_open);

        // While open, other keys are ignored (e.g. `i` must not open the picker).
        app.on_key(KeyCode::Char('i'));
        assert!(!app.picker_open);

        // `h` closes it again.
        app.on_key(KeyCode::Char('h'));
        assert!(!app.help_open);

        // Reopen and close with Esc.
        app.on_key(KeyCode::Char('?'));
        assert!(app.help_open);
        app.on_key(KeyCode::Esc);
        assert!(!app.help_open);
    }

    #[test]
    fn inner_spin_uses_dimension_appropriate_planes_and_advances() {
        let mut app = App::new();
        let idx_4d = app
            .polytopes
            .iter()
            .position(|p| !p.is_3d())
            .expect("4D polytope exists");

        // Outer stays 3D (index 0), inner is 4D.
        app.set_inner(Some(idx_4d));
        assert!(app.current().is_3d());
        assert_eq!(app.planes, [Plane::YZ, Plane::XZ]);
        assert_eq!(app.inner_planes, [Plane::XW, Plane::YZ]);

        app.advance(0.5);
        assert!(app.angles[0] != 0.0 && app.angles[1] != 0.0);
        assert!(app.inner_angles[0] != 0.0 && app.inner_angles[1] != 0.0);
    }
}
