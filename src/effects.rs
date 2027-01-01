use crate::shapes as art;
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
    node: usize,
    pub(crate) tris: Vec<usize>,
}
pub struct Effects {
    pub(crate) panels: Vec<Vec<Panel>>,
    shader: crate::render::Shader,
    noise: Texture,
    clouds: Vec<Cloud>,
    vao: VertexArray,
    buffer: Buffer,
    instances: Vec<[f32; 12]>,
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
    // Bind triangles to nodes once. Connected nodes share one transform
    // until a hit tears the last path between them.
    pub(crate) fn fracture(model: &crate::asset::Geometry, ship: usize) -> Vec<Panel> {
        let cage = crate::asset::cage(ship);
        let mut groups = vec![vec![]; cage.nodes.len()];
        let point = |i: u32| Vec3::from_slice(&model.vertices[i as usize]);
        for (i, tri) in model.indices.chunks_exact(3).enumerate() {
            let p = (point(tri[0]) + point(tri[1]) + point(tri[2])) / 3.;
            groups[cage.nearest(p)].push(i * 3);
        }
        groups
            .into_iter()
            .enumerate()
            .filter(|(_, g)| !g.is_empty())
            .map(|(node, tris)| Panel { node, tris })
            .collect()
    }
    pub unsafe fn new(g: &Context) -> Self {
        let shader = program(
            g,
            include_str!("shaders/burst.vert"),
            include_str!("shaders/burst.frag"),
        );
        let noise = g.create_texture().unwrap();
        g.bind_texture(TEXTURE_3D, Some(noise));
        let bytes = include_bytes!("../art/vfx/density.r8");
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
            PixelUnpackData::Slice(Some(bytes)),
        );
        g.generate_mipmap(TEXTURE_3D);
        g.tex_parameter_i32(TEXTURE_3D, TEXTURE_MIN_FILTER, LINEAR_MIPMAP_LINEAR as i32);
        let vao = g.create_vertex_array().unwrap();
        g.bind_vertex_array(Some(vao));
        // Repeat the authored slice once at setup, preserving triangle order.
        let mut corners = Vec::new();
        for i in 0..14 {
            for v in art::SLICE.iter() {
                corners.push([v[0], v[1], i as f32]);
            }
        }
        g.bind_buffer(ARRAY_BUFFER, Some(g.create_buffer().unwrap()));
        g.buffer_data_u8_slice(ARRAY_BUFFER, bytemuck::cast_slice(&corners), STATIC_DRAW);
        g.enable_vertex_attrib_array(0);
        g.vertex_attrib_pointer_f32(0, 3, FLOAT, false, 12, 0);
        let buffer = g.create_buffer().unwrap();
        g.bind_buffer(ARRAY_BUFFER, Some(buffer));
        for i in 1..=3 {
            g.enable_vertex_attrib_array(i);
            g.vertex_attrib_pointer_f32(i, 4, FLOAT, false, 48, 16 * (i as i32 - 1));
            g.vertex_attrib_divisor(i, 1);
        }
        Self {
            panels: Vec::with_capacity(crate::sim::FIGHTERS),
            shader,
            noise,
            clouds: vec![],
            vao,
            buffer,
            instances: vec![],
        }
    }
    fn slices(&mut self, eye: Vec3, view: Vec3) {
        self.clouds
            .sort_by(|a, b| b.p.dot(view).total_cmp(&a.p.dot(view)));
        self.instances.clear();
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
            self.instances.push([
                c.p.x,
                c.p.y,
                c.p.z,
                c.radius,
                c.seed,
                c.age,
                c.fire,
                c.flash,
                c.smoke,
                fade / n as f32,
                n as f32,
                0.,
            ]);
        }
    }
}

