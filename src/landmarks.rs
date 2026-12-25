use crate::ground::Shore;
// Course landmarks use the same world-space stone materials as the slopes.
use crate::{
    render::Gfx,
    scene::{rand, rgb},
    sim::*,
};
use glam::*;

// World-station schedules never depend on a camera's draw distance.
pub fn span_at(k: usize, i: i32) -> bool {
    if i < 0 || (k != 0 && k != 2) {
        return false;
    }
    let sector = i / 40;
    let key = sector * 127 + k as i32 * 31;
    let offset = if sector < 2 {
        18 + k as i32
    } else {
        6 + (rand(key) * 27.) as i32
    };
    let gap = sector >= 3 && rand(key + 1) < 0.22;
    !gap && i % 40 == offset
}
pub fn cascade_at(k: usize, i: i32, side: f32) -> bool {
    let (period, first) = if k == 2 {
        (24, if side > 0. { 15 } else { 5 })
    } else {
        (17, if side > 0. { 6 } else { 13 })
    };
    let n = i.div_euclid(period);
    let key = n * 53 + side as i32 * 163;
    let offset = if n == 0 {
        first
    } else {
        3 + (rand(key) * (period - 6) as f32) as i32
    };
    i.rem_euclid(period) == offset
}
// A damaged reach loses whole groups of upper arches. Both the foliage
// and the masonry use the same break so vines still have a ledge.
pub fn ruined(s: f32, u: f32) -> bool {
    let sector = (s / 480.) as i32;
    if sector == 0 || sector % 4 == 3 {
        return false;
    }
    let bias = rand(sector * 617) * 0.72 - 0.36;
    (u - bias).abs() < 0.18 + 0.26 * rand(sector * 713)
}

