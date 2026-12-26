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
            let strength = match v[9] {
                -0.13 => 0.64,
                -0.11 | -0.22 => 0.42 + 0.48 * smooth.dot(face).max(0.).powi(6),
                _ => 0.87,
            };
            let normal = face.lerp(smooth, strength).normalize_or_zero();
            let color = Vec3::from_slice(&v[6..]).lerp(c / w, 0.84);
            v[3..6].copy_from_slice(&normal.to_array());
            v[6..9].copy_from_slice(&color.to_array());
        }
    }
}

// Split each long edge independently. The new point depends only on the
// two endpoints, so neighbouring triangles and separate strips meet.
type Vertex = [f32; 14];
fn midpoint(a: Vertex, b: Vertex, mountain: bool) -> Vertex {
    let mut v: Vertex = std::array::from_fn(|i| (a[i] + b[i]) * 0.5);
    if matches!(v[9], -0.26 | -0.27) {
        return v;
    }
    let p = Vec3::from_slice(&v);
    let d = Vec3::from_slice(&a).distance(Vec3::from_slice(&b));
    let scale = if mountain { 5. } else { 1. };
    let q = p / scale;
    let phase = q.x * 0.42 + q.z * 0.63;
    let shift = vec3(
        (q.y * 0.82 + phase).sin() + 0.48 * (q.z * 1.8 - q.y * 0.65).cos(),
        (q.x * 0.95 - q.z * 0.51).cos() + 0.54 * (phase * 2.51).sin(),
        (q.y * 0.72 - phase).sin() + 0.46 * (q.x * 1.23 + q.y).cos(),
    );
    let amp = (d * 0.058).min(0.63 * scale);
    let p = p + shift * amp;
    v[..3].copy_from_slice(&p.to_array());
    v
}

pub fn fracture(mesh: &mut Vec<f32>, horizon: usize, glacier: bool) {
    let mut out = Vec::with_capacity(mesh.len() * 2);
    let mut bend = false;
    for (i, tri) in mesh.chunks_exact(42).enumerate() {
        // Leave the collision triangles of the banks and boulders intact.
        if !matches!(tri[9], -0.1 | -0.13 | -0.26 | -0.27) {
            out.extend_from_slice(tri);
            continue;
        }
        bend |= matches!(tri[9], -0.26 | -0.27);
        let mountain = i * 42 >= horizon;
        let t: &[Vertex] = bytemuck::cast_slice(tri);
        let p = [0, 1, 2].map(|j| Vec3::from_slice(&t[j]));
        if p[0] == p[2] || p[1] == p[2] || p[0] == p[1] {
            continue;
        }
        let limit = if tri[9] == -0.26 {
            3.8
        } else if tri[9] == -0.27 {
            8.
        } else if mountain {
            58.
        } else if glacier && tri[9] == -0.13 {
            28.
        } else {
            6.
        };
        let edges = [0, 1, 2].map(|j| {
            let (a, b) = (p[j], p[(j + 1) % 3]);
            let mut threshold = limit;
            if matches!(tri[9], -0.26 | -0.27) {
                // Identical edge splits on a 96 m cache boundary at either LOD.
                let block = ((-a.z / 96.).round()) * 96.;
                if (a.z + block).abs() < 0.76 && (b.z + block).abs() < 0.76 {
                    threshold = 3.8;
                }
                if a.y.min(b.y) > 81. {
                    threshold = 32.;
                }
            }
            a.distance_squared(b) > threshold * threshold
        });
        let count = edges.iter().filter(|&&b| b).count();
        if count == 0 {
            out.extend_from_slice(tri);
            continue;
        }
        let start = match count {
            1 => edges.iter().position(|&v| v).unwrap(),
            2 => (edges.iter().position(|&v| !v).unwrap() + 1) % 3,
            _ => 0,
        };
        let [a, b, c] = [0, 1, 2].map(|j| t[(start + j) % 3]);
        let mut emit =
            |vertices: [Vertex; 3]| out.extend_from_slice(bytemuck::cast_slice(&vertices));
        let ab = midpoint(a, b, mountain);
        if count == 1 {
            emit([a, ab, c]);
            emit([ab, b, c]);
            continue;
        }
        let bc = midpoint(b, c, mountain);
        emit([ab, b, bc]);
        if count == 2 {
            emit([a, ab, bc]);
            emit([a, bc, c]);
        } else {
            let ca = midpoint(c, a, mountain);
            emit([a, ab, ca]);
            emit([ab, bc, ca]);
            emit([ca, bc, c]);
        }
    }
    if bend {
        for v in out
            .chunks_exact_mut(14)
            .filter(|v| matches!(v[9], -0.26 | -0.27))
        {
            crate::vector::bend::displace(v);
        }
    }
    *mesh = out;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn corner(p: Vec3) -> Vertex {
        let mut v = [0.; 14];
        v[..3].copy_from_slice(&p.to_array());
        v[5] = 1.;
        v[9] = -0.1;
        v
    }
    #[test]
    fn adjacent_strips_share_displaced_edges_with_opposite_winding() {
        let a = corner(vec3(17., 10., -96.));
        let b = corner(vec3(17., 26., -96.));
        let m = midpoint(a, b, false);
        for points in [
            [a, b, corner(vec3(17., 16., -84.))],
            [b, a, corner(vec3(17., 10., -98.))],
        ] {
            let mut mesh = bytemuck::cast_slice(&points).to_vec();
            fracture(&mut mesh, 42, false);
            assert!(mesh.chunks_exact(14).any(|v| v == m));
        }
    }
    #[test]
    fn shading_preserves_ground_collision_and_skips_water() {
        for material in [-0.16, -0.23, -1.] {
            let mut tri = [
                corner(Vec3::ZERO),
                corner(Vec3::X * 20.),
                corner(Vec3::Z * 20.),
            ];
            for v in &mut tri {
                v[9] = material;
            }
            let mut mesh = bytemuck::cast_slice(&tri).to_vec();
            shade(&mut mesh);
            fracture(&mut mesh, 42, false);
            assert_eq!(mesh.len(), 42);
            for (original, v) in tri.iter().zip(mesh.chunks_exact(14)) {
                assert_eq!(original[..3], v[..3]);
                if material == -1. {
                    assert_eq!(original, v);
                }
            }
        }
    }
}
