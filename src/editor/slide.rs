use super::*;
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Slide {
    pub last: Option<(Vec3, Vec2)>,
    // Fractional location on the unedited surface for each moved vertex.
    uv: HashMap<usize, Vec2>,
}

impl Editor {
    pub(super) fn slide_drag(
        &mut self,
        g: &Gfx,
        seed: usize,
        hit: Vec3,
        normal: Vec3,
        mouse: Vec2,
    ) {
        let Some((from, prev)) = self.slide.last.replace((hit, mouse)) else {
            return;
        };
        let delta = hit - from;
        let distance = delta.length();
        let spacing = self.doc.d.spacing;
        if prev == mouse || distance < 1e-5 || distance > self.radius.max(spacing) * 3. {
            return;
        }
        if !self.painting {
            self.begin_stroke();
            self.slide.uv.clear();
        }
        let terrain = self.terrain.as_mut().unwrap();
        let Change::Stroke(original) = self.undo.last_mut().unwrap() else {
            return;
        };
        terrain.grid = Arc::default();
        let grid = Arc::make_mut(&mut self.doc.grid);
        let gain = self.strength / (self.strength + 15.);
        let steps = (distance / (spacing.min(self.radius) * 0.35))
            .ceil()
            .clamp(1., 64.) as usize;
        let mut lo = [grid.width, grid.height];
        let mut hi = [0, 0];
        // Flood only the sheet hit by the ray. A nearby opposite wall may be
        // inside the world-space radius but disconnected within the stroke.
        let mut stack = vec![seed, seed + 1, seed + grid.width, seed + grid.width + 1];
        let mut seen = HashSet::new();
        let mut patch = vec![];
        let mid = (from + hit) * 0.5;
        while let Some(i) = stack.pop() {
            if !seen.insert(i)
                || grid.points[i].truncate().distance_squared(mid)
                    > (self.radius + distance * 0.5).powi(2)
            {
                continue;
            }
            let x = i % grid.width;
            let y = i / grid.width;
            if x == 0 || x + 1 == grid.width || y == 0 || y + 1 == grid.height {
                continue;
            }
            stack.extend(ring(i, grid.width));
            patch.push(i);
        }
        for step in 0..steps {
            let centre = from + delta * ((step as f32 + 0.5) / steps as f32);
            for &i in &patch {
                let offset = (grid.points[i].truncate() - centre) / self.radius;
                let weight = sculpt::weight(offset, normal, self.mask.as_ref().map(|m| &m.1));
                if weight > 0.
                    && self
                        .slide
                        .shift(original, grid, i, delta * (weight * gain / steps as f32))
                {
                    for (a, x) in [i % grid.width, i / grid.width].into_iter().enumerate() {
                        lo[a] = lo[a].min(x);
                        hi[a] = hi[a].max(x);
                    }
                }
            }
        }
        let width = grid.width;
        terrain.grid = self.doc.grid.clone();
        if lo[0] < width {
            unsafe { terrain.refresh(&g.gl, lo, hi, true) }
        }
        self.trim_history();
    }
}

// Same top-left to bottom-right diagonal as the renderer and collision mesh.
fn ring(i: usize, w: usize) -> [usize; 6] {
    [i + 1, i + w + 1, i + w, i - 1, i - w - 1, i - w]
}

fn sample(original: &Tiles, grid: &Grid, uv: Vec2) -> Vec4 {
    let x = (uv.x as usize).min(grid.width - 2);
    let y = (uv.y as usize).min(grid.height - 2);
    let f = uv - vec2(x as f32, y as f32);
    let a = x + y * grid.width;
    let [p, q, r, s] =
        [a, a + 1, a + grid.width, a + grid.width + 1].map(|i| original.original(grid, i));
    let mut v = p * (1. - f.max_element())
        + s * f.min_element()
        + if f.x > f.y {
            q * (f.x - f.y)
        } else {
            r * (f.y - f.x)
        };
    // Preserve paint in surface space. Nonadjacent layers can't be encoded
    // as a single blend, so select a real corner instead of inventing IDs.
    let ids = [p.w, q.w, r.w, s.w];
    let min = ids.into_iter().fold(f32::INFINITY, f32::min).floor();
    v.w = if ids.iter().all(|&id| id <= min + 1.) {
        p.lerp(q, f.x).lerp(r.lerp(s, f.x), f.y).w
    } else {
        ids[usize::from(f.x >= 0.5) + 2 * usize::from(f.y >= 0.5)]
    };
    v
}

