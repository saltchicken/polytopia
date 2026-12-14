//! Preset persistence: capture the current settings to a JSON file and reload them on startup.
//!
//! A preset stores every user-adjustable setting (per-layer polytope + size, the active layer,
//! the global spin speed, and the zoom level) so it can be re-applied the next time the program
//! starts. Transient UI state (picker, help modal, pause) is intentionally not persisted.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Schema version of the preset file. Bump when the shape changes incompatibly so old files can be
/// detected and skipped rather than mis-parsed.
pub const PRESET_VERSION: u32 = 1;

/// A single layer's persisted settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerPreset {
    /// Polytope index for this layer, or `None` if the layer is empty.
    pub poly: Option<usize>,
    /// Radius multiplier (1.0 fills the viewport).
    pub scale: f64,
}

/// The full set of user-adjustable settings captured into a preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    /// Schema version (see [`PRESET_VERSION`]).
    pub version: u32,
    /// Which layer the editing keys target.
    pub active: usize,
    /// Global spin-speed multiplier.
    pub speed: f64,
    /// Viewport zoom level (>1 magnifies).
    pub zoom: f64,
    /// Per-layer settings, one entry per layer slot (in slot order).
    pub layers: Vec<LayerPreset>,
}

/// Resolve the preset file path under the user's config directory.
///
/// Follows the XDG Base Directory layout: `$XDG_CONFIG_HOME/polytopia/preset.json`, falling back to
/// `$HOME/.config/polytopia/preset.json` (or `%USERPROFILE%\polytopia\preset.json` on Windows).
/// Returns `None` when no sensible base directory can be determined.
pub fn preset_path() -> Option<PathBuf> {
    let base = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .filter(|h| !h.is_empty())
                .map(|h| PathBuf::from(h).join(".config"))
        })
        .or_else(|| std::env::var("USERPROFILE").ok().map(PathBuf::from));

    base.map(|b| b.join("polytopia").join("preset.json"))
}

/// Serialize `preset` to the preset file, creating the parent directory if needed.
pub fn save(preset: &Preset) -> io::Result<()> {
    let path = preset_path().ok_or_else(|| {
        io::Error::new(ErrorKind::NotFound, "could not determine config directory")
    })?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(preset)
        .map_err(|e| io::Error::new(ErrorKind::InvalidData, e))?;
    fs::write(&path, json)
}

/// Load and deserialize the preset file.
///
/// Returns `Ok(None)` when no preset exists yet (or no config directory is available), so callers
/// can fall back to defaults. A present-but-unparseable or version-mismatched file yields an error
/// rather than silently discarding user data.
pub fn load() -> io::Result<Option<Preset>> {
    let Some(path) = preset_path() else {
        return Ok(None);
    };
    if !path.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path)?;
    let preset: Preset =
        serde_json::from_str(&text).map_err(|e| io::Error::new(ErrorKind::InvalidData, e))?;
    if preset.version != PRESET_VERSION {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!(
                "unsupported preset version {} (expected {PRESET_VERSION})",
                preset.version
            ),
        ));
    }
    Ok(Some(preset))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Preset {
        Preset {
            version: PRESET_VERSION,
            active: 1,
            speed: 1.5,
            zoom: 2.0,
            layers: vec![
                LayerPreset {
                    poly: Some(3),
                    scale: 0.6,
                },
                LayerPreset {
                    poly: None,
                    scale: 0.45,
                },
            ],
        }
    }

    #[test]
    fn round_trips_through_json() {
        let original = sample();
        let json = serde_json::to_string(&original).unwrap();
        let back: Preset = serde_json::from_str(&json).unwrap();
        assert_eq!(original, back);
    }

    #[test]
    fn deserializes_from_pretty_json() {
        let json = r#"{
            "version": 1,
            "active": 0,
            "speed": 1.0,
            "zoom": 1.0,
            "layers": [
                { "poly": 2, "scale": 0.5 },
                { "poly": null, "scale": 0.4 }
            ]
        }"#;
        let p: Preset = serde_json::from_str(json).unwrap();
        assert_eq!(p.layers[0].poly, Some(2));
        assert_eq!(p.layers[1].poly, None);
    }

    #[test]
    fn preset_path_ends_with_expected_name() {
        // Regardless of the environment, the leaf must be the preset file.
        if let Some(path) = preset_path() {
            assert_eq!(
                path.file_name().and_then(|n| n.to_str()),
                Some("preset.json")
            );
        }
    }
}
