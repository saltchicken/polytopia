//! Application state and the TUI event loop.

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::DefaultTerminal;

use crate::geometry::{Plane, Rotation};
use crate::polytopes::{PickerTab, Polytope};
use crate::render::{self, LayerPolytope};

/// Frame interval for the animation loop (~60 fps).
const TICK: Duration = Duration::from_millis(16);
/// Global speed multiplier bounds (adjusted with ↑/↓).
const MIN_SCALE: f64 = 0.1;
const MAX_SCALE: f64 = 5.0;
/// Zoom bounds (adjusted with +/-): >1 magnifies the polytope, <1 shrinks it.
const MIN_ZOOM: f64 = 0.5;
const MAX_ZOOM: f64 = 4.0;
/// Maximum number of concentric polytope layers. All layers are equal — there is no special
/// "outer" slot; the outermost shape is simply whichever layer has the largest scale.
const MAX_LAYERS: usize = 4;
/// Scale bounds for a layer (adjusted with `<`/`>` or `,`/`.`). 1.0 fills the viewport.
const DEFAULT_LAYER_SCALE: f64 = 0.45;
const MIN_LAYER_SCALE: f64 = 0.20;
const MAX_LAYER_SCALE: f64 = 1.0;
const LAYER_SCALE_STEP: f64 = 0.05;

/// One polytope layer: an optional polytope plus its independent scale and spin. All layers are
/// equal — there is no special "outer" slot. Layers are numbered from 1 in the UI (slot index 0 ==
/// "layer 1"); a future background layer would occupy a separate concept, not slot 0.
struct Layer {
    /// The selected polytope, or `None` if this layer is empty.
    poly: Option<usize>,
    /// Most recently selected polytope, restored when toggling with `I`.
    last: Option<usize>,
    /// Radius multiplier (1.0 fills the viewport).
    scale: f64,
    /// Animated planes for this layer (chosen by its dimension).
    planes: [Plane; 2],
    /// Current angle (radians) for each animated plane.
    angles: [f64; 2],
    /// Base spin speed (rad/s) for each animated plane.
    speeds: [f64; 2],
}

