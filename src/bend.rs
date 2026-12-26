// Opt-in Redrock slice. One half-float RGBA texel per 2 m lattice vertex.
// Coordinates are in metres. The final 4 m join the next legacy station.
use super::{column, sample};
use crate::{ground::Shore, render::Gfx};
use glam::*;
use std::sync::LazyLock;

pub const START: usize = 384;
const END: usize = 896;
const JOIN: usize = 900;
const HALF: usize = 576;
const WIDTH: usize = 2 * HALF + 1;
const WATER: usize = 12;
const TOE: usize = 44;
const CREST: usize = 116;
static ENABLE: LazyLock<bool> = LazyLock::new(|| std::env::var_os("CANYON_BEND").is_some());
pub fn active(s: i32) -> bool {
    (START as i32..JOIN as i32).contains(&s) && *ENABLE
}

static MAP: LazyLock<Vec<Vec4>> = LazyLock::new(|| {
    let bytes = include_bytes!("../assets/bend.rgba16f");
    assert_eq!(bytes.len(), WIDTH * 257 * 8);
    bytes
        .chunks_exact(8)
        .enumerate()
        .map(|(i, b)| {
            let read = |j: usize| half::f16::from_le_bytes([b[j], b[j + 1]]).to_f32();
            let base = vec3(
                2. * ((i % WIDTH) as f32 - HALF as f32),
                0.,
                -((START + 2 * (i / WIDTH)) as f32),
            );
            (base + vec3(read(0), read(2), read(4))).extend(read(6))
        })
        .collect()
});
fn index(j: usize) -> usize {
    if j <= CREST {
        j
    } else {
        CREST + ((j - CREST) * (HALF - CREST) + 12) / 24
    }
}
const LAST: usize = CREST + 24;
fn at(s: usize, side: f32, j: usize) -> Vec4 {
    let x = index(j);
    let off = if side < 0. { HALF - x } else { HALF + x };
    let a = MAP[((s.min(END) - START) / 2) * WIDTH + off];
    if s > START && s <= END {
        return a;
    }
    // Match the old edge exactly, including its higher position precision.
    let (first, len, old, count) = match j {
        0..=WATER => (0, WATER, 0, 1),
        13..=TOE => (WATER, TOE - WATER, 1, 29),
        45..=CREST => (TOE, CREST - TOE, 30, 36),
        _ => (CREST, 24, 66, 24),
    };
    let cuts = |k: usize| ((k * len) as f32 / count as f32).round_ties_even() as usize;
    let k = ((j - first) * count / len).min(count - 1);
    let t = (j - first - cuts(k)) as f32 / (cuts(k + 1) - cuts(k)) as f32;
    let row = column((s.max(START) / 6) as i32);
    let p = sample(side, row, old + k).lerp(sample(side, row, old + k + 1), t);
    let pos = if s == 898 {
        a.lerp(at(JOIN, side, j), 0.5)
    } else {
        p
    };
    pos.truncate().extend(a.w)
}
fn quad(s: usize, side: f32, j: usize) -> [Vec3; 4] {
    [(s, j), (s + 2, j), (s + 2, j + 1), (s, j + 1)].map(|(x, y)| at(x, side, y).truncate())
}
pub fn bank(shore: &mut (impl Shore + ?Sized), s: usize) {
    for row in (s..s + 6).step_by(2) {
        for side in [-1., 1.] {
            for j in WATER..TOE {
                shore.ground_face(quad(row, side, j), Vec3::ZERO, -0.23, 0.);
            }
        }
    }
}
pub fn surface(s: f32, y: f32, side: f32) -> Option<(f32, Vec3)> {
    let row = (s.round() as usize) & !1;
    let q = vec2(y, -s);
    for x in [row - 2, row] {
        if !(START..JOIN).contains(&x) {
            continue;
        }
        for j in TOE..CREST {
            let [a, b, c, d] = quad(x, side, j);
            if y < a.y.min(b.y) || y > c.y.max(d.y) {
                continue;
            }
            for (u, v) in [(b - a, c - a), (c - a, d - a)] {
                let uv = Mat2::from_cols(u.yz(), v.yz()).inverse() * (q - a.yz());
                if uv.min_element() >= -1e-5 && uv.element_sum() <= 1.00001 {
                    let n = u.cross(v).normalize();
                    return Some((a.x + u.x * uv.x + v.x * uv.y, -side * n.x.signum() * n));
                }
            }
        }
    }
    None
}
type Vertex = [f32; 14];
fn vertex(s: usize, side: f32, j: usize, lod: i32) -> Vertex {
    let v = at(s, side, j);
    let du = at(s, side, (j + 1).min(LAST)) - at(s, side, j.saturating_sub(1));
    let dv = at((s + 2).min(JOIN), side, j) - at((s - 2).max(START), side, j);
    let n = du.truncate().cross(dv.truncate()).normalize_or_zero() * side;
    // Expand the categorical alpha into a one-hot basis before interpolation.
    let w = [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z][v.w as usize];
    [
        v.x,
        v.y,
        v.z,
        n.x,
        n.y,
        n.z,
        v.x,
        v.y,
        v.z,
        if lod == 0 { -0.26 } else { -0.27 },
        0.,
        w.x,
        w.y,
        w.z,
    ]
}
pub fn draw(g: &mut Gfx, start: usize, side: f32, lod: i32) {
    let stride = match lod {
        0 => 2,
        40 => 4,
        _ => 6,
    };
    let row = |s| {
        (0..=LAST)
            .map(|j| vertex(s, side, j, lod))
            .collect::<Vec<_>>()
    };
    let mut a = row(start);
    let water = |s| [-1., 1.].map(|d| at(s, d, WATER).truncate());
    for s in (start..start + 12).step_by(stride) {
        let b = row(s + stride);
        if side < 0. {
            g.water(0, water(s), water(s + stride));
        }
        // The water plane hides the submerged bed. Keep the full bed in the map.
        for j in WATER..LAST {
            let pair = [a[j], b[j], b[j + 1], a[j], b[j + 1], a[j + 1]];
            g.mesh.extend_from_slice(bytemuck::cast_slice(&pair));
        }
        a = b;
    }
}

