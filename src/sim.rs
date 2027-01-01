use crate::editor::runtime::Track;
use crate::wreck::{self, Cause, Separation, Wreck};
use glam::*;
use std::collections::VecDeque;
use std::sync::Arc;
// Gun, inner R/L, outer R/L, starboard exhaust and starboard wingtip.
pub static SOCKETS: std::sync::LazyLock<[[Vec3; 7]; FIGHTERS]> =
    std::sync::LazyLock::new(|| std::array::from_fn(crate::asset::sockets));
pub const DT: f32 = 1. / 120.;
// Integer 48 kHz clock shared by weapon cadence, first-step travel and sample playback.
pub const CLOCK: u64 = 48_000;
pub const STEP: u64 = CLOCK / 120;
const PERIOD: u64 = CLOCK * 60 / 3000;
pub const MOTOR: u64 = 4 * CLOCK;
// Fixed reference in metres per second, independent of environment.
const MACH: f32 = 343.;
pub const CRUISE: f32 = 1000. / 3.6;
#[derive(Clone, Copy)]
pub struct FlightStats {
    pub cruise: f32,
    pub burner: f32,
    pub turn: f32,  // degrees per second at full bank and cruise
    pub climb: f32, // commanded vertical speed in m/s
}
pub struct Fighter {
    pub name: &'static str,
    pub model: &'static str,
    pub stats: FlightStats,
}
pub const FIGHTERS: usize = FLEET.len();
pub const FLEET: &[Fighter] = &[
    Fighter {
        name: "Arrow",
        model: "arrow",
        stats: FlightStats {
            cruise: CRUISE,
            burner: 2. * MACH,
            turn: 62.,
            climb: 48.,
        },
    },
    Fighter {
        name: "Volt",
        model: "volt",
        stats: FlightStats {
            cruise: 980. / 3.6,
            burner: 2.08 * MACH,
            turn: 60.,
            climb: 52.,
        },
    },
    Fighter {
        name: "Comet",
        model: "comet",
        stats: FlightStats {
            cruise: 1040. / 3.6,
            burner: 2.03 * MACH,
            turn: 58.,
            climb: 45.,
        },
    },
    Fighter {
        name: "Swift",
        model: "swift",
        stats: FlightStats {
            cruise: 965. / 3.6,
            burner: 1.95 * MACH,
            turn: 67.,
            climb: 50.,
        },
    },
];
pub const MISSILE_SPEED: f32 = 2.5 * MACH;
const MISSILE_DAMAGE: f32 = 100.;
const GUN_DAMAGE: f32 = 10.;
const RESPAWN_TICKS: u64 = CLOCK / STEP;
const BULLET_SPEED: f32 = 1000.;
const ROUND_RADIUS: f32 = 0.04;

pub const FLYAWAY: f32 = 2.5;
#[derive(Default, Clone, Copy)]
pub struct Input {
    pub x: f32,
    pub y: f32,
    pub boost: bool,
    pub gun: bool,
    pub missile: bool,
    pub chaff: bool,
}
#[derive(Clone)]
pub struct Pilot {
    pub distance: f32,
    pub p: Vec3,
    pub velocity: Vec3,
    pub speed: f32,
    pub roll: f32,
    pub surfaces: Vec2,
    pub hull: f32,
    pub fuel: f32,
    pub ammo: i32,
    pub rockets: i32,
    pub chaff_left: u8,
    chaff_held: bool,
    chaff_time: f32,
    chaff_failed: bool,
    tracking: Option<(usize, u64)>,
    pub releases: Vec<(u64, Vec3, Vec3)>,
    pub burn: bool,
    pub wreck: Option<Wreck>,
    pub flash: f32,
    pub end: f32,
    pub ship: usize,
    fire: u64,
    lock: f32,
    pub condensation: f32,
    pub trail: VecDeque<(Vec3, Quat, bool, f32)>,
}
pub(crate) fn rand(i: i32) -> f32 {
    let mut x = i as u32;
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    (x ^ (x >> 16)) as f32 / u32::MAX as f32
}
const CHAFF_CAPACITY: u8 = 4;
pub const CHAFF_DURATION: f32 = 1.2;
impl Pilot {
    pub fn chaff_active(&self) -> bool {
        self.chaff_time > 0.
    }
    pub fn jamming(&self) -> bool {
        self.chaff_active() && !self.chaff_failed
    }

