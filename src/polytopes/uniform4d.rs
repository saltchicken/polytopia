//! Uniform (non-regular) 4D polytopes: the prism polychora over the Platonic and Archimedean solids.
//!
//! A prism over a 3D polytope `P` is `P × [−L/2, L/2]` in the `w` direction, where `L` is `P`'s
//! edge length. It is a uniform 4-polytope — vertex-transitive and edge-uniform — so the standard
//! minimum-distance edge derivation (`Polytope::new_with_family`) recovers exactly its edges: the
//! two base copies of `P` plus the vertical connectors between corresponding vertices. The cube's
//! prism is the tesseract (already present), so we add the prisms over the other four Platonic
//! solids and all 13 Archimedean solids.

use super::{Family, Polytope};
use crate::geometry::Vec4;

/// Minimum pairwise distance between vertices — the edge length of a uniform polytope.
fn min_pairwise_distance(vertices: &[Vec4]) -> f64 {
    let mut min_d = f64::INFINITY;
    for i in 0..vertices.len() {
        for j in (i + 1)..vertices.len() {
            let dx = vertices[i].x - vertices[j].x;
            let dy = vertices[i].y - vertices[j].y;
            let dz = vertices[i].z - vertices[j].z;
            let dw = vertices[i].w - vertices[j].w;
            min_d = min_d.min((dx * dx + dy * dy + dz * dz + dw * dw).sqrt());
        }
    }
    min_d
}

/// Build the prism polychoron over a 3D polytope `parent`: two copies of its vertices at
/// `w = ±L/2` (where `L` is the parent's edge length). `Polytope::new_with_family` derives the
/// edges and normalizes the circumradius.
fn prism_over(name: &'static str, parent: &Polytope) -> Polytope {
    let half = min_pairwise_distance(&parent.vertices) / 2.0;
    let mut v = Vec::with_capacity(parent.vertices.len() * 2);
    for p in &parent.vertices {
        v.push(Vec4::new(p.x, p.y, p.z, -half));
        v.push(Vec4::new(p.x, p.y, p.z, half));
    }
    Polytope::new_with_family(name, Family::UniformPolychoron, v)
}

impl Polytope {
    /// Tetrahedral prism: 8 vertices, 16 edges, degree 4. Prism over the tetrahedron.
    pub fn tetrahedral_prism() -> Self {
        prism_over("tetrahedral prism", &Self::tetrahedron())
    }

    /// Octahedral prism: 12 vertices, 30 edges, degree 5. Prism over the octahedron.
    pub fn octahedral_prism() -> Self {
        prism_over("octahedral prism", &Self::octahedron())
    }

    /// Dodecahedral prism: 40 vertices, 80 edges, degree 4. Prism over the dodecahedron.
    pub fn dodecahedral_prism() -> Self {
        prism_over("dodecahedral prism", &Self::dodecahedron())
    }

    /// Icosahedral prism: 24 vertices, 72 edges, degree 6. Prism over the icosahedron.
    pub fn icosahedral_prism() -> Self {
        prism_over("icosahedral prism", &Self::icosahedron())
    }

    // ── Prisms over the 13 Archimedean solids ──────────────────────────────────────

    /// Truncated tetrahedral prism: 24 vertices, 48 edges. Prism over the truncated tetrahedron.
    pub fn truncated_tetrahedral_prism() -> Self {
        prism_over(
            "truncated tetrahedral prism",
            &super::archimedean::truncated_tetrahedron(),
        )
    }

    /// Cuboctahedral prism: 24 vertices, 60 edges. Prism over the cuboctahedron.
    pub fn cuboctahedral_prism() -> Self {
        prism_over("cuboctahedral prism", &super::archimedean::cuboctahedron())
    }

    /// Truncated cubic prism: 48 vertices, 96 edges. Prism over the truncated cube.
    pub fn truncated_cubic_prism() -> Self {
        prism_over(
            "truncated cubic prism",
            &super::archimedean::truncated_cube(),
        )
    }

    /// Truncated octahedral prism: 48 vertices, 96 edges. Prism over the truncated octahedron.
    pub fn truncated_octahedral_prism() -> Self {
        prism_over(
            "truncated octahedral prism",
            &super::archimedean::truncated_octahedron(),
        )
    }

    /// Rhombicuboctahedral prism: 48 vertices, 120 edges. Prism over the rhombicuboctahedron.
    pub fn rhombicuboctahedral_prism() -> Self {
        prism_over(
            "rhombicuboctahedral prism",
            &super::archimedean::rhombicuboctahedron(),
        )
    }

    /// Truncated cuboctahedral prism: 96 vertices, 192 edges. Prism over the truncated cuboctahedron.
    pub fn truncated_cuboctahedral_prism() -> Self {
        prism_over(
            "truncated cuboctahedral prism",
            &super::archimedean::truncated_cuboctahedron(),
        )
    }

    /// Icosidodecahedral prism: 60 vertices, 150 edges. Prism over the icosidodecahedron.
    pub fn icosidodecahedral_prism() -> Self {
        prism_over(
            "icosidodecahedral prism",
            &super::archimedean::icosidodecahedron(),
        )
    }

    /// Truncated dodecahedral prism: 120 vertices, 240 edges. Prism over the truncated dodecahedron.
    pub fn truncated_dodecahedral_prism() -> Self {
        prism_over(
            "truncated dodecahedral prism",
            &super::archimedean::truncated_dodecahedron(),
        )
    }

    /// Truncated icosahedral prism: 120 vertices, 240 edges. Prism over the truncated icosahedron.
    pub fn truncated_icosahedral_prism() -> Self {
        prism_over(
            "truncated icosahedral prism",
            &super::archimedean::truncated_icosahedron(),
        )
    }

