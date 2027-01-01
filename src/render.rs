use crate::shapes as art;
use glam::*;
use glow::{Context, HasContext};
pub const VIEW_DISTANCE: f32 = 6000.;
pub type Rect = [i32; 4];

pub struct Gfx {
    post: crate::post::Post,
    pub(crate) gallery: crate::editor::preview::Gallery,
    pub(crate) distant: [[bool; 4]; 4],
    pub(crate) frames: [Airframe; crate::sim::FIGHTERS],
    pub field: Option<crate::field::Terrain>,
    pub show_field: bool,
    pub scene_models:
        std::collections::HashMap<std::path::PathBuf, std::rc::Rc<crate::editor::props::Model>>,
    pub effects: crate::effects::Effects,
    pub gl: Context,
    world: Shader,
    pub(crate) light: crate::lighting::Lighting,
    ui: Shader,
    vao: glow::VertexArray,
    buf: glow::Buffer,
    font: glow::Texture,
    widths: [f32; 128],
    pub mesh: Vec<f32>,
    pub(crate) placement_cache: (
        std::sync::Weak<crate::editor::runtime::Track>,
        Vec<crate::lighting::Scenery>,
    ),
    pub scenery: Vec<crate::lighting::Scenery>,
    pub(crate) hud: Vec<f32>,
    pub plume: Vec<f32>,
    pub translucent: Vec<f32>,
    pub rect: Rect,
    pub size: Vec2,
    pub(crate) hardware: crate::hardware::Hardware,
    pub lamps: Vec<(Vec3, Vec3, f32)>,
}
// One definition for the CPU vertex writers and GLSL stages. The final
// component of local carries the kind, independently of metalness and glow.
macro_rules! surfaces {
    ($($name:ident=$id:literal),*) => {
        #[derive(Clone,Copy)]
        #[repr(u8)]
        pub(crate) enum Kind {$($name=$id),*}
        impl Kind { pub fn tag(self)->f32{ self as u8 as f32 } }
        const TYPES:&str=concat!($("const int K_",stringify!($name),"=",stringify!($id),";\n",)*);
    }
}
surfaces!(
    Solid = 0,
    Prop = 1,
    Foliage = 2,
    Liquid = 3,
    Sky = 4,
    Ceiling = 5,
    Airframe = 6,
    Glass = 7,
    Missile = 8,
    Contrail = 9,
    Strip = 10,
    Motor = 11,
    Glow = 12
);
pub(crate) const WORLD_LAYOUT: [i32; 5] = [3, 3, 3, 2, 4];
pub(crate) const WORLD_STRIDE: usize = 15;
pub(crate) unsafe fn program(gl: &Context, v: &str, f: &str) -> Shader {
    let p = gl.create_program().unwrap();
    for (kind, src) in [(glow::VERTEX_SHADER, v), (glow::FRAGMENT_SHADER, f)] {
        let s = gl.create_shader(kind).unwrap();
        gl.shader_source(s, &src.replace("// SURFACE_TYPES", TYPES));
        gl.compile_shader(s);
        assert!(
            gl.get_shader_compile_status(s),
            "{}",
            gl.get_shader_info_log(s)
        );
        gl.attach_shader(p, s);
        gl.delete_shader(s);
    }
    gl.link_program(p);
    assert!(
        gl.get_program_link_status(p),
        "{}",
        gl.get_program_info_log(p)
    );
    let mut locations = std::collections::HashMap::new();
    for i in 0..gl.get_active_uniforms(p) {
        if let Some(u) = gl.get_active_uniform(p, i) {
            if let Some(loc) = gl.get_uniform_location(p, &u.name) {
                locations.insert(u.name.trim_end_matches("[0]").to_owned(), loc);
            }
        }
    }
    Shader { id: p, locations }
}