impl Gfx {
    // Keep the negative space under the span readable well beyond the
    // detailed masonry and buttresses. This avoids a bridge-sized pop.
    pub fn far_span(&mut self, k: usize, s: f32) {
        let r = width(k, s) + if k == 2 { 6. } else { 10. };
        let base = rim(k, s);
        for j in 0..24 {
            let v = |i: i32, top: bool| {
                let u = i as f32 / 12. - 1.;
                let arch = (1. - u * u).sqrt();
                let h = if k == 2 {
                    if top {
                        if ruined(s, u * r / (r + 69.)) {
                            30.
                        } else {
                            40.
                        }
                    } else {
                        3. + arch * 22.
                    }
                } else if top {
                    24. + rand(i) * 2.
                } else {
                    13. * arch
                };
                point(k, s, u * r, base + h)
            };
            self.face(
                [v(j, false), v(j + 1, false), v(j + 1, true), v(j, true)],
                crate::landscape::stone(k),
                -0.1,
                0.,
            );
        }
        for side in [-1., 1.] {
            let p = point(k, s, side * r, 0.);
            self.masonry(
                p - Vec3::X * 7.,
                p + Vec3::X * 7.,
                base + 33.,
                14.,
                crate::landscape::stone(k),
            );
        }
    }
    pub fn rock_bridge(&mut self, s: f32) {
        let key = s as i32 * 19;
        let sandstone = rgb(0xcc421d);
        let sector = (s / 480.) as i32;
        let rise = if sector == 0 {
            14.
        } else {
            8. + rand(key + 11) * 22.
        };
        let tilt = if sector == 0 {
            5.
        } else {
            rand(key + 5) * 42. - 21.
        };
        let mut last = [Vec3::ZERO; 10];
        // Trace a closed, chipped cross-section over a low catenary.
        // The underside stays above the flight ceiling across the span.
        for j in 0..=48 {
            let u = j as f32 / 24. - 1.;
            let arch = (1. - u.abs().powf(2.4)).max(0.).sqrt();
            let phase = rand(key) * 6.;
            let drift = (u * 3.5 + phase).sin() * 4. + u * tilt;
            let thickness = 6.
                + rand(key + 21) * 7.
                + (1. - arch) * 23.
                + rand(key + j) * 1.3
                + (u * 7. + phase).sin() * 1.6;
            let depth = 6. + (1. - arch) * 11. + rand(key + j * 231) * 2.;
            let ring = [
                (-0.7, 0.),
                (-0.96, 0.16),
                (-1., 0.5),
                (-0.94, 0.64),
                (-1.06, 0.82),
                (-0.82, 1.),
                (0.86, 1.),
                (1., 0.68),
                (1., 0.18),
                (0.74, 0.),
            ]
            .map(|(z, h)| {
                let t = s + z * depth + drift;
                let x = u * (width(0, t) + 10.);
                let y = rim(0, t) - 1.
                    + rise * arch
                    + thickness * h
                    + rand(key + j * 133 + (h * 194.) as i32) * 1.24;
                point(0, t, x, y)
            });
            if j > 0 {
                for l in 0..10 {
                    let b = (l + 1) % 10;
                    self.face(
                        [last[l], last[b], ring[b], ring[l]],
                        sandstone * (0.68 + 0.36 * rand(key + l as i32 * 31 + j / 5)),
                        -0.1,
                        0.,
                    );
                }
            }
            last = ring;
        }
        for side in [-1., 1.] {
            // Massive eroded abutments anchor both ends.
            for n in 0..4 {
                let seed = key + side as i32 * 23 + n;
                let t = s + (n as f32 - 1.5) * 11.;
                let high = rim(0, t) + 11. + rise * 0.67 + rand(seed) * 25.;
                let radius = 14. + rand(seed + 2) * 14.;
                let mut prev = [Vec3::ZERO; 11];
                for (level, (frac, w)) in [
                    (0., 1.),
                    (0.39, 0.94),
                    (0.44, 0.84),
                    (0.62, 0.86),
                    (0.71, 0.8),
                    (0.74, 0.73),
                    (0.95, 0.68),
                    (1., 0.59),
                ]
                .into_iter()
                .enumerate()
                {
                    let ring = std::array::from_fn(|j| {
                        let a = j as f32 * std::f32::consts::TAU / 11.;
                        let d = radius * w * (0.88 + 0.12 * rand(seed * 13 + j as i32));
                        let at = t + d * a.sin();
                        point(
                            0,
                            at,
                            side * (width(0, at) + radius - d * a.cos()),
                            high * frac + rand(seed + j as i32) * 2.,
                        )
                    });
                    if level != 0 {
                        for j in 0..11 {
                            let b = (j + 1) % 11;
                            self.face(
                                [prev[j], prev[b], ring[b], ring[j]],
                                sandstone * (0.75 + rand(seed + level as i32) * 0.24),
                                -0.1,
                                0.,
                            );
                        }
                    }
                    prev = ring;
                }
                for j in 1..10 {
                    self.face(
                        [prev[0], prev[j], prev[j + 1], prev[0]],
                        sandstone,
                        -0.1,
                        0.,
                    );
                }
            }
        }
    }

