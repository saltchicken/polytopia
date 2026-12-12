//! The 13 Archimedean solids (vertex-transitive, uniform 3D polyhedra with regular but not
//! necessarily identical faces).
//!
//! Every constructor returns a [`Polytope`] whose vertices are in the `w == 0` hyperplane and
//! whose edges are derived by the standard minimum-distance rule.

use super::{Family, Polytope};
use crate::geometry::Vec4;

const PHI: f64 = std::f64::consts::GOLDEN_RATIO;
const SQRT2: f64 = std::f64::consts::SQRT_2;

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

/// Generate all distinct sign-flipped permutations of `base`, deduplicated.
fn orbit3(base: [f64; 3]) -> Vec<Vec4> {
    let mut out: Vec<Vec4> = Vec::new();
    let perms: [[usize; 3]; 6] = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for p in perms {
        for sx in [-1.0_f64, 1.0] {
            for sy in [-1.0_f64, 1.0] {
                for sz in [-1.0_f64, 1.0] {
                    let v = Vec4::new(base[p[0]] * sx, base[p[1]] * sy, base[p[2]] * sz, 0.0);
                    if !out.iter().any(|w| same(w, &v)) {
                        out.push(v);
                    }
                }
            }
        }
    }
    out
}

fn same(a: &Vec4, b: &Vec4) -> bool {
    (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9 && (a.z - b.z).abs() < 1e-9
}

/// Points at fraction `t` from each endpoint along every edge of `parent`.
fn edge_points(parent: &Polytope, t: f64) -> Vec<Vec4> {
    let mut out = Vec::new();
    for &(a, b) in &parent.edges {
        let u = parent.vertices[a];
        let v = parent.vertices[b];
        let p1 = Vec4::new(
            u.x + t * (v.x - u.x),
            u.y + t * (v.y - u.y),
            u.z + t * (v.z - u.z),
            0.0,
        );
        let p2 = Vec4::new(
            v.x + t * (u.x - v.x),
            v.y + t * (u.y - v.y),
            v.z + t * (u.z - v.z),
            0.0,
        );
        if !out.iter().any(|w| same(w, &p1)) {
            out.push(p1);
        }
        if !out.iter().any(|w| same(w, &p2)) {
            out.push(p2);
        }
    }
    out
}

// ---- 3D face-finding (needed for the two "hard" solids) ----

type V3 = [f64; 3];

fn v3(v: &Vec4) -> V3 {
    [v.x, v.y, v.z]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}
fn normalize(a: V3) -> V3 {
    let n = norm(a);
    [a[0] / n, a[1] / n, a[2] / n]
}

/// Find the faces (vertex-index cycles) of a convex polyhedron centered at the origin.
fn faces_of(verts: &[Vec4], edges: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let n = verts.len();
    let mut adj: Vec<Vec<usize>> = vec![vec![]; n];
    for &(a, b) in edges {
        adj[a].push(b);
        adj[b].push(a);
    }
    // Order each vertex's neighbors by angle around its outward normal.
    let mut order: Vec<Vec<usize>> = vec![vec![]; n];
    for v in 0..n {
        let nv = normalize(v3(&verts[v]));
        let refv = if nv[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let b = normalize(cross(nv, refv));
        let c = cross(nv, b);
        let mut nbrs: Vec<(f64, usize)> = adj[v]
            .iter()
            .map(|&u| {
                let d = normalize([
                    verts[u].x - verts[v].x,
                    verts[u].y - verts[v].y,
                    verts[u].z - verts[v].z,
                ]);
                (dot(d, c).atan2(dot(d, b)), u)
            })
            .collect();
        nbrs.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
        order[v] = nbrs.into_iter().map(|(_, u)| u).collect();
    }

    let mut faces: Vec<Vec<usize>> = Vec::new();
    let mut seen: Vec<Vec<usize>> = Vec::new();
    for &(a, b) in edges {
        let mut face = vec![a, b];
        let (mut prev, mut cur) = (a, b);
        loop {
            let ord = &order[cur];
            let pos = ord.iter().position(|&x| x == prev).unwrap();
            let next = ord[(pos + 1) % ord.len()];
            if next == a {
                break;
            }
            face.push(next);
            (prev, cur) = (cur, next);
        }
        let mut key = face.clone();
        key.sort_unstable();
        if !seen.contains(&key) {
            seen.push(key);
            faces.push(face);
        }
    }
    faces
}

/// Compute face centers for a polytope.
fn face_centers(parent: &Polytope) -> Vec<V3> {
    let faces = faces_of(&parent.vertices, &parent.edges);
    faces
        .iter()
        .map(|f| {
            let s: V3 = f.iter().fold([0.0; 3], |acc, &i| {
                [
                    acc[0] + parent.vertices[i].x,
                    acc[1] + parent.vertices[i].y,
                    acc[2] + parent.vertices[i].z,
                ]
            });
            let n = f.len() as f64;
            [s[0] / n, s[1] / n, s[2] / n]
        })
        .collect()
}

/// Minimum distance between any two face centers.
fn min_face_center_distance(centers: &[V3]) -> f64 {
    let mut min_d = f64::INFINITY;
    for i in 0..centers.len() {
        for j in (i + 1)..centers.len() {
            let d = norm([
                centers[i][0] - centers[j][0],
                centers[i][1] - centers[j][1],
                centers[i][2] - centers[j][2],
            ]);
            min_d = min_d.min(d);
        }
    }
    min_d
}

/// Edge length of a polytope (minimum pairwise vertex distance).
fn edge_length(parent: &Polytope) -> f64 {
    let mut min_d = f64::INFINITY;
    for &(a, b) in &parent.edges {
        let dx = parent.vertices[a].x - parent.vertices[b].x;
        let dy = parent.vertices[a].y - parent.vertices[b].y;
        let dz = parent.vertices[a].z - parent.vertices[b].z;
        let d = (dx * dx + dy * dy + dz * dz).sqrt();
        min_d = min_d.min(d);
    }
    min_d
}

// ---------------------------------------------------------------------------
// The 13 Archimedean solid constructors
// ---------------------------------------------------------------------------

/// Truncated tetrahedron: 12 vertices, 18 edges, degree 3.
/// Permutations of (±3, ±1, ±1) with an even number of minus signs.
pub fn truncated_tetrahedron() -> Polytope {
    let mut v = Vec::new();
    for base in [[3.0_f64, 1.0, 1.0], [1.0, 3.0, 1.0], [1.0, 1.0, 3.0]] {
        for sx in [-1.0_f64, 1.0] {
            for sy in [-1.0_f64, 1.0] {
                for sz in [-1.0_f64, 1.0] {
                    let minus = (sx < 0.0) as usize + (sy < 0.0) as usize + (sz < 0.0) as usize;
                    if minus.is_multiple_of(2) {
                        let p = Vec4::new(base[0] * sx, base[1] * sy, base[2] * sz, 0.0);
                        if !v.iter().any(|w| same(w, &p)) {
                            v.push(p);
                        }
                    }
                }
            }
        }
    }
    Polytope::new_with_family("truncated tetrahedron", Family::Archimedean, v)
}

/// Cuboctahedron: 12 vertices, 24 edges, degree 4.
/// Permutations of (±1, ±1, 0).
pub fn cuboctahedron() -> Polytope {
    Polytope::new_with_family(
        "cuboctahedron",
        Family::Archimedean,
        orbit3([1.0, 1.0, 0.0]),
    )
}

/// Truncated cube: 24 vertices, 36 edges, degree 3.
/// Permutations of (±1, ±1, ±(√2−1)).
pub fn truncated_cube() -> Polytope {
    Polytope::new_with_family(
        "truncated cube",
        Family::Archimedean,
        orbit3([1.0, 1.0, SQRT2 - 1.0]),
    )
}

/// Truncated octahedron: 24 vertices, 36 edges, degree 3.
/// Permutations of (0, ±1, ±2).
pub fn truncated_octahedron() -> Polytope {
    Polytope::new_with_family(
        "truncated octahedron",
        Family::Archimedean,
        orbit3([0.0, 1.0, 2.0]),
    )
}

/// Rhombicuboctahedron (small rhombicuboctahedron): 24 vertices, 48 edges, degree 4.
/// Permutations of (±1, ±1, ±(1+√2)).
pub fn rhombicuboctahedron() -> Polytope {
    Polytope::new_with_family(
        "rhombicuboctahedron",
        Family::Archimedean,
        orbit3([1.0, 1.0, 1.0 + SQRT2]),
    )
}

/// Truncated cuboctahedron (great rhombicuboctahedron): 48 vertices, 72 edges, degree 3.
/// Permutations of (±1, ±(1+√2), ±(1+2√2)).
pub fn truncated_cuboctahedron() -> Polytope {
    Polytope::new_with_family(
        "truncated cuboctahedron",
        Family::Archimedean,
        orbit3([1.0, 1.0 + SQRT2, 1.0 + 2.0 * SQRT2]),
    )
}

/// Icosidodecahedron: 30 vertices, 60 edges, degree 4.
/// Rectification of the dodecahedron (edge midpoints).
pub fn icosidodecahedron() -> Polytope {
    let dodec = Polytope::dodecahedron();
    Polytope::new_with_family(
        "icosidodecahedron",
        Family::Archimedean,
        edge_points(&dodec, 0.5),
    )
}

/// Truncated dodecahedron: 60 vertices, 90 edges, degree 3.
/// Truncation of the dodecahedron at t = 1/(2+φ).
pub fn truncated_dodecahedron() -> Polytope {
    let dodec = Polytope::dodecahedron();
    Polytope::new_with_family(
        "truncated dodecahedron",
        Family::Archimedean,
        edge_points(&dodec, 1.0 / (2.0 + PHI)),
    )
}

/// Truncated icosahedron: 60 vertices, 90 edges, degree 3.
/// Truncation of the icosahedron at t = 1/3.
pub fn truncated_icosahedron() -> Polytope {
    let ico = Polytope::icosahedron();
    Polytope::new_with_family(
        "truncated icosahedron",
        Family::Archimedean,
        edge_points(&ico, 1.0 / 3.0),
    )
}

/// Rhombicosidodecahedron: 60 vertices, 120 edges, degree 4.
/// Cantellation of the dodecahedron: for each (vertex v, face f) incidence, place a point at
/// P = (1−s)·v + s·C_f where s = L/(L+d) (L = edge length, d = min face-center distance).
pub fn rhombicosidodecahedron() -> Polytope {
    let dodec = Polytope::dodecahedron();
    let centers = face_centers(&dodec);
    let edge_len = edge_length(&dodec);
    let d = min_face_center_distance(&centers);
    let s = edge_len / (edge_len + d);

    let faces = faces_of(&dodec.vertices, &dodec.edges);
    let mut out = Vec::new();
    for (fi, f) in faces.iter().enumerate() {
        let c = centers[fi];
        for &vi in f {
            let v = dodec.vertices[vi];
            let p = Vec4::new(
                (1.0 - s) * v.x + s * c[0],
                (1.0 - s) * v.y + s * c[1],
                (1.0 - s) * v.z + s * c[2],
                0.0,
            );
            if !out.iter().any(|w| same(w, &p)) {
                out.push(p);
            }
        }
    }
    Polytope::new_with_family("rhombicosidodecahedron", Family::Archimedean, out)
}

/// Truncated icosidodecahedron: 120 vertices, 180 edges, degree 3.
/// Omnitruncation of the dodecahedron: for each (vertex v, edge (v,w) in face f) incidence,
/// place a point at P = v + α·(w−v) + β·(C_f−v) where
/// α = 1/(2+φ+Lφ/d), β = α·L·φ/d.
pub fn truncated_icosidodecahedron() -> Polytope {
    let dodec = Polytope::dodecahedron();
    let centers = face_centers(&dodec);
    let edge_len = edge_length(&dodec);
    let d = min_face_center_distance(&centers);
    let ratio = edge_len * PHI / d;
    let alpha = 1.0 / (2.0 + PHI + ratio);
    let beta = alpha * ratio;

    let faces = faces_of(&dodec.vertices, &dodec.edges);
    let mut out = Vec::new();
    for (fi, f) in faces.iter().enumerate() {
        let c = centers[fi];
        for k in 0..f.len() {
            let vi = f[k];
            let wi = f[(k + 1) % f.len()];
            let v = dodec.vertices[vi];
            let w = dodec.vertices[wi];
            // Point near v on edge (v,w) in face f:
            let p1 = Vec4::new(
                v.x + alpha * (w.x - v.x) + beta * (c[0] - v.x),
                v.y + alpha * (w.y - v.y) + beta * (c[1] - v.y),
                v.z + alpha * (w.z - v.z) + beta * (c[2] - v.z),
                0.0,
            );
            // Point near w on edge (v,w) in face f:
            let p2 = Vec4::new(
                w.x + alpha * (v.x - w.x) + beta * (c[0] - w.x),
                w.y + alpha * (v.y - w.y) + beta * (c[1] - w.y),
                w.z + alpha * (v.z - w.z) + beta * (c[2] - w.z),
                0.0,
            );
            if !out.iter().any(|x| same(x, &p1)) {
                out.push(p1);
            }
            if !out.iter().any(|x| same(x, &p2)) {
                out.push(p2);
            }
        }
    }
    Polytope::new_with_family("truncated icosidodecahedron", Family::Archimedean, out)
}

/// Pentagonal prism: 10 vertices, 15 edges, degree 3.
pub fn pentagonal_prism() -> Polytope {
    let r = 1.0_f64;
    let h = 2.0 * (std::f64::consts::PI / 5.0).sin(); // = side length of unit-circumradius pentagon
    let mut v = Vec::new();
    for k in 0..5 {
        let a = 2.0 * std::f64::consts::PI * k as f64 / 5.0;
        v.push(Vec4::new(r * a.cos(), r * a.sin(), h / 2.0, 0.0));
        v.push(Vec4::new(r * a.cos(), r * a.sin(), -h / 2.0, 0.0));
    }
    Polytope::new_with_family("pentagonal prism", Family::Archimedean, v)
}

/// Pentagonal antiprism: 10 vertices, 20 edges, degree 4.
pub fn pentagonal_antiprism() -> Polytope {
    let r = 1.0_f64;
    let h = r; // height for unit-edge antiprism
    let mut v = Vec::new();
    for k in 0..5 {
        let a = 2.0 * std::f64::consts::PI * k as f64 / 5.0;
        v.push(Vec4::new(r * a.cos(), r * a.sin(), h / 2.0, 0.0));
        let b = a + std::f64::consts::PI / 5.0; // rotate top ring by 36°
        v.push(Vec4::new(r * b.cos(), r * b.sin(), -h / 2.0, 0.0));
    }
    Polytope::new_with_family("pentagonal antiprism", Family::Archimedean, v)
}

/// Triangular prism: 6 vertices, 9 edges, degree 3.
pub fn triangular_prism() -> Polytope {
    let r = 1.0_f64;
    let h = 2.0 * (std::f64::consts::PI / 3.0).sin(); // = √3, side length of unit-circumradius triangle
    let mut v = Vec::new();
    for k in 0..3 {
        let a = 2.0 * std::f64::consts::PI * k as f64 / 3.0;
        v.push(Vec4::new(r * a.cos(), r * a.sin(), h / 2.0, 0.0));
        v.push(Vec4::new(r * a.cos(), r * a.sin(), -h / 2.0, 0.0));
    }
    Polytope::new_with_family("triangular prism", Family::Archimedean, v)
}

/// Square antiprism: 8 vertices, 16 edges, degree 4.
pub fn square_antiprism() -> Polytope {
    let r = 1.0_f64;
    let h = 2.0_f64.sqrt().sqrt(); // = 2^(1/4), height for unit-circumradius regular square antiprism
    let mut v = Vec::new();
    for k in 0..4 {
        let a = 2.0 * std::f64::consts::PI * k as f64 / 4.0;
        v.push(Vec4::new(r * a.cos(), r * a.sin(), h / 2.0, 0.0));
        let b = a + std::f64::consts::PI / 4.0; // rotate bottom ring by 45°
        v.push(Vec4::new(r * b.cos(), r * b.sin(), -h / 2.0, 0.0));
    }
    Polytope::new_with_family("square antiprism", Family::Archimedean, v)
}

/// Hexagonal prism: 12 vertices, 18 edges, degree 3.
pub fn hexagonal_prism() -> Polytope {
    let r = 1.0_f64;
    let h = 2.0 * (std::f64::consts::PI / 6.0).sin(); // = 1, side length of unit-circumradius hexagon
    let mut v = Vec::new();
    for k in 0..6 {
        let a = 2.0 * std::f64::consts::PI * k as f64 / 6.0;
        v.push(Vec4::new(r * a.cos(), r * a.sin(), h / 2.0, 0.0));
        v.push(Vec4::new(r * a.cos(), r * a.sin(), -h / 2.0, 0.0));
    }
    Polytope::new_with_family("hexagonal prism", Family::Archimedean, v)
}

/// Hexagonal antiprism: 12 vertices, 24 edges, degree 4.
pub fn hexagonal_antiprism() -> Polytope {
    let r = 1.0_f64;
    let h = (3.0_f64.sqrt() - 1.0).sqrt(); // = √(√3−1), height for unit-circumradius regular hexagonal antiprism
    let mut v = Vec::new();
    for k in 0..6 {
        let a = 2.0 * std::f64::consts::PI * k as f64 / 6.0;
        v.push(Vec4::new(r * a.cos(), r * a.sin(), h / 2.0, 0.0));
        let b = a + std::f64::consts::PI / 6.0; // rotate bottom ring by 30°
        v.push(Vec4::new(r * b.cos(), r * b.sin(), -h / 2.0, 0.0));
    }
    Polytope::new_with_family("hexagonal antiprism", Family::Archimedean, v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, p: &Polytope, exp_v: usize, exp_e: usize, exp_deg: usize) {
        assert_eq!(p.vertices.len(), exp_v, "{} vertex count", name);
        assert_eq!(p.edges.len(), exp_e, "{} edge count", name);
        // Verify uniform degree.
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
    fn all_archimedean_solid_counts() {
        check("truncated tetrahedron", &truncated_tetrahedron(), 12, 18, 3);
        check("cuboctahedron", &cuboctahedron(), 12, 24, 4);
        check("truncated cube", &truncated_cube(), 24, 36, 3);
        check("truncated octahedron", &truncated_octahedron(), 24, 36, 3);
        check("rhombicuboctahedron", &rhombicuboctahedron(), 24, 48, 4);
        check(
            "truncated cuboctahedron",
            &truncated_cuboctahedron(),
            48,
            72,
            3,
        );
        check("icosidodecahedron", &icosidodecahedron(), 30, 60, 4);
        check(
            "truncated dodecahedron",
            &truncated_dodecahedron(),
            60,
            90,
            3,
        );
        check("truncated icosahedron", &truncated_icosahedron(), 60, 90, 3);
        check(
            "rhombicosidodecahedron",
            &rhombicosidodecahedron(),
            60,
            120,
            4,
        );
        check(
            "truncated icosidodecahedron",
            &truncated_icosidodecahedron(),
            120,
            180,
            3,
        );
        check("pentagonal prism", &pentagonal_prism(), 10, 15, 3);
        check("pentagonal antiprism", &pentagonal_antiprism(), 10, 20, 4);
        check("triangular prism", &triangular_prism(), 6, 9, 3);
        check("square antiprism", &square_antiprism(), 8, 16, 4);
        check("hexagonal prism", &hexagonal_prism(), 12, 18, 3);
        check("hexagonal antiprism", &hexagonal_antiprism(), 12, 24, 4);
    }

    #[test]
    fn all_are_3d() {
        let solids = [
            truncated_tetrahedron(),
            cuboctahedron(),
            truncated_cube(),
            truncated_octahedron(),
            rhombicuboctahedron(),
            truncated_cuboctahedron(),
            icosidodecahedron(),
            truncated_dodecahedron(),
            truncated_icosahedron(),
            rhombicosidodecahedron(),
            truncated_icosidodecahedron(),
            pentagonal_prism(),
            pentagonal_antiprism(),
            triangular_prism(),
            square_antiprism(),
            hexagonal_prism(),
            hexagonal_antiprism(),
        ];
        for p in &solids {
            assert!(p.is_3d(), "{} should be 3D", p.name);
        }
    }
}