// Each linked program owns its locations. The renderer uploads arrays
// from element zero, which drivers may report with or without the suffix.
pub(crate) struct Shader {
    pub id: glow::Program,
    locations: std::collections::HashMap<String, glow::UniformLocation>,
}
impl Shader {
    pub fn loc(&self, name: &str) -> Option<glow::UniformLocation> {
        self.locations.get(name.trim_end_matches("[0]")).copied()
    }
}
impl Gfx {
    pub unsafe fn new(gl: Context) -> Self {
        let world = program(
            &gl,
            include_str!("shaders/world.vert"),
            concat!(
                include_str!("shaders/common.glsl"),
                include_str!("shaders/sky.glsl"),
                include_str!("shaders/terrain.glsl"),
                include_str!("shaders/vehicles.glsl"),
                include_str!("shaders/water.glsl"),
                include_str!("shaders/shade.glsl"),
                include_str!("shaders/lighting.glsl"),
                include_str!("shaders/fog.glsl"),
                include_str!("shaders/effects.glsl"),
                include_str!("shaders/world.frag"),
            ),
        );
        let ui = program(
            &gl,
            include_str!("shaders/ui.vert"),
            include_str!("shaders/ui.frag"),
        );
        let vao = gl.create_vertex_array().unwrap();
        let buf = gl.create_buffer().unwrap();
        let face = fontdue::Font::from_bytes(
            include_bytes!("../assets/ui.ttf") as &[u8],
            Default::default(),
        )
        .unwrap();
        let font = gl.create_texture().unwrap();
        gl.bind_texture(glow::TEXTURE_2D, Some(font));
        let mut atlas = vec![0u8; 1024 * 512];
        let mut widths = [0.; 128];
        for (i, width) in widths.iter_mut().enumerate().take(127).skip(32) {
            let (m, data) = face.rasterize(i as u8 as char, 48.);
            *width = m.advance_width;
            for y in 0..m.height {
                for x in 0..m.width {
                    let px = (i % 16 * 64 + 4 + x) as isize + m.xmin as isize;
                    let py = (i / 16 * 64 + 49 + y - m.height) as isize - m.ymin as isize;
                    atlas[(py * 1024 + px) as usize] = data[y * m.width + x];
                }
            }
        }
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::R8 as i32,
            1024,
            512,
            0,
            glow::RED,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(&atlas)),
        );
        gl.generate_mipmap(glow::TEXTURE_2D);
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::LINEAR_MIPMAP_LINEAR as i32,
        );
        // Upload one high-res airframe at a time. Wrecks only need panel
        // transforms after the GPU has both sets of indices.
        let mut effects = crate::effects::Effects::new(&gl);
        let mut maps = Vec::new();
        let frames = std::array::from_fn(|ship| {
            let plane = crate::asset::Model::plane(ship);
            let upload = |name, format| crate::lighting::decode_map(&gl, plane.png(name), format);
            maps.push([
                upload("base", glow::SRGB8_ALPHA8),
                upload("orm", glow::RGBA8),
                upload("normal", glow::RGBA8),
            ]);
            let mesh = plane.geometry(0);
            let mut parts = crate::effects::Effects::fracture(&mesh, ship);
            let mut frame = Airframe::new(&gl, &mesh, &parts);
            frame.far = Some(Box::new(Airframe::new(&gl, &plane.geometry(1), &[])));
            for part in &mut parts {
                part.tris = Vec::new();
            }
            effects.panels.push(parts);
            frame
        });
        Self {
            distant: [[false; 4]; 4],
            frames,
            field: None,
            show_field: false,
            scene_models: Default::default(),
            post: crate::post::Post::new(&gl),
            gallery: crate::editor::preview::Gallery::new(&gl),
            effects,
            light: crate::lighting::Lighting::new(&gl, maps.try_into().unwrap()),
            placement_cache: Default::default(),
            scenery: vec![],
            hardware: crate::hardware::Hardware::new(&gl),
            gl,
            world,
            ui,
            vao,
            buf,
            font,
            widths,
            mesh: vec![],
            hud: vec![],
            plume: vec![],
            translucent: vec![],
            rect: [0; 4],
            size: Vec2::ONE,
            lamps: vec![],
        }
    }
    pub fn begin(&mut self, rect: Rect, sky: Vec3) {
        self.hardware.clear();
        self.rect = rect;
        self.light.environment = Default::default();
        self.light.wakes.clear();

        self.show_field = false;
        for frame in &mut self.frames {
            frame.instances.clear();
            frame.controls.clear();
        }
        let [x, y, w, h] = rect;
        let scale = (w as f32 / 950.).min(h as f32 / 540.);
        self.size = vec2(w as f32, h as f32) / scale;
        unsafe {
            let g = &self.gl;
            g.viewport(x, y, w, h);
            g.enable(glow::SCISSOR_TEST);
            g.scissor(x, y, w, h);
            g.clear_color(sky.x, sky.y, sky.z, 1.);
            g.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT)
        }
    }
    pub(crate) unsafe fn upload(&self, v: &[f32], sizes: &[i32]) -> i32 {
        let g = &self.gl;
        g.bind_vertex_array(Some(self.vao));
        g.bind_buffer(glow::ARRAY_BUFFER, Some(self.buf));
        g.buffer_data_u8_slice(
            glow::ARRAY_BUFFER,
            bytemuck::cast_slice(v),
            glow::STREAM_DRAW,
        );
        let stride = sizes.iter().sum::<i32>();
        let mut off = 0;
        for (i, &len) in sizes.iter().enumerate() {
            g.enable_vertex_attrib_array(i as u32);
            g.vertex_attrib_pointer_f32(i as u32, len, glow::FLOAT, false, stride * 4, off);
            off += len * 4
        }
        v.len() as i32 / stride
    }
    pub fn world(&mut self, eye: Vec3, look: Vec3, fog: Vec3, time: f32, fov: f32) -> Mat4 {
        let [_, _, w, h] = self.rect;
        let up = if (look - eye).normalize().y.abs() > 0.999999 {
            Vec3::NEG_Z
        } else {
            Vec3::Y
        };
        let v = Mat4::look_at_rh(eye, look, up);
        let p = Mat4::perspective_rh_gl(fov, w as f32 / h as f32, 0.2, VIEW_DISTANCE);
        let mut bins = [0u32; 480];
        let mut lights = vec![];
        let mut power = vec![];
        self.lamps
            .sort_by_key(|l| (l.0.distance_squared(eye)) as u32);
        for (i, &(pos, col, r)) in self.lamps.iter().take(32).enumerate() {
            lights.extend(pos.extend(r).to_array());
            power.extend(col.to_array());
            let c = v.transform_point3(pos);
            let d = -c.z;
            if d + r <= 0.2 {
                continue;
            }
            let depth = |z: f32| ((z.max(0.2).log2() + 2.) as usize).min(11);
            let range = |a: f32, f: f32, n: usize| {
                let cell = |u: f32| (((u * f + 1.) * 0.5 * n as f32) as usize).min(n - 1);
                let lo = (a - r) / (if a < r { (d - r).max(0.2) } else { d + r });
                let hi = (a + r) / (if a > -r { (d - r).max(0.2) } else { d + r });
                cell(lo)..=cell(hi)
            };
            for z in depth(d - r)..=depth(d + r) {
                for j in range(c.y, p.y_axis.y, 5) {
                    for l in range(c.x, p.x_axis.x, 8) {
                        bins[40 * z + 8 * j + l] |= 1 << i;
                    }
                }
            }
        }
        unsafe {
            let g = &self.gl;
            g.enable(glow::DEPTH_TEST);
            g.disable(glow::BLEND);
            // Keep the linked programs on the same camera and cluster data.
            // Keep centimetre offsets visible even 14 km from world zero.
            let mut relative = v;
            relative.w_axis = (-(Mat3::from_mat4(v) * eye.with_z(0.))).extend(1.);
            let vp = p * relative;
            for program in [
                &self.light.terrain_program,
                &self.light.liquid_program,
                &self.world,
            ] {
                g.use_program(Some(program.id));
                let u = |s| program.loc(s);
                g.uniform_1_f32(u("originZ").as_ref(), eye.z);
                g.uniform_matrix_4_f32_slice(u("vp").as_ref(), false, &vp.to_cols_array());
                g.uniform_3_f32_slice(u("eye").as_ref(), &eye.to_array());
                g.uniform_3_f32_slice(u("fog").as_ref(), &fog.to_array());
                g.uniform_4_f32(u("rect").as_ref(), 0., 0., w as f32, h as f32);
                g.uniform_1_f32(u("time").as_ref(), time);
                g.uniform_4_u32_slice(u("bins[0]").as_ref(), &bins);
                g.uniform_4_f32_slice(u("lights[0]").as_ref(), &lights);
                g.uniform_3_f32_slice(u("power[0]").as_ref(), &power);
            }
            let solids = (self.mesh.len() / WORLD_STRIDE) as i32;
            self.mesh.append(&mut self.translucent);
            let total = self.upload(&self.mesh, &WORLD_LAYOUT);
            let compact = w * h < 520_000;
            // Race placements are already grouped. The moving flood plane
            // forms a final batch. Editor placements are sorted on submission.
            let mut environment = self.light.environment;
            environment.reflections &= self.scenery.iter().any(|p| p.water);
            self.light.environment = environment;
            let terrain = self.field.as_mut().filter(|_| self.show_field);
            let terrain = terrain.map(|t| {
                t.update_sun(
                    g,
                    &self.light.depth_program,
                    self.light.environment.direction(),
                );
                let camera = crate::field::TerrainView::new(eye, v, p, h);
                t.prepare(
                    g,
                    camera,
                    self.light.environment,
                    crate::lighting::reflection_size(compact)[1],
                );
                &*t
            });
            self.hardware.upload(g);
            let batch = crate::lighting::Batch {
                hardware: &self.hardware,
                scenery: &self.scenery,
                terrain,
                frames: &self.frames,
                vao: self.vao,

                alpha: solids..total,
                ray_from_clip: (p * Mat4::from_mat3(Mat3::from_mat4(v))).inverse(),
                compact,
                time,
            };
            self.light.passes(g, &self.world, eye, look, vp, &batch);
            let view = self.post.begin(g, w, h);
            batch.draw(
                g,
                &self.world,
                Some(&self.light),
                false,
                p * v,
                Some(self.post.target(view)),
            );
            g.active_texture(glow::TEXTURE0);
            if !self.plume.is_empty() || self.hardware.burning() {
                g.enable(glow::BLEND);
                g.blend_func(glow::SRC_ALPHA, glow::ONE);
                g.depth_mask(false);
                if !self.plume.is_empty() {
                    let n = self.upload(&self.plume, &WORLD_LAYOUT);
                    g.draw_arrays(glow::TRIANGLES, 0, n);
                }
                self.hardware.draw(g, &self.world, true);
                g.depth_mask(true);
                self.plume.clear();
            }
            self.draw_clouds(eye, look, p * v);
            self.post.finish(&self.gl, view, self.rect, p.y_axis.y);
        }
        self.scenery.clear();
        self.mesh.clear();
        self.lamps.clear();
        p * v
    }
    pub fn upload_mask(&self, image: &image::GrayImage) -> Result<glow::Texture, String> {
        unsafe {
            let g = &self.gl;
            let limit = g.get_parameter_i32(glow::MAX_TEXTURE_SIZE) as u32;
            if image.width().max(image.height()) > limit {
                return Err(format!("Mask exceeds GPU limit of {limit} pixels"));
            }
            let tex = g.create_texture()?;
            g.active_texture(glow::TEXTURE0);
            g.bind_texture(glow::TEXTURE_2D, Some(tex));
            let alignment = g.get_parameter_i32(glow::UNPACK_ALIGNMENT);
            g.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            g.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::R8 as i32,
                image.width() as i32,
                image.height() as i32,
                0,
                glow::RED,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(image.as_raw())),
            );
            g.pixel_store_i32(glow::UNPACK_ALIGNMENT, alignment);
            for (param, value) in [
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            ] {
                g.tex_parameter_i32(glow::TEXTURE_2D, param, value as i32);
            }
            g.generate_mipmap(glow::TEXTURE_2D);
            Ok(tex)
        }
    }
    pub fn mask_tile(&mut self, tex: glow::Texture, at: Vec2, size: f32) {
        self.flush();
        for uv in [
            Vec2::ZERO,
            Vec2::X,
            Vec2::ONE,
            Vec2::ONE,
            Vec2::Y,
            Vec2::ZERO,
        ] {
            self.hud.extend((at + uv * size).to_array());
            self.hud.extend(uv.to_array());
            self.hud.extend([1.; 4]);
        }
        self.flush_texture(tex, true)
    }
    pub fn flush(&mut self) {
        self.flush_texture(self.font, false)
    }
    fn flush_texture(&mut self, tex: glow::Texture, mask: bool) {
        unsafe {
            let g = &self.gl;
            g.disable(glow::DEPTH_TEST);
            g.enable(glow::BLEND);
            g.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            g.use_program(Some(self.ui.id));
            g.active_texture(glow::TEXTURE0);
            g.bind_texture(glow::TEXTURE_2D, Some(tex));
            g.uniform_1_i32(self.ui.loc("maskTile").as_ref(), mask as i32);
            g.uniform_2_f32(self.ui.loc("size").as_ref(), self.size.x, self.size.y);
            let count = self.upload(&self.hud, &[2, 2, 4]);
            g.draw_arrays(glow::TRIANGLES, 0, count);
        }
        self.hud.clear()
    }
    fn quad(&mut self, x: f32, y: f32, w: f32, h: f32, uv: Vec2, c: Vec4) {
        for (a, b) in [(0., 0.), (1., 0.), (1., 1.), (0., 0.), (1., 1.), (0., 1.)] {
            self.hud.extend([
                x + w * a,
                y + h * b,
                uv.x + a / 16.,
                uv.y + b / 8.,
                c.x,
                c.y,
                c.z,
                c.w,
            ])
        }
    }
    pub fn panel(&mut self, x: f32, y: f32, w: f32, h: f32, c: Vec4) {
        self.icon(&art::PANEL, vec2(x, y), vec2(w, h), c, 1.)
    }
    pub fn text(&mut self, mut x: f32, y: f32, h: f32, s: &str, c: Vec4) {
        let sc = h / 36.;
        x -= 4. * sc;
        for b in s.bytes() {
            self.quad(
                x,
                y - 13. * sc,
                64. * sc,
                64. * sc,
                vec2((b % 16) as f32 / 16., (b / 16) as f32 / 8.),
                c,
            );
            x += self.widths[b as usize] * sc
        }
    }
    pub fn text_width(&self, h: f32, s: &str) -> f32 {
        s.bytes().map(|b| self.widths[b as usize]).sum::<f32>() * h / 36.
    }
    pub fn center(&mut self, y: f32, h: f32, s: &str, c: Vec4) {
        let w = self.text_width(h, s);
        self.text((self.size.x - w) * 0.5, y, h, s, c)
    }
    pub fn model(&mut self, id: usize, pos: Vec3, q: Quat, scale: f32) {
        self.powered_model(id, pos, q, scale, Vec3::ZERO);
    }
    pub fn powered_model(&mut self, id: usize, pos: Vec3, q: Quat, scale: f32, pose: Vec3) {
        let frame = &mut self.frames[id];
        let controls = frame.controls.len();
        for (i, &(origin, axis)) in frame.hinges.iter().enumerate() {
            let angle = match i {
                0 | 1 => -pose[i],
                2 | 3 => (pose.x - pose.y) * 0.35,
                _ => -(pose.x + pose.y) * 0.5,
            };
            let q = Quat::from_axis_angle(axis, angle);
            frame
                .controls
                .push(Mat4::from_rotation_translation(q, origin - q * origin).to_cols_array());
        }
        frame.instances.push(Pose {
            model: Mat4::from_scale_rotation_translation(Vec3::splat(scale), q, pos),
            settings: pose,
            panel: None,
            low: false,
            controls,
        });
    }
    pub fn pickup_model(&mut self, ammo: bool, pos: Vec3, q: Quat, scale: f32) {
        use crate::hardware::Kind::*;
        self.hardware.push(
            if ammo { Ammo } else { Repair },
            Mat4::from_scale_rotation_translation(Vec3::splat(scale), q, pos),
            Vec3::ONE,
        );
    }
    pub fn missile(&mut self, pos: Vec3, dir: Vec3, tint: Vec3, burning: bool) {
        self.missile_pose(
            pos,
            Quat::from_rotation_arc(Vec3::NEG_Z, dir),
            tint,
            burning,
        );
    }
    pub fn missile_pose(&mut self, pos: Vec3, q: Quat, tint: Vec3, burning: bool) {
        use crate::hardware::Kind::*;
        let m = Mat4::from_rotation_translation(q, pos);
        self.hardware.push(Missile, m, tint);
        if burning {
            self.hardware.push(Motor, m, tint);
            self.hardware.push(Glow, m, tint);
        }
    }
    pub fn face(&mut self, pts: [Vec3; 4], c: Vec3, kind: Kind) {
        let n = (pts[1] - pts[0]).cross(pts[2] - pts[0]).normalize_or_zero();
        for i in [0, 1, 2, 0, 2, 3] {
            self.mesh.extend(pts[i].to_array());
            self.mesh.extend(n.to_array());
            self.mesh
                .extend([c.x, c.y, c.z, 0., 0., 0., 0., 0., kind.tag()]);
        }
    }
}

