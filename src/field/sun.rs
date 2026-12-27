//! Distant, static terrain shadows. All cameras share one depth texture.
//! The near map still includes moving casters and contact detail.
use super::{Patch, Terrain};
use glam::*;
use glow::*;

pub(super) struct Sun {
    dir: Vec3,
    clip: Mat4,
    size: IVec2,
    depth: Texture,
    fb: Framebuffer,
    dirty: Option<(IVec2, IVec2)>,
    refit: bool,
}

// Project each patch conservatively. The light projection is affine.
fn extent(transform: Mat4, p: &Patch) -> (Vec3, Vec3) {
    let center = transform.transform_point3((p.min + p.max) * 0.5);
    let radius = Mat3::from_mat4(transform).abs() * ((p.max - p.min) * 0.5);
    (center - radius, center + radius)
}

fn fit(patches: &[Patch], dir: Vec3, limit: i32) -> (Mat4, IVec2) {
    let bounds = |transform| {
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = -lo;
        for p in patches {
            let (a, b) = extent(transform, p);
            lo = lo.min(a);
            hi = hi.max(b);
        }
        (lo, hi)
    };
    let (lo, hi) = bounds(Mat4::IDENTITY);
    // Align the long side with the map to avoid wasting texels on long,
    // narrow courses. Use a perpendicular up vector for grazing sunlight.
    let span = hi - lo;
    let axis = if span.z > span.x { Vec3::Z } else { Vec3::X };
    let up = if axis.dot(dir).abs() > 0.995 {
        Vec3::Y
    } else {
        axis
    };
    let light = Mat4::look_to_rh((lo + hi) * 0.5, -dir, up);
    let (mut l, mut h) = bounds(light);
    // Leave room for small edits at the perimeter.
    l -= Vec3::splat(24.);
    h += Vec3::splat(24.);
    let clip = Mat4::orthographic_rh_gl(l.x, h.x, l.y, h.y, -h.z, -l.z) * light;
    let pixels = (h - l).truncate() / 1.5;
    let scale = (limit as f32 / pixels.max_element())
        .min((16_777_216. / (pixels.x * pixels.y)).sqrt())
        .min(1.);
    let size = (pixels * scale)
        .ceil()
        .as_ivec2()
        .clamp(IVec2::splat(32), IVec2::splat(limit));
    (clip, size)
}

impl Sun {
    unsafe fn new(g: &Context, patches: &[Patch], dir: Vec3) -> Self {
        let (clip, size) = fit(
            patches,
            dir,
            g.get_parameter_i32(MAX_TEXTURE_SIZE).min(8192),
        );
        let depth = g.create_texture().unwrap();
        g.active_texture(TEXTURE4);
        g.bind_texture(TEXTURE_2D, Some(depth));
        g.tex_image_2d(
            TEXTURE_2D,
            0,
            DEPTH_COMPONENT16 as i32,
            size.x,
            size.y,
            0,
            DEPTH_COMPONENT,
            UNSIGNED_SHORT,
            PixelUnpackData::Slice(None),
        );
        for (p, v) in [
            (TEXTURE_WRAP_S, CLAMP_TO_EDGE),
            (TEXTURE_WRAP_T, CLAMP_TO_EDGE),
            (TEXTURE_MIN_FILTER, LINEAR),
            (TEXTURE_COMPARE_MODE, COMPARE_REF_TO_TEXTURE),
        ] {
            g.tex_parameter_i32(TEXTURE_2D, p, v as i32);
        }
        let fb = g.create_framebuffer().unwrap();
        g.bind_framebuffer(FRAMEBUFFER, Some(fb));
        g.framebuffer_texture_2d(FRAMEBUFFER, DEPTH_ATTACHMENT, TEXTURE_2D, Some(depth), 0);
        g.draw_buffer(NONE);
        g.read_buffer(NONE);
        assert_eq!(
            g.check_framebuffer_status(FRAMEBUFFER),
            FRAMEBUFFER_COMPLETE
        );
        Self {
            dir,
            clip,
            size,
            depth,
            fb,
            dirty: Some((IVec2::ZERO, size)),
            refit: false,
        }
    }