// The extra relief is cosmetic. Reuse pre-displacement positions for the
// grain and the shadow pass, and pin the waterline and two end joins.
pub(crate) fn displace(v: &mut [f32]) {
    let p = Vec3::from_slice(&v[6..]);
    let fade = (((-p.z - START as f32).min(JOIN as f32 + p.z)) / 6.).clamp(0., 1.)
        * (p.y / 1.5).clamp(0., 1.);
    if fade == 0. {
        return;
    }
    let n = Vec3::from_slice(&v[3..]).normalize_or_zero();
    let tile = include_bytes!("../assets/bend-height.r8");
    let height = |uv: Vec2| {
        let t = uv * (128. / 24.) - 0.5;
        let x = t.floor().as_ivec2();
        let f = t - x.as_vec2();
        let row = |j: i32| {
            let sample =
                |i: i32| tile[(((x.y + j) & 127) * 128 + ((x.x + i) & 127)) as usize] as f32;
            sample(0) + (sample(1) - sample(0)) * f.x
        };
        (row(0) * (1. - f.y) + row(1) * f.y) / 255.
    };
    let a = n * n;
    let y = p.y + 0.45 * (0.087 * p.z + 0.06 * p.x).sin() + 0.03 * p.z;
    let h = vec3(height(vec2(p.z, -y)), height(p.xz()), height(vec2(p.x, -y))).dot(a);
    let w = Vec3::from_slice(&v[11..]);
    let amplitude = 0.22 + w.dot(vec3(-0.18, -0.10, 0.08));
    let pos = p + n * ((h - 0.56) * 3.).clamp(-1., 1.) * amplitude * fade;
    v[..3].copy_from_slice(&pos.to_array());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn half_float_grid_and_contact_surface_agree() {
        for side in [-1., 1.] {
            for s in (START..JOIN).step_by(2) {
                assert_eq!(at(s, side, WATER).y, 0.);
                for j in TOE..CREST {
                    let [a, b, c, d] = quad(s, side, j);
                    for (u, v) in [(b, c), (c, d)] {
                        let p = (a + u + v) / 3.;
                        let (x, n) = surface(-p.z, p.y, side).unwrap();
                        assert!(
                            (x - p.x).abs() < 0.003 && n.x * side < 0.,
                            "{side} {s} {j} {p} {x}"
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn shared_lod_corners_have_identical_relief() {
        for s in (START..JOIN).step_by(96) {
            for j in WATER..=LAST {
                let mut a = vertex(s, 1., j, 0);
                let mut b = vertex(s, 1., j, 40);
                displace(&mut a);
                displace(&mut b);
                assert_eq!(a[..9], b[..9]);
            }
        }
    }
}