// The intact fighter shares one indexed mesh across players, mirrors and shadows.
// A second index range per detachable panel references the same vertices.
// GL_INT_2_10_10_10_REV. Keep position, UV, radiance and tags as floats.
fn pack_normal(n: Vec3) -> u32 {
    let [x, y, z] = n
        .normalize_or_zero()
        .to_array()
        .map(|v| ((v * 511.).round() as i32 as u32) & 1023);
    x | (y << 10) | (z << 20)
}

struct Pose {
    model: Mat4,
    settings: Vec3,
    panel: Option<usize>,
    low: bool,
    controls: usize,
}
pub struct Airframe {
    index_type: u32,
    stride: i32,
    controls: Vec<[f32; 16]>,
    vao: glow::VertexArray,
    opaque: i32,
    glass: i32,
    panels: Vec<(i32, i32)>,
    hinges: Vec<(Vec3, Vec3)>,
    pub(crate) span: f32,
    far: Option<Box<Airframe>>,
    instances: Vec<Pose>,
}
impl Airframe {
    pub(crate) fn use_low(&mut self) {
        self.instances.last_mut().unwrap().low = true;
    }

    pub(crate) fn piece(&mut self, index: usize, transform: Mat4, heat: f32) {
        self.instances.push(Pose {
            model: transform,
            settings: vec3(0., 0., -1. - heat),
            panel: Some(index),
            low: false,
            controls: 0,
        });
    }
    unsafe fn new(
        g: &Context,
        mesh: &crate::asset::Geometry,
        parts: &[crate::effects::Panel],
    ) -> Self {
        let hinges = mesh.hinges.clone();
        let vao = g.create_vertex_array().unwrap();
        g.bind_vertex_array(Some(vao));
        let vertices = &mesh.vertices;
        let mut indices = Vec::new();
        let mut glass = Vec::new();
        let original = &mesh.indices;
        for &id in original {
            let v = &vertices[id as usize];
            if v[9] == Kind::Glass.tag() {
                glass.push(id)
            } else {
                indices.push(id)
            }
        }
        let opaque = indices.len() as i32;
        indices.extend_from_slice(&glass);
        let panels = parts
            .iter()
            .map(|part| {
                let offset = indices.len();
                for &start in &part.tris {
                    let i = start;
                    indices.extend_from_slice(&original[i..i + 3]);
                }
                ((indices.len() - offset) as i32, offset as i32)
            })
            .collect();
        debug_assert_eq!(
            indices.len(),
            original.len() * if parts.is_empty() { 1 } else { 2 }
        );
        let packed: Vec<[u32; 9]> = vertices
            .iter()
            .map(|v| {
                let mut out = [0; 9];
                out[..3].copy_from_slice(bytemuck::cast_slice(&v[..3]));
                out[3] = pack_normal(Vec3::from_slice(&v[3..6]));
                out[4..].copy_from_slice(bytemuck::cast_slice(&v[6..]));
                out
            })
            .collect();
        g.bind_buffer(glow::ARRAY_BUFFER, Some(g.create_buffer().unwrap()));
        g.buffer_data_u8_slice(
            glow::ARRAY_BUFFER,
            bytemuck::cast_slice(&packed),
            glow::STATIC_DRAW,
        );
        g.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(g.create_buffer().unwrap()));
        let (index_type, stride) = crate::hardware::upload_indices(g, &indices);
        for (i, count, offset) in [(0, 3, 0), (2, 3, 16), (3, 2, 28), (4, 3, 0)] {
            g.enable_vertex_attrib_array(i);
            g.vertex_attrib_pointer_f32(i, count, glow::FLOAT, false, 36, offset);
        }
        g.enable_vertex_attrib_array(1);
        g.vertex_attrib_pointer_f32(1, 4, glow::INT_2_10_10_10_REV, true, 36, 12);
        g.bind_vertex_array(None);
        Self {
            vao,
            index_type,
            stride,
            controls: Vec::new(),
            opaque,
            glass: glass.len() as i32,
            panels,
            hinges,
            span: vertices.iter().map(|v| v[0].abs()).fold(0., f32::max) * 2.,
            far: None,
            instances: Vec::new(),
        }
    }
    pub unsafe fn draw(
        &self,
        g: &Context,
        program: &Shader,
        glass: bool,
        maps: Option<[glow::Texture; 3]>,
        auxiliary: bool,
    ) {
        if self.instances.is_empty() {
            return;
        }
        let u = |s| program.loc(s);
        if let Some(textures) = maps {
            for (i, t) in textures.into_iter().enumerate() {
                g.active_texture(glow::TEXTURE8 + i as u32);
                g.bind_texture(glow::TEXTURE_2D, Some(t));
            }
        }
        let controls = u("controls[0]");
        let active = u("useFrame");
        let matrix = u("airframe");
        let settings = u("flight");
        g.uniform_1_i32(active.as_ref(), 1);
        for Pose {
            model: m,
            settings: pose,
            panel: part,
            low,
            controls: start,
        } in &self.instances
        {
            // Broken panels index the close mesh even in auxiliary passes.
            let geo = if (auxiliary || *low) && part.is_none() {
                self.far.as_deref().unwrap_or(self)
            } else {
                self
            };
            g.bind_vertex_array(Some(geo.vao));
            if glass && part.is_some() {
                continue;
            }
            if !self.hinges.is_empty() && part.is_none() {
                g.uniform_matrix_4_f32_slice(
                    controls.as_ref(),
                    false,
                    bytemuck::cast_slice(&self.controls[*start..*start + self.hinges.len()]),
                );
            }
            g.uniform_matrix_4_f32_slice(matrix.as_ref(), false, &m.to_cols_array());
            g.uniform_3_f32_slice(settings.as_ref(), &pose.to_array());
            let (n, off) = if let Some(i) = part {
                self.panels[*i]
            } else if glass {
                (geo.glass, geo.opaque)
            } else {
                (geo.opaque, 0)
            };
            g.draw_elements(glow::TRIANGLES, n, geo.index_type, off * geo.stride);
        }
        g.uniform_1_i32(active.as_ref(), 0);
    }
}