    pub(super) unsafe fn dispose(self, g: &Context) {
        g.delete_framebuffer(self.fb);
        g.delete_texture(self.depth);
    }

    pub(super) fn changed(&mut self, p: &Patch) {
        let (lo, hi) = extent(self.clip, p);
        if lo.min_element() < -1. || hi.max_element() > 1. {
            self.refit = true;
            return;
        }
        let screen = |v: Vec3| (v.truncate() * 0.5 + 0.5) * self.size.as_vec2();
        let a = (screen(lo).floor().as_ivec2() - 2).max(IVec2::ZERO);
        let b = (screen(hi).ceil().as_ivec2() + 2).min(self.size);
        self.dirty = Some(self.dirty.map_or((a, b), |(x, y)| (a.min(x), b.max(y))));
    }
}

impl Terrain {
    pub(crate) fn sun_map(&self) -> Option<(Texture, Mat4)> {
        self.sun.as_ref().map(|s| (s.depth, s.clip))
    }

    pub(crate) unsafe fn update_sun(&mut self, g: &Context, program: Program, dir: Vec3) {
        if self.sun.as_ref().is_some_and(|s| s.dir != dir || s.refit) {
            self.sun.take().unwrap().dispose(g);
        }
        let sun = self
            .sun
            .get_or_insert_with(|| Sun::new(g, &self.patches, dir));
        let Some((a, b)) = sun.dirty.take() else {
            return;
        };
        let size = sun.size;
        let clip = sun.clip;

        g.bind_framebuffer(FRAMEBUFFER, Some(sun.fb));
        g.viewport(0, 0, size.x, size.y);
        g.enable(SCISSOR_TEST);
        g.scissor(a.x, a.y, b.x - a.x, b.y - a.y);
        g.clear(DEPTH_BUFFER_BIT);
        g.use_program(Some(program));
        g.uniform_matrix_4_f32_slice(
            g.get_uniform_location(program, "vp").as_ref(),
            false,
            &clip.to_cols_array(),
        );
        g.uniform_1_i32(g.get_uniform_location(program, "leaves").as_ref(), 6);
        // On a brush edit, include every caster projecting into the old
        // and new footprints, including surfaces newly exposed behind them.
        let center = (a + b).as_vec2() / size.as_vec2() - 1.;
        let scale = size.as_vec2() / (b - a).as_vec2();
        let crop =
            Mat4::from_scale(scale.extend(1.)) * Mat4::from_translation(-center.extend(0.)) * clip;
        self.prepare_grid(g, None, false);
        g.enable(POLYGON_OFFSET_FILL);
        g.polygon_offset(1.5, 4.);
        self.draw(g, program, super::Pass::Sun, crop);
        g.disable(POLYGON_OFFSET_FILL);
        g.bind_framebuffer(FRAMEBUFFER, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn patch(min: Vec3, max: Vec3) -> Patch {
        Patch {
            x: 0,
            y: 0,
            w: 32,
            h: 32,
            min,
            max,
        }
    }

    #[test]
    fn map_encloses_terrain_for_low_and_high_sun() {
        // Both map orientations, including an axis aligned with the light.
        for long in [Vec3::X, Vec3::Z] {
            let q = long * 16_384.;
            let patches = [
                patch(-Vec3::ONE * 100., Vec3::ONE * 100.),
                patch(q - Vec3::ONE * 300., q + Vec3::ONE * 300.),
            ];
            for dir in [
                Vec3::X,
                Vec3::Y,
                Vec3::Z,
                vec3(-0.4, 0.52, -0.7).normalize(),
            ] {
                let (clip, size) = fit(&patches, dir, 4096);
                assert!(size.min_element() >= 32 && size.max_element() <= 4096);
                for p in &patches {
                    let (lo, hi) = extent(clip, p);
                    assert!(lo.min_element() >= -1. && hi.max_element() <= 1.);
                    assert!(lo.cmple(hi).all());
                }
                let near = clip.transform_point3(dir);
                let far = clip.transform_point3(-dir);
                assert!(near.z < far.z);
            }
        }
    }
}
