//! Pure 4D geometry: points, plane rotations, and two-stage perspective projection.
//!
//! Everything lives in 4D ([`Vec4`]). A "3D" polytope is simply one whose vertices all have
//! `w == 0`. Rendering any polytope uses the same pipeline:
//!
//!   rotate in 4D  ->  perspective-project 4D -> 3D  ->  perspective-project 3D -> 2D
//!
//! This module has no TUI/terminal dependencies, so its math can be unit-tested in isolation.

/// A point in 3D space (the intermediate stage between the two projections).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Euclidean length.
    #[allow(dead_code)] // part of the geometry API; exercised by tests / future use
    pub fn norm(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }
}

/// A point in 4D space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec4 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Vec4 {
    pub const fn new(x: f64, y: f64, z: f64, w: f64) -> Self {
        Self { x, y, z, w }
    }

    /// Euclidean length.
    #[allow(dead_code)] // part of the geometry API; exercised by tests / future use
    pub fn norm(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt()
    }

    /// Uniformly scale all four coordinates by `k`.
    pub const fn scale(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k, self.z * k, self.w * k)
    }
}

/// The six rotation planes of 4D space. Rotating in a plane turns the two coordinates that
/// define it and leaves the other two untouched. (In 3D, "rotating around an axis" is exactly
/// a rotation in the plane perpendicular to that axis.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // the full set of 4D rotation planes is part of the API
pub enum Plane {
    XY,
    XZ,
    XW,
    YZ,
    YW,
    ZW,
}

impl Plane {
    /// Rotate `p` in this plane by `angle` radians.
    pub fn rotate(self, p: Vec4, angle: f64) -> Vec4 {
        let (s, c) = angle.sin_cos();
        match self {
            Plane::XY => Vec4::new(c * p.x - s * p.y, s * p.x + c * p.y, p.z, p.w),
            Plane::XZ => Vec4::new(c * p.x - s * p.z, p.y, s * p.x + c * p.z, p.w),
            Plane::XW => Vec4::new(c * p.x - s * p.w, p.y, p.z, s * p.x + c * p.w),
            Plane::YZ => Vec4::new(p.x, c * p.y - s * p.z, s * p.y + c * p.z, p.w),
            Plane::YW => Vec4::new(p.x, c * p.y - s * p.w, p.z, s * p.y + c * p.w),
            Plane::ZW => Vec4::new(p.x, p.y, c * p.z - s * p.w, s * p.z + c * p.w),
        }
    }
}

/// An ordered list of plane rotations, applied left to right.
#[derive(Debug, Clone, Default)]
pub struct Rotation {
    pub steps: Vec<(Plane, f64)>,
}

impl Rotation {
    /// The identity rotation (no steps).
    #[allow(dead_code)] // convenience API; exercised by tests / future use
    pub fn identity() -> Self {
        Self::default()
    }

    /// Apply all rotations in order to `p`.
    pub fn apply(&self, p: Vec4) -> Vec4 {
        self.steps
            .iter()
            .fold(p, |acc, (plane, angle)| plane.rotate(acc, *angle))
    }
}

/// Perspective-project a 4D point to 3D. The camera sits at `w = dist` looking toward the
/// origin; points with larger `w` (nearer the camera) are scaled up.
///
/// `dist` must be greater than `p.w` so the denominator stays positive.
pub fn project_4d(p: Vec4, dist: f64) -> Vec3 {
    let s = dist / (dist - p.w);
    Vec3::new(p.x * s, p.y * s, p.z * s)
}

/// Perspective-project a 3D point to the 2D screen plane. The camera sits at `z = dist`;
/// points with larger `z` are scaled up. Returns `(px, py)` with y pointing up.
///
/// `dist` must be greater than `p.z`.
pub fn project_3d(p: Vec3, dist: f64) -> (f64, f64) {
    let s = dist / (dist - p.z);
    (p.x * s, p.y * s)
}