    // Extrude an X/Y profile with a front, back and exposed soffit.
    fn masonry(&mut self, a: Vec3, b: Vec3, top: f32, depth: f32, c: Vec3) {
        let back = Vec3::NEG_Z * depth;
        let u = a.with_y(top);
        let v = b.with_y(top);
        self.face([a, b, v, u], c, -0.31, 0.);
        self.face([u, v, v + back, u + back], c, -0.31, 0.);
        self.face([a, b, b + back, a + back], c * 0.67, -0.31, 0.);
        self.face([a + back, b + back, v + back, u + back], c, -0.31, 0.);
    }
    pub fn aqueduct(&mut self, s: f32) {
        let stone = rgb(0x85745c);
        let r = width(2, s) + 6.;
        let base = rim(2, s) + 3.;
        let top = base + 29.;
        let center = point(2, s, 0., 0.);
        self.overgrown(center, r, top, base);
        for j in 0..44 {
            let section = |n: i32, offset: f32| {
                let u = (n as f32 / 44. - 0.5) * std::f32::consts::PI;
                center + vec3((r + offset) * u.sin(), base + (22. + offset) * u.cos(), 0.)
            };
            let a = section(j, 0.);
            let b = section(j + 1, 0.);
            self.masonry(a, b, top, 13., stone);
            let lip = Vec3::Z * 0.95;
            self.face(
                [
                    a + lip,
                    b + lip,
                    section(j + 1, 4.) + lip,
                    section(j, 4.) + lip,
                ],
                stone * (0.9 + 0.4 * rand(j)),
                -0.32,
                0.,
            );
            self.face([a, b, b + lip, a + lip], stone * 0.61, -0.31, 0.);
        }
        for side in [-1., 1.] {
            let p = center + side * Vec3::X * r;
            self.masonry(p - Vec3::X * 6., p + Vec3::X * 6., top, 13., stone);
            for sign in [-1., 1.] {
                let edge = p + Vec3::X * sign * 6.;
                self.masonry(edge, edge - Vec3::Z * 13., top, 0., stone);
            }
        }
        // A pair of smaller side spans carries the channel into the hills.
        for side in [-1., 1.] {
            for n in 0..16 {
                let arc = |l: i32| {
                    let u = (l as f32 / 16. - 0.5) * std::f32::consts::PI;
                    center + vec3(side * (r + 28. + 23. * u.sin()), base + 17. * u.cos(), 0.)
                };
                self.masonry(arc(n), arc(n + 1), top, 13., stone);
            }
            let foot = center + Vec3::X * side * (r + 51.);
            self.masonry(foot, foot + Vec3::X * side * 18., top, 13., stone);
        }
        let r = r + 69.;
        let count = (2. * r / 10.).ceil() as i32;
        let half = r / count as f32;
        for j in 0..count {
            let x = (j as f32 * 2. + 1.) * half - r;
            let p = center + vec3(x, top, -2.);
            if ruined(s, x / r) {
                let seed = s as i32 + j * 31;
                let h = 1. + rand(seed).powi(2) * 7.;
                self.masonry(
                    p - Vec3::X * half,
                    p - Vec3::X * (half - 2.3),
                    top + h,
                    9.,
                    stone,
                );
                for n in 0..4 {
                    self.boulder(
                        p + vec3(
                            (rand(seed + n) * 2. - 1.) * half,
                            1.,
                            -rand(seed + 23 + n) * 5.,
                        ),
                        0.75 + rand(n + seed + 81) * 1.93,
                        stone,
                        seed + n,
                    );
                }
                continue;
            }
            let coping = p + vec3(-half, 10., 2.6);
            self.masonry(
                coping,
                coping + Vec3::X * half * 2.,
                top + 12.,
                14.,
                stone * 1.2,
            );
            for n in 0..10 {
                let arc = |l: i32| {
                    let u = (l as f32 / 10. - 0.5) * std::f32::consts::PI;
                    p + vec3((half - 1.1) * u.sin(), 5. + 4.1 * u.cos(), 0.)
                };
                self.masonry(arc(n), arc(n + 1), top + 11., 9., stone);
            }
            for side in [-1., 1.] {
                let edge = p + Vec3::X * side * half;
                self.masonry(edge, edge - side * Vec3::X * 1.1, top + 11., 9., stone);
                let inner = edge - side * Vec3::X * 1.1;
                self.face(
                    [
                        inner,
                        inner + Vec3::Y * 5.,
                        inner + vec3(0., 5., -9.),
                        inner - Vec3::Z * 9.,
                    ],
                    stone,
                    -0.31,
                    0.,
                );
            }
        }
        {
            let h = top;
            let a = center + vec3(-r, h - 1., 0.6);
            self.masonry(a, a + Vec3::X * r * 2., h + 1., 14., stone * 1.2);
        }
    }
}