    fn new(track: &Track, i: usize, ship: usize) -> Self {
        Self {
            distance: 0.,
            p: track.at(0.).0
                + track.at(0.).1.cross(Vec3::Y).normalize_or(Vec3::X) * (i as f32 - 1.5) * 12.,
            velocity: vec3(0., 0., -1.),
            speed: 0.,
            roll: 0.,
            surfaces: Vec2::ZERO,
            hull: 100.,
            fuel: 100.,
            ammo: 80,
            rockets: 4,
            chaff_left: CHAFF_CAPACITY,
            chaff_held: false,
            chaff_time: 0.,
            chaff_failed: false,
            tracking: None,
            releases: Vec::new(),
            burn: false,
            wreck: None,
            flash: 0.,
            end: 0.,
            ship,
            fire: 0,
            lock: 0.,
            condensation: 0.,
            trail: VecDeque::new(),
        }
    }
    fn trail_sample(&mut self) {
        self.trail
            .push_front((self.p, self.rot(), self.burn, self.condensation));
        self.trail.truncate(36);
    }
    fn depart(&mut self, track: &Track, id: usize, age: f32) {
        self.condensation *= (-12. * DT).exp();
        // Ease out of the actual crossing pose, then climb above the course.
        self.roll *= (-4. * DT).exp();
        self.surfaces *= (-5. * DT).exp();
        self.flash = 0.;
        self.chaff_time = 0.;
        let cruise = FLEET[self.ship].stats.cruise;
        let d = track.length + age * cruise;
        let right = track.at(d).1.cross(Vec3::Y).normalize_or(Vec3::X);
        let dir = (track.departure(d + 85.) + right * (id as f32 - 1.5) * (age * 30.).min(58.)
            - self.p)
            .normalize_or(track.at(d).1);
        self.velocity = self.velocity.lerp(dir * cruise, 1. - (-7. * DT).exp());
        self.speed = self.velocity.length();
        self.p += self.velocity * DT;
        self.burn = age < 0.65;
    }
    pub fn rot(&self) -> Quat {
        if let Some(w) = &self.wreck {
            return w.rot;
        }
        Quat::from_rotation_y(-self.velocity.x.atan2(-self.velocity.z))
            * Quat::from_rotation_x((self.velocity.y / self.speed.max(30.)).clamp(-0.55, 0.55))
            * Quat::from_rotation_z(self.roll)
    }
    pub(crate) fn hit(&mut self, track: &Track, h: f32, tick: u64, bursts: &mut Vec<Burst>) {
        self.damage(
            track,
            h,
            Cause::Gun(self.p + self.rot() * Vec3::Z * 3.),
            tick,
            bursts,
        );
    }
    fn damage(&mut self, track: &Track, h: f32, cause: Cause, tick: u64, bursts: &mut Vec<Burst>) {
        if self.wreck.is_some() {
            return;
        }
        self.hull = (self.hull - h).max(0.);
        if self.hull > 0. {
            return;
        }
        let (w, contact) = Wreck::strike(self, cause, tick);
        let ground = track.near_floor(self.p, 1.2) || track.near_floor(contact, 0.33);
        self.tracking = None;
        self.wreck = Some(w);
        self.burn = false;
        self.chaff_time = 0.;
        self.flash = 0.24;
        self.condensation = 0.;
        self.trail.clear();
        self.trail_sample();
        if ground {
            self.break_up(tick, bursts, true, Vec3::Y);
            return;
        }
        self.speed = self.velocity.length();
        bursts.push(Burst {
            tick,
            kind: Blast::Aircraft,
            p: contact,
            velocity: self.velocity * 0.20,
            parts: self
                .wreck
                .as_ref()
                .map(|w| w.parts(self.p, self.velocity, None, false)),
        });
    }
    pub fn progress(&self) -> f32 {
        self.distance
    }
    pub fn grounded(&self) -> bool {
        self.wreck.as_ref().is_some_and(|w| w.impact.is_some())
    }
    fn tumble(&mut self, track: &Track, id: usize, tick: u64, bursts: &mut Vec<Burst>) {
        let wreck = self.wreck.as_mut().unwrap();
        self.flash = (self.flash - DT).max(0.);
        if let Some(at) = wreck.impact {
            if tick - at >= RESPAWN_TICKS {
                let (pos, dir) = track.at(self.distance);
                self.p = pos + dir.cross(Vec3::Y).normalize_or(Vec3::X) * (id as f32 - 1.5) * 7.;
                self.speed = FLEET[self.ship].stats.cruise;
                self.velocity = dir * self.speed;
                self.roll = 0.;
                self.surfaces = Vec2::ZERO;
                self.hull = 100.;
                self.lock = 0.;
                self.flash = 0.;
                self.wreck = None;
            }
            return;
        }
        let from = self.p;
        wreck.advance(&mut self.velocity);
        self.p += self.velocity * DT;
        self.speed = self.velocity.length();
        self.trail.push_front((self.p, wreck.rot, false, 0.));
        self.trail.truncate(36);
        if let Some((t, n)) = track.sweep(from, self.p, 1.) {
            self.p = from.lerp(self.p, t);
            self.break_up(tick, bursts, false, n);
        } else if self.p.y < wreck.origin.y - 250. {
            self.break_up(tick, bursts, false, Vec3::Y);
        }
    }
    fn break_up(&mut self, tick: u64, bursts: &mut Vec<Burst>, immediate: bool, normal: Vec3) {
        bursts.push(Burst {
            tick,
            kind: Blast::Wreck(self.ship, self.rot()),
            parts: self
                .wreck
                .as_ref()
                .map(|w| w.parts(self.p, self.velocity, Some(normal), immediate)),
            p: self.p,
            velocity: self.velocity * vec3(0.35, 0., 0.35),
        });
        let w = self.wreck.as_mut().unwrap();
        w.impact = Some(tick);
        w.rebound = crate::wreck::rebound(self.velocity, normal);
        self.speed = 0.;
        self.condensation = 0.;
        self.trail.clear();
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Blast {
    Missile,
    Aircraft,
    Wreck(usize, Quat),
}
pub struct Burst {
    pub parts: Option<Separation>,
    pub tick: u64,
    pub kind: Blast,
    pub p: Vec3,
    pub velocity: Vec3,
}
impl Burst {
    pub fn age(&self, tick: u64) -> f32 {
        (tick - self.tick) as f32 * DT
    }
    pub fn duration(&self) -> f32 {
        match self.kind {
            Blast::Missile => 1.45,
            Blast::Aircraft => 2.1,
            Blast::Wreck(..) => 2.4,
        }
    }
}
pub struct Shot {
    pub p: Vec3,
    pub v: Vec3,
    pub target: Option<usize>,
    pub owner: usize,
    pub born: u64,
    pub start: Vec3,
    pub missile: bool,
}
pub struct Pickup {
    pub p: Vec3,
    pub ammo: bool,
    pub delay: f32,
}
pub const WAKE_TICKS: u64 = 30;
pub struct Exhaust {
    pub tick: u64,
    pub owner: usize,
    pub from: Vec3,
    pub to: Vec3,
}
pub struct GunEvent {
    pub born: u64,
    pub owner: usize,
    // Store relative offsets at emission, even across a slow render frame.
    pub offsets: [Vec3; 4],
}
pub struct Race {
    pub track: Arc<Track>,
    pub pilots: Vec<Pilot>,
    pub shots: Vec<Shot>,
    pub exhaust: VecDeque<Exhaust>,
    pub gun_events: Vec<GunEvent>,
    pub impacts: Vec<(Vec3, Vec3)>,
    pub bursts: Vec<Burst>,
    pub frame_start: u64,
    pub drops: Vec<Pickup>,
    pub humans: usize,
    pub time: f32,
    pub tick: u64,
}
impl Shot {
    fn guide(&mut self, target: &Pilot, dt: f32) {
        if target.jamming() || target.end > 0. || target.wreck.is_some() {
            self.target = None;
            self.v = (self.v + Vec3::Y * 350.).normalize_or(Vec3::Y) * MISSILE_SPEED;
            return;
        }
        // Arcade lead pursuit. Steer towards a short prediction, with limited turn authority.
        let delta = target.p - self.p;
        let lead = (delta.length() / MISSILE_SPEED).min(0.55);
        let desired = (delta + target.velocity * lead).normalize_or_zero() * MISSILE_SPEED;
        self.v = (self.v + (desired - self.v).clamp_length_max(MISSILE_SPEED * 3.2 * dt))
            .normalize_or_zero()
            * MISSILE_SPEED;
    }
}

impl Race {
    // Predict only a short straight flight. The gun itself stays fixed to the airframe.
    fn gun_solution(&self, i: usize) -> bool {
        const HORIZON: f32 = 0.35;
        let shooter = &self.pilots[i];
        let pose = shooter.rot();
        let origin = shooter.p + pose * SOCKETS[shooter.ship][0];
        let velocity = pose * Vec3::NEG_Z * BULLET_SPEED;
        self.pilots.iter().enumerate().any(|(j, target)| {
            let delta = target.p - origin;
            if j == i || target.end > 0. || target.wreck.is_some() || delta.dot(velocity) <= 0. {
                return false;
            }
            let local = target.rot().conjugate();
            let travel = (velocity - target.velocity) * HORIZON;
            crate::asset::cage(target.ship)
                .contact(local * -delta, local * travel, ROUND_RADIUS)
                .is_some_and(|fraction| {
                    let hit = origin + velocity * (fraction * HORIZON);
                    self.track.sweep(origin, hit, 0.).is_none()
                })
        })
    }
    pub fn missile_lock(&self, i: usize) -> Option<usize> {
        let a = &self.pilots[i];
        if a.wreck.is_some() || a.rockets == 0 || a.lock > 0. || a.end > 0. || self.time < 0. {
            return None;
        }
        let aim = a.rot() * Vec3::NEG_Z;
        self.pilots
            .iter()
            .enumerate()
            .filter(|(j, b)| {
                let delta = b.p - a.p;
                *j != i
                    && b.end == 0.
                    && b.wreck.is_none()
                    && !b.jamming()
                    && delta.length_squared() < 210. * 210.
                    && delta.normalize_or_zero().dot(aim) > 0.68
                    && self.track.sweep(a.p, a.p + delta, 0.).is_none()
            })
            .min_by(|(_, b), (_, c)| {
                b.p.distance_squared(a.p)
                    .total_cmp(&c.p.distance_squared(a.p))
            })
            .map(|(j, _)| j)
    }
    pub fn new(k: usize, humans: usize, ships: [usize; 4]) -> Self {
        Self::on(Track::standard(k), humans, ships)
    }
    pub fn on(track: Arc<Track>, humans: usize, ships: [usize; 4]) -> Self {
        let n = if humans <= 1 { 4 } else { humans };
        let drops = track.drops();
        Self {
            pilots: (0..n)
                .map(|i| {
                    Pilot::new(
                        &track,
                        i,
                        if i < humans {
                            ships[i]
                        } else {
                            (ships[0] + i) % FIGHTERS
                        },
                    )
                })
                .collect(),
            shots: vec![],
            exhaust: VecDeque::new(),
            gun_events: vec![],
            impacts: vec![],
            bursts: vec![],
            track,
            frame_start: 0,
            drops,
            humans,
            time: -3.,
            tick: 0,
        }
    }
    pub fn rank(&self, i: usize) -> usize {
        let a = &self.pilots[i];
        1 + self
            .pilots
            .iter()
            .enumerate()
            .filter(|(j, b)| match (a.end > 0., b.end > 0.) {
                (true, true) => (b.end, *j) < (a.end, i),
                (false, false) => (-b.progress(), *j) < (-a.progress(), i),
                (_, finished) => finished,
            })
            .count()
    }
    pub fn approach(&mut self, time: f32) {
        if (self.time - time).abs() > DT * 1.5 {
            for a in &mut self.pilots {
                a.condensation = 0.;
                a.trail.clear();
            }
        }
        self.time = time;
        let u = -time / 3.;
        let descent = u * u * (3. - 2. * u);
        for (i, a) in self.pilots.iter_mut().enumerate() {
            let cruise = FLEET[a.ship].stats.cruise;
            let (p, dir) = self.track.approach(u, cruise);
            let side = (i as f32 - 1.5) * 12.;
            a.distance = 0.;
            a.p = p + dir.cross(Vec3::Y).normalize_or(Vec3::X) * side * (1. + 0.7 * descent);
            a.velocity = dir * cruise;
            a.speed = a.velocity.length();
            a.roll = side.signum() * 0.42 * (std::f32::consts::TAU * descent).sin();
            if ((time * 120.).round() as i32) % 2 == 0 {
                a.trail_sample();
            }
        }
    }
    pub fn done(&self) -> bool {
        self.pilots
            .iter()
            .enumerate()
            .all(|(i, a)| a.end > 0. && (i >= self.humans.max(1) || self.time - a.end >= FLYAWAY))
    }
    pub fn begin_frame(&mut self) {
        self.frame_start = self.tick;
        self.gun_events.clear();
        self.impacts.clear();
        for b in &mut self.shots {
            b.start = b.p;
        }
    }
    pub fn step(&mut self, inputs: [Input; 4]) {
        if self.time < 0. {
            self.approach(((self.time * 120.).round() + 1.) * DT);
            return;
        }
        self.time += DT;
        let now = self.tick * STEP;
        self.tick += 1;
        self.bursts.retain(|b| b.age(self.tick) < b.duration());
        let track = &self.track;
        for d in &mut self.drops {
            d.delay -= DT
        }
        let mut old: Vec<_> = self.pilots.iter().map(|a| a.p).collect();
        // Snapshot before moving anyone so launch sees exactly the HUD's candidate.
        let locks: Vec<_> = (0..old.len()).map(|i| self.missile_lock(i)).collect();
        let mut pursuit = [None; 4];
        let mut launch_ready = [false; 4];
        let mut gun_ready = [false; 4];
        for (i, a) in self.pilots.iter().enumerate().skip(self.humans) {
            // A modest lead correction only when it agrees with the race line.
            if a.end == 0. && a.wreck.is_none() {
                let forward = a.velocity.normalize_or_zero();
                pursuit[i] = self
                    .pilots
                    .iter()
                    .enumerate()
                    .filter_map(|(j, b)| {
                        let delta = b.p - a.p;
                        let range = delta.length();
                        if i == j
                            || b.end > 0.
                            || b.wreck.is_some()
                            || !(50.0..260.).contains(&range)
                            || forward.dot(delta) < 0.975 * range
                        {
                            return None;
                        }
                        let lead = delta
                            + b.velocity
                                * (range / (BULLET_SPEED - b.velocity.dot(forward)).max(200.));
                        Some((range, lead.normalize_or_zero()))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, dir)| dir);
            }
            if let Some(j) = locks[i] {
                let target = &self.pilots[j];
                let delta = target.p - a.p;
                let forward = a.velocity.normalize_or_zero();
                let closing = MISSILE_SPEED - forward.dot(target.velocity);
                let eta = forward.dot(delta) / closing;
                let intercept = delta + target.velocity * eta;
                // Allow time to turn onto the predicted intercept. Avoid tail-chasing
                // shots on crossing aircraft and wasteful launches at point blank range.
                launch_ready[i] = eta > 0.055
                    && intercept.dot(forward)
                        > intercept.length() * (1.6 * eta + 0.025).min(0.55).cos()
                    && track.sweep(a.p, a.p + intercept, 0.).is_none();
            }
            gun_ready[i] = a.ammo > 0
                && a.fire < now + STEP
                && a.end == 0.
                && a.wreck.is_none()
                && self.gun_solution(i);
        }
        let mut launches = Vec::new();

        for (i, a) in self.pilots.iter_mut().enumerate() {
            if a.end > 0. {
                let age = self.time - a.end;
                if age <= FLYAWAY + 0.1 {
                    a.depart(track, i, age);
                    if self.tick.is_multiple_of(2) {
                        a.trail_sample();
                    }
                }
                continue;
            }

            if a.wreck.is_some() {
                a.tumble(track, i, self.tick, &mut self.bursts);
                if a.wreck.is_none() {
                    old[i] = a.p;
                }
                continue;
            }
            let mut u = inputs[i];
            if i >= self.humans {
                let t = self.time + i as f32 * 3.;
                let (target, dir) = track.at((a.distance + 150.).min(track.length));
                let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
                let target = target + right * (i as f32 - 1.5) * 6.;
                let mut aim = (target - a.p).xz().normalize_or(dir.xz());
                let mut altitude = target.y + 2. * t.sin();
                if let Some(lead) = pursuit[i] {
                    let correction = lead.xz() - aim;
                    if correction.length() < 0.10 {
                        aim += correction * 0.6;
                        altitude += (lead.y * 150. - (altitude - a.p.y)).clamp(-5., 5.) * 0.7;
                    }
                }
                let heading = a.velocity.xz().normalize_or(aim);
                let error = heading.perp_dot(aim).atan2(heading.dot(aim));
                u.x = error * 6.8 + a.roll * 0.32;
                u.y = (altitude - a.p.y) * 0.08;
                u.gun = gun_ready[i];
                // Ignore fleeting locks while passing another pilot.
                a.tracking =
                    locks[i].map(|j| a.tracking.filter(|&(k, _)| j == k).unwrap_or((j, now)));
                u.missile = launch_ready[i]
                    && !u.gun
                    && a.tracking
                        .is_some_and(|(_, since)| now - since >= CLOCK / 5);
                // Look ahead through the coast after releasing the burner.
                let forward = a.velocity.normalize_or_zero();
                u.boost = a.fuel > if a.burn { 1. } else { 24. }
                    && error.abs() < 0.085
                    && a.roll.abs() < 0.42
                    && [210., 390., 570.].into_iter().all(|ahead| {
                        let (p, bearing) = track.at((a.distance + ahead).min(track.length));
                        forward.dot(bearing) > 0.965
                            && (p - a.p).cross(forward).length() < 32. + ahead * 0.055
                    });
                u.chaff = self.shots.iter().any(|shot| {
                    shot.missile
                        && shot.target == Some(i)
                        && now.saturating_sub(shot.born) >= CLOCK / 5
                        && shot.p.distance_squared(a.p) < 90. * 90.
                        && (shot.v - a.velocity).dot(a.p - shot.p) > 0.
                });
            }
            if u.missile && a.lock == 0. && a.rockets > 0 {
                a.lock = 0.7;
                a.rockets -= 1;
                launches.push((i, now, true, a.rot(), a.rockets as usize + 1));
            }
            if u.gun && a.ammo > 0 {
                let born = a.fire.max(now);
                if born < now + STEP {
                    a.fire = born + PERIOD;
                    a.ammo -= 1;
                    launches.push((i, born, false, a.rot(), 0));
                }
            }
            for b in [&mut a.flash, &mut a.lock, &mut a.chaff_time] {
                *b = (*b - DT).max(0.)
            }
            let deploy = u.chaff && !a.chaff_held;
            a.chaff_held = u.chaff;
            if deploy && a.chaff_left > 0 && !a.chaff_active() {
                a.chaff_left -= 1;
                a.releases.clear();
                // One deterministic roll per burst, shared by all seekers for its lifetime.
                a.chaff_failed = rand((now / STEP * 4 + i as u64) as i32) >= 0.70;
                a.chaff_time = CHAFF_DURATION
            }
            // Emit a short train so the plume is visible from the chase camera.
            if a.chaff_active()
                && a.releases.len() < 8
                && a.releases
                    .last()
                    .is_none_or(|&(tick, _, _)| self.tick - tick >= 12)
            {
                a.releases
                    .push((self.tick, a.p + a.rot() * Vec3::Z * 2., a.velocity));
            }
            a.burn = u.boost && a.fuel > 0.;
            a.fuel = (a.fuel
                + if a.burn {
                    -31.
                } else if u.boost {
                    0.
                } else {
                    12.
                } * DT)
                .clamp(0., 100.);
            let old_rot = a.rot();
            // Arcade force model in metres and seconds. No course input.
            let forward = vec3(a.velocity.x, 0., a.velocity.z).normalize_or(Vec3::NEG_Z);
            let right = forward.cross(Vec3::Y);
            let stats = FLEET[a.ship].stats;
            const BANK: f32 = 1.2;
            a.roll += (-BANK * u.x.clamp(-1., 1.) - a.roll) * DT * 7.;
            const DRAG: f32 = 0.0025;
            let drag = DRAG * a.velocity.length();
            let thrust = if a.burn {
                DRAG * stats.burner.powi(2)
            } else {
                DRAG * stats.cruise.powi(2)
            };
            // At full bank, horizontal lift / speed equals the specified yaw rate.
            let lift_gain = (stats.turn.to_radians() / BANK.sin() - 9.81 / stats.cruise) / BANK;
            let lift = (Vec3::Y * a.roll.cos() - right * a.roll.sin())
                * (9.81 + lift_gain * a.speed * a.roll.abs());
            let gravity = -9.81 * Vec3::Y;
            // Vertical thrust trim keeps neutral flight level even while banking.
            // Ease out of climbs before the upper bound. A falling rim can also
            // push us down, but never changes heading or steers around a bend.
            let clearance = track.ceiling - a.p.y - 5.;
            let climb = (u.y.clamp(-1., 1.) * stats.climb).min(clearance * 2.8);
            // Visual elevon demand follows the existing controller, with servo lag.
            let pitch = ((climb - a.velocity.y) / stats.climb).clamp(-1., 1.) * 0.23;
            let bank = (u.x + a.roll / BANK).clamp(-1., 1.) * 0.28;
            let demand =
                vec2(pitch - bank, pitch + bank).clamp(Vec2::splat(-0.314), Vec2::splat(0.314));
            a.surfaces += (demand - a.surfaces) * (DT * 17.);
            let trim = 9.81 - lift.y + 2.9 * (climb - a.velocity.y);
            // Excess normal force per unit mass. Exclude thrust and drag so
            // straight-line acceleration cannot create wingtip vortices.
            let support = lift + Vec3::Y * trim;
            let normal_load = support
                .reject_from_normalized(a.velocity.normalize_or(forward))
                .length();
            let demand = ((normal_load - 9.81) / 300.).clamp(0., 1.);
            a.condensation += (demand - a.condensation) * (1. - (-18. * DT).exp());
            let accel = forward * thrust - a.velocity * drag + lift + gravity + Vec3::Y * trim;
            a.velocity += accel * DT;
            if a.velocity.dot(forward) < 14. {
                a.velocity += forward * (14. - a.velocity.dot(forward));
            }
            a.speed = a.velocity.length();
            a.p += a.velocity * DT;
            let max_alt = track.ceiling - 5.;
            if a.p.y > max_alt {
                a.p.y = max_alt;
                a.velocity.y = a.velocity.y.min(0.);
            }
            let (start, forward) = track.at(0.);
            if a.distance < 1. && (a.p - start).dot(forward) < -35. {
                a.p = start - forward * 34.;
                a.velocity = forward * a.speed;
                a.hit(&self.track, 12., self.tick, &mut self.bursts);
                if a.wreck.is_some() {
                    continue;
                }
            }
            if let Some((t, cause)) = wreck::sweep(track, old[i], old_rot, a) {
                a.p = old[i].lerp(a.p, t);
                a.damage(&self.track, 100., cause, self.tick, &mut self.bursts);
                continue;
            }
            if self.tick.is_multiple_of(2) {
                a.trail_sample();
            }
            for d in &mut self.drops {
                if d.delay <= 0. && a.p.distance(d.p) < 5.5 {
                    d.delay = 6.;
                    if d.ammo {
                        a.ammo = 80;
                        a.rockets = 4;
                        a.chaff_left = CHAFF_CAPACITY;
                    } else {
                        a.hull = 100.
                    }
                }
            }
            a.distance = track.project(a.p, a.distance);
            if a.distance >= track.length - 0.001 {
                let (finish, dir) = track.at(track.length);
                let overshoot = (a.p - finish).dot(dir);
                if overshoot >= 0. && a.velocity.dot(dir) > 0. {
                    a.end = (self.time - (overshoot / a.velocity.dot(dir)).clamp(0., DT))
                        .max(f32::EPSILON);
                }
            }
        }
        // Transfer closing speed between ships without pushing either through a wall.
        for i in 1..self.pilots.len() {
            let (others, tail) = self.pilots.split_at_mut(i);
            let a = &mut tail[0];
            for b in others {
                let delta = a.p - b.p;
                if a.wreck.is_some()
                    || b.wreck.is_some()
                    || a.end > 0.
                    || b.end > 0.
                    || delta.length_squared() > 25.
                {
                    continue;
                }
                let n = delta.normalize_or(Vec3::X);
                let closing = (b.velocity - a.velocity).dot(n);
                if closing > 0. {
                    let impulse = n * (0.68 * closing + 2.);
                    a.velocity += impulse;
                    b.velocity -= impulse;
                    if closing > 14. {
                        a.hit(&self.track, 12., self.tick, &mut self.bursts);
                        b.hit(&self.track, 12., self.tick, &mut self.bursts);
                    }
                }
            }
        }
        for (owner, born, missile, rot, mount) in launches {
            let t = (born - now) as f32 / STEP as f32;
            let pilot = &self.pilots[owner];
            let pose = rot.slerp(pilot.rot(), t);
            let aim = pose * Vec3::NEG_Z;
            let local = SOCKETS[pilot.ship][mount];
            let origin = old[owner].lerp(pilot.p, t) + pose * local;
            if !missile {
                let mut offsets = [Vec3::ZERO; 4];
                for (j, listener) in self.pilots.iter().enumerate() {
                    offsets[j] = origin - old[j].lerp(listener.p, t);
                }
                self.gun_events.push(GunEvent {
                    born,
                    owner,
                    offsets,
                });
            }
            self.shots.push(Shot {
                owner,
                born,
                start: origin,
                missile,
                p: origin,
                target: if missile { locks[owner] } else { None },
                v: aim * if missile { MISSILE_SPEED } else { BULLET_SPEED },
            });
        }
        while self
            .exhaust
            .front()
            .is_some_and(|e| self.tick - e.tick >= WAKE_TICKS)
        {
            self.exhaust.pop_front();
        }
        self.shots.retain_mut(|b| {
            let age = (now + STEP) - b.born;
            let dt = age.min(STEP) as f32 / CLOCK as f32;
            let tail = b.p - b.v.normalize_or_zero() * 1.25;
            if b.missile && age > MOTOR {
                b.target = None;
                b.v *= 1. - 0.25 * dt;
                b.v.y -= 9.81 * dt;
            } else if let Some(j) = b.target {
                // Let the missile leave its rail before turning. The lock is already held.
                if age > STEP || self.pilots[j].jamming() {
                    b.guide(&self.pilots[j], dt);
                }
            }
            let travel = b.v * dt;
            let hit = self
                .pilots
                .iter()
                .enumerate()
                .filter(|(i, a)| *i != b.owner && a.end == 0. && a.wreck.is_none())
                .filter_map(|(i, a)| {
                    let start = a.p.lerp(old[i], dt / DT);
                    let offset = b.p - start;
                    let delta = travel - (a.p - start);
                    let rot = a.rot().conjugate();
                    let extra = if b.missile { 1.4 } else { ROUND_RADIUS };
                    let origin = rot * offset;
                    let ray = rot * delta;
                    crate::asset::cage(a.ship)
                        .contact(origin, ray, extra)
                        .map(|t| (t, i))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let ray = travel * hit.map_or(1., |h| h.0);
            let wall = self.track.sweep(b.p, b.p + ray, 0.).map(|h| h.0);
            if b.missile && age <= MOTOR {
                self.exhaust.push_back(Exhaust {
                    tick: self.tick,
                    owner: b.owner,
                    from: tail,
                    to: b.p + ray * wall.unwrap_or(1.) - b.v.normalize_or_zero() * 1.25,
                });
            }
            if !b.missile && (wall.is_some() || hit.is_some() || age >= 2 * CLOCK) {
                self.impacts.push((b.start, b.p + ray * wall.unwrap_or(1.)));
            }
            let expired = age >= MOTOR + 2 * CLOCK;
            // Direct hits trigger the aircraft burst instead of two overlapping flashes.
            if b.missile && (wall.is_some() || (hit.is_none() && expired)) {
                self.bursts.push(Burst {
                    tick: self.tick,
                    kind: Blast::Missile,
                    parts: None,
                    p: b.p + ray * wall.unwrap_or(1.),
                    velocity: if wall.is_some() {
                        Vec3::ZERO
                    } else {
                        b.v * 0.12
                    },
                });
            }
            if wall.is_some() {
                return false;
            }
            if let Some((t, i)) = hit {
                let a = &mut self.pilots[i];
                let damage = if b.missile {
                    MISSILE_DAMAGE
                } else {
                    GUN_DAMAGE
                };
                if a.hull <= damage {
                    a.p = a.p.lerp(old[i], (1. - t) * dt / DT);
                }
                let p = b.p + ray;
                a.damage(
                    &self.track,
                    damage,
                    if b.missile {
                        Cause::Missile(p)
                    } else {
                        Cause::Gun(p)
                    },
                    self.tick,
                    &mut self.bursts,
                );
                return false;
            }
            b.p += travel;
            if age >= MOTOR {
                b.target = None;
            }
            age < if b.missile {
                MOTOR + 2 * CLOCK
            } else {
                2 * CLOCK
            }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn elevons_mix_pitch_and_roll_with_servo_lag() {
        let demand = |x, y| {
            let mut race = Race::new(0, 1, [0; 4]);
            race.time = 0.;
            let mut u = [Input::default(); 4];
            u[0].x = x;
            u[0].y = y;
            race.step(u);
            race.pilots[0].surfaces
        };
        let pitch = demand(0., 1.);
        assert!(pitch.x > 0. && pitch.x < 0.23);
        assert_eq!(pitch.x, pitch.y);
        let bank = demand(1., 0.);
        assert!(bank.x < 0.);
        assert_eq!(bank.x, -bank.y);
        assert_eq!(bank, -demand(-1., 0.));
        assert!(demand(1., 1.).abs().max_element() <= 0.314 * DT * 17.);
    }

    #[test]
    fn fleet_uses_exported_sockets_in_a_bank() {
        for (ship, sockets) in SOCKETS.iter().enumerate() {
            assert!(sockets[5].x > 0. && sockets[6].x > sockets[5].x);
            for count in 1..=4 {
                let mut r = Race::new(0, 2, [0; 4]);
                r.time = 0.;
                r.pilots[0].ship = ship;
                r.pilots[0].rockets = count;
                r.pilots[0].roll = 0.53;
                let p = r.pilots[0].p;
                let q = r.pilots[0].rot();
                let mut u = [Input::default(); 4];
                u[0].missile = true;
                u[0].gun = true;
                r.step(u);
                assert_eq!(r.pilots[0].rockets, count - 1);
                assert_eq!(r.shots.len(), 2);
                for b in &r.shots {
                    let index = if b.missile { count as usize } else { 0 };
                    assert!(b.start.distance(p + q * sockets[index]) < 0.0001);
                }
            }
        }
    }

    #[test]
    fn cannon_clock_and_first_frame() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.time = 0.;
        let mut u = [Input::default(); 4];
        u[0].gun = true;
        for _ in 0..3 {
            r.step(u);
        }
        assert_eq!(
            r.gun_events.iter().map(|e| e.born).collect::<Vec<_>>(),
            [0, 960]
        );
        let b = &r.shots[1];
        assert!((b.start.distance(b.p) - 5.).abs() < 0.001);
        assert!((b.v.length() - 1000.).abs() < 0.001);
        for _ in 3..120 {
            r.step(u);
        }
        assert_eq!(r.gun_events.len(), 50);
        assert!(r
            .gun_events
            .windows(2)
            .all(|p| p[1].born - p[0].born == 960));
    }
    #[test]
    fn ai_leader_holds_fire_and_chaff() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.humans = 0;
        r.time = 0.;
        r.pilots[1].p = r.pilots[0].p + Vec3::Z * 60.;
        let a = &r.pilots[0];
        let before = (a.ammo, a.rockets, a.chaff_left);
        r.step(Default::default());
        let a = &r.pilots[0];
        assert_eq!(before, (a.ammo, a.rockets, a.chaff_left));
    }
    #[test]
    fn ai_needs_a_moving_gun_solution_even_with_lock() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.humans = 0;
        r.time = 0.;
        r.pilots[1].p = r.pilots[0].p + Vec3::NEG_Z * 100.;
        let ammo = r.pilots[0].ammo;
        assert!(r.gun_solution(0));
        r.pilots[1].velocity.x = 150.;
        assert!(!r.gun_solution(0));
        assert_eq!(r.missile_lock(0), Some(1));
        r.step(Default::default());
        assert_eq!(r.pilots[0].ammo, ammo);
        assert!(r.shots.is_empty());
    }
    #[test]
    fn ai_uses_a_sustained_lock_outside_the_old_firing_window() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.humans = 0;
        r.approach(0.);
        r.time = 2.;
        r.pilots[1].p = r.pilots[0].p + vec3(15., 0., -145.);
        for _ in 0..24 {
            r.step(Default::default());
            assert_eq!(r.pilots[0].rockets, 4);
        }
        r.step(Default::default());
        assert!(r
            .shots
            .iter()
            .any(|b| b.missile && b.owner == 0 && b.target == Some(1)));
    }
    #[test]
    fn swept_hit_preserves_final_tracer() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.time = 0.;
        let p = r.pilots[0].p;
        r.pilots[1].p = p + Vec3::NEG_Z * 7.;
        let mut u = [Input::default(); 4];
        u[0].gun = true;
        r.step(u);
        assert!(r.shots.is_empty());
        assert!(r.pilots[1].hull < 100.);
        assert_eq!(r.impacts.len(), 1);
        assert!(r.impacts[0].1.distance(p) < 4.);
        r.begin_frame();
        assert!(r.impacts.is_empty());
        let q = vec3(42.43741, 15., -720.);
        let (t, _) = r
            .track
            .sweep(q + Vec3::Z * 10., q - Vec3::Z * 10., 0.)
            .unwrap();
        assert!((0.0..0.5).contains(&t));
    }
    #[test]
    fn lock_matches_launch_and_expires() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.time = 0.;
        r.pilots[1].p = r.pilots[0].p + Vec3::NEG_Z * 55.;
        let lock = r.missile_lock(0);
        assert_eq!(lock, Some(1));
        let mut u = [Input::default(); 4];
        u[0].missile = true;
        r.step(u);
        assert_eq!(r.shots[0].target, lock);
        assert_eq!(r.missile_lock(0), None);
        // Jump past canyon bends to isolate the motor timer in clear air.
        r.tick = 479;
        r.step([Input::default(); 4]);
        assert_eq!(r.shots[0].target, None);
        assert!((r.shots[0].v.length() - MISSILE_SPEED).abs() < 0.01);
        let before_coast = r.shots[0].v;
        r.step([Input::default(); 4]);
        assert!(r.shots[0].v.length() < MISSILE_SPEED);
        let expected = before_coast * (1. - 0.25 * DT) - Vec3::Y * (9.81 * DT);
        assert!(r.shots[0].v.distance(expected) < 0.0001);
        r.pilots[0].lock = 0.;
        r.pilots[1].chaff_time = CHAFF_DURATION;
        assert_eq!(r.missile_lock(0), None);
        r.pilots[1].chaff_time = 0.;
        r.pilots[0].rockets = 0;
        assert_eq!(r.missile_lock(0), None);
    }
    #[test]
    fn missile_wake_preserves_owner_and_fades_after_burnout() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.time = 0.;
        let mut input = [Input::default(); 4];
        input[1].missile = true;
        r.step(input);
        let first = r.exhaust[0].from;
        r.step([Input::default(); 4]);
        assert_eq!(r.exhaust[0].owner, 1);
        assert_eq!(r.exhaust[0].from, first);
        assert_eq!(r.exhaust[0].to, r.exhaust[1].from);
        r.tick = MOTOR / STEP - 1;
        r.step([Input::default(); 4]);
        assert_eq!(r.exhaust.len(), 1);
        for _ in 0..WAKE_TICKS {
            r.step([Input::default(); 4]);
        }
        assert!(r.exhaust.is_empty());
    }
    #[test]
    fn aircraft_burst_replaces_missile_and_clears() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.time = 0.;
        r.pilots[1].p = r.pilots[0].p + Vec3::NEG_Z * 35.;
        r.pilots[1].hull = 40.;
        let mut u = [Input::default(); 4];
        u[0].missile = true;
        r.step(u);
        for _ in 0..28 {
            r.step([Input::default(); 4]);
        }
        assert_eq!(r.bursts.len(), 1);
        assert_eq!(r.bursts[0].kind, Blast::Aircraft);
        let victim = &r.pilots[1];
        let wreck = victim.wreck.as_ref().unwrap();
        assert_eq!(wreck.ignition, r.bursts[0].tick);
        assert_eq!(victim.trail.len() as u64, r.tick - wreck.ignition + 1);
        assert!(r.bursts[0].velocity.z < 0.);
        r.begin_frame();
        assert_eq!(r.bursts.len(), 1);
        for a in &mut r.pilots {
            a.end = 1.;
        }
        for _ in 0..260 {
            r.step([Input::default(); 4]);
        }
        assert!(r.bursts.is_empty());
    }
    #[test]
    fn river_strike_triggers_one_breakup() {
        let mut r = Race::new(0, 2, [2; 4]);
        r.time = 0.;
        // The former 1.2 m centre sphere hit the river in level flight.
        // With a common beam thickness, descend through the actual belly.
        r.pilots[0].p.y = 1.;
        r.step([Input::default(); 4]);
        assert!(r.pilots[0].wreck.is_none());
        r.pilots[0].velocity.y = -14.;
        for _ in 0..12 {
            r.step([Input::default(); 4]);
        }
        assert!(r.pilots[0].grounded());
        assert_eq!(r.bursts.len(), 1);
        assert!(matches!(r.bursts[0].kind, Blast::Wreck(2, _)));
    }
    #[test]
    fn secondary_wall_hit_splits_and_rebounds() {
        for dx in [0.25, 0.8] {
            let mut r = Race::new(0, 1, [0; 4]);
            r.approach(0.);
            r.time = 1.;
            let a = &mut r.pilots[0];
            a.p = vec3(48., 35., 0.);
            a.velocity = vec3(dx, 0., -1.).normalize() * CRUISE;
            a.speed = CRUISE;
            for _ in 0..60 {
                r.step([Input::default(); 4]);
                if r.pilots[0].grounded() {
                    break;
                }
            }
            let w = r.pilots[0].wreck.as_ref().unwrap();
            let parts = r.bursts.last().unwrap().parts.as_ref().unwrap();
            assert!(w.rebound.dot(parts.surface.unwrap()) > 0.);
            assert!(parts.damage.fragments.len() > w.damage.fragments.len());
        }
    }
    #[test]
    fn impact_geometry_drives_rotation_and_separation() {
        let crash = |heading: Vec3| {
            let mut r = Race::new(0, 2, [0; 4]);
            r.time = 1.;
            let a = &mut r.pilots[0];
            a.p = vec3(48. * heading.x.signum(), 35., 0.);
            a.velocity = heading.normalize() * CRUISE;
            a.speed = CRUISE;
            for _ in 0..10 {
                r.step([Input::default(); 4]);
                if r.pilots[0].wreck.is_some() {
                    break;
                }
            }
            let w = r.pilots[0].wreck.clone().unwrap();
            let first = r.bursts[0].parts.clone().unwrap();
            assert!(first
                .released
                .iter()
                .enumerate()
                .all(|(i, &v)| v != w.damage.attached(i)));
            for _ in 0..160 {
                r.step([Input::default(); 4]);
                if r.pilots[0].grounded() {
                    break;
                }
            }
            let last = r.bursts.last().unwrap().parts.as_ref().unwrap();
            assert!(first
                .released
                .iter()
                .zip(&last.released)
                .all(|(a, b)| a != b));
            w
        };
        let l = crash(vec3(-0.16, 0., -1.));
        let r = crash(vec3(0.16, 0., -1.));
        let nose = crash(Vec3::X);
        assert!(l.omega().y * r.omega().y < 0.);
        assert!((l.omega().y + r.omega().y).abs() < 0.02);
        assert!((0..l.damage.owner.len()).all(|i| l.damage.attached(i) || r.damage.attached(i)));
        assert!(nose.omega().length() < 0.01 * l.omega().length());
    }
    #[test]
    fn shock_crosses_airframe_and_reverses_roll() {
        let blast = |side: f32| {
            let mut r = Race::new(0, 2, [0; 4]);
            let a = &mut r.pilots[0];
            a.velocity = Vec3::NEG_Z * CRUISE;
            a.speed = CRUISE;
            let source = a.p + vec3(3. * side, 1.8, 1.2);
            a.damage(&r.track, 100., Cause::Missile(source), 0, &mut r.bursts);
            assert_eq!(source, r.bursts[0].p);
            let mut w = a.wreck.clone().unwrap();
            assert_eq!(w.omega(), Vec3::ZERO);
            w.advance(&mut a.velocity);
            let first = w.omega();
            for _ in 0..2 {
                w.advance(&mut a.velocity);
            }
            assert!(w.omega().distance(first) > 0.1);
            w.omega()
        };
        let l = blast(-1.);
        let r = blast(1.);
        assert!(l.z * r.z < 0.);
        assert!((l.z + r.z).abs() < 0.01);
    }
    #[test]
    fn wall_kills_even_at_full_hull() {
        for hull in [100., 20.] {
            let mut r = Race::new(0, 2, [0; 4]);
            r.time = 0.;
            r.pilots[0].hull = hull;
            r.pilots[0].p = vec3(48.6, 32., 0.);
            r.pilots[0].velocity = vec3(100., 0., -230.);
            r.pilots[0].speed = r.pilots[0].velocity.length();
            r.step([Input::default(); 4]);
            assert_eq!(r.bursts.len(), 1);
            assert_eq!(r.bursts[0].kind, Blast::Aircraft);
            assert!(r.pilots[0].wreck.is_some() && r.pilots[0].velocity.x < 100.);
            for _ in 0..120 {
                r.step([Input::default(); 4]);
            }
            assert!(
                r.pilots[0].grounded() && r.pilots[0].rot().angle_between(Quat::IDENTITY) > 0.01
            );
            assert!(r
                .bursts
                .iter()
                .any(|b| matches!(b.kind, Blast::Wreck(0, _))));
            for _ in 0..120 {
                r.step([Input::default(); 4]);
            }
            assert!(r.pilots[0].wreck.is_none() && r.pilots[0].hull == 100.);
        }
    }
    #[test]
    fn missile_bursts_at_wall() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.time = 0.;
        let a = &mut r.pilots[0];
        a.p = vec3(39., 16., 0.);
        a.velocity = Vec3::X * 40.;
        a.speed = 40.;
        let mut u = [Input::default(); 4];
        u[0].missile = true;
        for _ in 0..9 {
            r.step(u);
        }
        assert_eq!(r.bursts[0].kind, Blast::Missile);
        assert!((r.bursts[0].p.x - 52.).abs() < 0.01);
    }
    #[test]
    fn finish() {
        for k in 0..crate::editor::runtime::catalog().len() {
            let mut r = Race::new(k, 4, [0, 1, 2, 3]);
            r.humans = 0;
            for _ in 0..18000 {
                r.step([Input::default(); 4]);
                if r.pilots.iter().all(|p| p.end > 0.) {
                    break;
                }
            }
            assert!(r.pilots.iter().all(|p| p.end > 0.))
        }
    }
    #[test]
    fn vertical_envelope() {
        for k in 0..crate::editor::runtime::catalog().len() {
            let mut r = Race::new(k, 2, [0; 4]);
            r.time = 1.;
            // Stay on the launch straight and clear of the first wall.
            for _ in 0..205 {
                r.step(
                    [Input {
                        y: 1.,
                        ..Default::default()
                    }; 4],
                );
                let a = &r.pilots[0];
                assert!(a.p.y <= r.track.ceiling - 4.99);
            }
            let high = r.pilots[0].p.y;
            assert!(high > 40.);
            for _ in 0..85 {
                r.step(
                    [Input {
                        y: -1.,
                        ..Default::default()
                    }; 4],
                );
            }
            assert!(
                r.pilots[0].p.y < high - 8.,
                "{k} {high} {:?} {}",
                r.pilots[0].p,
                r.pilots[0].wreck.is_some()
            );
        }
    }
    #[test]
    fn no_rails() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.time = 1.;
        let x = r.pilots[0].p.x;
        for _ in 0..900 {
            r.step([Input::default(); 4]);
            if r.pilots[0].flash > 0. {
                break;
            }
            assert_eq!(x, r.pilots[0].p.x)
        }
        assert!(r.pilots[0].hull < 100.);
    }
    #[test]
    fn bank_and_coast() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.time = 1.;
        let mut u = [Input::default(); 4];
        u[0].x = 1.;
        for _ in 0..48 {
            r.step(u);
        }
        let a = &r.pilots[0];
        assert!(a.roll < -0.8 && a.velocity.x > 1.);
        let x = a.p.x;
        for _ in 0..30 {
            r.step([Input::default(); 4])
        }
        assert!(r.pilots[0].p.x > x + 0.4);
    }
    #[test]
    fn chaff_spends_one_burst_per_press_and_stays_empty() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.approach(0.);
        r.pilots.truncate(1);
        r.drops.clear();
        let mut u = [Input::default(); 4];
        u[0].chaff = true;
        for _ in 0..160 {
            r.step(u);
        }
        assert!(!r.pilots[0].chaff_active());
        assert_eq!(r.pilots[0].chaff_left, CHAFF_CAPACITY - 1);
        for left in (0..CHAFF_CAPACITY - 1).rev() {
            r.step([Input::default(); 4]);
            r.step(u);
            assert!(r.pilots[0].chaff_active());
            assert_eq!(r.pilots[0].chaff_left, left);
            r.pilots[0].chaff_time = 0.;
        }
        r.step([Input::default(); 4]);
        r.step(u);
        assert!(!r.pilots[0].chaff_active());
        assert_eq!(r.pilots[0].chaff_left, 0);
    }
    #[test]
    fn pickups_restock() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.time = 1.;
        r.pilots[0].rockets = 0;
        r.pilots[0].chaff_left = 0;
        r.pilots[1].hull = 30.;
        r.drops[0].p = r.pilots[0].p;
        r.drops[1].p = r.pilots[1].p;
        r.step([Input::default(); 4]);
        assert_eq!(r.pilots[0].rockets, 4);
        assert_eq!(r.pilots[0].chaff_left, CHAFF_CAPACITY);
        assert_eq!(r.pilots[1].hull, 100.);
    }
    #[test]
    fn flight_speeds() {
        for (ship, stats) in FLEET.iter().map(|f| &f.stats).enumerate() {
            let mut r = Race::new(0, 2, [ship; 4]);
            r.time = 0.;
            r.pilots[1].end = 1.;
            for (boost, steps, expected) in [(false, 1000, stats.cruise), (true, 387, stats.burner)]
            {
                for _ in 0..steps {
                    // Keep the test in clear air to isolate level-flight equilibrium.
                    r.pilots[0].p = vec3(0., 20., 0.);
                    r.step(
                        [Input {
                            boost,
                            ..Default::default()
                        }; 4],
                    );
                }
                assert!((r.pilots[0].speed - expected).abs() < 0.15);
            }
        }
    }
    #[test]
    fn full_bank_matches_hangar() {
        for (ship, stats) in FLEET.iter().map(|f| &f.stats).enumerate() {
            let mut r = Race::new(0, 2, [ship; 4]);
            r.time = 0.;
            r.pilots[1].end = 1.;
            let a = &mut r.pilots[0];
            a.p = vec3(0., 20., 0.);
            a.velocity = Vec3::NEG_Z * stats.cruise;
            a.speed = stats.cruise;
            a.roll = -1.2;
            r.step(
                [Input {
                    x: 1.,
                    ..Default::default()
                }; 4],
            );
            let v = r.pilots[0].velocity;
            assert!((v.x.atan2(-v.z).to_degrees() / DT - stats.turn).abs() < 0.01);
        }
    }
    #[test]
    fn condensation_follows_load() {
        let fly = |x, y, boost| {
            let mut r = Race::new(0, 2, [0; 4]);
            r.approach(0.);
            let mut u = [Input::default(); 4];
            u[0] = Input {
                x,
                y,
                boost,
                ..Default::default()
            };
            for _ in 0..24 {
                r.step(u);
            }
            r.pilots[0].condensation
        };
        let mid = fly(0.55, 0., false);
        let hard = fly(1., 0., false);
        assert!(fly(0., 0., true) < 0.001);
        assert!(mid > 0.05 && mid < hard && hard < fly(1., 0., true));
        assert!(fly(0., 1., false) > 0.05);
    }
    #[test]
    fn gun_stays_on_boresight_with_a_lock() {
        for ship in 0..FIGHTERS {
            let mut r = Race::new(0, 2, [ship, 0, 0, 0]);
            r.time = 0.;
            r.pilots[1].p = r.pilots[0].p + vec3(11., 0., -70.);
            for a in &mut r.pilots {
                a.velocity = Vec3::NEG_Z * CRUISE;
                a.speed = CRUISE;
            }
            assert_eq!(r.missile_lock(0), Some(1));
            let mut u = [Input::default(); 4];
            u[0].gun = true;
            r.step(u);
            let shot = &r.shots[0];
            assert_eq!(shot.target, None);
            assert_eq!(shot.v, Vec3::NEG_Z * BULLET_SPEED);
            for _ in 0..18 {
                r.step([Input::default(); 4]);
            }
            assert_eq!(r.pilots[1].hull, 100.);
        }
    }
    #[test]
    fn tenth_round_disables_flight() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.time = 0.;
        r.pilots[1].p = r.pilots[0].p + Vec3::NEG_Z * 55.;
        for a in &mut r.pilots {
            a.speed = CRUISE;
            a.velocity = Vec3::NEG_Z * CRUISE;
        }
        let mut u = [Input::default(); 4];
        u[0].gun = true;
        let mut hits = 0;
        for _ in 0..60 {
            r.step(u);
            let a = &r.pilots[1];
            if a.wreck.is_some() {
                break;
            }
            hits = ((100. - a.hull) / 10.) as i32;
            assert!((a.speed - CRUISE).abs() < 0.01 && a.flash == 0.);
            assert!(r.bursts.is_empty());
        }
        assert_eq!(hits, 9);
        assert!(r.pilots[1].wreck.is_some());
        assert_eq!(r.pilots[1].hull, 0.);
    }
    #[test]
    fn missile_wreck_releases_each_panel_once() {
        for ship in 0..FIGHTERS {
            let mut r = Race::new(0, 2, [0, ship, 0, 0]);
            r.approach(0.);
            r.time = 1.;
            r.pilots[1].p = r.pilots[0].p + Vec3::NEG_Z * 95.;
            let mut u = [Input::default(); 4];
            u[0].missile = true;
            for _ in 0..200 {
                r.step(u);
                u[0].missile = false;
                if r.pilots[1].grounded() {
                    break;
                }
            }
            let a = &r.pilots[1];
            assert!(a.grounded() && a.trail.is_empty());
            let mut events = r
                .bursts
                .iter()
                .filter_map(|b| b.parts.as_ref())
                .filter(|p| p.ship == ship);
            let strike = events.next().unwrap();
            let crash = events.next().unwrap();
            assert!(strike.surface.is_none() && crash.surface.is_some());
            assert!(strike
                .released
                .iter()
                .zip(&crash.released)
                .all(|(a, b)| a != b));
            let groups: std::collections::HashSet<_> = crash
                .damage
                .owner
                .iter()
                .zip(&crash.released)
                .filter_map(|(&group, &released)| released.then_some(group))
                .collect();
            assert!(groups.len() >= 6, "ship {ship} stayed mostly intact");
        }
    }
    #[test]
    fn missile_kill_spin_impact_and_return() {
        for k in 0..crate::editor::runtime::catalog().len() {
            let mut r = Race::new(k, 2, [0; 4]);
            r.time = 0.;
            r.pilots[1].p = r.pilots[0].p + Vec3::NEG_Z * 70.;
            let mut u = [Input::default(); 4];
            u[0].missile = true;
            r.step(u);
            assert!((r.shots[0].v.length() - 857.5).abs() < 0.01);
            u[0].missile = false;
            for _ in 0..20 {
                if r.pilots[1].wreck.is_some() {
                    break;
                }
                r.step(u);
            }
            assert!(r.pilots[1].wreck.is_some());
            assert!(r.missile_lock(1).is_none());
            r.pilots[0].end = 1.;
            let lost = r.pilots[1].progress();
            u[1] = Input {
                x: 1.,
                y: 1.,
                boost: true,
                chaff: true,
                gun: true,
                missile: true,
            };
            for _ in 0..120 {
                if r.pilots[1].grounded() {
                    break;
                }
                r.step(u);
                assert_eq!(r.pilots[1].progress(), lost);
            }
            assert!(
                r.pilots[1].grounded() && r.pilots[1].rot().angle_between(Quat::IDENTITY) > 0.01
            );
            for _ in 0..119 {
                r.step(u);
                assert!(r.pilots[1].grounded());
            }
            r.step(u);
            let a = &r.pilots[1];
            assert!(a.wreck.is_none() && a.hull == 100. && a.speed == CRUISE);
            assert!(a.ammo == 80 && a.rockets == 4 && a.chaff_time == 0. && !a.burn);
            assert!(a.trail.is_empty() && r.track.sweep(a.p, a.p, 4.).is_none());
            assert_eq!(a.progress(), lost);
        }
    }
    #[test]
    fn countermeasures() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.time = 1.;
        r.pilots[1].p = r.pilots[0].p + Vec3::NEG_Z * 35.;
        let mut u = [Input::default(); 4];
        u[0].missile = true;
        u[1].chaff = true;
        r.step(u);
        assert!(r.shots[0].target.is_none());
        assert_eq!(r.pilots[0].rockets, 3);
    }
}

