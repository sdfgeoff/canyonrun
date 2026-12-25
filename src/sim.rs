use glam::*;
use std::collections::VecDeque;
pub const DT: f32 = 1. / 120.;
pub const COURSES: [&str; 4] = ["Redrock Run", "Glacier Narrows", "Canopy Falls", "Caldera"];
pub const SHIPS: [&str; 4] = ["Arrow", "Volt", "Comet", "Swift"];
pub const LENGTH: [f32; 4] = [3600., 4100., 4400., 4800.];
pub fn center(k: usize, s: f32) -> f32 {
    // Straight launch area before the first bend.
    let u = (s - 95.).max(0.);
    let t = (u + 40. * ((-u / 40.).exp() - 1.)) * [1., 1.13, 1.21, 1.29][k];
    40. * (t / 116.).sin() + 14. * (t / 54. + k as f32).sin() + 55. * (t / 260.).sin()
}
pub fn tangent(k: usize, s: f32) -> f32 {
    (center(k, s + 2.) - center(k, s - 2.)) / 4.
}
// Continuous lower rim shared by the terrain, flight envelope and HUD.
pub fn rim(k: usize, s: f32) -> f32 {
    60. + 9. * (s / 153. + k as f32).sin() + 4. * (s / 85.).sin()
}
pub fn width(k: usize, s: f32) -> f32 {
    46. + 6. * (s / 70. + k as f32).cos()
}
pub fn point(k: usize, s: f32, x: f32, y: f32) -> Vec3 {
    vec3(center(k, s) + x, y, -s)
}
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
    pub p: Vec3,
    pub velocity: Vec3,
    pub speed: f32,
    pub roll: f32,
    pub hull: f32,
    pub fuel: f32,
    pub ammo: i32,
    pub rockets: i32,
    pub flare: f32,
    pub burn: bool,
    pub slow: f32,
    pub flash: f32,
    pub end: f32,
    pub ship: usize,
    fire: f32,
    lock: f32,
    guard: f32,
    pub trail: VecDeque<(Vec3, Quat, bool, bool)>,
}
impl Pilot {
    fn new(k: usize, i: usize, ship: usize) -> Self {
        Self {
            p: point(k, 0., (i as f32 - 1.5) * 12., 16.),
            velocity: vec3(0., 0., -1.),
            speed: 0.,
            roll: 0.,
            hull: 100.,
            fuel: 100.,
            ammo: 80,
            rockets: 4,
            flare: 0.,
            burn: false,
            slow: 0.,
            flash: 0.,
            end: 0.,
            ship,
            fire: 0.,
            lock: 0.,
            guard: 0.,
            trail: VecDeque::new(),
        }
    }
    pub fn rot(&self) -> Quat {
        Quat::from_rotation_y(-self.velocity.x.atan2(-self.velocity.z))
            * Quat::from_rotation_x((self.velocity.y / self.speed.max(30.)).clamp(-0.55, 0.55))
            * Quat::from_rotation_z(self.roll)
    }
    fn hit(&mut self, h: f32) {
        self.flash = 0.24;
        self.hull -= h;
        self.slow = self.slow.max(h * 0.013);
        if self.hull <= 0. {
            self.hull = 100.;
            self.slow = 2.;
            self.velocity *= 0.2;
        }
    }
}
pub struct Shot {
    pub p: Vec3,
    pub v: Vec3,
    pub target: Option<usize>,
    pub owner: usize,
    pub age: f32,
    pub missile: bool,
}
pub struct Pickup {
    pub p: Vec3,
    pub ammo: bool,
    pub delay: f32,
}
pub struct Race {
    pub pilots: Vec<Pilot>,
    pub shots: Vec<Shot>,
    pub drops: Vec<Pickup>,
    pub k: usize,
    pub humans: usize,
    pub time: f32,
    pub tick: u64,
}
pub fn pillar(k: usize, i: i32) -> Vec3 {
    point(
        k,
        240. * i as f32,
        0. + (i as f32 * 2.4 + k as f32).sin() * 18.,
        0.,
    )
}
pub fn solid(k: usize, p: Vec3, r: f32) -> bool {
    let s = -p.z;
    let i = (s / 240.).round() as i32;
    let q = pillar(k, i);
    p.y < r
        || p.y > rim(k, s) - r
        || (p.x - center(k, s)).abs() > width(k, s) - r
        || (i > 0 && s < LENGTH[k] - 40. && (p - q).xz().length() < 6. + r && p.y < 32. + r)
}
impl Race {
    pub fn new(k: usize, humans: usize, ships: [usize; 4]) -> Self {
        let n = if humans == 1 { 4 } else { humans };
        let mut drops = vec![];
        for j in 0..(LENGTH[k] / 120.) as usize {
            let s = 90. + 120. * j as f32;
            drops.push(Pickup {
                p: point(
                    k,
                    s,
                    ((j * 17 % 5) as f32 - 2.) * 9.,
                    10. + (j % 3) as f32 * 7.,
                ),
                ammo: j % 2 == 0,
                delay: 0.,
            })
        }
        Self {
            pilots: (0..n)
                .map(|i| {
                    Pilot::new(
                        k,
                        i,
                        if i < humans {
                            ships[i]
                        } else {
                            (ships[0] + i) % 4
                        },
                    )
                })
                .collect(),
            shots: vec![],
            drops,
            k,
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
                (false, false) => (b.p.z, *j) < (a.p.z, i),
                (_, finished) => finished,
            })
            .count()
    }
    pub fn recover(&mut self, i: usize) {
        let Some(a) = self.pilots.get_mut(i) else {
            return;
        };
        if a.end > 0. || self.time < 0. {
            return;
        }
        let s = (-a.p.z - 12.).max(0.);
        a.p = point(self.k, s, 0., 39.);
        a.velocity = vec3(tangent(self.k, s), 0., -1.).normalize() * 18.;
        a.roll = 0.;
        a.slow = 1.;
        a.trail.clear();
    }
    pub fn done(&self) -> bool {
        self.pilots[..self.humans].iter().all(|a| a.end > 0.)
    }
    pub fn step(&mut self, inputs: [Input; 4]) {
        self.time += DT;
        if self.time < 0. {
            return;
        }
        self.tick += 1;
        let k = self.k;
        for d in &mut self.drops {
            d.delay -= DT
        }
        let old: Vec<_> = self.pilots.iter().map(|a| a.p).collect();
        let finished: Vec<_> = self.pilots.iter().map(|a| a.end > 0.).collect();
        for (i, a) in self.pilots.iter_mut().enumerate() {
            if a.end > 0. {
                continue;
            }
            let s = -a.p.z;

            let mut u = inputs[i];
            if i >= self.humans {
                let t = self.time + i as f32 * 3.;
                let target = center(k, s + 66.) + 14. * (t * 0.74).sin();
                let desired = (target - a.p.x).atan2(66.);
                let heading = a.velocity.x.atan2(-a.velocity.z);
                u.x = (desired - heading) * 3.4 + a.roll * 0.52;
                u.y = (14. + 6. * t.sin() - a.p.y) * 0.08;
                u.gun = t % 3.2 < 0.34;
                u.missile = t % 9. < 0.1;
                u.boost = t % 8. < 1.1;
                u.chaff = t % 7. < 0.12;
            }
            for b in [
                &mut a.guard,
                &mut a.flash,
                &mut a.lock,
                &mut a.fire,
                &mut a.slow,
                &mut a.flare,
            ] {
                *b = (*b - DT).max(0.)
            }
            if u.chaff && a.flare <= 0. {
                a.flare = 5.
            }
            a.burn = u.boost && a.fuel > 0. && a.slow == 0.;
            a.fuel = (a.fuel
                + if a.burn {
                    -31.
                } else if u.boost {
                    0.
                } else {
                    12.
                } * DT)
                .clamp(0., 100.);
            // Arcade force model in metres and seconds. No course input.
            let forward = vec3(a.velocity.x, 0., a.velocity.z).normalize_or(Vec3::NEG_Z);
            let right = forward.cross(Vec3::Y);
            a.roll += (-1.2 * u.x.clamp(-1., 1.) - a.roll) * DT * 7.;
            let drag = 0.0075 * a.velocity.length();
            let thrust = if a.slow > 0. {
                -46.
            } else if a.burn {
                150.
            } else {
                63.5
            };
            let lift = (Vec3::Y * a.roll.cos() - right * a.roll.sin())
                * (9.81 + 106. * a.roll.abs())
                * (a.speed / 75.).clamp(0., 1.);
            let gravity = -9.81 * Vec3::Y;
            // Vertical thrust trim keeps neutral flight level even while banking.
            // Ease out of climbs before the upper bound. A falling rim can also
            // push us down, but never changes heading or steers around a bend.
            let clearance = rim(k, s) - a.p.y - 5.;
            let climb = (u.y.clamp(-1., 1.) * 34.).min(clearance * 2.8);
            let trim = 9.81 - lift.y + 2.9 * (climb - a.velocity.y);
            let accel = forward * thrust - a.velocity * drag + lift + gravity + Vec3::Y * trim;
            a.velocity += accel * DT;
            if a.velocity.dot(forward) < 14. {
                a.velocity += forward * (14. - a.velocity.dot(forward));
            }
            a.speed = a.velocity.length();
            a.p += a.velocity * DT;
            let max_alt = rim(k, -a.p.z) - 5.;
            if a.p.y > max_alt {
                a.p.y = max_alt;
                a.velocity.y = a.velocity.y.min(0.);
            }
            // Keep the launch area bounded if the pilot turns around.
            if a.p.z > 35. {
                a.p.z = 34.;
                a.velocity.z = -a.velocity.z.abs();
                a.hit(12.);
            }
            let rot = a.rot();
            // Substeps bound displacement even at maximum boost. Probe both wings.
            if [-3.5, 0., 3.5]
                .iter()
                .any(|x| solid(k, a.p + rot * Vec3::X * *x, 1.2))
            {
                if a.guard == 0. {
                    a.hit(36.);
                    a.speed = 22.;
                    a.guard = 1.;
                    a.slow = 0.9;
                }
                let z = -a.p.z;
                let c = center(k, z);
                let w = width(k, z) - 6.;
                a.p.x = a.p.x.clamp(c - w, c + w);
                a.p.y = a.p.y.clamp(5., max_alt);
                let q = pillar(k, (z / 240.).round() as i32);
                if z > 100. && (a.p - q).xz().length() < 12. && a.p.y < 37. {
                    a.p.x = q.x + if a.p.x < q.x { -13. } else { 13. };
                }
                let side = (a.p.x - c).signum();
                let normal = if a.p.y <= 5. {
                    Vec3::Y
                } else if (a.p - q).xz().length() < 16. {
                    Vec3::X * (a.p.x - q.x).signum()
                } else {
                    vec3(-side, 0., -side * tangent(k, z)).normalize()
                };
                a.velocity -= normal * 1.45 * a.velocity.dot(normal).min(0.);
                a.velocity = a.velocity.normalize_or(Vec3::NEG_Z) * 22.;
                a.speed = 22.;
                a.trail.clear();
            }
            if self.tick.is_multiple_of(2) {
                a.trail.push_front((a.p, rot, a.burn, a.roll.abs() > 0.65));
                a.trail.truncate(36)
            }
            for d in &mut self.drops {
                if d.delay <= 0. && a.p.distance(d.p) < 5.5 {
                    d.delay = 6.;
                    if d.ammo {
                        a.ammo = 80;
                        a.rockets = 4
                    } else {
                        a.hull = 100.
                    }
                }
            }
            let missile = u.missile && a.lock == 0. && a.rockets > 0;
            if missile || (u.gun && a.fire == 0. && a.ammo > 0) {
                let aim = rot * Vec3::NEG_Z;
                let target = (0..old.len())
                    .filter(|&j| {
                        j != i
                            && !finished[j]
                            && (old[j] - a.p).normalize_or_zero().dot(aim)
                                > if missile { 0.68 } else { 0.965 }
                            && a.p.distance(old[j]) < 210.
                    })
                    .min_by_key(|&j| (old[j].distance(a.p) * 100.) as u32);
                let dir = target
                    .map(|j| (old[j] - a.p).normalize_or_zero())
                    .unwrap_or(aim);
                if missile {
                    a.lock = 0.7;
                    a.rockets -= 1
                } else {
                    a.fire = 0.095;
                    a.ammo -= 1
                }
                self.shots.push(Shot {
                    owner: i,
                    p: a.p + aim * 3.,
                    target: if missile { target } else { None },
                    v: dir * if missile { 205. } else { 360. },
                    missile,
                    age: 0.,
                })
            }
            if -a.p.z >= LENGTH[k] {
                a.end = self.time - (-a.p.z - LENGTH[k]) / (-a.velocity.z).max(1.);
            }
        }
        // Transfer closing speed between ships without pushing either through a wall.
        for i in 1..self.pilots.len() {
            let (others, tail) = self.pilots.split_at_mut(i);
            let a = &mut tail[0];
            for b in others {
                let delta = a.p - b.p;
                if a.end > 0. || b.end > 0. || delta.length_squared() > 25. {
                    continue;
                }
                let n = delta.normalize_or(Vec3::X);
                let closing = (b.velocity - a.velocity).dot(n);
                if closing > 0. {
                    let impulse = n * (0.68 * closing + 2.);
                    a.velocity += impulse;
                    b.velocity -= impulse;
                    if closing > 14. {
                        a.hit(12.);
                        b.hit(12.);
                    }
                }
            }
        }
        self.shots.retain_mut(|b| {
            if let Some(j) = b.target {
                let a = &self.pilots[j];
                if a.flare > 3.8 {
                    b.target = None;
                    b.v.y += 80.;
                } else {
                    b.v = (a.p - b.p).normalize_or_zero() * 205.;
                }
            }
            b.p += b.v * DT;
            b.age += DT;
            if b.age > 2. || solid(k, b.p, 0.) {
                return false;
            }
            for (i, a) in self.pilots.iter_mut().enumerate() {
                if i != b.owner && a.end == 0. && b.p.distance(a.p) < 3.7 {
                    a.hit(if b.missile { 46. } else { 9. });
                    return false;
                }
            }
            true
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finish() {
        for k in 0..4 {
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
        for k in 0..4 {
            let mut r = Race::new(k, 2, [0; 4]);
            r.time = 1.;
            for _ in 0..300 {
                r.step(
                    [Input {
                        y: 1.,
                        ..Default::default()
                    }; 4],
                );
                let a = &r.pilots[0];
                assert!(a.p.y <= rim(k, -a.p.z) - 4.99);
            }
            let high = r.pilots[0].p.y;
            assert!(high > 40.);
            for _ in 0..100 {
                r.step(
                    [Input {
                        y: -1.,
                        ..Default::default()
                    }; 4],
                );
            }
            assert!(r.pilots[0].p.y < high - 8.);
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
    fn missile_slows_and_pickups_restock() {
        let mut r = Race::new(0, 2, [0; 4]);
        r.time = 1.;
        r.pilots[1].p = r.pilots[0].p + Vec3::NEG_Z * 35.;
        let mut u = [Input::default(); 4];
        u[0].missile = true;
        for _ in 0..30 {
            r.step(u);
        }
        assert!(r.pilots[1].slow > 0. && r.pilots[1].hull < 100.);
        r.drops[0].p = r.pilots[0].p;
        r.drops[1].p = r.pilots[1].p;
        r.step([Input::default(); 4]);
        assert_eq!(r.pilots[0].rockets, 4);
        assert_eq!(r.pilots[1].hull, 100.);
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
