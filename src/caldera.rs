use crate::{
    render::Gfx,
    scene::{rand, rgb},
    sim::*,
};
use glam::*;

impl Gfx {
    // Each cooling column has a chipped shoulder and a dark recessed joint.
    fn basalt(&mut self, p: Vec3, r: f32, h: f32, lean: Vec3, seed: i32) {
        let color = rgb(0x262330) * (0.47 + 0.61 * rand(seed + 29));
        let offset = rand(seed + 9) * 0.45;
        let ring = |width: f32, y: f32| -> [Vec3; 6] {
            std::array::from_fn(|j| {
                let a = j as f32 * std::f32::consts::TAU / 6. + offset;
                let d = r * width * (0.85 + rand(seed + j as i32) * 0.27);
                p + vec3(
                    a.cos() * d,
                    y + r * rand(seed + j as i32 + 17) * 0.16,
                    a.sin() * d,
                ) + lean * (y / h)
            })
        };
        let bottom = ring(1.12, -2.);
        let shoulder = ring(1., h - r * 0.31);
        let top = ring(0.83, h);
        for j in 0..6 {
            let b = (j + 1) % 6;
            self.face(
                [bottom[j], bottom[b], shoulder[b], shoulder[j]],
                color,
                -0.13,
                0.,
            );
            self.face(
                [shoulder[j], shoulder[b], top[b], top[j]],
                color * 1.33,
                -0.13,
                0.,
            );
        }
        for j in 1..5 {
            self.face(
                [top[0], top[j], top[j + 1], top[0]],
                color * 1.61,
                -0.13,
                0.,
            );
        }
    }
    pub fn colonnade(&mut self, i: i32, side: f32, near: bool) {
        let seed = i * 127 + side as i32 * 311;
        let station = i as f32 * 12.;
        for row in (if near { 0 } else { 1 })..3 {
            let n = [4, 2, 1][row];
            let group = i.div_euclid(4) * 53 + side as i32 * 31;
            let ramp = rand(group) * 0.29 + 0.84;
            for j in 0..n {
                let key = seed + row as i32 * 31 + 7 * j;
                let s = station + 12. * j as f32 / n as f32;
                let r = (0.92 + 0.25 * rand(key)) * [2.35, 5.3, 12.][row];
                let h = rim(3, s) * [0.46, 0.89, 1.43][row] * ramp * (0.78 + rand(key + 6) * 0.39);
                let p = point(3, s, side * (width(3, s) + r + [0., 3., 10.][row]), 0.);
                self.basalt(p, r, h, vec3(side, 0., 0.24) * h * 0.041, key);
            }
        }
        let foot = |j: i32| {
            let s = j as f32 * 12.;
            point(3, s, side * (width(3, s) + 12.), -2.)
        };
        let a = foot(i);
        let b = foot(i + 1);
        self.face(
            [a, b, b + Vec3::Y * 52., a + Vec3::Y * 52.],
            rgb(0x130f15),
            -0.13,
            0.,
        );
    }
    pub fn spire(&mut self, p: Vec3, seed: i32) {
        self.basalt(p, 3.7, 32., Vec3::X * 1.6, seed);
        for j in 0..11 {
            let a = j as f32 * std::f32::consts::TAU / 11.;
            let offset = vec3(a.cos(), 0., a.sin()) * 4.3;
            self.basalt(
                p + offset,
                2.1,
                13. + rand(seed + j) * 16.,
                Vec3::X * 1.3,
                seed + j * 7,
            );
            self.basalt(
                p + offset * 1.72,
                2.4,
                2. + rand(seed + j * 9) * 6.,
                Vec3::X * 0.49,
                seed + j * 41,
            );
        }
    }
}

impl Gfx {
    pub fn overflow(&mut self, i: i32, side: f32) {
        let s = i as f32 * 12.;
        let h = 28. + rand(i) * 26.;
        self.basalt(
            point(3, s, side * (width(3, s) + 5.), 0.),
            5.4,
            h - 0.65,
            Vec3::ZERO,
            i * 503,
        );
        let at = |t: f32, u: f32| {
            let z = s + u * (3.6 + t * 1.47);
            let x = width(3, z) + 6. - (t * 14.).min(1.) * 9. - t * t * 6.;
            point(3, z, x * side, h * (1. - t * t))
        };
        for j in 0..12 {
            let a = j as f32 / 12.;
            let b = (j + 1) as f32 / 12.;
            for (u, t) in [(-1., a), (1., a), (1., b), (-1., a), (1., b), (-1., b)] {
                self.translucent.extend(at(t, u).to_array());
                self.translucent
                    .extend([-side, 0., 0., 1., 1., 1., -8., 0., u, t, rand(i + 27)]);
            }
        }
        // Particle seeds are anchored to the vent. The vertex shader
        // advances each in world space, shared across all cameras.
        for j in 0..58 {
            let key = i * 97 + j * 71;
            let source = at(1., 0.) + vec3(rand(key + 1) * 8. - 4., 1., rand(key + 3) * 12. - 6.);
            let ash = j < 6;
            let radius = if ash {
                6. + rand(key + 2) * 9.
            } else {
                0.07 + rand(key + 2) * 0.21
            };
            for (u, v) in [
                (-1., -1.),
                (1., -1.),
                (1., 1.),
                (-1., -1.),
                (1., 1.),
                (-1., 1.),
            ] {
                let p = source + vec3(u * radius, v * radius, u * radius * side * 0.81);
                let out = if ash {
                    &mut self.translucent
                } else {
                    &mut self.plume
                };
                out.extend(p.to_array());
                out.extend([
                    0.,
                    1.,
                    0.,
                    1.,
                    1.,
                    1.,
                    if ash { -10. } else { -11. },
                    0.,
                    u,
                    v,
                    rand(key + 5),
                ]);
            }
        }
        for t in [0.33, 0.85, 1.] {
            let p = at(t, 0.) - Vec3::X * side * 2. + Vec3::Y * 2.;
            self.lamps.push((p, vec3(16., 2., 0.06), 24.));
            let w = if t == 1. { 17. } else { 11. };
            for (u, v) in [
                (-1., -1.),
                (1., -1.),
                (1., 1.),
                (-1., -1.),
                (1., 1.),
                (-1., 1.),
            ] {
                self.plume
                    .extend((p + vec3(u * w * 0.64, v * w, u * w * side)).to_array());
                self.plume
                    .extend([0., 1., 0., 1., 1., 1., -9., 0., u, v, 0.]);
            }
        }
    }
}
