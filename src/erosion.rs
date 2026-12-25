// Terrain arrives as unindexed triangles. Reconnect coincident corners for
// shading only. Never merge water, leaves, masonry or the underside of bridges
// with stone. Keep a fraction of the original normal for joint definition.
use glam::*;
use std::collections::HashMap;

fn rock(v: &[f32]) -> bool {
    (-0.25..0.).contains(&v[9])
}

fn aligned(a: Vec3, b: Vec3) -> Vec3 {
    if a.dot(b) < 0. {
        -b
    } else {
        b
    }
}

pub fn shade(mesh: &mut [f32]) {
    let mut sums = HashMap::new();
    let key = |v: &[f32]| [v[0].to_bits(), v[1].to_bits(), v[2].to_bits()];
    for tri in mesh.chunks_exact(42).filter(|v| rock(v)) {
        let p = Vec3::from_slice(tri);
        let q = Vec3::from_slice(&tri[14..]);
        let r = Vec3::from_slice(&tri[28..]);
        let normal = (q - p).cross(r - p).normalize_or_zero();
        if normal == Vec3::ZERO {
            continue;
        }
        for (v, (a, b, c)) in tri.chunks_exact(14).zip([(p, q, r), (q, r, p), (r, p, q)]) {
            // Angle weighting prevents a quad's diagonal getting double weight.
            let weight = (b - a).angle_between(c - a);
            let (n, color, w) = sums.entry(key(v)).or_insert((Vec3::ZERO, Vec3::ZERO, 0.));
            *n += aligned(*n, normal) * weight;
            *color += Vec3::from_slice(&v[6..]) * weight;
            *w += weight;
        }
    }
    for v in mesh.chunks_exact_mut(14).filter(|v| rock(v)) {
        if let Some(&(n, c, w)) = sums.get(&key(v)) {
            if w <= 0. {
                continue;
            }
            let face = Vec3::from_slice(&v[3..]);
            let smooth = aligned(face, n.normalize_or_zero());
            let strength = if v[9] == -0.13 { 0.64 } else { 0.87 };
            let normal = face.lerp(smooth, strength).normalize_or_zero();
            let color = Vec3::from_slice(&v[6..]).lerp(c / w, 0.84);
            v[3..6].copy_from_slice(&normal.to_array());
            v[6..9].copy_from_slice(&color.to_array());
        }
    }
}
