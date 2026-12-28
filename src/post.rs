// Shade contacts in camera space before the HUD. Render one view at a time
// so samples cannot cross into another player's portion of the screen.
use crate::render::{program, Rect};
use glow::*;
pub(crate) struct Target {
    bank: Texture,
    size: [i32; 2],
    depth: Texture,
    color: Texture,
    fb: Framebuffer,
}
pub struct Post {
    shader: Program,
    targets: Vec<Target>,
}
impl Target {
    pub(crate) unsafe fn record_bank(&self, g: &Context) {
        g.framebuffer_texture_2d(
            FRAMEBUFFER,
            COLOR_ATTACHMENT1,
            TEXTURE_2D,
            Some(self.bank),
            0,
        );
        g.draw_buffers(&[COLOR_ATTACHMENT0, COLOR_ATTACHMENT1]);
        g.clear_buffer_f32_slice(COLOR, 1, &[65504., 0., 0., 0.]);
    }
    pub(crate) unsafe fn sample_bank(&self, g: &Context) {
        g.draw_buffer(COLOR_ATTACHMENT0);
        g.framebuffer_texture_2d(FRAMEBUFFER, COLOR_ATTACHMENT1, TEXTURE_2D, None, 0);
        g.active_texture(TEXTURE5);
        g.bind_texture(TEXTURE_2D, Some(self.bank));
    }
}
impl Post {
    pub(crate) fn target(&self, index: usize) -> &Target {
        &self.targets[index]
    }
    pub unsafe fn new(g: &Context) -> Self {
        Self {
            shader: program(
                g,
                include_str!("shaders/post.vert"),
                include_str!("shaders/post.frag"),
            ),
            targets: Vec::new(),
        }
    }
    pub unsafe fn begin(&mut self, g: &Context, w: i32, h: i32) -> usize {
        let index = if let Some(i) = self.targets.iter().position(|x| x.size == [w, h]) {
            i
        } else {
            // Three-player mode can have two different target sizes.
            if self.targets.len() >= 4 {
                let old = self.targets.remove(0);
                g.delete_framebuffer(old.fb);
                g.delete_texture(old.depth);
                g.delete_texture(old.bank);
                g.delete_texture(old.color);
            }
            let fb = g.create_framebuffer().unwrap();
            g.bind_framebuffer(FRAMEBUFFER, Some(fb));
            let texture = |attachment, fmt, layout, ty, filter| {
                let t = g.create_texture().unwrap();
                g.bind_texture(TEXTURE_2D, Some(t));
                g.tex_image_2d(
                    TEXTURE_2D,
                    0,
                    fmt as i32,
                    w,
                    h,
                    0,
                    layout,
                    ty,
                    PixelUnpackData::Slice(None),
                );
                for p in [TEXTURE_MIN_FILTER, TEXTURE_MAG_FILTER] {
                    g.tex_parameter_i32(TEXTURE_2D, p, filter as i32);
                }
                for p in [TEXTURE_WRAP_S, TEXTURE_WRAP_T] {
                    g.tex_parameter_i32(TEXTURE_2D, p, CLAMP_TO_EDGE as i32);
                }
                g.framebuffer_texture_2d(FRAMEBUFFER, attachment, TEXTURE_2D, Some(t), 0);
                t
            };
            let color = texture(COLOR_ATTACHMENT0, RGBA8, RGBA, UNSIGNED_BYTE, LINEAR);
            let bank = texture(COLOR_ATTACHMENT1, R16F, RED, HALF_FLOAT, NEAREST);
            g.framebuffer_texture_2d(FRAMEBUFFER, COLOR_ATTACHMENT1, TEXTURE_2D, None, 0);
            let depth = texture(
                DEPTH_ATTACHMENT,
                DEPTH_COMPONENT24,
                DEPTH_COMPONENT,
                UNSIGNED_INT,
                NEAREST,
            );
            assert_eq!(
                g.check_framebuffer_status(FRAMEBUFFER),
                FRAMEBUFFER_COMPLETE
            );
            self.targets.push(Target {
                fb,
                bank,
                color,
                depth,
                size: [w, h],
            });
            self.targets.len() - 1
        };
        g.bind_framebuffer(FRAMEBUFFER, Some(self.targets[index].fb));
        g.viewport(0, 0, w, h);
        g.scissor(0, 0, w, h);
        g.clear(COLOR_BUFFER_BIT | DEPTH_BUFFER_BIT);
        index
    }
    pub unsafe fn finish(&self, g: &Context, index: usize, [x, y, w, h]: Rect) {
        let view = &self.targets[index];
        g.bind_framebuffer(FRAMEBUFFER, None);
        g.viewport(x, y, w, h);
        g.scissor(x, y, w, h);
        g.disable(DEPTH_TEST);
        g.disable(BLEND);
        g.use_program(Some(self.shader));
        g.uniform_1_f32(
            g.get_uniform_location(self.shader, "viewDistance").as_ref(),
            crate::render::VIEW_DISTANCE,
        );
        for (i, name, t) in [(0, "frame", view.color), (1, "depth", view.depth)] {
            g.active_texture(TEXTURE0 + i);
            g.bind_texture(TEXTURE_2D, Some(t));
            g.uniform_1_i32(g.get_uniform_location(self.shader, name).as_ref(), i as i32);
        }
        g.active_texture(TEXTURE0);
        g.draw_arrays(TRIANGLES, 0, 3);
    }
}
