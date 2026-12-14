//! Application state and the TUI event loop.

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::DefaultTerminal;

use crate::geometry::{Plane, Rotation};
use crate::polytopes::{PickerTab, Polytope};
use crate::render::{self, NestedPolytope, PickerTarget};

/// Frame interval for the animation loop (~60 fps).
const TICK: Duration = Duration::from_millis(16);
/// Global speed multiplier bounds (adjusted with ↑/↓).
const MIN_SCALE: f64 = 0.1;
const MAX_SCALE: f64 = 5.0;
/// Zoom bounds (adjusted with +/-): >1 magnifies the polytope, <1 shrinks it.
const MIN_ZOOM: f64 = 0.5;
const MAX_ZOOM: f64 = 4.0;
/// Maximum number of nested polytopes that can be drawn inside the outer one.
const MAX_NESTED: usize = 3;
/// Relative scale bounds for a nested polytope (adjusted with `<`/`>` or `,`/`.`).
const DEFAULT_NESTED_SCALE: f64 = 0.45;
const MIN_NESTED_SCALE: f64 = 0.20;
const MAX_NESTED_SCALE: f64 = 0.85;
const NESTED_SCALE_STEP: f64 = 0.05;

/// One nested polytope slot: an optional polytope plus its independent relative scale and spin.
struct Nested {
    /// The selected polytope, or `None` if this layer is empty.
    index: Option<usize>,
    /// Most recently selected polytope, restored when toggling with `I`.
    last: Option<usize>,
    /// Relative radius multiplier (fraction of the outer radius).
    scale: f64,
    /// Animated planes for this layer (chosen by its dimension).
    planes: [Plane; 2],
    /// Current angle (radians) for each animated plane.
    angles: [f64; 2],
    /// Base spin speed (rad/s) for each animated plane.
    speeds: [f64; 2],
}

impl Nested {
    fn new() -> Self {
        Self {
            index: None,
            last: None,
            scale: DEFAULT_NESTED_SCALE,
            planes: [Plane::YZ, Plane::XZ],
            angles: [0.0; 2],
            speeds: [-0.9, 0.7],
        }
    }

    /// Pick dimension-appropriate planes and counter-rotating speeds for this layer's polytope.
    fn reset_spin(&mut self, poly: &Polytope) {
        if poly.is_3d() {
            self.planes = [Plane::YZ, Plane::XZ];
            self.speeds = [-0.9, 0.7];
        } else {
            self.planes = [Plane::XW, Plane::YZ];
            self.speeds = [-1.0, 0.9];
        }
        self.angles = [0.0; 2];
    }

    /// The combined rotation to apply this frame to this layer.
    fn rotation(&self) -> Rotation {
        Rotation {
            steps: vec![
                (self.planes[0], self.angles[0]),
                (self.planes[1], self.angles[1]),
            ],
        }
    }
}

/// All the mutable state the TUI needs between frames.
struct App {
    polytopes: Vec<Polytope>,
    index: usize,
    /// Nested polytopes drawn inside the outer one (up to [`MAX_NESTED`]).
    nested: Vec<Nested>,
    /// Which nested slot the size/cycle/picker keys currently target.
    active_nested: usize,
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
            nested: (0..MAX_NESTED).map(|_| Nested::new()).collect(),
            active_nested: 0,
            planes: [Plane::YZ, Plane::XZ],
            angles: [0.0; 2],
            speeds: [0.6, 1.0],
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

    /// Set or clear nested slot `slot`, resetting its spin when enabled.
    fn set_nested(&mut self, slot: usize, index: Option<usize>) {
        let Some(n) = self.nested.get_mut(slot) else {
            return;
        };
        n.index = index;
        if let Some(i) = index {
            n.last = Some(i);
            n.reset_spin(&self.polytopes[i]);
        }
    }

