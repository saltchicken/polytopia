//! polytopia — a terminal TUI that renders rotating 3D and 4D polytopes as depth-shaded
//! wireframes.
//!
//! Polytopes are drawn with ratatui's [`Canvas`]: their vertices are rotated in 4D, perspective-
//! projected 4D -> 3D -> 2D, and shaded by depth so nearer edges appear brighter.
//!
//! Controls: `↑`/`↓` speed up/slow down · `+`/`-` zoom in/out · `[`/`]` previous/next polytope ·
//! `/` (or `Tab`) open the polytope picker — `j`/`k` or `↑`/`↓` to move, `Enter` to select, `Esc`
//! to close · `i` pick an inner polytope (`{`/`}` cycle, `I` toggle, `<`/`>` resize, `x` clear) ·
//! `s` save the current settings as a preset (auto-reloaded on next start) ·
//! `space` pause/resume · `b` toggle border · `q` or `Esc` quits.

mod app;
mod geometry;
mod polytopes;
mod preset;
mod render;

use std::io;

fn main() -> io::Result<()> {
    let terminal = ratatui::init();
    let result = app::run(terminal);
    ratatui::restore();
    result
}