impl Layer {
    fn new() -> Self {
        Self {
            poly: None,
            last: None,
            scale: DEFAULT_LAYER_SCALE,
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
    /// Concentric polytope layers (all equal; up to [`MAX_LAYERS`]). Layer 1 is populated by default.
    layers: Vec<Layer>,
    /// Which layer the size/cycle/picker keys currently target.
    active: usize,
    /// Global speed multiplier applied to each layer's spin (↑/↓).
    scale: f64,
    /// Whether the polytope-picker overlay is open.
    picker_open: bool,
    /// Which layer (slot index) the picker is selecting for.
    picker_target: usize,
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
        let mut layers = (0..MAX_LAYERS).map(|_| Layer::new()).collect::<Vec<_>>();
        // Default: layer 1 (slot 0) shows the first polytope at full scale; the rest are empty.
        let default_poly = 0;
        layers[0].poly = Some(default_poly);
        layers[0].scale = MAX_LAYER_SCALE;
        layers[0].reset_spin(&polytopes[default_poly]);
        Self {
            polytopes,
            layers,
            active: 0,
            scale: 1.0,
            picker_open: false,
            picker_target: 0,
            picker_tab: 0,
            picker_cursor: 0,
            picker_tabs,
            help_open: false,
            paused: false,
            zoom: 1.0,
            running: true,
        }
    }

    /// Set or clear layer `slot`, resetting its spin when enabled.
    fn set_layer(&mut self, slot: usize, index: Option<usize>) {
        let Some(l) = self.layers.get_mut(slot) else {
            return;
        };
        l.poly = index;
        if let Some(i) = index {
            l.last = Some(i);
            l.reset_spin(&self.polytopes[i]);
        }
    }

    /// Toggle layer `slot` on/off, remembering the most recent choice.
    fn toggle_layer(&mut self, slot: usize) {
        let Some(l) = self.layers.get(slot) else {
            return;
        };
        if l.poly.is_some() {
            self.set_layer(slot, None);
        } else {
            let fallback = l.last.unwrap_or(0);
            self.set_layer(slot, Some(fallback));
        }
    }

    /// Advance the animation by `dt` seconds (frame-rate independent).
    fn advance(&mut self, dt: f64) {
        for l in &mut self.layers {
            if l.poly.is_some() {
                for i in 0..2 {
                    l.angles[i] += l.speeds[i] * self.scale * dt;
                }
            }
        }
    }

    /// Cycle layer `slot` through `None -> Some(0) -> ... -> Some(n - 1) -> None`.
    fn step_layer(&mut self, slot: usize, delta: isize) {
        let n = self.polytopes.len() + 1;
        let current_slot = self
            .layers
            .get(slot)
            .and_then(|l| l.poly)
            .map_or(0, |i| i + 1);
        let next_slot = (current_slot as isize + delta).rem_euclid(n as isize) as usize;
        let next = if next_slot == 0 {
            None
        } else {
            Some(next_slot - 1)
        };
        self.set_layer(slot, next);
    }

    /// Switch the active layer by `delta` (wrapping over all layers).
    fn cycle_active(&mut self, delta: isize) {
        let n = self.layers.len();
        if n == 0 {
            return;
        }
        self.active = (self.active as isize + delta).rem_euclid(n as isize) as usize;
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

    /// Open the picker for layer `target` on the tab containing its active (or fallback) polytope.
    fn open_picker(&mut self, target: usize) {
        self.picker_target = target;
        let focus = self
            .layers
            .get(target)
            .and_then(|l| l.poly.or(l.last))
            .unwrap_or(0);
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

    /// Confirm the picker: assign the polytope under the cursor to the target layer and close.
    fn confirm_picker(&mut self) {
        if let Some(i) = self.picker_polytope_at(self.picker_cursor) {
            self.set_layer(self.picker_target, Some(i));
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
            // Scale the active layer.
            KeyCode::Char('>') | KeyCode::Char('.') => {
                if let Some(l) = self.layers.get_mut(self.active) {
                    l.scale = (l.scale + LAYER_SCALE_STEP).min(MAX_LAYER_SCALE);
                }
            }
            KeyCode::Char('<') | KeyCode::Char(',') => {
                if let Some(l) = self.layers.get_mut(self.active) {
                    l.scale = (l.scale - LAYER_SCALE_STEP).max(MIN_LAYER_SCALE);
                }
            }
            // Cycle the active layer's polytope.
            KeyCode::Char(']') => self.step_layer(self.active, 1),
            KeyCode::Char('[') => self.step_layer(self.active, -1),
            // Switch which layer the editing keys target.
            KeyCode::Char(';') => self.cycle_active(1),
            KeyCode::Char('\'') => self.cycle_active(-1),
            // Picker / toggle / clear for the active layer.
            KeyCode::Char('/') | KeyCode::Tab => self.open_picker(self.active),
            KeyCode::Char('I') => self.toggle_layer(self.active),
            KeyCode::Char('x') | KeyCode::Backspace | KeyCode::Delete => {
                self.set_layer(self.active, None)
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
            KeyCode::Char('x') | KeyCode::Backspace | KeyCode::Delete => {
                self.set_layer(self.picker_target, None);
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
        // Collect the populated layers (each with its own rotation, scale, and slot index for hue).
        let rendered: Vec<LayerPolytope> = app
            .layers
            .iter()
            .enumerate()
            .filter_map(|(slot, l)| {
                l.poly.map(|i| LayerPolytope {
                    poly: &app.polytopes[i],
                    rot: l.rotation(),
                    scale: l.scale,
                    layer: slot,
                })
            })
            .collect();
        terminal.draw(|frame| {
            let area = frame.area();
            render::draw_polytope(frame, area, &rendered, app.zoom, app.paused);
            // Show which layer the editing keys target; its color matches that layer's wireframe hue.
            render::draw_layer_badge(frame, area, app.active, app.layers.len());
            if app.help_open {
                render::draw_help(frame, area);
            }
            if app.picker_open {
                let current_index = app.layers.get(app.picker_target).and_then(|l| l.poly);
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
        // Skipped while paused so the shapes hold still (the frame is still redrawn each tick,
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
    fn defaults_to_one_populated_layer() {
        let app = App::new();
        assert_eq!(app.layers.len(), MAX_LAYERS);
        // Layer 1 (slot 0) is populated at full scale; the rest are empty.
        assert_eq!(app.layers[0].poly, Some(0));
        assert!((app.layers[0].scale - MAX_LAYER_SCALE).abs() < 1e-12);
        assert!(app.layers[1..].iter().all(|l| l.poly.is_none()));
        assert_eq!(app.active, 0);
    }

    #[test]
    fn picker_selects_and_clears_layer_polytope() {
        let mut app = App::new();
        // Press '/' to open the picker for the active layer (slot 0), move down one item, confirm.
        app.on_key(KeyCode::Char('/'));
        assert!(app.picker_open);
        assert_eq!(app.picker_target, 0);
        app.on_key(KeyCode::Down);
        app.on_key(KeyCode::Enter);
        assert!(!app.picker_open);
        assert_eq!(app.layers[0].poly, Some(1));

        // Pressing 'x' inside the picker clears that layer and closes it.
        app.on_key(KeyCode::Char('/'));
        assert!(app.picker_open);
        app.on_key(KeyCode::Char('x'));
        assert!(!app.picker_open);
        assert_eq!(app.layers[0].poly, None);
    }

    #[test]
    fn toggle_layer_remembers_last_selection() {
        let mut app = App::new();
        // `I`/`x` target the active layer, so switch to slot 1 first.
        app.on_key(KeyCode::Char(';'));
        assert_eq!(app.active, 1);
        app.set_layer(1, Some(3));
        assert_eq!(app.layers[1].poly, Some(3));

        // Shift+I turns it off.
        app.on_key(KeyCode::Char('I'));
        assert_eq!(app.layers[1].poly, None);

        // Shift+I again restores the last selected polytope.
        app.on_key(KeyCode::Char('I'));
        assert_eq!(app.layers[1].poly, Some(3));

        // 'x' clears it without losing last.
        app.on_key(KeyCode::Char('x'));
        assert_eq!(app.layers[1].poly, None);
        app.on_key(KeyCode::Char('I'));
        assert_eq!(app.layers[1].poly, Some(3));
    }

    #[test]
    fn step_layer_cycles_through_none_and_all_polytopes() {
        let mut app = App::new();
        let n = app.polytopes.len();
        // Use an empty layer (slot 1) so the default-populated slot 0 doesn't interfere.
        assert_eq!(app.layers[1].poly, None);

        app.on_key(KeyCode::Char(';')); // switch active to slot 1
        assert_eq!(app.active, 1);

        app.on_key(KeyCode::Char(']'));
        assert_eq!(app.layers[1].poly, Some(0));

        // Stepping backwards from Some(0) returns to None, then wraps to Some(n - 1).
        app.on_key(KeyCode::Char('['));
        assert_eq!(app.layers[1].poly, None);
        app.on_key(KeyCode::Char('['));
        assert_eq!(app.layers[1].poly, Some(n - 1));

        // Stepping forward from Some(n - 1) returns to None.
        app.on_key(KeyCode::Char(']'));
        assert_eq!(app.layers[1].poly, None);
    }

    #[test]
    fn layer_scale_is_clamped_to_bounds() {
        let mut app = App::new();
        for _ in 0..50 {
            app.on_key(KeyCode::Char('>'));
        }
        assert!((app.layers[0].scale - MAX_LAYER_SCALE).abs() < 1e-12);

        for _ in 0..50 {
            app.on_key(KeyCode::Char('<'));
        }
        assert!((app.layers[0].scale - MIN_LAYER_SCALE).abs() < 1e-12);
    }

    #[test]
    fn help_modal_toggles_and_closes() {
        let mut app = App::new();
        assert!(!app.help_open);

        // `?` opens the help modal.
        app.on_key(KeyCode::Char('?'));
        assert!(app.help_open);

        // While open, other keys are ignored (e.g. `/` must not open the picker).
        app.on_key(KeyCode::Char('/'));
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
    fn layer_spin_uses_dimension_appropriate_planes_and_advances() {
        let mut app = App::new();
        let idx_4d = app
            .polytopes
            .iter()
            .position(|p| !p.is_3d())
            .expect("4D polytope exists");

        // Put a 4D polytope in slot 1; it should pick the 4D spin planes.
        app.set_layer(1, Some(idx_4d));
        assert_eq!(app.layers[1].planes, [Plane::XW, Plane::YZ]);

        app.advance(0.5);
        assert!(app.layers[1].angles[0] != 0.0 && app.layers[1].angles[1] != 0.0);
    }

    #[test]
    fn layers_are_independent() {
        let mut app = App::new();
        app.set_layer(1, Some(2));
        app.set_layer(2, Some(3));
        assert_eq!(app.layers[1].poly, Some(2));
        assert_eq!(app.layers[2].poly, Some(3));
        assert_eq!(app.layers[3].poly, None);

        // Clearing one layer leaves the others intact.
        app.set_layer(1, None);
        assert_eq!(app.layers[1].poly, None);
        assert_eq!(app.layers[2].poly, Some(3));
    }

    #[test]
    fn active_layer_switches_and_targets_keys() {
        let mut app = App::new();
        assert_eq!(app.active, 0);

        // Forward switch moves to the next layer.
        app.on_key(KeyCode::Char(';'));
        assert_eq!(app.active, 1);
        app.set_layer(1, Some(4));
        assert_eq!(app.layers[1].poly, Some(4));

        // Backwards switch from slot 0 wraps to the last layer.
        app.on_key(KeyCode::Char('\'')); // 1 -> 0
        assert_eq!(app.active, 0);
        app.on_key(KeyCode::Char('\'')); // 0 -> wraps to MAX_LAYERS - 1
        assert_eq!(app.active, MAX_LAYERS - 1);

        // The '/' picker now targets the active layer.
        app.on_key(KeyCode::Char('/'));
        assert_eq!(app.picker_target, MAX_LAYERS - 1);
    }
}
