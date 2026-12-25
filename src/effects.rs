// Camera-facing volume slices share a world-oriented density field. All views
// evaluate the same immutable burst records and deterministic fragment paths.
use crate::{
    render::{program, Gfx},
    scene::rand,
    sim::*,
};
use glam::*;
use glow::{HasContext, *};

pub struct Effects {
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
    pub unsafe fn new(g: &Context) -> Self {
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
    pub fn explosions(&mut self, r: &Race, eye: Vec3) {
        for b in &r.bursts {
            let age = b.age(r.tick);
            let phase = age / b.duration();
            let (size, count) = match b.kind {
                Blast::Missile => (6., 58),
                Blast::Aircraft => (10., 94),
                Blast::Crash => (3.2, 34),
            };
            let seed = (b.tick % 4093) as i32 + (b.p.x * 37.) as i32;
            let drift = b.velocity * ((1. - (-3. * age).exp()) / 3.);
            let p = b.p + drift + Vec3::Y * (age * age * 2.6);
            let distance = eye.distance(p);
            if distance > 450. {
                continue;
            }
            let flash = (-18. * age).exp();
            let fire = (1. - phase * 1.85).max(0.).powi(2);
            let radius = size * (0.16 + 0.84 * (1. - (-6. * age).exp()) + 0.22 * phase);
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
                    vec3(1., 0.27, 0.045) * (flash * 175. + fire * 48.),
                    size * 3.,
                ));
            }
            if age > 0.95 {
                continue;
            }
            for j in 0..if distance > 100. { count / 3 } else { count } {
                let k = seed + j * 17;
                let life = 0.23 + rand(k) * 0.72;
                if age >= life {
                    continue;
                }
                let d = vec3(rand(k + 1), rand(k + 2), rand(k + 3)) - 0.5;
                let speed = d.normalize_or_zero() * size * (2.5 + rand(k + 4) * 6.) + b.velocity;
                let path =
                    |t: f32| b.p + speed * ((1. - (-1.9 * t).exp()) / 1.9) - Vec3::Y * 6. * t * t;
                let a = path(age);
                let end = path((age - 0.028).max(0.));
                let side = (a - end).cross(eye - a).normalize_or_zero() * (0.07 + distance * 0.001);
                let heat = 1. - age / life;
                for (pos, u, v) in [
                    (a, -1., 1.),
                    (a, 1., 1.),
                    (end, -1., 0.),
                    (a, 1., 1.),
                    (end, 1., 0.),
                    (end, -1., 0.),
                ] {
                    self.plume.extend((pos + side * u).to_array());
                    self.plume.extend([
                        0.,
                        1.,
                        0.,
                        1.,
                        0.54 * heat,
                        0.035,
                        -3.,
                        0.,
                        u,
                        v * heat,
                        0.,
                    ]);
                }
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
