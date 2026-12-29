//! Horizontal current for flooded terrain. Rasterize the submerged footprint
//! once, then project the prevailing current around its boundaries.
use super::{Grid, Terrain};
use glam::*;
use glow::*;
use std::time::Instant;

#[derive(Default)]
pub(super) struct Flow {
    texture: Option<Texture>,
    bounds: Vec4,
    level: Option<(f32, f32)>,
    pub(super) dirty: Option<Instant>,
    pending: Option<std::thread::JoinHandle<Map>>,
}

struct Map {
    bounds: Vec4,
    width: usize,
    pixels: Vec<u8>,
}
impl Map {
    fn build(grid: &Grid, level: f32, dir: Vec2, limit: u32) -> Self {
        let (bounds, width, wet) = footprint(grid, level, limit);
        Self {
            bounds,
            width,
            pixels: currents(width, &wet, dir),
        }
    }
}

fn footprint(grid: &Grid, level: f32, limit: u32) -> (Vec4, usize, Vec<f32>) {
    let mut lo = Vec2::splat(f32::INFINITY);
    let mut hi = -lo;
    // A partly submerged triangle can extend beyond its wet vertices.
    for (i, p) in grid.points.iter().enumerate() {
        if p.y <= level {
            let x = i % grid.width;
            let y = i / grid.width;
            for j in y.saturating_sub(1)..=(y + 1).min(grid.height - 1) {
                for k in x.saturating_sub(1)..=(x + 1).min(grid.width - 1) {
                    let q = grid.at(k, j).xz();
                    lo = lo.min(q);
                    hi = hi.max(q);
                }
            }
        }
    }
    if !lo.is_finite() {
        return (Vec4::ONE, 1, vec![0.]);
    }
    // Reserve a dry perimeter for the stencil. Limit both the longer axis
    // and total area so a wide ocean doesn't allocate a map-sized texture.
    let span = hi - lo;
    let pitch = 1.25f32
        .max(span.max_element() / (limit.min(16384) - 12) as f32)
        .max((span.x * span.y / 2_000_000.).sqrt());
    lo -= Vec2::splat(6. * pitch);
    let size = (span / pitch).ceil().as_uvec2() + UVec2::splat(12);
    let w = size.x as usize;
    let mut wet = vec![0.; w * size.y as usize];
    let project = |p: Vec3| (p.xz() - lo) / pitch - Vec2::splat(0.5);
    let mut triangle = |a: Vec3, b: Vec3, c: Vec3| {
        if a.y.min(b.y).min(c.y) > level {
            return;
        }
        let (p, q, r) = (project(a), project(b), project(c));
        let det = (q - p).perp_dot(r - p);
        if det.abs() < 1e-7 {
            return;
        }
        let min = p.min(q).min(r).ceil().as_uvec2().max(UVec2::ONE);
        let max = p
            .max(q)
            .max(r)
            .floor()
            .as_uvec2()
            .min(size - UVec2::splat(2));
        for y in min.y..=max.y {
            for x in min.x..=max.x {
                let d = vec2(x as f32, y as f32) - p;
                let u = d.perp_dot(r - p) / det;
                let v = (q - p).perp_dot(d) / det;
                if u >= -1e-5
                    && v >= -1e-5
                    && u + v <= 1.00001
                    && a.y + u * (b.y - a.y) + v * (c.y - a.y) <= level
                {
                    wet[y as usize * w + x as usize] = 1.;
                }
            }
        }
    };
    for y in 0..grid.height - 1 {
        for x in 0..grid.width - 1 {
            let a = grid.at(x, y);
            let b = grid.at(x + 1, y);
            let c = grid.at(x, y + 1);
            let d = grid.at(x + 1, y + 1);
            triangle(a, b, d);
            triangle(a, d, c);
        }
    }
    let scale = (size.as_vec2() * pitch).recip();
    (vec4(lo.x, lo.y, scale.x, scale.y), w, wet)
}

// Source terms are the divergence of a uniform flow at land boundaries.
// Jacobi iterations with no flux through dry neighbours give a local pressure
// correction. This is a steady visual approximation, not a fluid simulation.
fn currents(w: usize, wet: &[f32], dir: Vec2) -> Vec<u8> {
    let mut data = vec![0; wet.len() * 4];
    let mut p = vec![0.; wet.len()];
    let mut next = p.clone();
    let mut cover = wet.to_vec();
    let mut blurred = p.clone();
    let cells = w..wet.len() - w;
    for _ in 0..24 {
        for i in cells.clone() {
            let adj = [i - 1, i + 1, i - w, i + w];
            let mut sum = 0.;
            let mut blur = 0.;
            for j in adj {
                sum += p[i] + wet[j] * (p[j] - p[i]);
                blur += cover[j];
            }
            next[i] = wet[i]
                * (sum + dir.x * (wet[i - 1] - wet[i + 1]) + dir.y * (wet[i - w] - wet[i + w]))
                * 0.25;
            blurred[i] = if i % w == 0 || i % w == w - 1 {
                0.
            } else {
                cover[i] * 0.5 + blur * 0.125
            };
        }
        std::mem::swap(&mut p, &mut next);
        std::mem::swap(&mut cover, &mut blurred);
    }
    for i in 0..wet.len() {
        let mut v = Vec2::ZERO;
        if wet[i] > 0. {
            let flux = |j: usize, d: f32| wet[j] * (d + p[i] - p[j]);
            v = 0.5
                * vec2(
                    flux(i + 1, dir.x) - flux(i - 1, -dir.x),
                    flux(i + w, dir.y) - flux(i - w, -dir.y),
                );
            v *= cover[i].clamp(0., 1.);
        }
        let encode = |x: f32| (128. + x * 64.).round() as u8;
        data[i * 4..i * 4 + 4].copy_from_slice(&[
            encode(v.x),
            encode(v.y),
            (255. * cover[i]) as u8,
            255,
        ]);
    }
    data
}

