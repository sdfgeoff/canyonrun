// Bake two cutout masks once, shared by all courses, views and shadow maps.
// Leaf colour encodes local exposure inside the crown.
use crate::{
    render::Gfx,
    scene::{rand, rgb},
    sim::*,
};
use glam::*;

pub const SIZE: i32 = 512;
pub fn atlas() -> Vec<u8> {
    let mut pixels = vec![0; (SIZE * SIZE * 8) as usize];
    let mut leaf = |p: Vec2, w: f32, h: f32, angle: f32, light: f32| {
        let axis = Vec2::from_angle(angle);
        let r = w.max(h).ceil() as i32;
        for y in (p.y as i32 - r).max(0)..=(p.y as i32 + r).min(SIZE - 1) {
            for x in (p.x as i32 - r).max(0)..=(p.x as i32 + r).min(2 * SIZE - 1) {
                let delta = vec2(x as f32, y as f32) - p;
                let u = delta.dot(axis) / w;
                let v = delta.perp_dot(axis) / h;
                if u * u + v.abs() > 1. {
                    continue;
                }
                let start = ((y * 2 * SIZE + x) * 4) as usize;
                let shade = light * (if v > 0. { 1. } else { 0.71 }) * (1. - u.abs() * 0.24);
                pixels[start..start + 4].copy_from_slice(&[
                    (shade * 246.) as u8,
                    (shade * 202.) as u8,
                    (shade * 133.) as u8,
                    255,
                ]);
            }
        }
    };
    // Successively smaller sprays with leaves above their own occluded core.
    for i in 0..126 {
        let seed = i * 2089;
        let angle = rand(seed) * std::f32::consts::TAU;
        let d = rand(seed + 1).sqrt();
        let center = vec2(258., 244.) + Vec2::from_angle(angle) * d * vec2(177., 172.);
        let r = 27. + rand(seed + 2) * 45.;
        let light = (0.37 + rand(seed + 3) * 0.84) * (0.6 + center.y / 515.);
        for j in 0..89 {
            let key = seed + 8 * j + 5;
            let a = rand(key) * std::f32::consts::TAU;
            let dist = rand(key + 1).sqrt();
            let p = center + Vec2::from_angle(a) * dist * r;
            let h = light * (0.3 + rand(key + 3) * 0.7 + (p.y - center.y) / r * 0.29);
            leaf(
                p,
                5. + rand(key + 4) * 11.,
                2. + rand(key + 5) * 5.,
                a + rand(key + 6) - 0.5,
                h,
            );
        }
    }
    for i in 0..18 {
        let seed = i * 7919;
        let x = 539. + rand(seed) * 459.;
        let end = rand(seed + 1) * 350. + 6.;
        for j in 0..105 {
            let t = j as f32 / 104.;
            let p = vec2(x + 10. * (t * 9. + i as f32).sin(), 512. - t * (512. - end));
            leaf(p, 5., 1.6, 1.57, 0.34);
            let key = seed + j * 41;
            if rand(key) > 0.24 {
                let sign = if j % 2 == 0 { 1. } else { -1. };
                leaf(
                    p + vec2(sign * 6., -4.),
                    7. + rand(key + 3) * 12.,
                    5.,
                    -sign * rand(key + 1),
                    0.29 + rand(key + 2) * 0.78,
                );
            }
        }
    }
    pixels
}
impl Gfx {
    fn spray(&mut self, p: Vec3, across: Vec3, up: Vec3, c: Vec3, vine: bool) {
        for (u, v) in [
            (-1., -1.),
            (1., -1.),
            (1., 1.),
            (-1., -1.),
            (1., 1.),
            (-1., 1.),
        ] {
            self.mesh.extend((p + across * u + up * v).to_array());
            let n = (across.cross(up).normalize_or_zero() * 0.65
                + Vec3::Y * (0.56 + 0.5 * v)
                + across.normalize_or_zero() * u)
                .normalize_or(Vec3::Y);
            self.mesh.extend(n.to_array());
            self.mesh.extend([
                c.x,
                c.y,
                c.z,
                -0.42,
                0.,
                if vine { 0.75 } else { 0.25 } + u * 0.246,
                0.5 + v * 0.494,
                0.,
            ]);
        }
    }
    pub fn bush(&mut self, p: Vec3, r: f32, seed: i32, dry: bool) {
        let hue = rand(seed + 15);
        let c = if dry {
            rgb(0x263812).lerp(rgb(0x676118), hue)
        } else {
            rgb(0x041b0a).lerp(rgb(0x51900d), hue.powi(2))
        };
        let up = Vec3::Y
            * r
            * if dry {
                0.6
            } else {
                0.53 + rand(seed + 12) * 0.59
            };
        let angle = rand(seed + 7) * 1.71;
        for a in [angle, angle + std::f32::consts::FRAC_PI_2] {
            self.spray(
                p + up * 0.21,
                vec3(a.cos(), 0., a.sin()) * r * 1.26,
                up,
                c,
                false,
            );
        }
    }
    pub fn vines(&mut self, p: Vec3, w: f32, len: f32, seed: i32) {
        self.spray(
            p - Vec3::Y * len * 0.5,
            Vec3::X * w,
            Vec3::Y * len * 0.5,
            rgb(0x20480e) * (0.63 + rand(seed) * 0.64),
            true,
        );
    }
    pub fn plant(&mut self, k: usize, i: i32, side: f32) {
        if k != 0 && k != 2 {
            return;
        }
        let dry = k == 0;
        let seed = i * 1243 + side as i32 * 371;
        let s = i as f32 * 12.;
        let bank = crate::landscape::banks(k, 2 * i)[(side > 0.) as usize];
        let root = point(k, s, width(k, s) * side, 0.);
        let density = rand(seed + 5);
        for j in 0..if dry { 4 } else { 9 } {
            let key = seed + j * 47;
            if dry && rand(key) > density {
                continue;
            }
            let p = bank.lerp(root, rand(key + 2) * 0.88 + 0.11)
                + vec3(0., 1.1, rand(key + 1) * 9. - 4.);
            let size = (0.83 + rand(key + 3) * 2.3) * if dry { 1.05 } else { 1.43 };
            self.bush(p, size, key, dry);
        }
        for l in [4, 7, 10, 13, 15] {
            let wet = rand(seed.div_euclid(3700) + l as i32 * 908);
            if !dry && l < 15 && wet < 0.48 {
                continue;
            }
            let count = if dry {
                1
            } else if l == 15 {
                5
            } else {
                3
            };
            for n in 0..count {
                let key = seed + l as i32 * 31 + n * 7;
                if dry && rand(key) < 0.74 {
                    continue;
                }
                let p = crate::landscape::edge(k, i, side, l)
                    .lerp(crate::landscape::edge(k, i + 1, side, l), rand(key + 1));
                let size = if dry {
                    0.48 + rand(key + 2) * 1.51
                } else {
                    1.65 + rand(key + 2).powi(2) * if l == 15 { 10. } else { 5.8 }
                };
                self.bush(
                    p - Vec3::X * side * if dry { 0.03 } else { 0.72 },
                    size,
                    key,
                    dry,
                );
                if !dry && n == 0 {
                    let d = Vec3::Y * (2. + rand(key + 3) * 6.);
                    self.spray(p - d, Vec3::Z * 3., d, rgb(0x285007), true);
                }
            }
        }
    }
    pub fn overgrown(&mut self, center: Vec3, r: f32, top: f32, base: f32) {
        for i in -45..=45 {
            let key = i * 37;
            let u = i as f32 / 45.;
            let cap = center + vec3(u * (r + 63.), top + 12., 1.);
            if rand(key + 3) > 0.33 {
                self.bush(cap, 0.7 + rand(key + 5).powi(2) * 4., key, false);
            }
            let p = center + vec3(u * r, base + 22. * (1. - u * u).sqrt() + 1.1, 1.6);
            if rand(key + 2) > 0.55 {
                self.bush(p, 1.1 + rand(key + 4) * 2.3, key, false);
                self.vines(
                    p,
                    0.7 + rand(key) * 1.8,
                    3. + rand(key + 1).powi(3) * 16.,
                    key,
                );
            }
            if rand(key + 11) < 0.19 {
                self.vines(cap, 1.3, 8. + rand(key + 8) * 22., key + 37);
            }
        }
    }
}