impl Slide {
    fn shift(&mut self, original: &mut Tiles, grid: &mut Grid, i: usize, drag: Vec3) -> bool {
        let w = grid.width;
        let uv = self
            .uv
            .get(&i)
            .copied()
            .unwrap_or(vec2((i % w) as f32, (i / w) as f32));
        let limit = vec2((w - 1) as f32, (grid.height - 1) as f32);
        let tangent = |axis: Vec2| {
            let l = (uv - axis * 0.25).max(Vec2::ZERO);
            let h = (uv + axis * 0.25).min(limit);
            (sample(original, grid, h) - sample(original, grid, l)).truncate() / h.distance(l)
        };
        // Least-squares projection of a world drag onto the local grid basis.
        let (a, b) = (tangent(Vec2::X), tangent(Vec2::Y));
        let n = a.cross(b);
        let det = n.length_squared();
        if det < 1e-12 {
            return false;
        }
        let du = vec2(drag.cross(b).dot(n), a.cross(drag).dot(n)) / det;
        let next = (uv + du.clamp_length_max(0.45)).clamp(Vec2::ZERO, limit);
        if next == uv {
            return false;
        }
        let v = sample(original, grid, next);
        let fan = ring(i, w);
        let old = original.original(grid, i).truncate();
        let scale = a.length().min(b.length());
        let direction = n.normalize();
        let displacement = v.truncate() - old;
        for j in 0..6 {
            let l = fan[j];
            let r = fan[(j + 1) % 6];
            let face = (original.original(grid, l).truncate() - old)
                .cross(original.original(grid, r).truncate() - old);
            let moved = (grid.points[l] - v)
                .truncate()
                .cross((grid.points[r] - v).truncate());
            // Reject reversals and slivers. Pin across a hard crease but
            // permit motion parallel to its edge.
            let normal = face.normalize_or_zero();
            let tolerance = if direction.dot(normal) < 0.91 {
                0.0001
            } else {
                0.12
            };
            if moved.dot(face) <= 0.08 * face.length_squared()
                || displacement.dot(normal).abs() > tolerance * scale
            {
                return false;
            }
        }
        original.save(grid, i);
        grid.points[i] = v;
        self.uv.insert(i, next);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(f: impl Fn(f32, f32) -> Vec3) -> Grid {
        Grid {
            width: 7,
            height: 7,
            points: (0..49)
                .map(|i| f((i % 7) as f32 - 3., (i / 7) as f32 - 3.).extend(0.))
                .collect(),
        }
    }
    #[test]
    fn slide_along_wall_preserves_surface_and_winding() {
        let src = patch(|x, y| vec3(7., x, -y));
        let mut dst = src.clone();
        let mut saved = Tiles::default();
        let mut slide = Slide::default();
        assert!(!slide.shift(&mut saved, &mut dst, 24, Vec3::X));
        for _ in 0..40 {
            slide.shift(&mut saved, &mut dst, 24, Vec3::Y * 0.1);
        }
        let p = dst.points[24];
        assert_eq!(p.x, 7.);
        assert!(p.y > 0.8 && p.y < 1.);
        assert_eq!(p.z, 0.);
        assert!(slide.shift(&mut saved, &mut dst, 24, -Vec3::Y * 0.2));
        assert!(dst.points[24].y < p.y);
    }
    #[test]
    fn motion_along_a_crease_only() {
        let src = patch(|x, y| vec3(x.min(0.), x.max(0.), -y));
        let mut dst = src.clone();
        let mut saved = Tiles::default();
        let mut slide = Slide::default();
        assert!(!slide.shift(&mut saved, &mut dst, 24, Vec3::X * 0.05));
        assert!(slide.shift(&mut saved, &mut dst, 24, Vec3::Z * 0.2));
        assert!((dst.points[24].z - 0.2).abs() < 1e-5);
    }
    #[test]
    fn nonadjacent_paint_never_creates_a_third_layer() {
        let mut src = patch(|x, y| vec3(x, 0., -y));
        src.points[25].w = 2.;
        for i in 0..=10 {
            let id = sample(&Tiles::default(), &src, vec2(3. + i as f32 / 10., 3.)).w;
            assert!(id == 0. || id == 2.);
        }
        src.points[25].w = 1.;
        assert_eq!(sample(&Tiles::default(), &src, vec2(3.25, 3.)).w, 0.25);
    }
}
