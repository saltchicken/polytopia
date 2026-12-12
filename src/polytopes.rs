//! Concrete polytopes: a small library of regular 3D and 4D polytopes.
//!
//! A [`Polytope`] is pure data — a name, its vertices (in 4D; 3D polytopes simply have `w == 0`),
//! and the edges connecting them. Edges are *derived* from the vertices: for every regular
//! polytope the edges are exactly the pairs of vertices at the minimum pairwise distance, so we
//! don't hand-list them. Adding a new polytope is therefore just "give me the vertices".
//!
//! The polytopes themselves live in submodules grouped by family: [`platonic`] (the 3D Platonic
//! solids) and [`regular4d`] (the regular polychora).

mod archimedean;
mod platonic;
mod regular4d;
mod uniform4d;

use crate::geometry::Vec4;

/// A wireframe polytope: named 4D vertices plus the edges (index pairs) between them.
#[derive(Debug, Clone)]
pub struct Polytope {
    pub name: &'static str,
    pub family: Family,
    pub vertices: Vec<Vec4>,
    pub edges: Vec<(usize, usize)>,
}

/// The family a polytope belongs to, used for picker grouping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Platonic,
    Archimedean,
    Polychoron,
    UniformPolychoron,
}

/// A single tab in the polytope picker: one family's section, shown as its own view.
/// The user tabs between sections; within a tab they scroll over `items`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerTab {
    /// The section label (e.g. "3D — Platonic solids"), shown at the top of the active view.
    pub label: &'static str,
    /// Selectable polytopes in this tab, as indices into the `polytopes` slice.
    pub items: Vec<usize>,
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
        let family = if vertices.iter().all(|v| v.w.abs() < 1e-9) {
            // 3D: determine by vertex count (Platonic have ≤20, Archimedean have ≥10)
            // We'll set this explicitly in constructors; default to Platonic for the
            // original 5 solids.
            Family::Platonic
        } else {
            Family::Polychoron
        };
        let vertices = normalize_radius(vertices);
        let edges = derive_edges(&vertices);
        Self {
            name,
            family,
            vertices,
            edges,
        }
    }

    /// Build a polytope with an explicit family tag (used by Archimedean constructors).
    pub fn new_with_family(name: &'static str, family: Family, vertices: Vec<Vec4>) -> Self {
        let vertices = normalize_radius(vertices);
        let edges = derive_edges(&vertices);
        Self {
            name,
            family,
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
        let mut v = vec![
            Self::tetrahedron(),
            Self::cube(),
            Self::octahedron(),
            Self::dodecahedron(),
            Self::icosahedron(),
        ];
        // 13 Archimedean solids
        v.push(archimedean::truncated_tetrahedron());
        v.push(archimedean::cuboctahedron());
        v.push(archimedean::truncated_cube());
        v.push(archimedean::truncated_octahedron());
        v.push(archimedean::rhombicuboctahedron());
        v.push(archimedean::truncated_cuboctahedron());
        v.push(archimedean::icosidodecahedron());
        v.push(archimedean::truncated_dodecahedron());
        v.push(archimedean::truncated_icosahedron());
        v.push(archimedean::rhombicosidodecahedron());
        v.push(archimedean::truncated_icosidodecahedron());
        v.push(archimedean::pentagonal_prism());
        v.push(archimedean::pentagonal_antiprism());
        // 4 additional prisms/antiprisms
        v.push(archimedean::triangular_prism());
        v.push(archimedean::square_antiprism());
        v.push(archimedean::hexagonal_prism());
        v.push(archimedean::hexagonal_antiprism());
        // 6 regular polychora
        v.push(Self::tesseract());
        v.push(Self::cell());
        v.push(Self::five_cell());
        v.push(Self::twenty_four_cell());
        v.push(Self::cell_600());
        v.push(Self::cell_120());
        // 4 uniform polychora: prisms over the Platonic solids (the cube's prism is the tesseract)
        v.push(Self::tetrahedral_prism());
        v.push(Self::octahedral_prism());
        v.push(Self::dodecahedral_prism());
        v.push(Self::icosahedral_prism());
        // 13 uniform polychora: prisms over the Archimedean solids
        v.push(Self::truncated_tetrahedral_prism());
        v.push(Self::cuboctahedral_prism());
        v.push(Self::truncated_cubic_prism());
        v.push(Self::truncated_octahedral_prism());
        v.push(Self::rhombicuboctahedral_prism());
        v.push(Self::truncated_cuboctahedral_prism());
        v.push(Self::icosidodecahedral_prism());
        v.push(Self::truncated_dodecahedral_prism());
        v.push(Self::truncated_icosahedral_prism());
        v.push(Self::rhombicosidodecahedral_prism());
        v.push(Self::truncated_icosidodecahedral_prism());
        v.push(Self::pentagonal_prismatic_prism());
        v.push(Self::pentagonal_antiprismatic_prism());
        v
    }

    /// Build the polytope-picker tabs: one tab per family (Platonic, Archimedean, Polychora,
    /// Uniform polychora), preserving original order within each group. Empty families are
    /// omitted so every tab has at least one selectable item.
    pub fn picker_tabs(polytopes: &[Polytope]) -> Vec<PickerTab> {
        let groups: [(&'static str, Family); 4] = [
            ("3D — Platonic solids", Family::Platonic),
            ("3D — Archimedean solids", Family::Archimedean),
            ("4D — Regular polychora", Family::Polychoron),
            ("4D — Uniform polychora", Family::UniformPolychoron),
        ];
        let mut tabs = Vec::new();
        for (label, family) in groups {
            let items: Vec<usize> = (0..polytopes.len())
                .filter(|&i| polytopes[i].family == family)
                .collect();
            if items.is_empty() {
                continue;
            }
            tabs.push(PickerTab { label, items });
        }
        tabs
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
        // (name, vertices, edges) for each polytope.
        let expected: [(&str, usize, usize); 45] = [
            ("tetrahedron", 4, 6),
            ("cube", 8, 12),
            ("octahedron", 6, 12),
            ("dodecahedron", 20, 30),
            ("icosahedron", 12, 30),
            ("truncated tetrahedron", 12, 18),
            ("cuboctahedron", 12, 24),
            ("truncated cube", 24, 36),
            ("truncated octahedron", 24, 36),
            ("rhombicuboctahedron", 24, 48),
            ("truncated cuboctahedron", 48, 72),
            ("icosidodecahedron", 30, 60),
            ("truncated dodecahedron", 60, 90),
            ("truncated icosahedron", 60, 90),
            ("rhombicosidodecahedron", 60, 120),
            ("truncated icosidodecahedron", 120, 180),
            ("pentagonal prism", 10, 15),
            ("pentagonal antiprism", 10, 20),
            ("triangular prism", 6, 9),
            ("square antiprism", 8, 16),
            ("hexagonal prism", 12, 18),
            ("hexagonal antiprism", 12, 24),
            ("tesseract", 16, 32),
            ("16-cell", 8, 24),
            ("5-cell", 5, 10),
            ("24-cell", 24, 96),
            ("600-cell", 120, 720),
            ("120-cell", 600, 1200),
            ("tetrahedral prism", 8, 16),
            ("octahedral prism", 12, 30),
            ("dodecahedral prism", 40, 80),
            ("icosahedral prism", 24, 72),
            ("truncated tetrahedral prism", 24, 48),
            ("cuboctahedral prism", 24, 60),
            ("truncated cubic prism", 48, 96),
            ("truncated octahedral prism", 48, 96),
            ("rhombicuboctahedral prism", 48, 120),
            ("truncated cuboctahedral prism", 96, 192),
            ("icosidodecahedral prism", 60, 150),
            ("truncated dodecahedral prism", 120, 240),
            ("truncated icosahedral prism", 120, 240),
            ("rhombicosidodecahedral prism", 120, 300),
            ("truncated icosidodecahedral prism", 240, 480),
            ("pentagonal prismatic prism", 20, 40),
            ("pentagonal antiprismatic prism", 20, 50),
        ];
        let all = Polytope::all();
        assert_eq!(all.len(), 45, "expected 45 polytopes");
        for poly in &all {
            check_valid(poly);
            let e = expected
                .iter()
                .find(|(n, _, _)| *n == poly.name)
                .unwrap_or_else(|| panic!("{} not in expected list", poly.name));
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
    fn picker_tabs_group_by_family() {
        let all = Polytope::all();
        let tabs = Polytope::picker_tabs(&all);

        // One tab per non-empty family group (4 groups).
        assert_eq!(tabs.len(), 4, "expected a tab for each family group");

        let count = |f: Family| all.iter().filter(|p| p.family == f).count();
        let n_platonic = count(Family::Platonic);
        let n_archimedean = count(Family::Archimedean);
        let n_polychoron = count(Family::Polychoron);
        let n_uniform = count(Family::UniformPolychoron);

        // Tab order and sizes match the family groups.
        assert_eq!(tabs[0].items.len(), n_platonic);
        assert_eq!(tabs[1].items.len(), n_archimedean);
        assert_eq!(tabs[2].items.len(), n_polychoron);
        assert_eq!(tabs[3].items.len(), n_uniform);

        // Every polytope appears exactly once across all tabs, with a valid index.
        let items: Vec<usize> = tabs.iter().flat_map(|t| &t.items).copied().collect();
        assert_eq!(
            items.len(),
            all.len(),
            "every polytope must be selectable exactly once"
        );
        let mut sorted = items.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..all.len()).collect::<Vec<_>>());

        // Each tab's items all belong to that tab's family.
        let families = [
            Family::Platonic,
            Family::Archimedean,
            Family::Polychoron,
            Family::UniformPolychoron,
        ];
        for (tab, family) in tabs.iter().zip(families) {
            assert!(
                tab.items.iter().all(|&i| all[i].family == family),
                "tab \"{}\" must contain only {:?} polytopes",
                tab.label,
                family
            );
        }

        // All four groups are non-empty.
        assert!(
            n_platonic > 0 && n_archimedean > 0 && n_polychoron > 0 && n_uniform > 0,
            "every family group must be non-empty"
        );
    }
}
