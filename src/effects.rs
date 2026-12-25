// Camera-facing volume slices share a world-oriented density field. All views
// evaluate the same immutable burst records and deterministic fragment paths.
use crate::{
    render::{program, Gfx},
    scene::rand,
    sim::*,
};
use glam::*;
use glow::{HasContext, *};

pub(crate) struct Panel {
    mask: u32,
    pivot: Vec3,
    pub(crate) tris: Vec<usize>,
}
pub struct Effects {
    pub(crate) panels: Vec<Vec<Panel>>,
    shader: Program,
    noise: Texture,
    clouds: Vec<Cloud>,
    vertices: Vec<f32>,
}
struct Cloud {
    p: Vec3,
    radius: f32,
    seed: f32,
    age: f32,
    fire: f32,
    flash: f32,
    smoke: f32,
}
impl Effects {
    // Split the actual fighter into panels once at load time, retaining its
    // local paint coordinates. Each section spins about its own centroid.
    fn fracture(model: &[f32]) -> Vec<Panel> {
        let mut groups: [Vec<usize>; 20] = Default::default();
        for (i, tri) in model.chunks_exact(33).enumerate() {
            let p = (Vec3::from_slice(tri)
                + Vec3::from_slice(&tri[11..])
                + Vec3::from_slice(&tri[22..]))
                / 3.;
            let x = ((p.x + 4.) / 1.6).clamp(0., 4.) as usize;
            let z = ((p.z + 4.) / 2.).clamp(0., 3.) as usize;
            groups[z * 5 + x].push(i * 33);
        }
        groups
            .into_iter()
            .enumerate()
            .filter(|(_, g)| !g.is_empty())
            .map(|(cell, tris)| {
                let mut pivot = Vec3::ZERO;
                for &i in &tris {
                    for v in model[i..i + 33].chunks_exact(11) {
                        pivot += Vec3::from_slice(v);
                    }
                }
                Panel {
                    mask: 1 << cell,
                    pivot: pivot / (tris.len() * 3) as f32,
                    tris,
                }
            })
            .collect()
    }
    pub unsafe fn new(g: &Context, models: &[Vec<f32>]) -> Self {
        let shader = program(g, include_str!("burst.vert"), include_str!("burst.frag"));
        let noise = g.create_texture().unwrap();
        g.bind_texture(TEXTURE_3D, Some(noise));
        let bytes: Vec<_> = (0..64 * 64 * 64).map(|i| (rand(i) * 255.) as u8).collect();
        g.tex_image_3d(
            TEXTURE_3D,
            0,
            R8 as i32,
            64,
            64,
            64,
            0,
            RED,
            UNSIGNED_BYTE,
            PixelUnpackData::Slice(Some(&bytes)),
        );
        g.generate_mipmap(TEXTURE_3D);
        g.tex_parameter_i32(TEXTURE_3D, TEXTURE_MIN_FILTER, LINEAR_MIPMAP_LINEAR as i32);
        Self {
            panels: models[..4].iter().map(|m| Self::fracture(m)).collect(),
            shader,
            noise,
            clouds: vec![],
            vertices: vec![],
        }
    }
    fn slices(&mut self, eye: Vec3, view: Vec3) {
        self.clouds
            .sort_by(|a, b| b.p.dot(view).total_cmp(&a.p.dot(view)));
        let x = view.cross(Vec3::Y).normalize_or(Vec3::X);
        let y = x.cross(view);
        self.vertices.clear();
        for c in self.clouds.drain(..) {
            let distance = c.p.distance(eye);
            let depth = (c.p - eye).dot(view);
            if depth <= 0. || distance > 440. {
                continue;
            }
            // Pull density down as the camera flies through a cloud.
            let fade = ((distance / c.radius - 0.85) * 0.5).clamp(0., 1.);
            if fade == 0. {
                continue;
            }
            let n = if distance > 130. || c.radius < 1.8 {
                5
            } else if distance < 2. * c.radius {
                8
            } else {
                14
            };
            let weight = fade / n as f32;
            for i in 0..n {
                let z = 1. - (2. * i as f32 + 1.) / n as f32;
                let w = (1. - z * z).sqrt();
                for (u, v) in [(-w, -w), (w, -w), (w, w), (-w, -w), (w, w), (-w, w)] {
                    let q = x * u + y * v + view * z;
                    self.vertices.extend((c.p + q * c.radius).to_array());
                    self.vertices.extend(q.to_array());
                    self.vertices
                        .extend([c.seed, c.age, c.fire, c.flash, c.smoke, weight]);
                }
            }
        }
    }
}

