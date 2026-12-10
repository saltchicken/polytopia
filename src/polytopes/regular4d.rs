//! The regular 4D polytopes (convex regular polychora).

use super::Polytope;
use crate::geometry::Vec4;

impl Polytope {
    /// Tesseract (4-cube): 16 vertices, 32 edges.
    pub fn tesseract() -> Self {
        let mut v = Vec::with_capacity(16);
        for x in [-1.0_f64, 1.0] {
            for y in [-1.0_f64, 1.0] {
                for z in [-1.0_f64, 1.0] {
                    for w in [-1.0_f64, 1.0] {
                        v.push(Vec4::new(x, y, z, w));
                    }
                }
            }
        }
        Self::new("tesseract", v)
    }

    /// 16-cell (4-simplex): 8 vertices, 24 edges.
    pub fn cell() -> Self {
        Self::new(
            "16-cell",
            vec![
                Vec4::new(1.0, 0.0, 0.0, 0.0),
                Vec4::new(-1.0, 0.0, 0.0, 0.0),
                Vec4::new(0.0, 1.0, 0.0, 0.0),
                Vec4::new(0.0, -1.0, 0.0, 0.0),
                Vec4::new(0.0, 0.0, 1.0, 0.0),
                Vec4::new(0.0, 0.0, -1.0, 0.0),
                Vec4::new(0.0, 0.0, 0.0, 1.0),
                Vec4::new(0.0, 0.0, 0.0, -1.0),
            ],
        )
    }
}