#[test]
fn countdown_hands_over_level_at_cruise() {
    for k in 0..crate::editor::runtime::catalog().len() {
        let mut race = Race::new(k, 4, [3, 1, 0, 2]);
        race.approach(-3.);
        let held = [Input {
            x: 1.,
            boost: true,
            gun: true,
            missile: true,
            ..Default::default()
        }; 4];
        for _ in 0..360 {
            race.step(held);
        }
        assert_eq!(race.time, 0.);
        assert_eq!(race.tick, 0);
        assert!(race.shots.is_empty());
        for a in &race.pilots {
            let (start, forward) = race.track.at(0.);
            assert_eq!(a.velocity, forward * FLEET[a.ship].stats.cruise);
            assert!((a.p - start).dot(forward).abs() < 0.001);
            assert_eq!(a.roll, 0.);
            assert_eq!(a.fuel, 100.);
            assert_eq!(a.trail.len(), 36);
        }
        race.step(held);
        assert!(race
            .pilots
            .iter()
            .all(|a| a.roll < 0. && a.burn && a.wreck.is_none()));
    }
}

#[test]
fn finish_order_freezes_at_line_while_others_can_still_race() {
    for k in 0..crate::editor::runtime::catalog().len() {
        let mut r = Race::new(k, 2, [0, 1, 2, 3]);
        r.time = 30.;
        for (i, a) in r.pilots.iter_mut().enumerate() {
            a.distance = r.track.length - 1. - i as f32 * 16.;
            let (p, dir) = r.track.at(a.distance);
            a.p = p;
            a.velocity = dir * CRUISE;
            a.speed = CRUISE;
        }
        r.step([Input::default(); 4]);
        let at = r.pilots[0].end;
        assert!((at - (30. + 1. / CRUISE)).abs() < 0.00001);
        assert_eq!(r.pilots[1].end, 0.);
        assert_eq!(r.missile_lock(1), None);
        for _ in 0..300 {
            r.step([Input::default(); 4]);
        }
        assert!(!r.done());
        assert!(r.pilots[0].p.y > r.track.ceiling);
        assert_eq!(r.pilots[0].end, at);
        assert_eq!(r.rank(0), 1);
        for _ in 0..10 {
            r.step([Input::default(); 4]);
        }
        assert!(r.done());
    }
}

