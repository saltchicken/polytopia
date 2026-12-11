//! Concrete polytopes: a small library of regular 3D and 4D polytopes.
//!
//! A [`Polytope`] is pure data — a name, its vertices (in 4D; 3D polytopes simply have `w == 0`),
//! and the edges connecting them. Edges are *derived* from the vertices: for every regular
//! polytope the edges are exactly the pairs of vertices at the minimum pairwise distance, so we
//! don't hand-list them. Adding a new polytope is therefore just "give me the vertices".
//!
//! The polytopes themselves live in submodules grouped by family: [`platonic`] (the 3D Platonic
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

/// A single row in the polytope picker: either a non-selectable section header or a selectable
/// polytope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerRow {
    /// A section header (e.g. "3D — Platonic solids"). Not selectable.
    Header(&'static str),
    /// A selectable polytope, referenced by its index into the `polytopes` slice.
    Item(usize),
}

/// Circumradius every polytope is normalized to. Polytopes are defined in their natural
/// coordinate systems (unit radius for the 600-cell, √8 radius for the 120-cell, etc.); rescaling
/// them all to one common radius keeps every shape at a consistent on-screen size — otherwise the
/// 120-cell (radius √8 ≈ 2.83) would clip the fixed `render::WORLD_HALF` viewport and the 5-cell /
/// 600-cell (radius ~1) would look tiny next to the tesseract (radius 2). Radius 2 matches the
/// largest polytope that already fits the viewport, so nothing clips after rescaling.
const TARGET_RADIUS: f64 = 2.0;

impl Polytope {
    /// Build a polytope from its vertices: normalize them to [`TARGET_RADIUS`] and derive the
    /// edges automatically.
    pub fn new(name: &'static str, vertices: Vec<Vec4>) -> Self {
        let vertices = normalize_radius(vertices);
        let edges = derive_edges(&vertices);
        Self {
            name,
            vertices,
            edges,
        }
    }

    /// True if every vertex lies in the `w == 0` hyperplane (i.e. it is a 3D polytope).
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
            Self::five_cell(),
            Self::twenty_four_cell(),
            Self::cell_600(),
            Self::cell_120(),
        ]
    }

    /// Build the polytope-picker rows: every polytope grouped by dimension (all 3D polytopes
    /// first, then all 4D polytopes), preserving original order within each group and inserting a
    /// [`PickerRow::Header`] before each non-empty group.
    pub fn picker_rows(polytopes: &[Polytope]) -> Vec<PickerRow> {
        let groups: [(&'static str, bool); 2] = [
            ("3D — Platonic solids", true),
            ("4D — Regular polychora", false),
        ];
        let mut rows = Vec::new();
        for (label, is_3d) in groups {
            let items: Vec<usize> = (0..polytopes.len())
                .filter(|&i| polytopes[i].is_3d() == is_3d)
                .collect();
            if items.is_empty() {
                continue;
            }
            rows.push(PickerRow::Header(label));
            for i in items {
                rows.push(PickerRow::Item(i));
            }
        }
        rows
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

/// Rescale `vertices` so their maximum distance from the origin is exactly [`TARGET_RADIUS`]. A
/// uniform scale preserves the shape and its edge structure (the min-pairwise-distance pairs), so
/// it does not change which edges are derived.
fn normalize_radius(vertices: Vec<Vec4>) -> Vec<Vec4> {
    let max_r = vertices.iter().map(|v| (*v).norm()).fold(0.0, f64::max);
    if max_r <= 0.0 {
        return vertices;
    }
    let k = TARGET_RADIUS / max_r;
    vertices
        .into_iter()
        .map(|v| Vec4::new(v.x * k, v.y * k, v.z * k, v.w * k))
        .collect()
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
        let expected: [(&str, usize, usize); 11] = [
            ("tetrahedron", 4, 6),
            ("cube", 8, 12),
            ("octahedron", 6, 12),
            ("dodecahedron", 20, 30),
            ("icosahedron", 12, 30),
            ("tesseract", 16, 32),
            ("16-cell", 8, 24),
            ("5-cell", 5, 10),
            ("24-cell", 24, 96),
            ("600-cell", 120, 720),
            ("120-cell", 600, 1200),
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

    #[test]
    fn vertices_are_distinct() {
        for poly in Polytope::all() {
            let v = &poly.vertices;
            for i in 0..v.len() {
                for j in (i + 1)..v.len() {
                    assert!(
                        dist(&v[i], &v[j]) > 1e-6,
                        "{}: vertices {} and {} coincide",
                        poly.name,
                        i,
                        j
                    );
                }
            }
        }
    }

    #[test]
    fn all_vertices_have_equal_degree() {
        // Regular polytopes are vertex-transitive, so every vertex touches the same number of
        // edges. This catches a malformed (non-regular) vertex set, e.g. from a bad permutation
        // orbit in the 600-cell / 120-cell constructors.
        for poly in Polytope::all() {
            let n = poly.vertices.len();
            let mut degree = vec![0usize; n];
            for (a, b) in &poly.edges {
                degree[*a] += 1;
                degree[*b] += 1;
            }
            let first = degree[0];
            assert!(
                degree.iter().all(|&d| d == first),
                "{}: vertex degrees not uniform (expected {} each): {:?}",
                poly.name,
                first,
                degree
            );
        }
    }

    #[test]
    fn all_polytopes_normalized_to_target_radius() {
        // Every polytope is rescaled to a common circumradius so they render at a consistent size
        // and none (e.g. the √8-radius 120-cell) clips the fixed viewport.
        for poly in Polytope::all() {
            let max_r = poly
                .vertices
                .iter()
                .map(|v| (*v).norm())
                .fold(0.0, f64::max);
            assert!(
                (max_r - TARGET_RADIUS).abs() < 1e-9,
                "{}: circumradius {} != target {}",
                poly.name,
                max_r,
                TARGET_RADIUS
            );
        }
    }

    #[test]
    fn picker_rows_group_by_dimension() {
        let all = Polytope::all();
        let rows = Polytope::picker_rows(&all);

        // One header per non-empty dimension group, plus one row per polytope.
        assert_eq!(
            rows.len(),
            all.len() + 2,
            "expected a header for each dimension group"
        );

        let n_3d = all.iter().filter(|p| p.is_3d()).count();
        let second_header = 1 + n_3d; // first header (row 0) + the 3D items that follow it.

        // Row 0 is the first header; the second header sits right after the 3D group.
        assert!(matches!(rows[0], PickerRow::Header(_)));
        assert!(
            matches!(rows[second_header], PickerRow::Header(_)),
            "row {second_header} should be the 4D group header"
        );

        // Every polytope appears exactly once as an Item, with a valid index.
        let items: Vec<usize> = rows
            .iter()
            .filter_map(|r| match r {
                PickerRow::Item(i) => Some(*i),
                _ => None,
            })
            .collect();
        assert_eq!(
            items.len(),
            all.len(),
            "every polytope must be selectable exactly once"
        );
        let mut sorted = items.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..all.len()).collect::<Vec<_>>());

        // All 3D polytopes come before the second header; all 4D polytopes come after it.
        for (pos, row) in rows.iter().enumerate() {
            if let PickerRow::Item(i) = row {
                if all[*i].is_3d() {
                    assert!(
                        pos < second_header,
                        "3D polytope at row {pos} should be in the first group"
                    );
                } else {
                    assert!(
                        pos > second_header,
                        "4D polytope at row {pos} should be in the second group"
                    );
                }
            }
        }
    }
}
