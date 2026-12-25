use crate::{render::Gfx, sim::*};
use glam::*;
pub fn rgb(hex: u32) -> Vec3 {
    vec3(
        (hex >> 16) as f32,
        ((hex >> 8) & 255) as f32,
        (hex & 255) as f32,
    ) / 255.
}
pub fn sky(k: usize) -> Vec3 {
    rgb([0x8ed8f5, 0xb5dbfa, 0x9fdfdf, 0x796895][k])
}
fn rand(i: i32) -> f32 {
    let x = (i as u32).wrapping_mul(2654435769);
    (x ^ (x >> 16)) as f32 / u32::MAX as f32
}
impl Gfx {
    pub fn canyon(&mut self, k: usize, s: f32) {
        let stone = rgb([0xd9370e, 0x4898ef, 0x183925, 0x191327][k]);
        let water = rgb([0x004a53, 0x022463, 0x004538, 0xfe1600][k]);
        let j = (s / 12.).floor() as i32;
        for i in j - 6..j + 65 {
            let dist = i as f32 * 12.;
            let pt = |x, y, z| point(k, dist + z, x, y);
            self.face(
                [
                    pt(-100., 0., 0.),
                    pt(100., 0., 0.),
                    pt(100., 0., 12.),
                    pt(-100., 0., 12.),
                ],
                water,
                -1.,
                if k == 3 { 2.4 } else { 0. },
            );
            for side in [-1., 1.] {
                let seed = i + side as i32 * 3124;
                let edge = |l: i32, z: i32| {
                    let t = dist + z as f32 * 12.;
                    let m = seed + z;
                    let x = width(k, t)
                        + (if l == 0 {
                            0.
                        } else {
                            rand(m * 97 + l * 37) * 4.
                        })
                        + (l / 3) as f32 * 1.6;
                    let h = if l == 0 {
                        -1.
                    } else {
                        rim(k, t) * l as f32 / 10. + rand(m * 23 + l) * 3.
                    };
                    point(k, t, x * side, h)
                };
                for l in 0..10 {
                    let mut color = stone * (0.67 + 0.31 * rand(seed + l) + 0.17 * (l % 3) as f32);
                    if k == 1 && l >= 7 {
                        color = Vec3::ONE
                    }
                    if k == 2 && (l > 5 || l % 3 == 1) {
                        color = rgb(0x429323) * (0.65 + rand(seed))
                    }
                    self.face(
                        [edge(l, 0), edge(l, 1), edge(l + 1, 1), edge(l + 1, 0)],
                        color,
                        -0.1,
                        0.,
                    );
                }
                let a = edge(10, 0);
                let b = edge(10, 1);
                let up = vec3(side * 40., 28. * rand(seed), 0.);
                self.face(
                    [a, b, b + vec3(side * 40., 28. * rand(seed + 1), 0.), a + up],
                    stone,
                    -0.1,
                    0.,
                );
                if i % 40 == 12 {
                    // A high stone bridge above the legal flight ceiling.
                    let edge = |z: f32| point(k, dist + z, side * 65., rim(k, dist) + 3.);
                    let top = vec3(0., 14., 0.);
                    let mid = pt(0., rim(k, dist) + 3., 0.);
                    self.face([edge(0.), mid, mid + top, edge(0.) + top], stone, -0.1, 0.);
                    self.face(
                        [edge(0.), mid, pt(0., rim(k, dist) + 3., 14.), edge(14.)],
                        stone * 0.45,
                        -0.1,
                        0.,
                    );
                }
                if i % 6 == 0 {
                    let x = (width(k, dist) - 4.) * side;
                    let sign = |u: f32, y: f32| pt(x + u, y + 17., 0.);
                    self.face(
                        [sign(-4., -3.), sign(4., -3.), sign(4., 3.), sign(-4., 3.)],
                        rgb(0x0b1016),
                        0.,
                        0.,
                    );
                    for a in [-1.6, 1.6] {
                        for b in [-1., 1.] {
                            self.line(
                                sign(a + side, 2.3 * b) + Vec3::Z * 0.2,
                                sign(a - side, 0.) + Vec3::Z * 0.2,
                                0.46,
                                rgb(0xffa000),
                                1.6,
                            );
                        }
                    }
                }
            }
            if i > 0 && i % 20 == 0 && dist < LENGTH[k] - 40. {
                let p = pillar(k, i / 20);
                for l in 0..9 {
                    let a = l as f32 * std::f32::consts::TAU / 9.;
                    let b = a + std::f32::consts::TAU / 9.;
                    let v = |a: f32, h: f32| p + vec3(a.sin() * 6., h, a.cos() * 6.);
                    self.face([v(a, 0.), v(b, 0.), v(b, 32.), v(a, 32.)], stone, -0.1, 0.);
                    self.face(
                        [v(a, 32.), v(b, 32.), p + Vec3::Y * 32., p + Vec3::Y * 32.],
                        stone,
                        -0.1,
                        0.,
                    );
                    self.line(v(a, 31.), v(b, 31.), 0.35, rgb(0xff6415), 2.);
                }
            }
        }
        let f = LENGTH[k];
        for i in 0..20 {
            for h in 0..2 {
                let a = |x, y| point(k, f, x * 5. - 50., y * 5. + 46.);
                let x = i as f32;
                let y = h as f32;
                self.face(
                    [a(x, y), a(x + 1., y), a(x + 1., y + 1.), a(x, y + 1.)],
                    Vec3::splat(if (i + h) % 2 == 0 { 1. } else { 0.01 }),
                    0.,
                    0.4,
                )
            }
        }
    }
    pub fn race(&mut self, r: &Race, id: usize) {
        let a = &r.pilots[id];
        let s = -a.p.z;
        let k = r.k;
        self.canyon(k, if a.velocity.z > 0. { s - 635. } else { s });
        let forward = vec3(a.velocity.x, 0., a.velocity.z).normalize_or(Vec3::NEG_Z);
        let aspect = self.size.x / self.size.y;
        let pitch = (a.velocity.y / a.speed.max(52.)).clamp(-0.45, 0.45);
        let mut eye =
            a.p - forward * (13. + (1.5 - aspect).max(0.) * 9.) + Vec3::Y * (4.7 - 7.8 * pitch);
        eye.y = eye.y.min(rim(k, -eye.z) - 0.4);
        let c = center(k, -eye.z);
        let w = width(k, -eye.z) - 2.;
        eye.x = eye.x.clamp(c - w, c + w);
        let look = a.p + forward * 15. + Vec3::Y * (1.8 + 8. * pitch);
        for d in &r.drops {
            if d.delay <= 0. && d.p.distance(eye) < 450. {
                self.model(4 + d.ammo as usize, d.p, Quat::IDENTITY, 3.4);
                self.lamps.push((
                    d.p,
                    if d.ammo {
                        vec3(8., 3., 0.)
                    } else {
                        vec3(0., 9., 4.)
                    },
                    14.,
                ));
            }
        }
        for (i, b) in r.pilots.iter().enumerate() {
            if b.p.distance(eye) > 480. || b.end > 0. && i != id {
                continue;
            }
            let q = b.rot();
            self.model(b.ship, b.p, q, 1.);
            let tint = |on| {
                if on {
                    vec3(1., 0.21, 0.018)
                } else {
                    vec3(0.04, 0.57, 1.)
                }
            };
            self.lamps
                .push((b.p + q * Vec3::Z * 4., tint(b.burn) * 9., 9.));
            for side in [-1., 1.] {
                let engine = vec3(
                    side * [0.56, 0.53, 0.69, 1.03][b.ship],
                    if b.ship == 2 { 0.36 } else { 0. },
                    3.25,
                );
                let mut last = b.p + q * engine;
                let wing = vec3(side * 3.6, 0., [2.45, 1.68, 2.45, -1.8][b.ship]);
                let mut tip = b.p + q * wing;
                for (j, &(pos, rot, burn, hard)) in b.trail.iter().enumerate() {
                    let next = pos + rot * engine;
                    let w = 1. - j as f32 / 36.;
                    self.line(
                        last,
                        next,
                        w * if burn { 0.29 } else { 0.14 },
                        tint(burn) * w,
                        2.,
                    );
                    let edge = pos + rot * wing;
                    if hard && j < 16 {
                        self.line(tip, edge, 0.042 * w, Vec3::ONE, 0.45)
                    }
                    last = next;
                    tip = edge;
                }
            }
            if b.flare > 3.8 {
                let t = 5. - b.flare;
                for j in 0..26 {
                    let p = b.p
                        + vec3(rand(j * 123) - 0.5, rand(j * 11) - 0.5, rand(j * 55) + 0.7)
                            * t
                            * 32.;
                    self.line(p, p + Vec3::Z, 0.1, vec3(1., 0.7, 0.18), 4.);
                }
            }
        }
        for b in &r.shots {
            let color = if b.missile {
                vec3(1., 0.12, 0.025)
            } else {
                vec3(1., 0.55, 0.05)
            };
            self.line(
                b.p,
                b.p - b.v * 0.024,
                if b.missile { 0.32 } else { 0.14 },
                color,
                4.,
            );
            if b.missile {
                self.lamps.push((b.p, color * 14., 14.));
            }
        }
        self.world(eye, look, sky(k), r.time, if a.burn { 1.25 } else { 1.1 });
    }
}