#[test]
fn moving_surfaces_have_matching_hinges() {
    for (ship, name) in crate::sim::FLEET.iter().map(|f| f.model).enumerate() {
        let plane = crate::asset::Model::plane(ship);
        let near = plane.geometry(0);
        let far = plane.geometry(1);
        assert_eq!(near.hinges, far.hinges);
        for mesh in [near, far] {
            let count = mesh.hinges.len();
            assert!((2..=6).contains(&count) && count.is_multiple_of(2));
            for (i, (origin, axis)) in mesh.hinges.iter().enumerate() {
                assert!(axis.is_normalized());
                assert_eq!(origin.x < 0., i % 2 == 0, "{name} side {i}");
                assert!(if (2..4).contains(&i) {
                    axis.y > 0.
                } else {
                    axis.x > 0.
                });
            }
            let mut found = vec![false; count];
            for tri in mesh.indices.chunks_exact(3) {
                let aux = |i: usize| mesh.vertices[tri[i] as usize][10];
                if aux(0) >= 11. {
                    assert_eq!(aux(0), aux(1));
                    assert_eq!(aux(0), aux(2));
                    found[aux(0) as usize - 11] = true;
                }
            }
            assert!(found.into_iter().all(|v| v), "{name} missing control");
        }
    }
}

#[test]
fn arrow_wing_stencils_keep_the_master_projection() {
    for name in 0..=1 {
        let mesh = crate::asset::Model::plane(
            crate::sim::FLEET
                .iter()
                .position(|f| f.model == "arrow")
                .unwrap(),
        )
        .geometry(name);
        let mut sides = [0usize; 2];
        for vertex in mesh.vertices {
            let scalar = |i: usize| vertex[i];
            let (x, y, z) = (scalar(0), scalar(1), scalar(2));
            let side = usize::from(x < 0.);
            let u = scalar(6) * 4096. - 3072. * side as f32;
            let v = scalar(7) * 2048.;
            if (368.0..624.0).contains(&u)
                && (1616.0..1872.0).contains(&v)
                && x.abs() > 1.45
                && y > 0.
                && z > 1.4
            {
                assert!((u - 32. - 222. * x.abs()).abs() < 0.01, "{name} stencil U");
                assert!((v - 1250. - 222. * z).abs() < 0.01, "{name} stencil V");
                sides[side] += 1;
            }
        }
        assert!(sides.iter().all(|n| *n > 0), "{name} missing wing marking");
    }
}

