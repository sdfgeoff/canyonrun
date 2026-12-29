// Shade contacts in camera space before the HUD. Render one view at a time
// so samples cannot cross into another player's portion of the screen.
use crate::render::{program, Rect};
use glow::*;
pub(crate) struct Target {
    bloom: [Level; 4],
    bank: Texture,
    size: [i32; 2],
    depth: Texture,
    color: Texture,
    fb: Framebuffer,
}
struct Level {
    size: [i32; 2],
    fb: Framebuffer,
    color: Texture,
}
impl Level {
    unsafe fn new(g: &Context, size: [i32; 2]) -> Self {
        let fb = g.create_framebuffer().unwrap();
        g.bind_framebuffer(FRAMEBUFFER, Some(fb));
        let color = attachment(
            g,
            size,
            COLOR_ATTACHMENT0,
            R11F_G11F_B10F,
            RGB,
            HALF_FLOAT,
            LINEAR,
        );
        assert_eq!(
            g.check_framebuffer_status(FRAMEBUFFER),
            FRAMEBUFFER_COMPLETE
        );
        Self { size, fb, color }
    }
}
pub struct Post {
    down: Program,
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
                concat!(
                    "#version 330 core\n",
                    include_str!("shaders/display.glsl"),
                    include_str!("shaders/post.frag")
                ),
            ),
            down: program(
                g,
                include_str!("shaders/post.vert"),
                include_str!("shaders/down.frag"),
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
                for level in old.bloom {
                    g.delete_framebuffer(level.fb);
                    g.delete_texture(level.color);
                }
                g.delete_framebuffer(old.fb);
                g.delete_texture(old.depth);
                g.delete_texture(old.bank);
                g.delete_texture(old.color);
            }
            let fb = g.create_framebuffer().unwrap();
            g.bind_framebuffer(FRAMEBUFFER, Some(fb));
            let texture =
                |att, fmt, layout, ty, filter| attachment(g, [w, h], att, fmt, layout, ty, filter);
            let color = texture(COLOR_ATTACHMENT0, R11F_G11F_B10F, RGB, HALF_FLOAT, LINEAR);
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
            let bloom = [4, 8, 16, 32].map(|d| Level::new(g, [(w / d).max(1), (h / d).max(1)]));
            self.targets.push(Target {
                bloom,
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
    pub unsafe fn finish(&self, g: &Context, index: usize, [x, y, w, h]: Rect, projection: f32) {
        let view = &self.targets[index];
        g.disable(DEPTH_TEST);
        g.disable(BLEND);
        // Filter the HDR world within this viewport only. HUD follows resolve.
        g.use_program(Some(self.down));
        g.active_texture(TEXTURE0);
        let mut source = view.color;
        let first = g.get_uniform_location(self.down, "extract");
        for level in &view.bloom {
            let [w, h] = level.size;
            g.bind_framebuffer(FRAMEBUFFER, Some(level.fb));
            g.viewport(0, 0, w, h);
            g.scissor(0, 0, w, h);
            g.bind_texture(TEXTURE_2D, Some(source));
            g.uniform_1_i32(first.as_ref(), (source == view.color) as i32);
            g.draw_arrays(TRIANGLES, 0, 3);
            source = level.color;
        }
        g.bind_framebuffer(FRAMEBUFFER, None);
        g.viewport(x, y, w, h);
        g.scissor(x, y, w, h);
        g.use_program(Some(self.shader));
        g.uniform_1_f32(
            g.get_uniform_location(self.shader, "focal").as_ref(),
            0.5 * h as f32 * projection,
        );
        g.uniform_1_f32(
            g.get_uniform_location(self.shader, "viewDistance").as_ref(),
            crate::render::VIEW_DISTANCE,
        );
        for (i, name, t) in [
            (0, "frame", view.color),
            (1, "depth", view.depth),
            (2, "tight", view.bloom[0].color),
            (3, "mediumGlow", view.bloom[1].color),
            (4, "spread", view.bloom[2].color),
            (5, "veil", view.bloom[3].color),
        ] {
            g.active_texture(TEXTURE0 + i);
            g.bind_texture(TEXTURE_2D, Some(t));
            g.uniform_1_i32(g.get_uniform_location(self.shader, name).as_ref(), i as i32);
        }
        g.active_texture(TEXTURE0);
        g.draw_arrays(TRIANGLES, 0, 3);
    }
}
unsafe fn attachment(
    g: &Context,
    [w, h]: [i32; 2],
    att: u32,
    fmt: u32,
    layout: u32,
    ty: u32,
    filter: u32,
) -> Texture {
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
    g.framebuffer_texture_2d(FRAMEBUFFER, att, TEXTURE_2D, Some(t), 0);
    t
}
