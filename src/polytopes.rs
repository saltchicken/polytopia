//! Concrete polytopes: a small library of regular 3D and 4D shapes.
//!
//! A [`Polytope`] is pure data — a name, its vertices (in 4D; 3D shapes simply have `w == 0`),
//! and the edges connecting them. Edges are *derived* from the vertices: for every regular
//! polytope the edges are exactly the pairs of vertices at the minimum pairwise distance, so we
//! don't hand-list them. Adding a new shape is therefore just "give me the vertices".
//!
//! The shapes themselves live in submodules grouped by family: [`platonic`] (the 3D Platonic
//! solids) and [`regular4d`] (the regular polychora).

mod platonic;
mod regular4d;

use crate::geometry::Vec4;

/// A wireframe polytope: named 4D vertices plus the edges (index pairs) between them.
#[derive(Debug, Clone)]
pub struct Polytope {
    pub name: &'static str,
    pub vertices: Vec<Vec4>,
    pub edges: Vec<(usize, usize)>,
}

impl Polytope {
    /// Build a polytope from its vertices, deriving the edges automatically.
    pub fn new(name: &'static str, vertices: Vec<Vec4>) -> Self {
        let edges = derive_edges(&vertices);
        Self {
            name,
            vertices,
            edges,
        }
    }

    /// True if every vertex lies in the `w == 0` hyperplane (i.e. it is a 3D shape).
    pub fn is_3d(&self) -> bool {
        self.vertices.iter().all(|v| v.w.abs() < 1e-9)
    }

    /// Every built-in polytope, in display order.
    pub fn all() -> Vec<Polytope> {
        vec![
            Self::tetrahedron(),
            Self::cube(),
            Self::octahedron(),
            Self::dodecahedron(),
            Self::icosahedron(),
            Self::tesseract(),
            Self::cell(),
        ]
    }
}

/// Euclidean distance between two 4D points.
fn dist(a: &Vec4, b: &Vec4) -> f64 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let dz = a.z - b.z;
    let dw = a.w - b.w;
    (dx * dx + dy * dy + dz * dz + dw * dw).sqrt()
}

/// Derive the edges of a regular polytope from its vertices: connect every pair of vertices
/// whose distance equals the minimum pairwise distance (the edge length).
fn derive_edges(vertices: &[Vec4]) -> Vec<(usize, usize)> {
    let n = vertices.len();
    if n < 2 {
        return Vec::new();
    }

    // Minimum pairwise distance == the edge length of a regular polytope.
    let mut min_d = f64::INFINITY;
    for i in 0..n {
        for j in (i + 1)..n {
            min_d = min_d.min(dist(&vertices[i], &vertices[j]));
        }
    }

    // Connect every pair sitting within a small relative tolerance of that length.
    let tol = min_d * 1e-6;
    let mut edges = Vec::new();
    for i in 0..n {
        for j in (i + 1)..n {
            if (dist(&vertices[i], &vertices[j]) - min_d).abs() <= tol {
                edges.push((i, j));
            }
        }
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_valid(p: &Polytope) {
        let n = p.vertices.len();
        assert!(!p.vertices.is_empty(), "{} has no vertices", p.name);
        for (a, b) in &p.edges {
            assert!(*a < n && *b < n, "{}: edge ({a},{b}) out of range", p.name);
            assert_ne!(a, b, "{}: degenerate edge", p.name);
        }
    }

    #[test]
    fn vertex_and_edge_counts() {
        // (name, vertices, edges) for each regular polytope.
        let expected: [(&str, usize, usize); 7] = [
            ("tetrahedron", 4, 6),
            ("cube", 8, 12),
            ("octahedron", 6, 12),
            ("dodecahedron", 20, 30),
            ("icosahedron", 12, 30),
            ("tesseract", 16, 32),
            ("16-cell", 8, 24),
        ];
        for poly in Polytope::all() {
            check_valid(&poly);
            let e = expected.iter().find(|(n, _, _)| *n == poly.name).unwrap();
            assert_eq!(poly.vertices.len(), e.1, "{} vertex count", poly.name);
            assert_eq!(poly.edges.len(), e.2, "{} edge count", poly.name);
        }
    }

    #[test]
    fn dimension_flags() {
        let all = Polytope::all();
        assert!(all.iter().find(|p| p.name == "cube").unwrap().is_3d());
        assert!(!all.iter().find(|p| p.name == "tesseract").unwrap().is_3d());
    }

    #[test]
    fn edges_are_unique() {
        for poly in Polytope::all() {
            let mut sorted: Vec<_> = poly.edges.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(
                sorted.len(),
                poly.edges.len(),
                "{} has duplicate edges",
                poly.name
            );
        }
    }
}
