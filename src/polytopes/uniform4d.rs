//! Uniform (non-regular) 4D polytopes: the prism polychora over the Platonic solids.
//!
//! A prism over a 3D polytope `P` is `P × [−L/2, L/2]` in the `w` direction, where `L` is `P`'s
//! edge length. It is a uniform 4-polytope — vertex-transitive and edge-uniform — so the standard
//! minimum-distance edge derivation (`Polytope::new_with_family`) recovers exactly its edges: the
//! two base copies of `P` plus the vertical connectors between corresponding vertices. The cube's
//! prism is the tesseract (already present), so we add the prisms over the other four Platonic
//! solids.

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
    }

    #[test]
    fn prisms_are_4d_uniform_polychora() {
        for p in [
            Polytope::tetrahedral_prism(),
            Polytope::octahedral_prism(),
            Polytope::dodecahedral_prism(),
            Polytope::icosahedral_prism(),
        ] {
            assert!(!p.is_3d(), "{} should be 4D", p.name);
            assert_eq!(p.family, Family::UniformPolychoron, "{} family", p.name);
        }
    }
}
