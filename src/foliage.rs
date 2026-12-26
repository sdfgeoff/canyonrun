// Bake three cutout masks once, shared by all courses, views and shadow maps.
// Leaf colour encodes local exposure inside the crown.
use crate::{
    render::Gfx,
    scene::{rand, rgb},
    sim::*,
};
use glam::*;

pub const SIZE: i32 = 512;
pub fn atlas() -> Vec<u8> {
    let mut pixels = vec![0; (SIZE * SIZE * 12) as usize];
    let mut leaf = |p: Vec2, w: f32, h: f32, angle: f32, light: f32| {
        let axis = Vec2::from_angle(angle);
        let r = w.max(h).ceil() as i32;
        for y in (p.y as i32 - r).max(0)..=(p.y as i32 + r).min(SIZE - 1) {
            for x in (p.x as i32 - r).max(0)..=(p.x as i32 + r).min(3 * SIZE - 1) {
                let delta = vec2(x as f32, y as f32) - p;
                let u = delta.dot(axis) / w;
                let v = delta.perp_dot(axis) / h;
                if u * u + v.abs() > 1. {
                    continue;
                }
                let start = ((y * 3 * SIZE + x) * 4) as usize;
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
    // Third cell: narrow, staggered leaflets feather the palm outline.
    for j in 0..48 {
        let x = 1034. + j as f32 * 10.;
        for side in [-1., 1.] {
            let key = j * 183 + side as i32;
            let length = 158. + rand(key) * 78.;
            let sweep = 19. + rand(key + 1) * 32.;
            let end = vec2(sweep, side * length);
            leaf(
                vec2(x, 256.) + end * 0.49,
                end.length() * 0.518,
                7. + rand(key + 3) * 6.,
                end.to_angle(),
                0.47 + rand(key + 4) * 0.84,
            );
        }
    }
    leaf(vec2(1280., 256.), 256., 17., 0., 1.);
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
                if vine { 0.5 } else { 1. / 6. } + u * 0.164,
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
        self.understory(k, i, side);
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
                let mut p = crate::landscape::edge(k, i, side, l)
                    .lerp(crate::landscape::edge(k, i + 1, side, l), rand(key + 1));
                if crate::vector::active(k, i) {
                    p.y = p.y.min(rim(k, -p.z) - 4.);
                    p.x = crate::vector::wall(k, -p.z, p.y, side);
                }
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
        let span = r + 69.;
        let bays = (2. * span / 10.).ceil();
        let ledge = |x: f32| {
            let index = ((x / span + 1.) * bays * 0.5).floor();
            let u = (index * 2. + 1.) / bays - 1.;
            top + if crate::landmarks::ruined(-center.z, u) {
                1.
            } else {
                12.
            }
        };
        for side in [-1., 1.] {
            for j in 0..4 {
                let x = (r + 2. + j as f32 * 2.3) * side;
                let foot = center + vec3(x, ledge(x) - 0.4, -1.);
                self.palm(foot, 5. + rand(83 + j) * 9., j * 31 + 7, side);
            }
        }
        for i in -45..=45 {
            let key = i * 37 - center.z as i32;
            let u = i as f32 / 45.;
            let x = u * (r + 63.);
            let cap = center + vec3(x, ledge(x), 0.65);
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

impl Gfx {
    fn palm(&mut self, root: Vec3, h: f32, seed: i32, side: f32) {
        let tilt = vec3(-side * 0.26, 0., (rand(seed) - 0.5) * 0.4);
        let middle = root + (Vec3::Y * 0.53 + tilt * 0.31) * h;
        let crown = root + (Vec3::Y + tilt) * h;
        for (a, b) in [(root, middle), (middle, crown)] {
            self.line(a, b, h * 0.024, rgb(0x34241b), 0.);
        }
        for j in 0..15 {
            let key = seed + j * 313;
            let angle = j as f32 * 2.4 + rand(key) * 0.45;
            let dir = vec3(angle.sin(), 0., angle.cos());
            let cross = dir.cross(Vec3::Y);
            let reach = h * (0.29 + rand(key + 1) * 0.37);
            let c = rgb(0x12500d).lerp(rgb(0x92b41c), rand(key + 8));
            let lift = 0.48 + rand(key + 94) * 0.94;
            let tip = |t: f32, u: f32| {
                let p = crown + (dir * t + Vec3::Y * (lift * t - t * t * 1.2)) * reach;
                let w = (std::f32::consts::PI * t).sin() * 0.24 + 0.036;
                p + (cross * u - Vec3::Y * u.abs() * 0.67) * w * reach
            };
            for n in 0..4 {
                let a = n as f32 * 0.25;
                let b = a + 0.25;
                for u in [-1., 1.] {
                    let shade = c * (0.56 + 0.16 * u + 0.24 * a);
                    for (t, v) in [(a, 0.), (a, u), (b, u), (a, 0.), (b, u), (b, 0.)] {
                        let normal =
                            (Vec3::Y + dir * (2.4 * t - lift) + cross * u * 0.6).normalize();
                        self.mesh.extend(tip(t, v).to_array());
                        self.mesh.extend(normal.to_array());
                        self.mesh.extend([
                            shade.x,
                            shade.y,
                            shade.z,
                            -0.42,
                            0.,
                            (2.02 + t * 0.96) / 3.,
                            0.5 + v * 0.48,
                            0.,
                        ]);
                    }
                }
            }
        }
    }
    pub fn understory(&mut self, k: usize, i: i32, side: f32) {
        let key = i * 337 + side as i32 * 461;
        let p = crate::landscape::banks(k, 2 * i)[(side > 0.) as usize];
        let wall = point(k, i as f32 * 12., side * width(k, i as f32 * 12.), 0.);
        let base = p.lerp(wall, 0.21 + rand(key) * 0.51);
        if k == 2 && rand(key + 6) > 0.5 && i.rem_euclid(8) > 1 {
            self.palm(base, 7. + rand(key + 1) * 9., key, side);
            if rand(key + 3) > 0.47 {
                self.palm(base + Vec3::Z * 4., 6. + rand(key + 7) * 5., key + 32, side);
            }
        }
        let dry = k == 0;
        if dry && rand(key) < 0.32 {
            return;
        }
        for n in 0..8 {
            let seed = key + n * 271;
            let anchor = base + vec3(rand(seed + 3) * 6. - 3., 0.6, rand(seed + 6) * 7. - 3.5);
            let h = 0.29 + 1.46 * rand(seed + 14);
            let c = if dry { rgb(0x89691f) } else { rgb(0x4a8f0e) };
            self.spray(
                anchor + Vec3::Y * h * 0.61,
                vec3(0.96, 0., rand(seed)) * h,
                Vec3::Y * h,
                c,
                true,
            );
        }
    }
}