#[test]
fn missile_response() {
    let mut defeated = 0;
    for tick in 0..100 {
        for range in [80., 180.] {
            let mut r = Race::new(0, 2, [0; 4]);
            r.approach(0.);
            r.humans = 1;
            r.tick = tick;
            r.pilots[0].p = vec3(0., 41., 0.);
            r.pilots[1].p = vec3(15., 41., -range);
            assert_eq!(r.missile_lock(0), Some(1));
            let mut u = [Input::default(); 4];
            u[0].missile = true;
            for _ in 0..56 {
                r.step(u);
                u[0].missile = false;
                if r.shots.is_empty() {
                    break;
                }
            }
            let a = &r.pilots[1];
            if range == 80. {
                assert!(a.wreck.is_some() && a.releases.is_empty());
            } else {
                assert!(!a.releases.is_empty());
                assert_eq!(a.wreck.is_none(), !a.chaff_failed);
                defeated += usize::from(a.wreck.is_none());
            }
        }
    }
    assert!((55..85).contains(&defeated));
}

#[test]
fn approach_heading_is_continuous() {
    for k in 0..crate::editor::runtime::catalog().len() {
        let mut r = Race::new(k, 4, [0, 1, 2, 3]);
        r.approach(-3.);
        let mut peak = 0_f32;
        for _ in 0..360 {
            let prev: Vec<_> = r.pilots.iter().map(|a| (a.p, a.velocity)).collect();
            r.step([Input::default(); 4]);
            for (a, (p, v)) in r.pilots.iter().zip(prev) {
                peak = peak.max(v.angle_between(a.velocity).to_degrees());
                if r.time == 0. {
                    assert!(((a.p - p) / DT - a.velocity).length() < 3.);
                }
            }
        }
        assert!(peak < 0.5, "{k} {peak}");
    }
}