#[test]
fn lod_pairs_preserve_extent_and_valid_normals() {
    for (ship, name) in crate::sim::FLEET.iter().map(|f| f.model).enumerate() {
        let [near, far] = [0, 1].map(|level| {
            let file = format!("{name} {level}");
            let data = crate::asset::Model::plane(ship).geometry(level);
            assert!(
                !data.indices.is_empty() && data.indices.len().is_multiple_of(3),
                "{file}"
            );
            let mut lo = Vec3::splat(f32::INFINITY);
            let mut hi = -lo;
            for v in &data.vertices {
                assert!(v.iter().all(|x| x.is_finite()), "{file}");
                let p = Vec3::from_slice(v);
                let normal = Vec3::from_slice(&v[3..]);
                assert!(normal.is_normalized(), "{file} invalid normal at {p}");
                lo = lo.min(p);
                hi = hi.max(p);
            }
            (lo, hi, data.indices.len())
        });
        assert!(far.2 < near.2, "{name} far mesh must be smaller");
        // Catch missing wingtips, noses or tails while allowing simpler profiles.
        assert!(
            near.0.abs_diff_eq(far.0, 0.05) && near.1.abs_diff_eq(far.1, 0.05),
            "{name} LOD bounds differ: {near:?} {far:?}"
        );
    }
}

#[test]
fn packed_fleet_normals_preserve_direction() {
    for i in 0..crate::sim::FIGHTERS {
        let model = crate::asset::Model::plane(i);
        for lod in 0..2 {
            for v in model.geometry(lod).vertices {
                let n = Vec3::from_slice(&v[3..6]).normalize_or_zero();
                let bits = pack_normal(n);
                let signed = |shift: u32| (((bits >> shift) << 22) as i32 >> 22) as f32;
                let decoded = vec3(signed(0), signed(10), signed(20)).normalize_or_zero();
                assert!(n.distance(decoded) < 0.00175, "{n} -> {decoded}");
            }
        }
    }
}
