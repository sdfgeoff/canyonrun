pub const FOV: f32 = 1.1;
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
pub fn sky() -> Vec3 {
    crate::lighting::Environment::default().fog.into()
}
pub(crate) use crate::sim::rand;
fn chase_fov(speed: f32, stats: FlightStats) -> f32 {
    let u = ((speed - stats.cruise) / (stats.burner - stats.cruise)).clamp(0., 1.);
    FOV + (1.25 - FOV) * u * u * (3. - 2. * u)
}
impl Gfx {
    pub fn mounted_missiles(&mut self, ship: usize, p: Vec3, q: Quat, owner: usize, count: i32) {
        for local in SOCKETS[ship][1..5].iter().take(count.max(0) as usize) {
            self.missile_pose(p + q * *local, q, missile_color(owner), false);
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
                0.,
                0.,
                p.x / v[6],
                p.y / v[6],
                v[10] * flicker,
                crate::render::Kind::Glow.tag(),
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
        self.missile(pos, Vec3::NEG_Z, missile_color(0), true);
        self.world(eye, throat, sky(), 0., 0.54);
    }
    pub fn missile_preview(&mut self) {
        let mid = vec3(0., 27., -56.);
        let eye = mid + vec3(-5., 0.25, 2.6);
        for i in 0..4 {
            let pos = mid + vec3(0., (1.5 - i as f32) * 0.81, 0.);
            self.missile(pos, Vec3::NEG_Z, missile_color(i), true);
        }
        self.world(eye, mid + Vec3::Z * 0.55, sky(), 0., 0.66);
    }
    pub fn pickup(&mut self, p: Vec3, ammo: bool, time: f32) {
        self.pickup_model(
            ammo,
            p,
            Quat::from_rotation_y(-0.2 + 0.1 * (time * 1.9 + p.z).sin()),
            3.4,
        );
        self.lamps.push((
            p,
            if ammo {
                vec3(8., 3., 0.)
            } else {
                vec3(0., 9., 4.)
            },
            14.,
        ));
    }
    pub fn race(&mut self, r: &Race, id: usize) -> Mat4 {
        self.race_view(r, id, id, None)
    }
    pub fn race_view(&mut self, r: &Race, viewport: usize, id: usize, aerial: Option<f32>) -> Mat4 {
        let a = &r.pilots[id];

        let fog = r.track.environment.fog.into();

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
            eye.y = eye.y.min(r.track.ceiling - 0.4);
        }
        if let Some((t, _)) = r.track.sweep(a.p, eye, 0.1) {
            eye = a.p.lerp(eye, (t - 0.03).max(0.));
        }
        let mut look = a.p + forward * 15. + Vec3::Y * (1.8 + 8. * pitch);
        if let Some(target) = impact {
            look = target;
        }
        if r.time < 0. {
            let u = -r.time / 3.;
            eye += vec3(if id < 2 { 1. } else { -1. }, 1., 1.) * u * u * 11.;
            look = look.lerp(a.p + Vec3::Y * 1.5, u * u * (3. - 2. * u));
        }
        if a.end > 0. {
            let t = (r.time - a.end).clamp(0., FLYAWAY);
            let lag = 34. * t * t;

            let u = (t * 2.).min(1.);
            let side = if id < 2 { -1. } else { 1. };
            let target = a.p - forward * (lag + 13.)
                + forward.cross(Vec3::Y) * side * 0.3 * lag
                + Vec3::Y * (4. - 0.09 * lag);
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
        r.track.draw(self, eye, look, r.time);
        for b in &r.bursts {
            let age = b.age(r.tick);
            if age < 0.3 {
                let kick = (1. - eye.distance(b.p) / 70.).max(0.) * (-12. * age).exp();
                look += vec3((age * 104.).sin(), (age * 78.).cos(), 0.) * kick * 0.58;
            }
        }
        for d in &r.drops {
            if d.delay <= 0. && d.p.distance(eye) < 450. {
                self.pickup(d.p, d.ammo, r.time);
            }
        }
        let mut fov = chase_fov(a.speed, FLEET[a.ship].stats);
        if aerial.is_some() {
            fov = 0.85;
        } else if a.end > 0. {
            fov += (0.78 - fov) * ((r.time - a.end) / FLYAWAY).clamp(0., 1.);
        }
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
            // Downwash follows the recent path, including opponents. Only
            // the visual surface responds. Flight and collision stay unchanged.
            let water = r.track.environment.water;
            if water.flood && water.ripples > 0. {
                if let Some(&(tail, ..)) = b.trail.back() {
                    if let Some(wake) = downwash(b.p, tail, water.level) {
                        self.light.wakes.push(wake);
                    }
                }
            }
            self.mounted_missiles(b.ship, b.p, q, i, b.rockets);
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
            if b.chaff_active() {
                let (count, dispersion, width) = art::FX.chaff;
                for (n, &(tick, origin, velocity)) in b.releases.iter().enumerate() {
                    let t = (r.tick - tick) as f32 * DT;
                    if t >= 0.5 {
                        continue;
                    }
                    let forward = velocity.normalize_or(Vec3::NEG_Z);
                    let side = forward.cross(Vec3::Y).normalize_or(Vec3::X);
                    let up = side.cross(forward);
                    let center =
                        origin + velocity * ((1. - (-4. * t).exp()) / 4.) - Vec3::Y * 4.9 * t * t;
                    for j in 0..count {
                        let k = j + count * n as i32;
                        let sign = if j % 2 == 0 { 1. } else { -1. };
                        let fan = side * sign * (0.3 + rand(k * 123)) + up * (rand(k * 11) - 0.08)
                            - forward * rand(k * 55);
                        let p = center + side * sign * 1.8 + fan * dispersion * t;
                        let glint = (t * 42. + k as f32).sin();
                        self.filament(
                            &art::CHAFF,
                            p,
                            p + (fan + up * glint) * 0.22,
                            width * (0.55 + 0.34 * glint) * (1. - 2. * t),
                        );
                    }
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
            self.missile(b.p, dir, color, burning);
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
        self.world(eye, look, fog, r.time, fov)
    }
}

#[test]
fn missile_budget_including_wake() {
    let model = crate::asset::MISSILE.geometry(0).indices.len() / 3;
    assert!(
        model
            + crate::asset::Model::new(include_bytes!("../assets/models/missile_glow.glb"))
                .geometry(0)
                .indices
                .len()
                / 3
            + art::WAKE.len() / 3 * WAKE_TICKS as usize
            <= 1000
    );
}

#[test]
fn chase_lens_follows_airspeed() {
    for stats in FLEET.iter().map(|f| f.stats) {
        let mut prev = FOV;
        for i in 0..=100 {
            let next = chase_fov(
                stats.cruise + (stats.burner - stats.cruise) * i as f32 / 100.,
                stats,
            );
            assert!((prev..=prev + 0.003).contains(&next));
            prev = next;
        }
        assert_eq!(prev, 1.25);
    }
}

fn downwash(nose: Vec3, tail: Vec3, level: f32) -> Option<[f32; 8]> {
    let delta = tail.xz() - nose.xz();
    let len = delta.length();
    let clearance = |p: Vec3| ((p.y - level) / 21.).clamp(0., 1.);
    let (a, b) = (clearance(nose), clearance(tail));
    if len < 1. || (a >= 1. && b >= 1.) {
        return None;
    }
    let dir = delta / len;
    Some([
        nose.x,
        nose.z,
        dir.x,
        dir.y,
        len.recip(),
        1. - a,
        1. - b,
        (len / 32.).min(1.),
    ])
}
#[test]
fn wake_follows_low_segments() {
    let p = vec3(3., 8., 4.);
    assert!(downwash(p, p, 1.).is_none());
    assert!(downwash(p, p + Vec3::Z * 36., -15.).is_none());
    let w = downwash(p, p + vec3(0., 20., 36.), 1.).unwrap();
    assert_eq!(&w[..4], &[3., 4., 0., 1.]);
    assert!((w[5] - 2. / 3.).abs() < 1e-5 && w[6] == 0.);
}
