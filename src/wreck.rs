// World-space impulses per unit mass. Local principal moments are in m².
use crate::sim::*;
use glam::*;

use crate::{
    asset::cage,
    cage::{Damage, RADIUS},
};
use std::sync::Arc;
#[derive(Clone)]
pub struct Separation {
    pub ship: usize,
    pub center: Vec3,
    pub rot: Quat,
    pub velocity: Vec3,
    pub surface: Option<Vec3>,
    pub omega: Vec3,
    pub released: Vec<bool>,
    pub damage: Arc<Damage>,
}
#[derive(Clone)]
pub struct Wreck {
    ship: usize,
    pub damage: Arc<Damage>,
    pub origin: Vec3,
    pub impact: Option<u64>,
    pub rebound: Vec3,
    pub rot: Quat,
    pub camera: Vec3,
    momentum: Vec3,
    wave: Option<(Vec3, f32)>,
}
pub enum Cause {
    Wall(Vec3, Vec3),
    Missile(Vec3),
    Gun(Vec3),
}

pub fn normal(k: usize, p: Vec3, radius: f32) -> Vec3 {
    let s = -p.z;

    if p.y <= radius {
        Vec3::Y
    } else if p.y >= rim(k, s) - radius {
        Vec3::NEG_Y
    } else if let Some(n) = crate::vector::hit(k, p, radius) {
        n
    } else if let Some(n) = crate::ground::hit(k, p, radius) {
        n
    } else {
        let d = p - pillar(k, (s / PILLAR_GAP).round() as i32);
        if d.y > 32. + radius - 0.05 {
            Vec3::Y
        } else {
            vec3(d.x, 0., d.z).normalize_or(Vec3::X)
        }
    }
}

// Interpolate moving probes, including the bank change during this tick.
pub fn sweep(k: usize, start: Vec3, q: Quat, a: &Pilot) -> Option<(f32, Cause)> {
    let end = a.rot();
    let mut first = 2.;
    let mut result = None;
    for node in &cage(a.ship).nodes {
        let local = *node;
        let from = start + q * local;
        let to = a.p + end * local;
        let steps = (from.distance(to) / 0.75).ceil().max(1.) as usize;
        let radius = RADIUS;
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
                let n = normal(k, p, radius);
                result = Some((hi, Cause::Wall(p, n)));
            }
            break;
        }
    }
    result
}

