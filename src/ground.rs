use crate::{
    landscape::{banks, stone},
    render::Gfx,
    scene::{rand, rgb},
    sim::*,
};
use glam::*;
use std::cell::RefCell;

// Use the same triangles for the visible bank, bullets and swept aircraft
// probes. The river itself is the y=0 base plane.
pub trait Shore {
    fn ground_face(&mut self, pts: [Vec3; 4], c: Vec3, m: f32, e: f32);
    fn shore(&mut self, k: usize, j: i32, step: i32) {
        if crate::vector::active(k, j.div_euclid(2)) {
            crate::vector::bank_collision(self, j);
            return;
        }
        let a = banks(k, j);
        let b = banks(k, j + 1);
        for (index, side) in [-1., 1.].into_iter().enumerate() {
            let seed = j * 811 + index as i32 * 59;
            let beach = rgb([0x91572e, 0xadb5bc, 0x293a28, 0x25192b][k]);
            let shelf = |l: i32, p: Vec3, u: f32| {
                let t = l as f32 * 6.;
                let wall = point(k, t, side * (width(k, t) + 8.), 0.);
                let h =
                    (u * 4.).min(1.) * (0.26 + 0.46 * rand(l * 733 + index as i32)) + u * u * 1.35;
                p.lerp(wall, u) + Vec3::Y * h
            };
            let mut last = [a[index], b[index]];
            for u in [0.12, 0.52, 1.] {
                let next = [shelf(j, a[index], u), shelf(j + 1, b[index], u)];
                self.ground_face(
                    [last[0], last[1], next[1], next[0]],
                    beach * (0.58 + 0.42 * u),
                    -0.23,
                    0.,
                );
                last = next;
            }
            if step > 34 {
                continue;
            }
            let cluster = rand(seed);
            let count = if cluster > 0.75 { 5 } else { 2 };
            let s = j as f32 * 6.;
            let crest = point(k, s, side * (width(k, s) + 3.), -3.);
            let size = 6. + rand(seed + 61) * 9.;
            let rock = if k == 0 { rgb(0xad5730) } else { stone(k) };
            self.boulder(crest, size, rock * (0.51 + 0.33 * cluster), seed + 64);
            if (k == 0 || k == 2) && cluster > 0.66 {
                // Scatter groups out into the current, with low flat tops.
                for n in 0..4 {
                    let key = seed + 71 * n;
                    let r = 1.15 + rand(key + 3) * 2.14;
                    let p =
                        a[index] + vec3(-side * rand(key + 4) * 6., -0.38 * r, rand(key + 2) * 6.);
                    self.boulder(p, r, rock * 0.54, key);
                }
            }
            for n in 0..count {
                let key = seed + n * 37 + 6;
                let u = if n == 0 {
                    rand(key) * 0.32 - 0.075
                } else {
                    rand(key) * 0.85
                };
                let p = shelf(j, a[index], u).lerp(shelf(j + 1, b[index], u), rand(key + 1));
                let r = 0.4 + rand(key + 2).powi(2) * (1.24 + cluster * 3.01);

                self.boulder(
                    p - Vec3::Y * r * 0.21,
                    r,
                    rock * (0.35 + 0.56 * rand(key + 5)),
                    key,
                );
            }
        }
    }
    fn boulder(&mut self, p: Vec3, r: f32, c: Vec3, key: i32) {
        let h = r * (0.56 + rand(key + 11) * 0.54);
        let sides = if r > 3. { 9 } else { 5 };
        let mut last = [Vec3::ZERO; 9];
        for (l, (w, y)) in [(1., -0.32), (0.94, 0.5), (0.43, 0.91)]
            .into_iter()
            .enumerate()
        {
            let mut ring = [Vec3::ZERO; 9];
            for (j, vertex) in ring.iter_mut().enumerate().take(sides) {
                let seed = key + j as i32;
                let a = j as f32 * std::f32::consts::TAU / sides as f32 + rand(key) * 6.;
                let d = r * w * (0.79 + 0.38 * rand(seed) + 0.12 * rand(seed + l as i32 * 37));
                *vertex = p + vec3(
                    d * a.cos() + 0.26 * r * y,
                    h * (y + rand(seed + 81) * 0.18),
                    d * a.sin() * 0.82,
                )
            }
            if l > 0 {
                for j in 0..sides {
                    let b = (j + 1) % sides;
                    self.ground_face([last[j], last[b], ring[b], ring[j]], c, -0.16, 0.);
                }
            }
            last = ring;
        }
        for j in 1..sides - 1 {
            self.ground_face([last[0], last[j], last[j + 1], last[0]], c, -0.16, 0.);
        }
    }
}
impl Shore for Gfx {
    fn ground_face(&mut self, p: [Vec3; 4], c: Vec3, m: f32, e: f32) {
        self.face(p, c, m, e)
    }
}