impl Gfx {
    pub unsafe fn draw_clouds(&mut self, eye: Vec3, look: Vec3, vp: Mat4) {
        if self.effects.clouds.is_empty() {
            return;
        }
        let view = (look - eye).normalize();
        self.effects.slices(eye, view);
        if self.effects.instances.is_empty() {
            return;
        }
        let x = view.cross(Vec3::Y).normalize_or(Vec3::X);
        let basis = Mat3::from_cols(x, x.cross(view), view);
        let g = &self.gl;
        let shader = &self.effects.shader;
        g.use_program(Some(shader.id));
        g.uniform_matrix_4_f32_slice(shader.loc("vp").as_ref(), false, &vp.to_cols_array());
        g.bind_texture(TEXTURE_3D, Some(self.effects.noise));
        g.uniform_1_i32(shader.loc("field").as_ref(), 0);
        g.uniform_matrix_3_f32_slice(shader.loc("basis").as_ref(), false, &basis.to_cols_array());
        g.bind_vertex_array(Some(self.effects.vao));
        g.bind_buffer(ARRAY_BUFFER, Some(self.effects.buffer));
        g.buffer_data_u8_slice(
            ARRAY_BUFFER,
            bytemuck::cast_slice(&self.effects.instances),
            STREAM_DRAW,
        );
        g.enable(BLEND);
        g.blend_func(ONE, ONE_MINUS_SRC_ALPHA);
        g.depth_mask(false);
        g.draw_arrays_instanced(
            TRIANGLES,
            0,
            14 * art::SLICE.len() as i32,
            self.effects.instances.len() as i32,
        );
        g.depth_mask(true);
    }
    pub fn damaged(&mut self, a: &Pilot, w: &crate::wreck::Wreck) {
        let transform = Mat4::from_rotation_translation(w.rot, a.p) * w.damage.fragments[0].shape;
        for (part, panel) in self.effects.panels[a.ship].iter().enumerate() {
            if w.damage.attached(panel.node) {
                self.frames[a.ship].piece(part, transform, -1.);
            }
        }
    }
    fn breakup(&mut self, b: &crate::wreck::Separation, age: f32, seed: i32) {
        for (group, f) in b.damage.fragments.iter().enumerate() {
            let mut panels = self.effects.panels[b.ship]
                .iter()
                .enumerate()
                .filter(|(_, p)| b.released[p.node] && b.damage.owner[p.node] == group)
                .peekable();
            if panels.peek().is_none() {
                continue;
            }
            let k = seed + group as i32 * 91;
            let pivot = f.pivot;
            let offset = b.rot * pivot;
            let mut v = b.velocity + b.omega.cross(offset);
            let outward = offset.normalize_or(Vec3::Y);
            if let Some(n) = b.surface {
                // Equal node masses. A larger surviving section gets less
                // separation speed from the same amount of blast energy.
                let mass = b.damage.owner.iter().filter(|&&id| id == group).count() as f32;
                v = crate::wreck::rebound(v, n) + outward * ((20. + rand(k) * 18.) / mass.sqrt());
                v += n * (10. - v.dot(n)).max(0.);
            }
            let drift = (1. - (-2.8 * age).exp()) / 2.8;
            let mut pos = b.center
                + offset
                + v * drift
                + (outward * (12. + rand(k) * 16.) + Vec3::Y * 14.) * (age - drift)
                - Vec3::Y * 15. * age * age;
            // A single low restitution bounce off the river plane. Invert
            // the drag integral for the time the falling panel crossed it.
            let water = self.light.environment.water;
            if water.flood && pos.y < water.level && v.y < -1. {
                let drop = (b.center.y + offset.y - water.level).max(0.);
                let remaining = 1. - 2.8 * drop / (-v.y);
                if remaining > 0. {
                    let since = age + remaining.ln() / 2.8;
                    if since >= 0. {
                        pos.y = water.level + (-v.y * remaining * 0.32 - 15. * since) * since;
                    }
                }
            }
            if water.flood && pos.y < water.level - 3. {
                continue;
            }
            let torque = outward.cross(v.normalize_or_zero()) * (7. + rand(k + 1) * 12.);
            let spin = Quat::from_scaled_axis(b.omega * drift + torque * (age - drift)) * b.rot;
            let heat = (1. - age * 2.4).max(0.) * rand(k + 8).powi(3) * 0.55;
            let transform = Mat4::from_rotation_translation(spin, pos - spin * pivot) * f.shape;
            for (i, _) in panels {
                self.frames[b.ship].piece(i, transform, heat);
            }
            if group % 3 == 0 && age < 1. {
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
            let water = self.light.environment.water;
            if water.flood && head.y < water.level {
                continue;
            }
            let tail = path((t - 0.085).max(0.));
            let side = (head - tail).cross(eye - head).normalize_or_zero() * 0.68;
            let strength = 1. - t / 0.75;
            let normal = side.cross(axis);
            if normal.length_squared() > 1e-9 {
                self.stamp(
                    &art::SHARD,
                    head,
                    Mat3::from_cols(side, axis, normal),
                    strength,
                );
            }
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
        self.strip(
            &art::SPARK,
            [end, a],
            [side; 2],
            vec3(1., heat, 1.),
            [0., heat],
        );
    }
    pub fn explosions(&mut self, r: &Race, eye: Vec3) {
        for b in &r.bursts {
            let age = b.age(r.tick);
            let phase = age / b.duration();
            let (size, count) = match b.kind {
                Blast::Missile => art::FX.bursts[0],
                Blast::Aircraft => art::FX.bursts[1],
                Blast::Wreck(..) => art::FX.bursts[2],
            };
            let seed = (b.tick % 4093) as i32 + (b.p.x * 37.) as i32;
            let drift = b.velocity * ((1. - (-3. * age).exp()) / 3.);
            let p = b.p + drift + Vec3::Y * (age * age * 2.6);
            let distance = eye.distance(p);
            if distance > 450. {
                continue;
            }
            if let Some(parts) = &b.parts {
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
    pub fn wreck_fire(
        &mut self,
        a: &Pilot,
        w: &crate::wreck::Wreck,
        tick: u64,
        eye: Vec3,
        local: bool,
    ) {
        let root = a.p + w.rot * w.vent;
        let age = (tick - w.ignition) as f32 * DT;
        let pulse = 0.85 + 0.18 * (age * 43.).sin() + 0.13 * (age * 81.).sin();
        self.lamps
            .push((root + Vec3::Y * 0.5, vec3(38., 8., 0.9) * pulse, 8.));
        let near = eye.distance_squared(root) < 105. * 105.;
        // Each history sample is one physics tick. Tie emission to its
        // birth tick so a rolling fighter leaves the same trail in every view.
        for (i, &(point, rot, _, _)) in a.trail.iter().enumerate() {
            let born = tick - i as u64;
            let t = i as f32 * DT;
            if t >= 0.28 {
                break;
            }
            let k = (born % 65536) as i32 * 13 + a.ship as i32 * 131;
            let offset = rot * w.vent;
            let source = point + offset;
            // Hot gas inherits the motion of the vent, then loses speed
            // rapidly to drag. Use the pose history to include rotation.
            let velocity = if let Some(&(prev, q, ..)) = a.trail.get(i + 1) {
                (source - (prev + q * w.vent)) / DT
            } else {
                a.velocity
            };
            let scatter = vec3(rand(k) - 0.5, rand(k + 1), rand(k + 2) - 0.5);
            if i == 0 || born.is_multiple_of(if near { 2 } else { 4 }) {
                let drift = (1. - (-14. * t).exp()) / 14.;
                let p = source + velocity * drift + scatter * (0.3 + t * 10.) + Vec3::Y * (t * 6.);
                let life = (1. - t / 0.28).max(0.);
                let heat = (1. - t / 0.088).max(0.);
                self.effects.clouds.push(Cloud {
                    p,
                    radius: (0.68 + 0.39 * rand(k + 3) + t * 5.) * life.min(0.5) * 2.,
                    seed: rand(k + 4) * 60.,
                    age: t * 6.,
                    fire: heat * (0.38 + 0.48 * rand(k + 5)) * pulse,
                    flash: 0.,
                    smoke: life * (1. - heat) * if local { 0.22 } else { 0.58 },
                });
            }
            if near && i > 0 && t < 0.18 {
                let launch = velocity + scatter * 42.;
                let path =
                    |u: f32| source + launch * ((1. - (-7. * u).exp()) / 7.) - Vec3::Y * 9. * u * u;
                let end = path(t);
                let start = path((t - 0.008).max(0.));
                let side = (end - start).cross(eye - end).normalize_or_zero() * 0.055;
                self.streak(end, start, side, 0.9 * (1. - t / 0.18));
            }
        }
    }
}