impl Gfx {
    // The sheets bow out from a lip and accelerate into the pool. Q.x runs
    // across each sheet and Q.y measures distance below its source.
    pub fn falls(&mut self, i: i32, side: f32) {
        let seed = i * 327 + side as i32;
        let s = 12. * i as f32;
        let height = rim(2, s) * (0.65 + rand(seed) * 0.31);
        let half = 8. + rand(seed + 1) * 8.;
        let mut pool = Vec3::ZERO;
        for n in 0..3 {
            let key = seed * 17 + n * 33;
            let start = s + if n == 0 {
                0.
            } else {
                (n as f32 * 2. - 3.) * half * 1.42
            };
            let w = if n == 0 { half } else { half * 0.41 };
            let h = if n == 0 {
                height
            } else {
                height * (0.44 + rand(key) * 0.46)
            };
            // Keep the rock crown below the sheet even on the widest falls.
            for j in -2..=2 {
                let t = start + w * j as f32 * 0.45;
                let r = (w * 0.36).clamp(1.6, 5.);
                let ledge = point(2, t, side * (width(2, t) + 1.8), h - r * 1.2);
                self.boulder(ledge, r, rgb(0x303732), key + j * 17);
            }
            for col in 0..6 {
                let sheet = |j: i32, l: i32| {
                    let u = j as f32 / 3. - 1.;
                    let t = l as f32 / 8.;
                    let s = start + u * w;
                    let bank =
                        crate::landscape::banks(2, (s / 6.).round() as i32)[(side > 0.) as usize];
                    let lip = center(2, s) + side * (width(2, s) + 1.7);
                    let delta = ((lip - bank.x) * side + 2.).clamp(8., 20.);
                    let x = lip - side * (t.powf(0.82) * delta + 0.69 * rand(key + j));
                    (
                        vec3(x, h * (1. - t * t), -s),
                        vec3(u, h * t * t, key as f32),
                    )
                };
                for l in 0..8 {
                    let a = sheet(col, l);
                    let b = sheet(col + 1, l);
                    let c = sheet(col + 1, l + 1);
                    let d = sheet(col, l + 1);
                    for (p, q) in [a, b, c, a, c, d] {
                        self.translucent.extend(p.to_array());
                        self.translucent
                            .extend([-side, 0., 0., 1., 1., 1., -6., 0.]);
                        self.translucent.extend(q.to_array());
                    }
                }
                let p = sheet(col, 8).0;
                if n == 0 && col == 3 {
                    pool = p;
                }
                self.spray_cloud(
                    p + Vec3::Y * 2.1,
                    vec3(5., 0., 3.),
                    5. + rand(key + col) * 3.,
                    key + col,
                );
                self.spray_cloud(p, Vec3::Z * 6., 4., key + col * 13);
            }
        }
        self.spray_cloud(pool + Vec3::Y * 4., Vec3::X * 19., 10., seed + 25);
    }
    fn spray_cloud(&mut self, p: Vec3, w: Vec3, h: f32, seed: i32) {
        for (u, v) in [
            (-1., -1.),
            (1., -1.),
            (1., 1.),
            (-1., -1.),
            (1., 1.),
            (-1., 1.),
        ] {
            self.translucent
                .extend((p + w * u + Vec3::Y * v * h).to_array());
            self.translucent
                .extend([0., 1., 0., 1., 1., 1., -7., 0., u, v, rand(seed)]);
        }
    }
}

