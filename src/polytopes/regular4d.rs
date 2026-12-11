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

    /// 600-cell: 120 vertices, 720 edges.
    ///
    /// Unit-radius coordinates (Wikipedia): the 8 vertices of a 16-cell, the 16 vertices of a
    /// tesseract, plus 96 "snub 24-cell" vertices given by the even permutations of
    /// `(±½φ, ±½, ±½/φ, 0)`. `Polytope::new` rescales every polytope to a common circumradius for
    /// consistent on-screen size.
    pub fn cell_600() -> Self {
        let phi = (1.0 + 5.0_f64.sqrt()) / 2.0;
        let inv_phi = 1.0 / phi;
        let mut v = Vec::with_capacity(120);
        // 8 vertices: permutations of (0, 0, 0, ±1) — the 16-cell.
        v.extend(orbit([0.0, 0.0, 0.0, 1.0], false));
        // 16 vertices: (±½, ±½, ±½, ±½) — the tesseract.
        v.extend(orbit([0.5, 0.5, 0.5, 0.5], false));
        // 96 vertices: even permutations of (±½φ, ±½, ±½/φ, 0).
        v.extend(orbit([0.5 * phi, 0.5, 0.5 * inv_phi, 0.0], true));
        Self::new("600-cell", v)
    }

    /// 120-cell: 600 vertices, 1200 edges.
    ///
    /// √8-radius coordinates (Wikipedia), long radius `2√2`, edge length `3 − √5`. The 600
    /// vertices are the `{permutations}` / `[even permutations]` of seven signed base vectors.
    /// `Polytope::new` rescales every polytope to a common circumradius for consistent on-screen
    /// size.
    pub fn cell_120() -> Self {
        let phi = (1.0 + 5.0_f64.sqrt()) / 2.0;
        let inv_phi = 1.0 / phi;
        let sqrt5 = 5.0_f64.sqrt();
        let mut v = Vec::with_capacity(600);
        // 24 vertices: permutations of (0, 0, ±2, ±2).
        v.extend(orbit([0.0, 0.0, 2.0, 2.0], false));
        // 64 vertices: permutations of (±φ, ±φ, ±φ, ±φ⁻²).
        v.extend(orbit([phi, phi, phi, inv_phi * inv_phi], false));
        // 64 vertices: permutations of (±1, ±1, ±1, ±√5).
        v.extend(orbit([1.0, 1.0, 1.0, sqrt5], false));
        // 64 vertices: permutations of (±φ⁻¹, ±φ⁻¹, ±φ⁻¹, ±φ²).
        v.extend(orbit([inv_phi, inv_phi, inv_phi, phi * phi], false));
        // 96 vertices: even permutations of (0, ±φ⁻¹, ±φ, ±√5).
        v.extend(orbit([0.0, inv_phi, phi, sqrt5], true));
        // 96 vertices: even permutations of (0, ±φ⁻², ±1, ±φ²).
        v.extend(orbit([0.0, inv_phi * inv_phi, 1.0, phi * phi], true));
        // 192 vertices: even permutations of (±φ⁻¹, ±1, ±φ, ±2).
        v.extend(orbit([inv_phi, 1.0, phi, 2.0], true));
        Self::new("120-cell", v)
    }
}

/// All 16 independent sign combinations for four coordinates (each entry is ±1).
fn signs4() -> Vec<[i32; 4]> {
    let mut out = Vec::with_capacity(16);
    for a in [-1_i32, 1] {
        for b in [-1_i32, 1] {
            for c in [-1_i32, 1] {
                for d in [-1_i32, 1] {
                    out.push([a, b, c, d]);
                }
            }
        }
    }
    out
}

/// All permutations of `[0, 1, 2, 3]`, or only the even-parity ones when `even_only` is set.
fn perms4(even_only: bool) -> Vec<[usize; 4]> {
    let mut a = [0usize, 1, 2, 3];
    let mut all: Vec<[usize; 4]> = Vec::new();
    heap_permute(&mut a, 4, &mut all);
    all.into_iter()
        .filter(|p| !even_only || is_even_perm(p))
        .collect()
}

/// Heap's algorithm: append every permutation of `a[..k]` to `out`.
fn heap_permute(a: &mut [usize], k: usize, out: &mut Vec<[usize; 4]>) {
    if k == 1 {
        out.push([a[0], a[1], a[2], a[3]]);
        return;
    }
    for i in 0..k {
        heap_permute(a, k - 1, out);
        if k.is_multiple_of(2) {
            a.swap(i, k - 1);
        } else {
            a.swap(0, k - 1);
        }
    }
}

/// True when the permutation has even parity (an even number of inversions).
fn is_even_perm(p: &[usize]) -> bool {
    let mut inv = 0;
    for i in 0..p.len() {
        for j in (i + 1)..p.len() {
            if p[i] > p[j] {
                inv += 1;
            }
        }
    }
    inv % 2 == 0
}

/// Build the full vertex orbit of `base`: every (optionally even-only) permutation of the
/// coordinate positions combined with every independent sign flip, duplicates removed. This is
/// how Wikipedia describes the 600-cell / 120-cell vertex sets ("permutations" and "even
/// permutations" of a signed base vector).
fn orbit(base: [f64; 4], even_only: bool) -> Vec<Vec4> {
    let mut out: Vec<Vec4> = Vec::new();
    for perm in perms4(even_only) {
        for s in signs4() {
            let v = Vec4::new(
                base[perm[0]] * s[0] as f64,
                base[perm[1]] * s[1] as f64,
                base[perm[2]] * s[2] as f64,
                base[perm[3]] * s[3] as f64,
            );
            if !out.iter().any(|w| same_vertex(w, &v)) {
                out.push(v);
            }
        }
    }
    out
}

/// Coordinate-wise equality with a tiny tolerance (guards against `-0.0` vs `0.0`).
fn same_vertex(a: &Vec4, b: &Vec4) -> bool {
    (a.x - b.x).abs() < 1e-9
        && (a.y - b.y).abs() < 1e-9
        && (a.z - b.z).abs() < 1e-9
        && (a.w - b.w).abs() < 1e-9
}