/// Full pipeline for one vertex: rotate in 4D, project 4D -> 3D, then 3D -> 2D.
///
/// Returns `(px, py, depth)` where `(px, py)` are screen-space coordinates (y up) and `depth`
/// is the intermediate 3D depth (`p.z` after the first projection), useful for shading.
pub fn project_vertex(p: Vec4, rot: &Rotation, dist_4d: f64, dist_3d: f64) -> (f64, f64, f64) {
    let r = rot.apply(p);
    let p3 = project_4d(r, dist_4d);
    let (px, py) = project_3d(p3, dist_3d);
    (px, py, p3.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_PLANES: [Plane; 6] = [
        Plane::XY,
        Plane::XZ,
        Plane::XW,
        Plane::YZ,
        Plane::YW,
        Plane::ZW,
    ];

    #[test]
    fn plane_rotation_preserves_length() {
        let v = Vec4::new(0.5, -1.0, 0.7, 0.3);
        let len = v.norm();
        for angle in [0.0_f64, 0.3, 1.0, 2.5, -1.2] {
            for plane in ALL_PLANES {
                let r = plane.rotate(v, angle);
                assert!(
                    (r.norm() - len).abs() < 1e-9,
                    "{plane:?} by {angle} changed length"
                );
            }
        }
    }

    #[test]
    fn zero_angle_is_noop() {
        let v = Vec4::new(0.2, -0.5, 0.9, -0.1);
        for plane in ALL_PLANES {
            let r = plane.rotate(v, 0.0);
            assert!((r.x - v.x).abs() < 1e-12);
            assert!((r.y - v.y).abs() < 1e-12);
            assert!((r.z - v.z).abs() < 1e-12);
            assert!((r.w - v.w).abs() < 1e-12);
        }
    }

    #[test]
    fn xy_quarter_turn_maps_x_to_y() {
        let r = Plane::XY.rotate(Vec4::new(1.0, 0.0, 0.0, 0.0), std::f64::consts::FRAC_PI_2);
        assert!((r.x - 0.0).abs() < 1e-9);
        assert!((r.y - 1.0).abs() < 1e-9);
    }

    #[test]
    fn xw_quarter_turn_maps_x_to_w() {
        let r = Plane::XW.rotate(Vec4::new(1.0, 0.0, 0.0, 0.0), std::f64::consts::FRAC_PI_2);
        assert!((r.x - 0.0).abs() < 1e-9);
        assert!((r.w - 1.0).abs() < 1e-9);
    }

    #[test]
    fn composed_rotation_preserves_length() {
        let v = Vec4::new(0.5, -1.0, 0.7, 0.3);
        let len = v.norm();
        let rot = Rotation {
            steps: vec![(Plane::XW, 0.4), (Plane::YZ, -0.9), (Plane::XY, 1.3)],
        };
        assert!((rot.apply(v).norm() - len).abs() < 1e-9);
    }

    #[test]
    fn project_4d_origin_is_origin() {
        let p = project_4d(Vec4::new(0.0, 0.0, 0.0, 0.0), 4.0);
        assert_eq!(p, Vec3::new(0.0, 0.0, 0.0));
    }

    #[test]
    fn project_4d_scales_near_points_larger() {
        // Larger w (nearer the w-camera) projects farther from the origin.
        let near = project_4d(Vec4::new(1.0, 0.0, 0.0, 0.5), 4.0);
        let far = project_4d(Vec4::new(1.0, 0.0, 0.0, -0.5), 4.0);
        assert!(near.x > far.x, "near={near:?} far={far:?}");
    }

    #[test]
    fn project_3d_scales_near_points_larger() {
        let near = project_3d(Vec3::new(1.0, 0.0, 0.5), 5.0);
        let far = project_3d(Vec3::new(1.0, 0.0, -0.5), 5.0);
        assert!(near.0 > far.0, "near={near:?} far={far:?}");
    }

    #[test]
    fn project_vertex_is_finite() {
        let rot = Rotation {
            steps: vec![(Plane::XW, 0.5), (Plane::YZ, 0.3)],
        };
        for v in [
            Vec4::new(1.0, 1.0, 1.0, 1.0),
            Vec4::new(-1.0, 0.5, -0.5, 0.2),
        ] {
            let (x, y, z) = project_vertex(v, &rot, 4.0, 5.0);
            assert!(x.is_finite() && y.is_finite() && z.is_finite());
        }
    }

    #[test]
    fn scale_scales_norm_proportionally() {
        let v = Vec4::new(1.0, -2.0, 3.0, -4.0);
        let scaled = v.scale(0.45);
        assert!((scaled.norm() - v.norm() * 0.45).abs() < 1e-12);
        assert_eq!(scaled, Vec4::new(0.45, -0.9, 1.35, -1.8));
    }
}
