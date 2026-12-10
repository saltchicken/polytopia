//! The five Platonic solids — regular 3D polytopes (all with `w == 0`).

use super::Polytope;
use crate::geometry::Vec4;

impl Polytope {
    /// Tetrahedron: 4 vertices, 6 edges.
    pub fn tetrahedron() -> Self {
        Self::new(
            "tetrahedron",
            vec![
                Vec4::new(1.0, 1.0, 1.0, 0.0),
                Vec4::new(1.0, -1.0, -1.0, 0.0),
                Vec4::new(-1.0, 1.0, -1.0, 0.0),
                Vec4::new(-1.0, -1.0, 1.0, 0.0),
            ],
        )
    }

    /// Cube: 8 vertices, 12 edges.
    pub fn cube() -> Self {
        let mut v = Vec::with_capacity(8);
        for x in [-1.0_f64, 1.0] {
            for y in [-1.0_f64, 1.0] {
                for z in [-1.0_f64, 1.0] {
                    v.push(Vec4::new(x, y, z, 0.0));
                }
            }
        }
        Self::new("cube", v)
    }

    /// Octahedron: 6 vertices, 12 edges.
    pub fn octahedron() -> Self {
        Self::new(
            "octahedron",
            vec![
                Vec4::new(1.0, 0.0, 0.0, 0.0),
                Vec4::new(-1.0, 0.0, 0.0, 0.0),
                Vec4::new(0.0, 1.0, 0.0, 0.0),
                Vec4::new(0.0, -1.0, 0.0, 0.0),
                Vec4::new(0.0, 0.0, 1.0, 0.0),
                Vec4::new(0.0, 0.0, -1.0, 0.0),
            ],
        )
    }

    /// Dodecahedron: 20 vertices, 30 edges.
    pub fn dodecahedron() -> Self {
        let phi = (1.0 + 5.0_f64.sqrt()) / 2.0;
        let inv = 1.0 / phi;
        let mut v = Vec::with_capacity(20);
        // (±1, ±1, ±1)
        for x in [-1.0_f64, 1.0] {
            for y in [-1.0_f64, 1.0] {
                for z in [-1.0_f64, 1.0] {
                    v.push(Vec4::new(x, y, z, 0.0));
                }
            }
        }
        // (0, ±1/φ, ±φ), (±1/φ, ±φ, 0), (±φ, 0, ±1/φ)
        for a in [-inv, inv] {
            for b in [-phi, phi] {
                v.push(Vec4::new(0.0, a, b, 0.0));
                v.push(Vec4::new(a, b, 0.0, 0.0));
                v.push(Vec4::new(b, 0.0, a, 0.0));
            }
        }
        Self::new("dodecahedron", v)
    }

    /// Icosahedron: 12 vertices, 30 edges.
    pub fn icosahedron() -> Self {
        let phi = (1.0 + 5.0_f64.sqrt()) / 2.0;
        let mut v = Vec::with_capacity(12);
        // Cyclic permutations of (0, ±1, ±φ).
        for a in [-1.0_f64, 1.0] {
            for b in [-phi, phi] {
                v.push(Vec4::new(0.0, a, b, 0.0));
                v.push(Vec4::new(a, b, 0.0, 0.0));
                v.push(Vec4::new(b, 0.0, a, 0.0));
            }
        }
        Self::new("icosahedron", v)
    }
}