impl Terrain {
    pub(super) unsafe fn prepare_flow(&mut self, g: &Context, w: crate::lighting::Water) {
        let f = &mut self.flow;
        if !w.flow_map || !w.flood {
            if let Some(t) = f.texture.take() {
                g.delete_texture(t);
            }
            f.level = None;
            f.pending = None;
            return;
        }
        // Build the initial map before the first race view. Editor changes
        // reuse the previous texture while one worker solves the new grid.
        if f.level != Some((w.level, w.heading)) {
            if f.texture.is_some() {
                f.dirty = Some(Instant::now());
            }
            f.level = Some((w.level, w.heading));
        }
        let map = if let Some(job) = &f.pending {
            if !job.is_finished() {
                return;
            }
            let result = f.pending.take().unwrap().join();
            if f.dirty.is_some() {
                return;
            }
            result.expect("flow calculation")
        } else if f.texture.is_none() {
            f.dirty = None;
            Map::build(
                &self.grid,
                w.level,
                w.direction(),
                g.get_parameter_i32(MAX_TEXTURE_SIZE) as u32,
            )
        } else {
            if f.dirty.is_some_and(|t| t.elapsed().as_millis() >= 180) {
                f.dirty = None;
                let grid = self.grid.clone();
                let limit = g.get_parameter_i32(MAX_TEXTURE_SIZE) as u32;
                f.pending = Some(std::thread::spawn(move || {
                    Map::build(&grid, w.level, w.direction(), limit)
                }));
            }
            return;
        };
        let Map {
            bounds,
            width,
            pixels,
        } = map;
        let tex = *f
            .texture
            .get_or_insert_with(|| g.create_texture().expect("flow texture"));
        g.active_texture(TEXTURE8);
        g.bind_texture(TEXTURE_2D, Some(tex));
        g.tex_image_2d(
            TEXTURE_2D,
            0,
            RGBA8 as i32,
            width as i32,
            (pixels.len() / 4 / width) as i32,
            0,
            RGBA,
            UNSIGNED_BYTE,
            PixelUnpackData::Slice(Some(&pixels)),
        );
        for key in [TEXTURE_WRAP_S, TEXTURE_WRAP_T] {
            g.tex_parameter_i32(TEXTURE_2D, key, CLAMP_TO_EDGE as i32);
        }
        g.tex_parameter_i32(TEXTURE_2D, TEXTURE_MIN_FILTER, LINEAR as i32);
        g.active_texture(TEXTURE0);
        f.bounds = bounds;
    }
}
impl Flow {
    pub(super) unsafe fn bind(&self, g: &Context, program: Program) {
        if let Some(loc) = g.get_uniform_location(program, "flowMap") {
            g.uniform_1_i32(Some(&loc), 8);
            g.uniform_4_f32_slice(
                g.get_uniform_location(program, "flowRect").as_ref(),
                &if self.texture.is_some() {
                    self.bounds
                } else {
                    Vec4::ZERO
                }
                .to_array(),
            );
            if self.texture.is_some() {
                g.active_texture(TEXTURE8);
                g.bind_texture(TEXTURE_2D, self.texture);
            }
        }
    }
    pub(super) unsafe fn dispose(self, g: &Context) {
        if let Some(t) = self.texture {
            g.delete_texture(t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rock_splits_and_slows_current() {
        let w = 41;
        let mut wet = vec![0.; w * w];
        for z in 1..40 {
            for x in 1..40 {
                if !(18..=22).contains(&x) || !(18..=22).contains(&z) {
                    wet[z * w + x] = 1.;
                }
            }
        }
        let map = currents(w, &wet, Vec2::Y);
        let rotated = currents(w, &wet, Vec2::X);
        assert_eq!(map[4 * (20 + 17 * w) + 1], rotated[4 * (17 + 20 * w)]);
        let at = |x: usize, z: usize| {
            let i = 4 * (x + z * w);
            vec2(map[i] as f32 - 128., map[i + 1] as f32 - 128.)
        };
        assert_eq!(at(20, 20), Vec2::ZERO);
        assert!(at(17, 17).x < 0. && at(23, 17).x > 0.);
        assert!(at(20, 17).y < at(8, 17).y);
        assert!(at(17, 23).x > 0. && at(23, 23).x < 0.);
    }
    #[test]
    fn level_changes_wetted_area() {
        let grid = Grid {
            width: 2,
            height: 2,
            points: vec![
                vec4(0., -1., 0., 0.),
                vec4(20., 1., 0., 0.),
                vec4(0., -1., 20., 0.),
                vec4(20., 1., 20., 0.),
            ],
        };
        let count = |level| footprint(&grid, level, 8192).2.iter().sum::<f32>();
        assert_eq!(count(-2.), 0.);
        assert_eq!(count(2.), 256.);
        assert_eq!(count(0.), 128.);
    }
}
