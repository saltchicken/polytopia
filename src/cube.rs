//! Pure 3D geometry for the cube: vertices, edges, rotation, and perspective projection.
//!
//! This module is intentionally free of any TUI/terminal dependencies so its math can be
//! unit-tested in isolation (no terminal required).

/// A point in 3D world space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }
}

/// The 8 vertices of a unit cube centered at the origin.
pub const VERTICES: [Vec3; 8] = [
    Vec3::new(-1.0, -1.0, -1.0), // 0
    Vec3::new(1.0, -1.0, -1.0),  // 1
    Vec3::new(1.0, 1.0, -1.0),   // 2
    Vec3::new(-1.0, 1.0, -1.0),  // 3
    Vec3::new(-1.0, -1.0, 1.0),  // 4
    Vec3::new(1.0, -1.0, 1.0),   // 5
    Vec3::new(1.0, 1.0, 1.0),    // 6
    Vec3::new(-1.0, 1.0, 1.0),   // 7
];

/// The 12 edges of the cube, each as a pair of indices into [`VERTICES`].
pub const EDGES: [(usize, usize); 12] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 0), // back face (z = -1)
    (4, 5),
    (5, 6),
    (6, 7),
    (7, 4), // front face (z = +1)
    (0, 4),
    (1, 5),
    (2, 6),
    (3, 7), // vertical connectors
];

/// Rotate `p` around the X axis by `angle` radians.
pub fn rotate_x(p: Vec3, angle: f64) -> Vec3 {
    let (s, c) = angle.sin_cos();
    Vec3::new(p.x, c * p.y - s * p.z, s * p.y + c * p.z)
}

/// Rotate `p` around the Y axis by `angle` radians.
pub fn rotate_y(p: Vec3, angle: f64) -> Vec3 {
    let (s, c) = angle.sin_cos();
    Vec3::new(c * p.x + s * p.z, p.y, -s * p.x + c * p.z)
}

/// Rotate `p` around the Z axis by `angle` radians.
pub fn rotate_z(p: Vec3, angle: f64) -> Vec3 {
    let (s, c) = angle.sin_cos();
    Vec3::new(c * p.x - s * p.y, s * p.x + c * p.y, p.z)
}

/// Apply a combined rotation (X, then Y, then Z) to `p`.
pub fn rotate(p: Vec3, ax: f64, ay: f64, az: f64) -> Vec3 {
    rotate_z(rotate_y(rotate_x(p, ax), ay), az)
}

/// Perspective-project a single point onto the 2D screen plane.
///
/// The camera sits at `z = distance` looking toward the origin; points closer to the camera
/// (larger `z`) are scaled up. Returns `(px, py)` with y pointing up.
///
/// `distance` must be greater than `p.z` so the denominator stays positive.
pub fn project_point(p: Vec3, distance: f64) -> (f64, f64) {
    let scale = distance / (distance - p.z);
    (p.x * scale, p.y * scale)
}

/// Project all 8 cube vertices for the given rotation angles and camera distance.
///
/// Returns `(px, py, z)` for each vertex in the same order as [`VERTICES`], where `(px, py)` are
/// screen-space coordinates (y pointing up) and `z` is the rotated depth (useful for shading).
pub fn project_cube(ax: f64, ay: f64, az: f64, distance: f64) -> [(f64, f64, f64); 8] {
    let mut out = [(0.0, 0.0, 0.0); 8];
    for (slot, vertex) in out.iter_mut().zip(VERTICES.iter()) {
        let r = rotate(*vertex, ax, ay, az);
        let (px, py) = project_point(r, distance);
        *slot = (px, py, r.z);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_has_8_vertices_and_12_edges() {
        assert_eq!(VERTICES.len(), 8);
        assert_eq!(EDGES.len(), 12);
    }

    #[test]
    fn edges_reference_valid_distinct_vertices() {
        for (a, b) in EDGES {
            assert!(a < 8 && b < 8, "edge ({a}, {b}) out of range");
            assert_ne!(a, b, "edge ({a}, {b}) is degenerate");
        }
    }

    #[test]
    fn identity_rotation_is_noop() {
        for v in VERTICES {
            let r = rotate(v, 0.0, 0.0, 0.0);
            assert!((r.x - v.x).abs() < 1e-9);
            assert!((r.y - v.y).abs() < 1e-9);
            assert!((r.z - v.z).abs() < 1e-9);
        }
    }

    #[test]
    fn rotation_preserves_length() {
        // Rotations are orthonormal, so the distance from the origin is invariant.
        let v = Vec3::new(0.5, -1.0, 0.7);
        let len_before = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
        for angle in [0.0_f64, 0.3, 1.0, 2.5, -1.2] {
            let r = rotate(v, angle, -angle, angle / 2.0);
            let len_after = (r.x * r.x + r.y * r.y + r.z * r.z).sqrt();
            assert!(
                (len_before - len_after).abs() < 1e-9,
                "length changed: {len_before} -> {len_after}"
            );
        }
    }

    #[test]
    fn rotate_x_quarter_turn_maps_y_to_z() {
        let p = Vec3::new(0.0, 1.0, 0.0);
        let r = rotate_x(p, std::f64::consts::FRAC_PI_2);
        assert!((r.y - 0.0).abs() < 1e-9);
        assert!((r.z - 1.0).abs() < 1e-9);
    }

    #[test]
    fn project_point_origin_is_origin() {
        let (px, py) = project_point(Vec3::new(0.0, 0.0, 0.0), 5.0);
        assert_eq!(px, 0.0);
        assert_eq!(py, 0.0);
    }

    #[test]
    fn project_point_scales_near_points_larger() {
        // A point closer to the camera (larger z) should project farther from center.
        let near = project_point(Vec3::new(1.0, 0.0, 0.5), 5.0);
        let far = project_point(Vec3::new(1.0, 0.0, -0.5), 5.0);
        assert!(
            near.0 > far.0,
            "near point should be scaled up more: near={near:?} far={far:?}"
        );
    }

    #[test]
    fn project_cube_returns_8_finite_points() {
        let pts = project_cube(0.5, 0.3, 0.1, 5.0);
        assert_eq!(pts.len(), 8);
        for (x, y, z) in pts {
            assert!(x.is_finite() && y.is_finite() && z.is_finite());
        }
    }
}
