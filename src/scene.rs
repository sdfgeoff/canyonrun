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
    pub fn mounted_missiles(
        &mut self,
        ship: usize,
        eye: Vec3,
        p: Vec3,
        q: Quat,
        owner: usize,
        count: i32,
    ) {
        for local in SOCKETS[ship][1..5].iter().take(count.max(0) as usize) {
            self.missile_pose(eye, p + q * *local, q, missile_color(owner), false);
        }
    }

    pub fn canyon(&mut self, k: usize, s: f32) {
        self.terrain(k, s, false);
    }
    fn terrain(&mut self, k: usize, s: f32, reverse: bool) {
        self.light.biome = k;
        self.light.station = s;

        let origin = point(k, s, 0., 0.);
        let corners = [
            vec3(-1160., 0., -1160.),
            vec3(1160., 0., -1160.),
            vec3(1160., 0., 1160.),
            vec3(-1160., 0., 1160.),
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
        self.strips(k, s, reverse);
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
    pub fn station(&mut self, k: usize, i: i32, step: i32) {
        let stone = crate::landscape::stone(k);
        let dist = i as f32 * 12.;

        self.channel(k, i, step);
        if crate::landmarks::span_at(k, i) {
            if step >= 52 {
                self.far_span(k, dist);
            } else if k == 0 {
                self.rock_bridge(dist);
            } else {
                self.aqueduct(dist);
            }
        }
        for side in [-1., 1.] {
            if step > 51 {
                let p = |j: i32, h| crate::landscape::edge(k, i + j, side, h);
                self.face([p(0, 0), p(1, 0), p(1, 15), p(0, 15)], stone, -0.1, 0.);
                continue;
            }
            if k == 3 {
                self.colonnade(i, side, step == 0);
                if crate::landmarks::cascade_at(k, i, side) {
                    self.overflow(i, side);
                }
            } else if k == 1 {
                self.glacier(i, side, step == 0);
            } else {
                self.cliff(k, i, side);
            }
            if k == 2 && crate::landmarks::cascade_at(k, i, side) {
                self.falls(i, side);
            }
            if step < 39 {
                self.plant(k, i, side);
            }
            if i % 8 == 0 {
                self.marker(k, dist, side);
            }
        }
        if i > 0 && i % PILLAR_STEPS == 0 && dist < LENGTH[k] - 40. {
            let p = pillar(k, i / PILLAR_STEPS);
            if k == 3 {
                self.spire(p, i);
                return;
            }
            if k == 2 {
                for l in 0..15 {
                    let angle = l as f32 * 2.4;
                    let top = p + vec3(4. * angle.sin(), 32., 4. * angle.cos());
                    self.bush(top, 1.1 + rand(i + l) * 2.7, i + l, false);
                    self.vines(top + Vec3::Z * 2., 1.7, 4. + rand(i + 3 * l) * 11., l + i);
                }
            }
            self.needle(k, p, i);
        }
    }
    // Cross-sections of the hot gas column. The first slices sit inside
    // the petals, so the near lip masks them naturally at oblique angles.
    fn exhaust_light(&mut self, root: Vec3, q: Quat, burner: bool, time: f32) {
        let tint = if burner {
            vec3(1., 0.29, 0.046)
        } else {
            vec3(0.068, 0.36, 1.)
        };
        let flicker = 1. + 0.035 * (time * 92. + root.x).sin();
        for (offset, radius, power) in [
            (-0.146, 0.65, 0.62),
            (0.005, 0.64, 0.88),
            (0.139, 0.71, 0.65),
            (0.24, 1.04, 0.21),
            (0.391, 0.68, 0.23),
        ] {
            let p = root + q * Vec3::Z * offset;
            let extent = radius * if burner { 1.14 } else { 1. };
            for (x, y) in [
                (-1., -1.),
                (1., -1.),
                (1., 1.),
                (-1., -1.),
                (1., 1.),
                (-1., 1.),
            ] {
                self.plume
                    .extend((p + q * vec3(x * extent, y * extent, 0.)).to_array());
                self.plume.extend([
                    0.,
                    1.,
                    0.,
                    tint.x,
                    tint.y,
                    tint.z,
                    -5.,
                    0.,
                    x,
                    y,
                    power * flicker,
                ]);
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
        let fov: f32 = if a.burn { 1.25 } else { 1.1 };
        let focus = self.rect[3] as f32 / (2. * (fov * 0.5).tan());
        let view = (look - eye).normalize();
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
                    SOCKETS[b.ship][5]
                };
                self.engine_fire(b, socket, r.time, i == id);
                continue;
            }
            self.powered_model(
                b.ship,
                b.p,
                q,
                1.,
                b.surfaces.extend(if b.burn { 2. } else { 1. }),
            );
            if i != id {
                let frame = &mut self.frames[b.ship];
                let depth = (b.p - eye).dot(view).max(1.);
                // Keep independent hysteresis for each camera and opponent.
                let pixels = frame.span * focus / depth;
                let low = &mut self.distant[id][i];
                *low = pixels < if *low { 150. } else { 120. };
                if *low {
                    frame.use_low();
                }
            }
            self.mounted_missiles(b.ship, eye, b.p, q, i, b.rockets);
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
                let mirror = vec3(side, 1., 1.);
                let engine = SOCKETS[b.ship][5] * mirror;
                if b.fire_time > 0. && side > 0. {
                    self.engine_fire(b, engine, r.time, i == id);
                }
                let mut last = b.p + q * engine;
                self.exhaust_light(last, q, b.burn, r.time);
                let mut prev_side = q * Vec3::X;
                let wing = SOCKETS[b.ship][6] * mirror;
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
        self.world(eye, look, sky(k), r.time, fov)
    }
}

#[test]
fn missile_budget_including_wake() {
    let bytes = include_bytes!("../assets/missile.mesh");
    assert_eq!(bytes.len() % (11 * 4 * 3), 0);
    let model = bytes.len() / (11 * 4 * 3);
    assert!(model + 4 + 2 * WAKE_TICKS as usize <= 1000);
}
