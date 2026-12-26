use crate::shapes as art;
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
pub fn aerial_heading(viewport: usize, t: f32) -> Vec3 {
    let side = if viewport.is_multiple_of(2) { 1. } else { -1. };
    let angle = side * (0.55 * (0.49 * t - 0.9).sin());
    vec3(angle.sin(), 0., -angle.cos())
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
        self.terrain(k, s, false, true);
    }
    fn terrain(&mut self, k: usize, s: f32, reverse: bool, launched: bool) {
        self.show_field = k == 0 && self.field.is_some();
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
        for (station, banner) in [(158., &art::START), (LENGTH[k], &art::FINISH)] {
            if (s - station).abs() > 1200. {
                continue;
            }
            let span = width(k, station) + 0.8;
            let height = (rim(k, station) + 2.) / 44.;
            let base = point(k, station, 0., 0.);
            if station != LENGTH[k] {
                self.stamp(
                    if launched { &art::GO } else { &art::HOLD },
                    base,
                    Mat3::from_diagonal(vec3(span / 50., height, 1.)),
                    1.,
                );
            }
            // Keep both supports outside the flyable volume.
            for side in [-span, span] {
                self.stamp(
                    &art::PYLON,
                    base + Vec3::X * side,
                    Mat3::from_diagonal(vec3(1., height, 1.)),
                    1.,
                );
            }
            self.stamp(
                banner,
                base,
                Mat3::from_diagonal(vec3(span / 50., height, 1.)),
                1.,
            );
        }
    }
    pub fn station(&mut self, k: usize, i: i32, step: i32) {
        let stone = crate::landscape::stone(k);
        let dist = i as f32 * 12.;

        let mapped = crate::vector::active(k, i);
        if !mapped {
            self.channel(k, i, step);
        }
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
            if mapped {
                crate::vector::draw(self, i, side, step);
                if step == 0 {
                    self.plant(k, i, side);
                }
                if step <= 51 && i % 8 == 0 && dist >= 0. && dist < LENGTH[k] {
                    self.marker(k, dist, side);
                }
                continue;
            }
            // The elevated approach and exit cameras can see between the
            // distant spires. Continue the ground underneath them.
            if dist < 1250. || dist > LENGTH[k] - 300. {
                let shelf = |j: i32, r: f32| {
                    let s = j as f32 * 12.;
                    let h = if r == 0. {
                        8.
                    } else {
                        21. + 13. * (s / 77. + r / 26.).sin() + 4. * rand(j)
                    };
                    point(k, s, side * (width(k, s) + 2. + r), h)
                };
                for [inner, outer] in [[0., 49.], [49., 147.], [147., 360.], [360., 1100.]] {
                    self.face(
                        [
                            shelf(i, inner),
                            shelf(i + 1, inner),
                            shelf(i + 1, outer),
                            shelf(i, outer),
                        ],
                        stone * 0.75,
                        -0.1,
                        0.,
                    );
                }
            }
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
            if i % 8 == 0 && dist >= 0. && dist < LENGTH[k] {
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
        let tint = art::FX.nozzle[burner as usize];
        let flicker = 1. + 0.035 * (time * 92. + root.x).sin();
        for v in art::NOZZLE.iter() {
            let p = Vec3::from_slice(v);
            let extent = if burner { 1.14 } else { 1. };
            self.plume
                .extend((root + q * (p * vec3(extent, extent, 1.))).to_array());
            self.plume.extend([
                0.,
                1.,
                0.,
                tint.x,
                tint.y,
                tint.z,
                -5.,
                0.,
                p.x / v[6],
                p.y / v[6],
                v[10] * flicker,
            ]);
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
        self.strip(
            &art::TRACER,
            [start - cap, end + cap],
            [across * radius; 2],
            Vec3::ONE,
            [alpha; 2],
        );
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
        self.race_view(r, id, id, None)
    }
    pub fn race_view(&mut self, r: &Race, viewport: usize, id: usize, aerial: Option<f32>) -> Mat4 {
        let a = &r.pilots[id];
        let s = -a.p.z;
        let k = r.k;

        let forward = a.wreck.as_ref().map_or_else(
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
        let impact = a.wreck.as_ref().and_then(|w| {
            w.impact.map(|at| {
                let t = (r.tick - at) as f32 * DT;
                let drift = w.rebound * ((1. - (-2.8 * t).exp()) / 2.8);
                eye += drift * 0.68 + (Vec3::Y * 7. - forward * 4.) * (1. - (-7. * t).exp());
                a.p + drift + Vec3::Y * (1. - 8. * t * t)
            })
        });
        if r.time >= 0. && a.end == 0. {
            eye.y = eye.y.min(rim(k, -eye.z) - 0.4);
        }
        let wall = |side| crate::vector::wall(k, -eye.z, eye.y, side) - side * 2.;
        eye.x = eye.x.clamp(wall(-1.), wall(1.));
        let mut look = a.p + forward * 15. + Vec3::Y * (1.8 + 8. * pitch);
        if let Some(target) = impact {
            look = target;
        }
        if r.time < 0. {
            let u = -r.time / 3.;
            eye += vec3(if id < 2 { 1. } else { -1. }, 1., 1.) * u * u * 11.;
            look = look.lerp(a.p + Vec3::Y * 1.5, u);
        }
        if a.end > 0. {
            let t = (r.time - a.end).clamp(0., FLYAWAY);
            let lag = 34. * t * t;
            let behind = s - lag - 13.;
            let u = (t * 2.).min(1.);
            let side = if id < 2 { -1. } else { 1. };
            let target = vec3(a.p.x + side * 0.3 * lag, a.p.y - 0.09 * lag + 4., -behind);
            eye = eye.lerp(target, u * u * (3. - 2. * u));
            look = look.lerp(a.p, u);
        }
        if let Some(t) = aerial {
            // World-stable heading keeps the ground steady during rolls and impacts.
            let heading = aerial_heading(viewport, t);
            let height = 59. + 8. * (0.72 * t).cos() + (1. - aspect).max(0.) * 35.;
            eye = a.p + Vec3::Y * height - heading * 18.;
            look = a.p + heading * 9.;
        }
        self.terrain(k, -eye.z, a.velocity.z > 0., r.time >= 0.);
        for b in &r.bursts {
            let age = b.age(r.tick);
            if age < 0.3 {
                let kick = (1. - eye.distance(b.p) / 70.).max(0.) * (-12. * age).exp();
                look += vec3((age * 104.).sin(), (age * 78.).cos(), 0.) * kick * 0.58;
            }
        }
        for d in &r.drops {
            if d.delay <= 0. && d.p.distance(eye) < 450. {
                self.model(
                    4 + d.ammo as usize,
                    d.p,
                    Quat::from_rotation_y(-0.2 + 0.1 * (r.time * 1.9 + d.p.z).sin()),
                    3.4,
                );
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
        let fov: f32 = if aerial.is_some() {
            0.85
        } else if a.end > 0. {
            1.1 - 0.32 * ((r.time - a.end) / FLYAWAY).clamp(0., 1.)
        } else if a.burn {
            1.25
        } else {
            1.1
        };
        let focus = self.rect[3] as f32 / (2. * (fov * 0.5).tan());
        let view = (look - eye).normalize();
        for (i, b) in r.pilots.iter().enumerate() {
            if b.grounded()
                || b.p.distance(eye) > 480.
                || b.end > 0. && r.time - b.end > FLYAWAY && i != id
            {
                continue;
            }
            let q = b.rot();
            if let Some(w) = &b.wreck {
                self.damaged(b, w);
                let socket = if !w
                    .damage
                    .attached(crate::asset::cage(b.ship).nearest(SOCKETS[b.ship][5]))
                {
                    vec3(0., 0., 1.8)
                } else {
                    SOCKETS[b.ship][5]
                };
                let socket = w.damage.fragments[0].shape.transform_point3(socket);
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
                let low = &mut self.distant[viewport][i];
                *low = pixels < if *low { 150. } else { 120. };
                if *low {
                    frame.use_low();
                }
            }
            self.mounted_missiles(b.ship, eye, b.p, q, i, b.rockets);
            let tint = |on: bool| art::FX.trail[on as usize];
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
                let mut strength = b.condensation;
                for (j, &(pos, rot, burn, load)) in b.trail.iter().enumerate() {
                    let next = pos + rot * engine;
                    let w = 1. - j as f32 / 36.;
                    let across = rot * Vec3::X;
                    let rad = art::FX.widths[burn as usize];
                    let c = tint(burn);
                    self.strip(
                        &art::WAKE,
                        [last, next],
                        [prev_side * rad, across * rad],
                        c,
                        [w * w; 2],
                    );
                    prev_side = across;
                    let edge = pos + rot * wing;
                    let next_strength = load * (1. - j as f32 / 18.).max(0.).powi(2);
                    self.contrail(tip, edge, strength, next_strength);
                    strength = next_strength;
                    last = next;
                    tip = edge;
                }
            }
            if b.flare > 3.8 {
                let t = 5. - b.flare;
                let (count, dispersion, width) = art::FX.chaff;
                let (origin, velocity) = b.release;
                let center =
                    origin + velocity * ((1. - (-4. * t).exp()) / 4.) - Vec3::Y * 4.9 * t * t;
                for j in 0..count {
                    let p = center
                        + vec3(rand(j * 123) - 0.5, rand(j * 11) - 0.5, rand(j * 55) + 0.7)
                            * t
                            * dispersion;
                    self.filament(&art::CHAFF, p, p + Vec3::Z, width);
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
            let life = |t: f32| 1. - (age + t) / WAKE_TICKS as f32;
            let fade = [life(1.), life(0.)];
            self.strip(
                &art::WAKE,
                [e.from, e.to],
                fade.map(|l| across * (0.8 - 0.48 * l)),
                color,
                fade.map(|l| l * l * 0.72),
            );
        }
        self.explosions(r, eye);
        self.world(eye, look, sky(k), r.time, fov)
    }
}

#[test]
fn missile_budget_including_wake() {
    let model = crate::asset::MISSILE.geometry(0).indices.len() / 3;
    assert!(model + art::GLOW.len() / 3 + art::WAKE.len() / 3 * WAKE_TICKS as usize <= 1000);
}
