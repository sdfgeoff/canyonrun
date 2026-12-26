// World-space impulses per unit mass. Local principal moments are in m².
use crate::sim::*;
use glam::*;

use crate::cage::{CAGES, REGIONS, WINGS};
#[derive(Clone, Copy)]
pub struct Separation {
    pub ship: usize,
    pub center: Vec3,
    pub rot: Quat,
    pub velocity: Vec3,
    pub omega: Vec3,
    pub mask: u32,
    pub shape: [Mat4; REGIONS],
}
#[derive(Clone, Copy)]
pub struct Wreck {
    ship: usize,
    pub shape: [Mat4; REGIONS],
    pub origin: Vec3,
    pub impact: Option<u64>,
    pub rot: Quat,
    pub camera: Vec3,
    pub missing: u32,
    momentum: Vec3,
    wave: Option<(Vec3, f32)>,
}
pub enum Cause {
    Wall(Vec3, Vec3),
    Missile(Vec3),
    Gun(Vec3),
}

// Interpolate moving probes, including the bank change during this tick.
pub fn sweep(k: usize, start: Vec3, q: Quat, a: &Pilot) -> Option<(f32, Cause)> {
    let end = a.rot();
    let mut first = 2.;
    let mut result = None;
    for node in &CAGES[a.ship].nodes {
        let local = node.p;
        let from = start + q * local;
        let to = a.p + end * local;
        let steps = (from.distance(to) / 0.75).ceil().max(1.) as usize;
        let radius = node.radius;
        for j in 0..=steps {
            let mut hi = j as f32 / steps as f32;
            let mut lo = ((j as f32 - 1.) / steps as f32).max(0.);
            if lo >= first {
                break;
            }
            if !solid(k, from.lerp(to, hi), radius) {
                continue;
            }
            for _ in 0..7 {
                let mid = (lo + hi) * 0.5;
                if solid(k, from.lerp(to, mid), radius) {
                    hi = mid
                } else {
                    lo = mid
                }
            }
            if hi < first {
                first = hi;
                let p = from.lerp(to, hi);
                let s = -p.z;
                let side = (p.x - center(k, s)).signum();
                let n = if p.y <= radius {
                    Vec3::Y
                } else if p.y >= rim(k, s) - radius {
                    Vec3::NEG_Y
                } else if (p.x - center(k, s)).abs() >= width(k, s) - radius {
                    let slope = tangent(k, s) + side * (width(k, s + 1.) - width(k, s - 1.)) * 0.5;
                    vec3(-side, 0., -side * slope).normalize()
                } else if let Some(n) = crate::ground::hit(k, p, radius) {
                    n
                } else {
                    let d = p - pillar(k, (s / PILLAR_GAP).round() as i32);
                    if d.y > 32. + radius - 0.05 {
                        Vec3::Y
                    } else {
                        vec3(d.x, 0., d.z).normalize_or(Vec3::X)
                    }
                };
                result = Some((hi, Cause::Wall(p, n)));
            }
            break;
        }
    }
    result
}

impl Wreck {
    pub fn new(a: &Pilot) -> Self {
        Self {
            origin: a.p,
            ship: a.ship,
            shape: [Mat4::IDENTITY; REGIONS],
            impact: None,
            rot: a.rot(),
            camera: a.velocity.with_y(0.).normalize_or(Vec3::NEG_Z),
            missing: 0,
            momentum: Vec3::ZERO,
            wave: None,
        }
    }
    fn inverse(&self, l: Vec3) -> Vec3 {
        self.rot * ((self.rot.conjugate() * l) / CAGES[self.ship].inertia)
    }
    pub fn omega(&self) -> Vec3 {
        self.inverse(self.momentum)
    }
    fn impulse(&mut self, v: &mut Vec3, r: Vec3, j: Vec3) {
        *v += j;
        self.momentum += r.cross(j);
    }
    pub fn strike(&mut self, v: &mut Vec3, cause: Cause) -> Vec3 {
        let p = match cause {
            Cause::Wall(p, _) | Cause::Missile(p) | Cause::Gun(p) => p,
        };
        let r = p - self.origin;
        let local = self.rot.conjugate() * r;
        let cage = &CAGES[self.ship];
        let load = match cause {
            Cause::Wall(_, n) => {
                self.rot.conjugate()
                    * (n * ((-v.dot(n)).max(0.) * 0.006 + 0.2) - *v * 0.0015).clamp_length_max(1.55)
            }
            Cause::Gun(_) => Vec3::Z * -0.42,
            Cause::Missile(_) => Vec3::Y * 1.6,
        };
        (self.missing, self.shape) = cage.crush(local, load, matches!(cause, Cause::Missile(_)));

        match cause {
            Cause::Wall(_, n) => {
                let normal =
                    1.32 * (-v.dot(n)).max(0.) / (1. + n.dot(self.inverse(r.cross(n)).cross(r)));
                self.impulse(v, r, n * normal);
                let slip = *v + self.omega().cross(r);
                let t = (slip - n * slip.dot(n)).normalize_or_zero();
                let friction = slip.dot(t) / (1. + t.dot(self.inverse(r.cross(t)).cross(r)));
                self.impulse(v, r, -t * friction.min(0.68 * normal));
            }
            Cause::Missile(_) => self.wave = Some((local, 0.)),
            Cause::Gun(_) => self.impulse(
                v,
                r,
                -r.normalize_or_zero() * 3. + self.rot * Vec3::NEG_Y * 6.,
            ),
        }
        p
    }
    pub fn parts(&self, ship: usize, center: Vec3, velocity: Vec3, mask: u32) -> Separation {
        Separation {
            ship,
            center,
            velocity,
            rot: self.rot,
            omega: self.omega(),
            shape: self.shape,
            mask,
        }
    }
    pub fn advance(&mut self, v: &mut Vec3) {
        // Short pressure pulse in the aircraft frame. Apply each patch once
        // as the wavefront passes it, with distance attenuation.
        if let Some((source, radius)) = self.wave {
            let next = radius + 343. * DT;
            for node in &CAGES[self.ship].nodes {
                let patch = node.p;
                let d = patch - source;
                let dist = d.length();
                if dist >= radius && dist < next {
                    let j = self.rot
                        * d.normalize_or_zero()
                        * (26. * 7.
                            / CAGES[self.ship].nodes.len() as f32
                            / (1. + dist * dist * 0.16));
                    self.impulse(v, self.rot * patch, j);
                }
            }
            self.wave = (next < 8.).then_some((source, next));
        }
        // Drag on remaining lifting surfaces also acts off-centre.
        let up = self.rot * Vec3::Y;
        let airspeed = *v;
        let spin = self.omega();
        for region in WINGS {
            let wing = CAGES[self.ship].centers[region];
            if self.missing & (1 << region) != 0 {
                continue;
            }
            let r = self.rot * wing;
            let air = airspeed + spin.cross(r);
            let lift = up * (0.00008 * air.length_squared() - 0.004 * air.dot(up) * air.length());
            self.impulse(v, r, (lift - air * (0.00055 * air.length())) * DT);
        }
        let local = self.rot.conjugate() * *v;
        let drag = vec3(0.008, 0.014, 0.003) * local.abs() * local;
        // Accelerated fall keeps the race penalty short on high-altitude kills.
        *v -= (self.rot * drag + Vec3::Y * 100.) * DT;
        self.momentum *= (-1.4 * DT).exp();
        self.rot = (Quat::from_scaled_axis(self.omega() * DT) * self.rot).normalize();
    }
}