impl Gfx {
    pub fn needle(&mut self, k: usize, p: Vec3, seed: i32) {
        let rock = crate::landscape::stone(k);
        // A tapered stack of harder cap rock and recessed, weathered seams
        // around the same 6 m radius obstacle used by the flight simulation.
        for piece in 0..6 {
            let key = seed + piece * 131;
            let angle = piece as f32 * 2.4 + rand(seed + 38);
            let dir = vec3(angle.cos(), 0., angle.sin());
            let main = piece == 0;
            let r = if main { 5.21 } else { 1.81 + rand(key) * 1.42 };
            let origin = if main { p } else { p + dir * 4.57 };
            let height = if main { 32. } else { 6. + rand(key + 14) * 20. };
            let mut last = [Vec3::ZERO; 11];
            for (l, (y, scale)) in [
                (0f32, 1.37),
                (0.22, 1.04),
                (0.3, 1.09),
                (0.35, 0.92),
                (0.66, 0.88),
                (0.71, 1.),
                (0.81, 0.97),
                (0.87, 0.82),
                (0.9, 0.98),
                (0.97, 0.95),
                (1., 0.72),
            ]
            .into_iter()
            .enumerate()
            {
                let ring = std::array::from_fn(|j| {
                    let a = j as f32 * std::f32::consts::TAU / 11.;
                    let radius = r * scale * (0.82 + rand(key + 17 * j as i32) * 0.36);
                    let w = if k == 1 {
                        radius * (1. - 0.69 * y.powi(4))
                    } else {
                        radius
                    };
                    let cap = (rand(key + 37 + j as i32) - 0.5) * if k == 1 { 3.2 } else { 1.54 };
                    origin
                        + vec3(a.cos() * w, height * y + cap, a.sin() * w)
                        + dir * y * if k == 1 { 2.1 } else { 0.79 }
                });
                if l > 0 {
                    let c = if k == 1 && l == 10 {
                        Vec3::ONE
                    } else {
                        rock * (0.68 + rand(key + l as i32) * 0.4)
                    };
                    for j in 0..11 {
                        let b = (j + 1) % 11;
                        self.face([last[j], last[b], ring[b], ring[j]], c, -0.1, 0.);
                    }
                }
                last = ring;
            }
            for j in 1..10 {
                self.face([last[0], last[j], last[j + 1], last[0]], rock, -0.1, 0.);
            }
            if !main && k != 1 {
                self.bush(origin + Vec3::Y * height, r, key, k == 0);
            }
            for j in 0..4 {
                let position = p
                    + dir * (6.2 + rand(key + j) * 3.5)
                    + dir.cross(Vec3::Y) * (j as f32 * 1.7 - 2.8);
                self.boulder(position, 1.1 + rand(key + 20 + j) * 2.7, rock, key + j);
            }
        }
    }
}

impl Gfx {
    pub fn marker(&mut self, k: usize, s: f32, side: f32) {
        let steel = rgb(0x384147);
        let centre = point(k, s, side * (width(k, s) - 1.6), 18.);
        let local = |x, y, z| centre + vec3(x * side, y, z + x * 0.28);
        for y in [-2.5, 2.5] {
            self.line(local(-4.5, y, -0.58), local(13., y, -0.58), 0.32, steel, 0.);
            self.line(
                local(2., y, -0.58),
                local(10., y * 2.6, -0.58),
                0.24,
                steel,
                0.,
            );
        }
        let corners = [(-5., -3.5), (5., -3.5), (5., 3.5), (-5., 3.5)];
        self.face(
            corners.map(|(x, y)| local(x, y, 0.)),
            rgb(0x0a1014),
            0.79,
            0.,
        );
        self.face(corners.map(|(x, y)| local(x, y, -0.54)), steel, 0.79, 0.);
        for j in 0..4 {
            let (x, y) = corners[j];
            let (u, v) = corners[(j + 1) % 4];
            self.face(
                [
                    local(x, y, 0.),
                    local(u, v, 0.),
                    local(u, v, -0.54),
                    local(x, y, -0.54),
                ],
                steel,
                0.79,
                0.,
            );
            self.line(local(x, y, 0.), local(u, v, 0.), 0.12, rgb(0x827c6a), 0.);
            let bolt = local(x * 0.92, y * 0.87, 0.02);
            self.line(bolt, bolt + Vec3::Z * 0.11, 0.16, rgb(0xa0a199), 0.);
        }
        for x in [-3.97, -1.08, 1.81] {
            for sign in [-1., 1.] {
                self.face(
                    [
                        local(x, 0., 0.05),
                        local(x + 1.55, 0., 0.05),
                        local(x + 3.55, sign * 2.72, 0.05),
                        local(x + 2., sign * 2.72, 0.05),
                    ],
                    rgb(0xff9003),
                    0.,
                    0.84,
                );
            }
        }
    }
}