    /// Rhombicosidodecahedral prism: 120 vertices, 300 edges. Prism over the rhombicosidodecahedron.
    pub fn rhombicosidodecahedral_prism() -> Self {
        prism_over(
            "rhombicosidodecahedral prism",
            &super::archimedean::rhombicosidodecahedron(),
        )
    }

    /// Truncated icosidodecahedral prism: 240 vertices, 480 edges.
    /// Prism over the truncated icosidodecahedron.
    pub fn truncated_icosidodecahedral_prism() -> Self {
        prism_over(
            "truncated icosidodecahedral prism",
            &super::archimedean::truncated_icosidodecahedron(),
        )
    }

    /// Pentagonal prismatic prism: 20 vertices, 40 edges. Prism over the pentagonal prism.
    pub fn pentagonal_prismatic_prism() -> Self {
        prism_over(
            "pentagonal prismatic prism",
            &super::archimedean::pentagonal_prism(),
        )
    }

    /// Pentagonal antiprismatic prism: 20 vertices, 50 edges. Prism over the pentagonal antiprism.
    pub fn pentagonal_antiprismatic_prism() -> Self {
        prism_over(
            "pentagonal antiprismatic prism",
            &super::archimedean::pentagonal_antiprism(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, p: &Polytope, exp_v: usize, exp_e: usize, exp_deg: usize) {
        assert_eq!(p.vertices.len(), exp_v, "{} vertex count", name);
        assert_eq!(p.edges.len(), exp_e, "{} edge count", name);
        let n = p.vertices.len();
        let mut deg = vec![0usize; n];
        for &(a, b) in &p.edges {
            deg[a] += 1;
            deg[b] += 1;
        }
        assert!(
            deg.iter().all(|&d| d == exp_deg),
            "{}: expected degree {}, got {:?}",
            name,
            exp_deg,
            deg
        );
    }

    #[test]
    fn prism_counts() {
        // Prisms over the 5 Platonic solids (cube's prism = tesseract, already regular).
        check(
            "tetrahedral prism",
            &Polytope::tetrahedral_prism(),
            8,
            16,
            4,
        );
        check("octahedral prism", &Polytope::octahedral_prism(), 12, 30, 5);
        check(
            "dodecahedral prism",
            &Polytope::dodecahedral_prism(),
            40,
            80,
            4,
        );
        check(
            "icosahedral prism",
            &Polytope::icosahedral_prism(),
            24,
            72,
            6,
        );
        // Prisms over the 13 Archimedean solids.
        check(
            "truncated tetrahedral prism",
            &Polytope::truncated_tetrahedral_prism(),
            24,
            48,
            4,
        );
        check(
            "cuboctahedral prism",
            &Polytope::cuboctahedral_prism(),
            24,
            60,
            5,
        );
        check(
            "truncated cubic prism",
            &Polytope::truncated_cubic_prism(),
            48,
            96,
            4,
        );
        check(
            "truncated octahedral prism",
            &Polytope::truncated_octahedral_prism(),
            48,
            96,
            4,
        );
        check(
            "rhombicuboctahedral prism",
            &Polytope::rhombicuboctahedral_prism(),
            48,
            120,
            5,
        );
        check(
            "truncated cuboctahedral prism",
            &Polytope::truncated_cuboctahedral_prism(),
            96,
            192,
            4,
        );
        check(
            "icosidodecahedral prism",
            &Polytope::icosidodecahedral_prism(),
            60,
            150,
            5,
        );
        check(
            "truncated dodecahedral prism",
            &Polytope::truncated_dodecahedral_prism(),
            120,
            240,
            4,
        );
        check(
            "truncated icosahedral prism",
            &Polytope::truncated_icosahedral_prism(),
            120,
            240,
            4,
        );
        check(
            "rhombicosidodecahedral prism",
            &Polytope::rhombicosidodecahedral_prism(),
            120,
            300,
            5,
        );
        check(
            "truncated icosidodecahedral prism",
            &Polytope::truncated_icosidodecahedral_prism(),
            240,
            480,
            4,
        );
        check(
            "pentagonal prismatic prism",
            &Polytope::pentagonal_prismatic_prism(),
            20,
            40,
            4,
        );
        check(
            "pentagonal antiprismatic prism",
            &Polytope::pentagonal_antiprismatic_prism(),
            20,
            50,
            5,
        );
    }

    #[test]
    fn prisms_are_4d_uniform_polychora() {
        for p in [
            Polytope::tetrahedral_prism(),
            Polytope::octahedral_prism(),
            Polytope::dodecahedral_prism(),
            Polytope::icosahedral_prism(),
            Polytope::truncated_tetrahedral_prism(),
            Polytope::cuboctahedral_prism(),
            Polytope::truncated_cubic_prism(),
            Polytope::truncated_octahedral_prism(),
            Polytope::rhombicuboctahedral_prism(),
            Polytope::truncated_cuboctahedral_prism(),
            Polytope::icosidodecahedral_prism(),
            Polytope::truncated_dodecahedral_prism(),
            Polytope::truncated_icosahedral_prism(),
            Polytope::rhombicosidodecahedral_prism(),
            Polytope::truncated_icosidodecahedral_prism(),
            Polytope::pentagonal_prismatic_prism(),
            Polytope::pentagonal_antiprismatic_prism(),
        ] {
            assert!(!p.is_3d(), "{} should be 4D", p.name);
            assert_eq!(p.family, Family::UniformPolychoron, "{} family", p.name);
        }
    }
}