    /// Toggle nested slot `slot` on/off, remembering the most recent choice.
    fn toggle_nested(&mut self, slot: usize) {
        let Some(n) = self.nested.get(slot) else {
            return;
        };
        if n.index.is_some() {
            self.set_nested(slot, None);
        } else {
            let fallback = n.last.unwrap_or(self.index);
            self.set_nested(slot, Some(fallback));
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

    /// Advance the animation by `dt` seconds (frame-rate independent).
    fn advance(&mut self, dt: f64) {
        for i in 0..2 {
            self.angles[i] += self.speeds[i] * self.scale * dt;
        }
        for n in &mut self.nested {
            if n.index.is_some() {
                for i in 0..2 {
                    n.angles[i] += n.speeds[i] * self.scale * dt;
                }
            }
        }
    }

    /// Cycle to the next/previous outer polytope (wrapping) and reset the spin.
    fn step(&mut self, delta: isize) {
        let n = self.polytopes.len();
        self.index = (self.index as isize + delta).rem_euclid(n as isize) as usize;
        self.reset_spin();
    }

    /// Cycle nested slot `slot` through `None -> Some(0) -> ... -> Some(n - 1) -> None`.
    fn step_nested(&mut self, slot: usize, delta: isize) {
        let n = self.polytopes.len() + 1;
        let current_slot = self
            .nested
            .get(slot)
            .and_then(|n| n.index)
            .map_or(0, |i| i + 1);
        let next_slot = (current_slot as isize + delta).rem_euclid(n as isize) as usize;
        let next = if next_slot == 0 {
            None
        } else {
            Some(next_slot - 1)
        };
        self.set_nested(slot, next);
    }

    /// Switch the active nested layer by `delta` (wrapping over all nested slots).
    fn cycle_active(&mut self, delta: isize) {
        let n = self.nested.len();
        if n == 0 {
            return;
        }
        self.active_nested = (self.active_nested as isize + delta).rem_euclid(n as isize) as usize;
    }

    /// The render-layer index (matching `build_draw_list`) for the currently active nested slot.
    ///
    /// Layer 0 is the outer polytope. Nested slots are assigned layers 1, 2, 3… in the order they
    /// appear in the filtered non-empty list. This returns the layer that the active slot's
    /// wireframe actually uses, so the badge color matches the on-screen hue.
    fn active_hue_layer(&self) -> usize {
        let before = self
            .nested
            .iter()
            .take(self.active_nested)
            .filter(|n| n.index.is_some())
            .count();
        1 + before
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
            PickerTarget::Nested(slot) => self
                .nested
                .get(slot)
                .and_then(|n| n.index.or(n.last))
                .unwrap_or(self.index),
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
                PickerTarget::Nested(slot) => self.set_nested(slot, Some(i)),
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
                if let Some(n) = self.nested.get_mut(self.active_nested) {
                    n.scale = (n.scale + NESTED_SCALE_STEP).min(MAX_NESTED_SCALE);
                }
            }
            KeyCode::Char('<') | KeyCode::Char(',') => {
                if let Some(n) = self.nested.get_mut(self.active_nested) {
                    n.scale = (n.scale - NESTED_SCALE_STEP).max(MIN_NESTED_SCALE);
                }
            }
            KeyCode::Char(']') => self.step(1),
            KeyCode::Char('[') => self.step(-1),
            KeyCode::Char(';') => self.cycle_active(1),
            KeyCode::Char('\'') => self.cycle_active(-1),
            KeyCode::Char('}') => self.step_nested(self.active_nested, 1),
            KeyCode::Char('{') => self.step_nested(self.active_nested, -1),
            KeyCode::Char('/') | KeyCode::Tab => self.open_picker(PickerTarget::Outer),
            KeyCode::Char('i') => self.open_picker(PickerTarget::Nested(self.active_nested)),
            KeyCode::Char('I') => self.toggle_nested(self.active_nested),
            KeyCode::Char('x') | KeyCode::Backspace | KeyCode::Delete => {
                self.set_nested(self.active_nested, None)
            }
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
                if matches!(self.picker_target, PickerTarget::Nested(_)) =>
            {
                if let PickerTarget::Nested(slot) = self.picker_target {
                    self.set_nested(slot, None);
                }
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
        // Collect the non-empty nested layers (each with its own rotation and scale) for rendering.
        let active: Vec<(usize, f64, Rotation)> = app
            .nested
            .iter()
            .filter_map(|n| n.index.map(|i| (i, n.scale, n.rotation())))
            .collect();
        let nested: Vec<NestedPolytope> = active
            .iter()
            .map(|(idx, scale, rot)| NestedPolytope {
                poly: &app.polytopes[*idx],
                rot,
                scale: *scale,
            })
            .collect();
        terminal.draw(|frame| {
            let area = frame.area();
            render::draw_polytope(
                frame,
                area,
                app.current(),
                &rot,
                &nested,
                app.zoom,
                app.paused,
            );
            // Always show which nested layer the editing keys target, so switching with `;`/`'`
            // gives immediate visual feedback.
            render::draw_layer_badge(
                frame,
                area,
                app.active_nested,
                app.nested.len(),
                app.active_hue_layer(),
            );
            if app.help_open {
                render::draw_help(frame, area);
            }
            if app.picker_open {
                let current_index = match app.picker_target {
                    PickerTarget::Outer => Some(app.index),
                    PickerTarget::Nested(slot) => app.nested.get(slot).and_then(|n| n.index),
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
    fn defaults_to_no_nested_polytopes() {
        let app = App::new();
        assert_eq!(app.nested.len(), MAX_NESTED);
        assert!(app.nested.iter().all(|n| n.index.is_none()));
        assert_eq!(app.active_nested, 0);
        assert!((app.nested[0].scale - DEFAULT_NESTED_SCALE).abs() < 1e-12);
    }

    #[test]
    fn picker_selects_and_clears_nested_polytope() {
        let mut app = App::new();
        // Press 'i' to open the nested picker, move down one item, and confirm.
        app.on_key(KeyCode::Char('i'));
        assert!(app.picker_open);
        assert_eq!(app.picker_target, PickerTarget::Nested(0));
        app.on_key(KeyCode::Down);
        app.on_key(KeyCode::Enter);
        assert!(!app.picker_open);
        assert_eq!(app.nested[0].index, Some(1));
        assert_eq!(app.index, 0); // outer polytope unchanged

        // Pressing 'x' inside the nested picker clears that layer and closes it.
        app.on_key(KeyCode::Char('i'));
        assert!(app.picker_open);
        app.on_key(KeyCode::Char('x'));
        assert!(!app.picker_open);
        assert_eq!(app.nested[0].index, None);
    }

    #[test]
    fn toggle_nested_remembers_last_selection() {
        let mut app = App::new();
        app.set_nested(0, Some(3));
        assert_eq!(app.nested[0].index, Some(3));

        // Shift+I turns it off.
        app.on_key(KeyCode::Char('I'));
        assert_eq!(app.nested[0].index, None);

        // Shift+I again restores the last selected nested polytope.
        app.on_key(KeyCode::Char('I'));
        assert_eq!(app.nested[0].index, Some(3));

        // 'x' clears it without losing last.
        app.on_key(KeyCode::Char('x'));
        assert_eq!(app.nested[0].index, None);
        app.on_key(KeyCode::Char('I'));
        assert_eq!(app.nested[0].index, Some(3));
    }

    #[test]
    fn step_nested_cycles_through_none_and_all_polytopes() {
        let mut app = App::new();
        let n = app.polytopes.len();
        assert_eq!(app.nested[0].index, None);

        app.on_key(KeyCode::Char('}'));
        assert_eq!(app.nested[0].index, Some(0));

        // Stepping backwards from Some(0) returns to None, then wraps to Some(n - 1).
        app.on_key(KeyCode::Char('{'));
        assert_eq!(app.nested[0].index, None);
        app.on_key(KeyCode::Char('{'));
        assert_eq!(app.nested[0].index, Some(n - 1));

        // Stepping forward from Some(n - 1) returns to None.
        app.on_key(KeyCode::Char('}'));
        assert_eq!(app.nested[0].index, None);
    }

    #[test]
    fn nested_scale_is_clamped_to_bounds() {
        let mut app = App::new();
        for _ in 0..50 {
            app.on_key(KeyCode::Char('>'));
        }
        assert!((app.nested[0].scale - MAX_NESTED_SCALE).abs() < 1e-12);

        for _ in 0..50 {
            app.on_key(KeyCode::Char('<'));
        }
        assert!((app.nested[0].scale - MIN_NESTED_SCALE).abs() < 1e-12);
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
    fn nested_spin_uses_dimension_appropriate_planes_and_advances() {
        let mut app = App::new();
        let idx_4d = app
            .polytopes
            .iter()
            .position(|p| !p.is_3d())
            .expect("4D polytope exists");

        // Outer stays 3D (index 0), nested layer is 4D.
        app.set_nested(0, Some(idx_4d));
        assert!(app.current().is_3d());
        assert_eq!(app.planes, [Plane::YZ, Plane::XZ]);
        assert_eq!(app.nested[0].planes, [Plane::XW, Plane::YZ]);

        app.advance(0.5);
        assert!(app.angles[0] != 0.0 && app.angles[1] != 0.0);
        assert!(app.nested[0].angles[0] != 0.0 && app.nested[0].angles[1] != 0.0);
    }

    #[test]
    fn nested_slots_are_independent() {
        let mut app = App::new();
        app.set_nested(0, Some(0));
        app.set_nested(1, Some(2));
        assert_eq!(app.nested[0].index, Some(0));
        assert_eq!(app.nested[1].index, Some(2));
        assert_eq!(app.nested[2].index, None);

        // Clearing one slot leaves the others intact.
        app.set_nested(0, None);
        assert_eq!(app.nested[0].index, None);
        assert_eq!(app.nested[1].index, Some(2));
    }

    #[test]
    fn active_hue_layer_tracks_populated_slots() {
        let mut app = App::new();

        // No slots populated: every slot renders as layer 1 (first in the empty filtered list).
        assert_eq!(app.active_nested, 0);
        assert_eq!(app.active_hue_layer(), 1);

        // Populate slot 0 only. Slot 0 is first → layer 1; slot 1 would be second → layer 2.
        app.set_nested(0, Some(0));
        assert_eq!(app.active_hue_layer(), 1); // active=0, no populated before it

        app.cycle_active(1);
        assert_eq!(app.active_nested, 1);
        assert_eq!(app.active_hue_layer(), 2); // active=1, one populated before (slot 0)

        // Populate slot 2 as well (slot 1 still empty). Filtered list: [slot0, slot2].
        app.set_nested(2, Some(3));
        assert_eq!(app.active_hue_layer(), 2); // active=1, still only slot 0 before it

        // Switch to slot 2: filtered list position is 1 (after slot 0), so layer = 2.
        app.cycle_active(1);
        assert_eq!(app.active_nested, 2);
        assert_eq!(app.active_hue_layer(), 2); // one populated before (slot 0)

        // Now populate slot 1 too. Filtered list: [slot0, slot1, slot2].
        app.set_nested(1, Some(5));
        assert_eq!(app.active_hue_layer(), 3); // active=2, two populated before (slots 0,1)
    }

    #[test]
    fn active_nested_slot_switches_and_targets_keys() {
        let mut app = App::new();
        assert_eq!(app.active_nested, 0);

        // Forward switch moves to the next layer.
        app.on_key(KeyCode::Char(';'));
        assert_eq!(app.active_nested, 1);
        app.set_nested(1, Some(4));
        assert_eq!(app.nested[1].index, Some(4));

        // Backwards switch from slot 0 wraps to the last layer.
        app.on_key(KeyCode::Char('\'')); // 1 -> 0
        assert_eq!(app.active_nested, 0);
        app.on_key(KeyCode::Char('\'')); // 0 -> wraps to MAX_NESTED - 1
        assert_eq!(app.active_nested, MAX_NESTED - 1);

        // The 'i' picker now targets the active layer.
        app.on_key(KeyCode::Char('i'));
        assert_eq!(app.picker_target, PickerTarget::Nested(MAX_NESTED - 1));
    }
}
