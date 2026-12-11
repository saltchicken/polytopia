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

    /// 16-cell (4-orthoplex): 8 vertices, 24 edges.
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

    /// 5-cell (4-simplex): 5 vertices, 10 edges.
    pub fn five_cell() -> Self {
        // A regular 4-simplex: five points in R^4 that are all mutually equidistant
        // (every pair at distance sqrt(2)) and centered at the origin. Derived from the
        // standard basis of R^5 projected onto its sum-zero hyperplane.
        let s2 = 2.0_f64.sqrt();
        let s6 = 6.0_f64.sqrt();
        let s12 = 12.0_f64.sqrt();
        let s20 = 20.0_f64.sqrt();
        Self::new(
            "5-cell",
            vec![
                Vec4::new(1.0 / s2, 1.0 / s6, 1.0 / s12, 1.0 / s20),
                Vec4::new(-1.0 / s2, 1.0 / s6, 1.0 / s12, 1.0 / s20),
                Vec4::new(0.0, -2.0 / s6, 1.0 / s12, 1.0 / s20),
                Vec4::new(0.0, 0.0, -3.0 / s12, 1.0 / s20),
                Vec4::new(0.0, 0.0, 0.0, -4.0 / s20),
            ],
        )
    }

    /// 24-cell: 24 vertices, 96 edges.
    pub fn twenty_four_cell() -> Self {
        // All permutations of (+-1, +-1, 0, 0): choose which two coordinates are nonzero,
        // then assign each a sign. (Self-dual; the only regular polychoron besides the
        // simplex, hypercube, and 16-cell whose vertices use no golden ratio.)
        let mut v = Vec::with_capacity(24);
        for a in [-1.0_f64, 1.0] {
            for b in [-1.0_f64, 1.0] {
                v.push(Vec4::new(a, b, 0.0, 0.0));
                v.push(Vec4::new(a, 0.0, b, 0.0));
                v.push(Vec4::new(a, 0.0, 0.0, b));
                v.push(Vec4::new(0.0, a, b, 0.0));
                v.push(Vec4::new(0.0, a, 0.0, b));
                v.push(Vec4::new(0.0, 0.0, a, b));
            }
        }
        Self::new("24-cell", v)
    }
}