// A wreck sheds speed along the wall and rebounds into the open canyon.
pub fn rebound(v: Vec3, n: Vec3) -> Vec3 {
    let inward = v.dot(n);
    let slide = v - n * inward;
    // Part of the tangential energy goes into deflecting debris off the surface.
    slide * 0.36 + n * (inward.abs() * 0.42 + slide.length() * 0.18)
}
impl Wreck {
    fn inverse(&self, l: Vec3) -> Vec3 {
        self.rot * ((self.rot.conjugate() * l) / cage(self.ship).inertia)
    }
    pub fn omega(&self) -> Vec3 {
        self.inverse(self.momentum)
    }
    fn impulse(&mut self, v: &mut Vec3, r: Vec3, j: Vec3) {
        *v += j;
        self.momentum += r.cross(j);
    }
    pub fn strike(a: &mut Pilot, cause: Cause) -> (Self, Vec3) {
        let p = match cause {
            Cause::Wall(p, _) | Cause::Gun(p) | Cause::Missile(p) => p,
        };
        let r = p - a.p;
        let rot = a.rot();
        let local = rot.conjugate() * r;
        let v = &mut a.velocity;
        let load = match cause {
            Cause::Wall(_, n) => {
                rot.conjugate()
                    * (n * ((-v.dot(n)).max(0.) * 0.006 + 0.2) - *v * 0.0015).clamp_length_max(1.55)
            }
            Cause::Gun(_) => Vec3::NEG_Z * 0.42,
            Cause::Missile(_) => Vec3::Y * 1.6,
        };
        let mut wreck = Self {
            origin: a.p,
            ship: a.ship,
            impact: None,
            rebound: Vec3::ZERO,
            rot,
            camera: v.with_y(0.).normalize_or(Vec3::NEG_Z),
            momentum: Vec3::ZERO,
            wave: None,
            damage: Arc::new(cage(a.ship).crush(
                local,
                load,
                matches!(cause, Cause::Missile(_)),
                None,
            )),
        };
        match cause {
            Cause::Wall(_, n) => {
                let normal =
                    1.32 * (-v.dot(n)).max(0.) / (1. + n.dot(wreck.inverse(r.cross(n)).cross(r)));
                wreck.impulse(v, r, n * normal);
                let slip = *v + wreck.omega().cross(r);
                let t = (slip - n * slip.dot(n)).normalize_or_zero();
                let friction = slip.dot(t) / (1. + t.dot(wreck.inverse(r.cross(t)).cross(r)));
                wreck.impulse(v, r, -t * friction.min(0.68 * normal));
            }
            Cause::Missile(_) => wreck.wave = Some((local, 0.)),
            Cause::Gun(_) => wreck.impulse(
                v,
                r,
                -r.normalize_or_zero() * 3. + wreck.rot * Vec3::NEG_Y * 6.,
            ),
        }
        (wreck, p)
    }
    pub fn parts(
        &self,
        center: Vec3,
        velocity: Vec3,
        surface: Option<Vec3>,
        immediate: bool,
    ) -> Separation {
        let cage = cage(self.ship);
        let damage = if let Some(n) = surface {
            // On body contact, compress the leading half of the cage against
            // the surface. Slide along the tangent while the far side carries on.
            let incoming = self.rot.conjugate() * velocity;
            let normal = self.rot.conjugate() * n;
            let speed = (-incoming.dot(normal)).max(0.);
            let slide = incoming - normal * incoming.dot(normal);
            let load = (normal * (speed * 0.012) - slide * 0.004).clamp_length_max(2.4);
            let crushed = cage.crush(-normal * 0.85, load, false, Some(&self.damage));
            // The final explosion loads the remaining links from the impact side.
            let shock = (incoming.length() * 0.006).min(1.28);
            Arc::new(cage.crush(-normal * 0.85, normal * shock, true, Some(&crushed)))
        } else {
            self.damage.clone()
        };
        let released = (0..cage.nodes.len())
            .map(|i| immediate || self.damage.attached(i) == surface.is_some())
            .collect();
        Separation {
            ship: self.ship,
            center,
            velocity,
            surface,
            rot: self.rot,
            omega: self.omega(),
            damage,
            released,
        }
    }
    pub fn advance(&mut self, v: &mut Vec3) {
        // Short pressure pulse in the aircraft frame. Apply each patch once
        // as the wavefront passes it, with distance attenuation.
        if let Some((source, radius)) = self.wave {
            let next = radius + 343. * DT;
            for (i, node) in cage(self.ship).nodes.iter().enumerate() {
                if !self.damage.attached(i) {
                    continue;
                }
                let patch = *node;
                let d = patch - source;
                let dist = d.length();
                if dist >= radius && dist < next {
                    let j = self.rot
                        * d.normalize_or_zero()
                        * (26. * 7.
                            / cage(self.ship).nodes.len() as f32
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
        let nodes = &cage(self.ship).nodes;
        let span2 = nodes.iter().map(|p| p.x * p.x).sum::<f32>().max(0.001);
        for (i, p) in nodes.iter().enumerate() {
            if !self.damage.attached(i) {
                continue;
            }
            // Outer nodes carry more of the lifting area. A missing tip
            // now removes only its own contribution to the moment.
            let weight = 2. * p.x * p.x / span2;
            let r = self.rot * self.damage.fragments[0].shape.transform_point3(*p);
            let air = airspeed + spin.cross(r);
            let lift = up * (0.00008 * air.length_squared() - 0.004 * air.dot(up) * air.length());
            self.impulse(
                v,
                r,
                (lift - air * (0.00055 * air.length())) * (DT * weight),
            );
        }
        let local = self.rot.conjugate() * *v;
        let drag = vec3(0.008, 0.014, 0.003) * local.abs() * local;
        // Accelerated fall keeps the race penalty short on high-altitude kills.
        *v -= (self.rot * drag + Vec3::Y * 100.) * DT;
        self.momentum *= (-1.4 * DT).exp();
        self.rot = (Quat::from_scaled_axis(self.omega() * DT) * self.rot).normalize();
    }
}