struct Surface {
    min: Vec2,
    max: Vec2,
    a: Vec3,
    b: Vec3,
    c: Vec3,
    normal: Vec3,
}
struct Strip {
    key: Option<(usize, i32)>,
    faces: Vec<Surface>,
}
impl Shore for Strip {
    fn ground_face(&mut self, [a, b, c, d]: [Vec3; 4], _: Vec3, _: f32, _: f32) {
        for (b, c) in [(b, c), (c, d)] {
            let normal = (b - a).cross(c - a);
            if normal.y.abs() < 0.00001 {
                continue;
            }
            self.faces.push(Surface {
                min: a.min(b).min(c).xz(),
                max: a.max(b).max(c).xz(),
                a,
                b,
                c,
                normal: normal.normalize() * normal.y.signum(),
            });
        }
    }
}
// Direct mapped per-thread cache also works in headless physics tests.
thread_local! {
    static GROUND:RefCell<[Strip;96]>=RefCell::new(std::array::from_fn(|_|Strip{key:None,faces:vec![]}));
}
pub fn hit(k: usize, p: Vec3, r: f32) -> Option<Vec3> {
    if p.y - r > 16. {
        return None;
    }
    GROUND.with_borrow_mut(|cache| {
        let row = (-p.z / 6.).floor() as i32;
        let mut height = p.y - r;
        let mut hit = None;
        // The largest cliff-toe boulder extends less than 18 m in Z.
        for j in row - 3..=row + 3 {
            let slot = (j + 23 * k as i32).rem_euclid(cache.len() as i32) as usize;
            let strip = &mut cache[slot];
            if strip.key != Some((k, j)) {
                strip.faces.clear();
                strip.shore(k, j, 0);
                strip.key = Some((k, j));
            }
            for f in &strip.faces {
                let x = p.xz();
                if x.cmplt(f.min).any() || x.cmpgt(f.max).any() {
                    continue;
                }
                let v = x - f.a.xz();
                let b = (f.b - f.a).xz();
                let c = (f.c - f.a).xz();
                let det = b.perp_dot(c);
                let u = v.perp_dot(c) / det;
                let w = b.perp_dot(v) / det;
                if u < 0. || w < 0. || u + w > 1. {
                    continue;
                }
                let h = f.a.y + (f.b.y - f.a.y) * u + (f.c.y - f.a.y) * w;
                if h > height {
                    height = h;
                    hit = Some(f.normal);
                }
            }
        }
        hit
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn banks_stop_low_passes_but_leave_channel_open() {
        for k in 0..4 {
            let mut intersections = 0;
            for j in 0..24 {
                let shore = banks(k, j);
                let mid = shore[0].lerp(shore[1], 0.5);
                assert!(hit(k, mid + Vec3::Y * 3., 0.32).is_none());
                let t = j as f32 * 6.;
                let p = point(k, t, width(k, t) - 2., 0.41);
                if hit(k, p, 0.32).is_some() {
                    intersections += 1
                }
                assert!(hit(k, p + Vec3::Y * 18., 0.32).is_none());
            }
            assert!(intersections >= 22);
        }
    }
}