impl Gfx {
    pub unsafe fn draw_clouds(&mut self, eye: Vec3, look: Vec3, vp: Mat4) {
        if self.effects.clouds.is_empty() {
            return;
        }
        self.effects.slices(eye, (look - eye).normalize());
        let g = &self.gl;
        let shader = self.effects.shader;
        g.use_program(Some(shader));
        g.uniform_matrix_4_f32_slice(
            g.get_uniform_location(shader, "vp").as_ref(),
            false,
            &vp.to_cols_array(),
        );
        g.bind_texture(TEXTURE_3D, Some(self.effects.noise));
        g.uniform_1_i32(g.get_uniform_location(shader, "field").as_ref(), 0);
        let n = self.upload(&self.effects.vertices, &[3, 3, 4, 2]);
        g.enable(BLEND);
        g.blend_func(ONE, ONE_MINUS_SRC_ALPHA);
        g.depth_mask(false);
        g.draw_arrays(TRIANGLES, 0, n);
        g.depth_mask(true);
    }
    pub fn damaged(&mut self, a: &Pilot, missing: u32) {
        let q = a.rot();
        for (part, panel) in self.effects.panels[a.ship].iter().enumerate() {
            if panel.mask & missing != 0 {
                continue;
            }
            if a.ship == 0 {
                self.frame
                    .piece(part, Mat4::from_rotation_translation(q, a.p), -1.);
                continue;
            }
            for &i in &panel.tris {
                for v in self.models[a.ship][i..i + 33].chunks_exact(11) {
                    self.mesh.extend((a.p + q * Vec3::from_slice(v)).to_array());
                    self.mesh.extend((q * Vec3::from_slice(&v[3..])).to_array());
                    self.mesh.extend_from_slice(&v[6..]);
                    self.mesh.extend_from_slice(&v[..3]);
                }
            }
        }
    }
    fn breakup(&mut self, b: crate::wreck::Separation, age: f32, seed: i32) {
        let model = &self.models[b.ship];
        for (i, panel) in self.effects.panels[b.ship].iter().enumerate() {
            if panel.mask & b.mask == 0 {
                continue;
            }
            let k = seed + i as i32 * 91;
            let offset = b.rot * panel.pivot;
            let v = b.velocity + b.omega.cross(offset);
            let outward = offset.normalize_or(Vec3::Y);
            let drift = (1. - (-2.8 * age).exp()) / 2.8;
            let mut pos = b.center
                + offset
                + v * drift
                + (outward * (12. + rand(k) * 16.) + Vec3::Y * 14.) * (age - drift)
                - Vec3::Y * 15. * age * age;
            // A single low restitution bounce off the river plane. Invert
            // the drag integral for the time the falling panel crossed it.
            if pos.y < 0. && v.y < -1. {
                let drop = (b.center.y + offset.y).max(0.);
                let remaining = 1. - 2.8 * drop / (-v.y);
                if remaining > 0. {
                    let since = age + remaining.ln() / 2.8;
                    if since >= 0. {
                        pos.y = (-v.y * remaining * 0.32 - 15. * since) * since;
                    }
                }
            }
            if pos.y < -3. {
                continue;
            }
            let torque = outward.cross(v.normalize_or_zero()) * (7. + rand(k + 1) * 12.);
            let spin = Quat::from_scaled_axis(b.omega * drift + torque * (age - drift)) * b.rot;
            let heat = (1. - age * 1.6).max(0.) * rand(k + 8);
            if b.ship == 0 {
                self.frame.piece(
                    i,
                    Mat4::from_rotation_translation(spin, pos - spin * panel.pivot),
                    heat,
                );
            } else {
                for &start in &panel.tris {
                    for v in model[start..start + 33].chunks_exact(11) {
                        let p = Vec3::from_slice(v);
                        self.mesh
                            .extend((pos + spin * (p - panel.pivot)).to_array());
                        self.mesh
                            .extend((spin * Vec3::from_slice(&v[3..])).to_array());
                        let charred =
                            Vec3::from_slice(&v[6..]) * 0.48 + vec3(1., 0.15, 0.006) * heat;
                        self.mesh.extend(charred.to_array());
                        self.mesh.extend([v[9], heat * 2., p.x, p.y, p.z]);
                    }
                }
            }
            if i % 3 == 0 && age < 1. {
                self.effects.clouds.push(Cloud {
                    p: pos,
                    radius: 1.5,
                    seed: rand(k) * 61.,
                    age,
                    fire: 1. - age,
                    flash: 0.,
                    smoke: 0.6 * (1. - age),
                });
            }
        }
    }
    fn scatter_fire(&mut self, b: &Burst, age: f32, seed: i32, size: f32, eye: Vec3) {
        let ground = matches!(b.kind, Blast::Wreck(..));
        let count = if ground { 9 } else { 6 };
        // Staggered pockets of flame and ballistic trails break up the silhouette.
        for i in 0..count {
            let k = seed + i * 37;
            let t = age - rand(k + 1) * 0.17;
            if !(0.0..1.45).contains(&t) {
                continue;
            }
            let theta = i as f32 * 2.4 + rand(k) * 0.6;
            let axis = vec3(
                theta.cos(),
                if ground {
                    rand(k + 2) * 1.25 + 0.18
                } else {
                    rand(k + 2) * 1.7 - 0.78
                },
                theta.sin(),
            );
            let scale = 1. - (-t * 7.).exp();
            let pos = b.p + (axis * size * 0.68 + b.velocity * 0.18) * scale + Vec3::Y * t * 3.;
            let life = 1. - t / 1.45;
            self.effects.clouds.push(Cloud {
                p: pos,
                radius: size * (0.15 + scale * (0.22 + rand(k + 3) * 0.28)),
                seed: rand(k + 4) * 48.,
                age: t,
                fire: life.powi(3) * 1.25,
                flash: 0.,
                smoke: life * 0.85,
            });
            if i % 2 == 0 || t > 0.75 {
                continue;
            }
            let velocity = axis * size * 4. + b.velocity;
            let path =
                |u: f32| b.p + velocity * ((1. - (-2. * u).exp()) * 0.5) - Vec3::Y * 14. * u * u;
            let head = path(t);
            if head.y < 0. {
                continue;
            }
            let tail = path((t - 0.085).max(0.));
            let side = (head - tail).cross(eye - head).normalize_or_zero() * 0.68;
            let strength = 1. - t / 0.75;
            self.face(
                [
                    head + side * 0.35,
                    head - side * 0.35,
                    head - side * 0.15 + axis * 0.85,
                    head + side * 0.15 + axis * 0.85,
                ],
                vec3(0.24, 0.067, 0.01),
                0.,
                4. * strength,
            );
            self.streak(head, tail, side, strength);
            for j in 0..5 {
                let u = t - 0.042 * j as f32;
                if u < 0. {
                    break;
                }
                self.effects.clouds.push(Cloud {
                    p: path(u),
                    radius: 0.75 + 0.23 * j as f32,
                    seed: rand(k) * 39.,
                    age: t,
                    fire: strength * (1. - j as f32 / 4.).max(0.),
                    flash: 0.,
                    smoke: 0.85 * strength,
                });
            }
        }
    }
    fn streak(&mut self, a: Vec3, end: Vec3, side: Vec3, heat: f32) {
        for (pos, u, v) in [
            (a, -1., 1.),
            (a, 1., 1.),
            (end, -1., 0.),
            (a, 1., 1.),
            (end, 1., 0.),
            (end, -1., 0.),
        ] {
            self.plume.extend((pos + side * u).to_array());
            self.plume
                .extend([0., 1., 0., 1., 0.54 * heat, 0.035, -3., 0., u, v * heat, 0.]);
        }
    }
    pub fn explosions(&mut self, r: &Race, eye: Vec3) {
        for b in &r.bursts {
            let age = b.age(r.tick);
            let phase = age / b.duration();
            let (size, count) = match b.kind {
                Blast::Missile => (9., 96),
                Blast::Aircraft => (14., 145),
                Blast::Wreck(..) => (11., 180),
            };
            let seed = (b.tick % 4093) as i32 + (b.p.x * 37.) as i32;
            let drift = b.velocity * ((1. - (-3. * age).exp()) / 3.);
            let p = b.p + drift + Vec3::Y * (age * age * 2.6);
            let distance = eye.distance(p);
            if distance > 450. {
                continue;
            }
            if let Some(parts) = b.parts {
                self.breakup(parts, age, seed);
            }
            if distance < 300. {
                self.scatter_fire(b, age, seed, size, eye);
            }
            let flash = (-15. * age).exp();
            let fire = (1. - phase * 1.85).max(0.).powi(2);
            let radius = size * (0.22 + 0.78 * (1. - (-10. * age).exp()) + 0.22 * phase);
            let smoke = (1. - phase).powi(2) * (1. - (-12. * age).exp());
            self.effects.clouds.push(Cloud {
                p,
                radius,
                seed: rand(seed) * 51.,
                age,
                fire,
                flash,
                smoke,
            });
            if fire > 0. {
                self.lamps.push((
                    p,
                    vec3(1., 0.27, 0.045) * (flash * 385. + fire * 115.),
                    size * 3.8,
                ));
            }
            if age > 0.95 {
                continue;
            }
            for j in 0..if distance > 100. {
                count * 2 / 3
            } else {
                count
            } {
                let k = seed + j * 17;
                let life = 0.23 + rand(k) * 0.72;
                if age >= life {
                    continue;
                }
                let d = vec3(rand(k + 1), rand(k + 2), rand(k + 3)) - 0.5;
                let mut speed =
                    d.normalize_or_zero() * size * (3.6 + rand(k + 4) * 6.) + b.velocity;
                if matches!(b.kind, Blast::Wreck(..)) {
                    speed.y = speed.y.abs();
                }
                let path =
                    |t: f32| b.p + speed * ((1. - (-1.9 * t).exp()) / 1.9) - Vec3::Y * 6. * t * t;
                let a = path(age);
                let end = path((age - 0.052).max(0.));
                let side = (a - end).cross(eye - a).normalize_or_zero() * (0.12 + distance * 0.002);
                let heat = 1. - age / life;
                self.streak(a, end, side, heat.sqrt());
            }
        }
    }
    pub fn engine_fire(&mut self, a: &Pilot, socket: Vec3, time: f32, local: bool) {
        let strength = (a.fire_time * 3.).min(1.);
        let p = a.p + a.rot() * socket;
        self.lamps.push((p, vec3(15., 3., 0.3) * strength, 6.));
        self.effects.clouds.push(Cloud {
            p,
            radius: 1.15,
            seed: 3.,
            age: time,
            fire: strength,
            flash: 0.,
            smoke: 0.,
        });
        for (i, (point, rot, _, _)) in a.trail.iter().enumerate().step_by(5) {
            let t = i as f32 / 36.;
            if t * 0.6 > ENGINE_FIRE - a.fire_time {
                break;
            }
            self.effects.clouds.push(Cloud {
                p: *point + *rot * socket + Vec3::Y * t * 1.9,
                radius: 1. + t * 1.7,
                age: time,
                seed: 3. + t,
                fire: strength * (1. - t * 4.).max(0.),
                flash: 0.,
                smoke: if local { 0.038 } else { 0.28 } * strength * (1. - t),
            });
        }
    }
}
