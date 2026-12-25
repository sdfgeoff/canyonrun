use crate::{render::Gfx, sim::*};
use glam::*;
pub fn rgb(hex: u32) -> Vec3 {
    vec3(
        (hex >> 16) as f32,
        ((hex >> 8) & 255) as f32,
        (hex & 255) as f32,
    ) / 255.
}
pub fn missile_color(owner: usize) -> Vec3 {
    [
        vec3(1., 0.073, 0.009),
        vec3(0.012, 0.61, 1.),
        vec3(0.31, 1., 0.019),
        vec3(0.84, 0.025, 0.94),
    ][owner]
}
pub fn sky(k: usize) -> Vec3 {
    rgb([0x8ed8f5, 0xb5dbfa, 0x9fdfdf, 0x796895][k])
}
pub(crate) fn rand(i: i32) -> f32 {
    let mut x = i as u32;
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    (x ^ (x >> 16)) as f32 / u32::MAX as f32
}
impl Gfx {
    fn outcrop(&mut self, p: Vec3, r: f32, h: f32, c: Vec3, key: i32) {
        let ring = |j: i32| {
            let u = (j % 6) as f32 * std::f32::consts::TAU / 6.;
            let w = r * (0.72 + rand(key + j % 6) * 0.53);
            p + vec3(w * u.cos(), 0., w * u.sin())
        };
        let peak = p + Vec3::Y * h;
        for j in 0..6 {
            let a = ring(j);
            let b = ring(j + 1);
            self.face([a, b, b.lerp(peak, 0.8), a.lerp(peak, 0.8)], c, 0., 0.);
            self.face(
                [a.lerp(peak, 0.8), b.lerp(peak, 0.8), peak, peak],
                c,
                0.,
                0.,
            );
        }
    }
    pub fn canyon(&mut self, k: usize, s: f32) {
        self.terrain(k, s, false);
    }
    fn terrain(&mut self, k: usize, s: f32, reverse: bool) {
        let stone = rgb([0xd9370e, 0x4898ef, 0x183925, 0x191327][k]);
        let water = rgb([0x012324, 0x021532, 0x001c12, 0xfe1600][k]);
        let origin = point(k, s, 0., 0.);
        let corners = [
            vec3(-868., 0., -868.),
            vec3(868., 0., -868.),
            vec3(868., 0., 868.),
            vec3(-868., 0., 868.),
        ];
        let top = Vec3::Y * 690.;
        for n in 0..4 {
            let a = origin + corners[n] - Vec3::Y * 120.;
            let b = origin + corners[(n + 1) % 4] - Vec3::Y * 120.;
            self.face([a, b, b + top, a + top], Vec3::ONE, -2., 0.);
        }
        self.face(
            corners.map(|p| origin + p + top - Vec3::Y * 120.),
            Vec3::ONE,
            -2.,
            0.,
        );
        let j = (s / 12.).floor() as i32;
        for step in -7..52 {
            let i = j + if reverse { -step } else { step };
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
                    // Recessed seams and buttresses, with stepped strata near the rim.
                    let band = l / 3;
                    let base = rand(m * 17 + band) * 3. + rand(m.div_euclid(3) + band) * 4.;
                    let inset = if l % 3 == 1 {
                        rand(m.div_euclid(3) * 73 + band) * 1.9
                    } else {
                        0.
                    };
                    let x = width(k, t) + base * 0.66 + inset + band as f32 * 0.31;
                    let h = if l == 0 {
                        -1.
                    } else {
                        (band as f32 + [0., 0.12, 0.26][(l % 3) as usize]) * rim(k, t) / 5.
                            + rand(m * 13 + band) * 1.3
                    };
                    point(k, t, x * side, h)
                };
                for l in 0..15 {
                    let mut color = stone * (0.89 + 0.26 * rand(l * 91 + seed.div_euclid(9)));
                    if k == 1 && l >= 12 {
                        color = Vec3::ONE
                    }
                    if k == 2 && (l > 10 || l % 3 == 1) {
                        color = rgb(0x43791b) * (0.5 + rand(seed))
                    }
                    self.face(
                        [edge(l, 0), edge(l, 1), edge(l + 1, 1), edge(l + 1, 0)],
                        color,
                        -0.1,
                        0.,
                    );
                }
                let ridge = |z: i32| {
                    let m = seed + z;
                    edge(15, z)
                        + vec3(
                            side * (13. + rand(m) * 18.),
                            6. + rand(m.div_euclid(5)) * 39. + rand(m) * 5.,
                            0.,
                        )
                };
                self.face(
                    [edge(15, 0), edge(15, 1), ridge(1), ridge(0)],
                    stone,
                    -0.1,
                    0.,
                );
                // Sloping gravel shelves narrow the water visually without hiding the wall.
                let bank = |z: i32| {
                    let t = dist + z as f32 * 12.;
                    point(
                        k,
                        t,
                        side * (width(k, t) - 5. - rand(seed + z) * 13.),
                        -0.25,
                    )
                };
                self.face(
                    [bank(0), bank(1), edge(1, 1), edge(1, 0)],
                    stone * 1.48,
                    -0.1,
                    0.,
                );
                for b in 0..(4 - (step.max(0) / 5)).max(0) {
                    let key = seed * 47 + b * 7;
                    let p = bank(0).lerp(bank(1), rand(key))
                        + Vec3::X * side * (1. + rand(key + 1) * 7.);
                    let r = 0.45 + rand(key + 2) * 1.5;
                    self.outcrop(p, r, r * 0.92, stone * 0.63, key);
                    if k == 0 || k == 2 {
                        self.outcrop(
                            p + Vec3::Y * r * 0.82 + Vec3::X * side,
                            r * 0.76,
                            r * if k == 2 { 1.85 } else { 0.49 },
                            rgb(if k == 2 { 0x315614 } else { 0x493f12 }),
                            key + 3,
                        );
                    }
                }
                if i % 40 == 18 {
                    let root = pt(side * 69., rim(k, dist) - 1., 6.);
                    for step in 0..9 {
                        let a = step as f32 * std::f32::consts::TAU / 9.;
                        let b = (step + 1) as f32 * std::f32::consts::TAU / 9.;
                        let p = |u: f32, h: f32| {
                            let w = if h < 0. { 22. } else { 14. };
                            root + vec3(u.sin() * w, h + 3. * (u * 4.).sin(), u.cos() * w * 1.4)
                        };
                        self.face(
                            [p(a, -69.), p(b, -69.), p(b, 31.), p(a, 31.)],
                            stone,
                            -0.1,
                            0.,
                        );
                    }
                    // Sculpt a broad natural arch with its underside above the flight envelope.
                    let arch = |l: i32, z: f32, top: bool| {
                        let u = l as f32 / 14.;
                        let h = if top {
                            27. + rand(l * 71) * 3. + u * 4.
                        } else {
                            3. + 16. * (1. - u * u).sqrt() + rand(l) * 1.6
                        };
                        pt(side * u * 67., rim(k, dist + z) + h, z)
                    };
                    for l in 0..14 {
                        for z in [0., 13.] {
                            self.face(
                                [
                                    arch(l, z, false),
                                    arch(l + 1, z, false),
                                    arch(l + 1, z, true),
                                    arch(l, z, true),
                                ],
                                stone,
                                -0.1,
                                0.,
                            );
                        }
                        self.face(
                            [
                                arch(l, 0., false),
                                arch(l + 1, 0., false),
                                arch(l + 1, 13., false),
                                arch(l, 13., false),
                            ],
                            stone,
                            -0.1,
                            0.,
                        );
                    }
                }
                if i % 8 == 0 {
                    let x = (width(k, dist) - 2.) * side;
                    for y in [15., 19.] {
                        self.line(
                            pt(x, y, 0.),
                            pt(x + side * 12., y, 0.),
                            0.22,
                            rgb(0x2f302d),
                            0.,
                        );
                    }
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
            if i > 0 && i % PILLAR_STEPS == 0 && dist < LENGTH[k] - 40. {
                let p = pillar(k, i / PILLAR_STEPS);
                for l in 0..9 {
                    let a = l as f32 * std::f32::consts::TAU / 9.;
                    let b = a + std::f32::consts::TAU / 9.;
                    let v = |a: f32, h: f32| {
                        let w = 5.95 + 0.61 * (h * 0.67 + a * 3.).sin() + 2.8 * (-0.25 * h).exp();
                        p + vec3(a.sin() * w, h, a.cos() * w)
                    };
                    for n in 0..12 {
                        let lo = n as f32 * 32. / 12.;
                        let hi = (n + 1) as f32 * 32. / 12.;
                        self.face([v(a, lo), v(b, lo), v(b, hi), v(a, hi)], stone, -0.1, 0.);
                    }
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
    fn tracer(&mut self, eye: Vec3, start: Vec3, end: Vec3) {
        let ray = end - start;
        let length = ray.length();
        if length < 0.001 {
            return;
        }
        let view = (eye - start).normalize_or_zero();
        let across = ray.cross(view).normalize_or(Vec3::X);
        let radius = (eye.distance(start) * 0.004).clamp(0.22, 1.2);
        let alpha = (8. / length).min(1.);
        // Extend the ends a little so a round viewed straight down its axis still has area.
        let cap = view.cross(across) * radius * 0.5;
        for (p, u) in [
            (start - cap, -1.),
            (end + cap, -1.),
            (end + cap, 1.),
            (start - cap, -1.),
            (end + cap, 1.),
            (start - cap, 1.),
        ] {
            self.plume.extend((p + across * radius * u).to_array());
            self.plume
                .extend([0., 1., 0., 1., 0.54, 0.09, -3., 0., u, alpha, 0.]);
        }
    }
    pub fn nozzle_preview(&mut self, angle: f32) {
        let pos = vec3(0., 27., -56.);
        let throat = pos + Vec3::Z * 1.25;
        let eye = throat + vec3(-angle.sin(), 0., angle.cos()) * 2.6;
        self.missile(eye, pos, Vec3::NEG_Z, missile_color(0), true);
        self.world(eye, throat, sky(0), 0., 0.54);
    }
    pub fn missile_preview(&mut self) {
        let mid = vec3(0., 27., -56.);
        let eye = mid + vec3(-5., 0.25, 2.6);
        for i in 0..4 {
            let pos = mid + vec3(0., (1.5 - i as f32) * 0.81, 0.);
            self.missile(eye, pos, Vec3::NEG_Z, missile_color(i), true);
        }
        self.world(eye, mid + Vec3::Z * 0.55, sky(0), 0., 0.66);
    }
    pub fn race(&mut self, r: &Race, id: usize) -> Mat4 {
        let a = &r.pilots[id];
        let s = -a.p.z;
        let k = r.k;
        self.terrain(k, s, a.velocity.z > 0.);
        let forward = a.wreck.map_or_else(
            || vec3(a.velocity.x, 0., a.velocity.z).normalize_or(Vec3::NEG_Z),
            |w| w.camera,
        );
        let aspect = self.size.x / self.size.y;
        let pitch = if a.wreck.is_some() {
            0.
        } else {
            (a.velocity.y / a.speed.max(52.)).clamp(-0.45, 0.45)
        };
        let mut eye =
            a.p - forward * (13. + (1.5 - aspect).max(0.) * 9.) + Vec3::Y * (4.7 - 7.8 * pitch);
        // Pull back during the existing respawn countdown to frame the debris.
        if let Some(at) = a.wreck.and_then(|w| w.impact) {
            let t = (r.tick - at) as f32 * DT;
            eye += (Vec3::Y * 6. - forward * 9.) * (1. - (-7. * t).exp());
        }
        eye.y = eye.y.min(rim(k, -eye.z) - 0.4);
        let c = center(k, -eye.z);
        let w = width(k, -eye.z) - 2.;
        eye.x = eye.x.clamp(c - w, c + w);
        let mut look = a.p + forward * 15. + Vec3::Y * (1.8 + 8. * pitch);
        if a.grounded() {
            look = a.p + Vec3::Y * 3.5;
        }
        for b in &r.bursts {
            let age = b.age(r.tick);
            if age < 0.3 {
                let kick = (1. - eye.distance(b.p) / 70.).max(0.) * (-12. * age).exp();
                look += vec3((age * 104.).sin(), (age * 78.).cos(), 0.) * kick * 0.58;
            }
        }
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
            if b.grounded() || b.p.distance(eye) > 480. || b.end > 0. && i != id {
                continue;
            }
            let q = b.rot();
            if let Some(w) = b.wreck {
                self.damaged(b, w.missing);
                let socket = if w.missing & (1 << 17) != 0 {
                    vec3(0., 0., 1.8)
                } else {
                    vec3(
                        [0.56, 0.53, 0.69, 1.03][b.ship],
                        if b.ship == 2 { 0.36 } else { 0. },
                        3.25,
                    )
                };
                self.engine_fire(b, socket, r.time, i == id);
                continue;
            }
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
                if b.fire_time > 0. && side > 0. {
                    self.engine_fire(b, engine, r.time, i == id);
                }
                let mut last = b.p + q * engine;
                let mut prev_side = q * Vec3::X;
                let wing = vec3(side * 3.6, 0., [2.45, 1.68, 2.45, -1.8][b.ship]);
                let mut tip = b.p + q * wing;
                for (j, &(pos, rot, burn, hard)) in b.trail.iter().enumerate() {
                    let next = pos + rot * engine;
                    let w = 1. - j as f32 / 36.;
                    let across = rot * Vec3::X;
                    let rad = if burn { 0.82 } else { 0.49 };
                    let c = tint(burn);
                    for (p, axis, u) in [
                        (last, prev_side, -1.),
                        (next, across, -1.),
                        (next, across, 1.),
                        (last, prev_side, -1.),
                        (next, across, 1.),
                        (last, prev_side, 1.),
                    ] {
                        self.plume.extend((p + axis * (u * rad)).to_array());
                        self.plume
                            .extend([0., 1., 0., c.x, c.y, c.z, -3., 0., u, w * w, 0.]);
                    }
                    prev_side = across;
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
        for &(start, end) in &r.impacts {
            self.tracer(eye, start, end)
        }
        for b in &r.shots {
            if !b.missile {
                self.tracer(eye, b.start, b.p);
                continue;
            }
            let color = missile_color(b.owner);
            let burning = r.tick * STEP - b.born < MOTOR;
            let dir = b.v.normalize_or_zero();
            self.missile(eye, b.p, dir, color, burning);
            if burning {
                self.lamps.push((b.p - dir * 1.65, color * 5., 7.));
            }
        }
        // World-space exhaust persists briefly after impact or burnout.
        for e in &r.exhaust {
            let color = missile_color(e.owner);
            let across = (e.to - e.from).cross(eye - e.from).normalize_or(Vec3::X);
            let age = (r.tick - e.tick) as f32;
            for (p, u, t) in [
                (e.from, -1., 1.),
                (e.from, 1., 1.),
                (e.to, 1., 0.),
                (e.to, 1., 0.),
                (e.to, -1., 0.),
                (e.from, -1., 1.),
            ] {
                let life = 1. - (age + t) / WAKE_TICKS as f32;
                self.plume
                    .extend((p + across * u * (0.8 - 0.48 * life)).to_array());
                self.plume.extend([
                    0.,
                    1.,
                    0.,
                    color.x,
                    color.y,
                    color.z,
                    -3.,
                    0.,
                    u,
                    life * life * 0.72,
                    0.,
                ]);
            }
        }
        self.explosions(r, eye);
        self.world(eye, look, sky(k), r.time, if a.burn { 1.25 } else { 1.1 })
    }
}

#[test]
fn missile_budget_including_wake() {
    let bytes = include_bytes!("../assets/missile.mesh");
    assert_eq!(bytes.len() % (11 * 4 * 3), 0);
    let model = bytes.len() / (11 * 4 * 3);
    assert!(model + 4 + 2 * WAKE_TICKS as usize <= 1000);
}
