use glam::*;
use glow::{Context, HasContext};
pub type Rect = [i32; 4];
pub const AIRFRAMES: [&str; 4] = ["arrow", "volt", "comet", "swift"];
pub struct Gfx {
    post: crate::post::Post,
    pub(crate) distant: [[bool; 4]; 4],
    pub(crate) frames: [Airframe; 4],
    pub cache: crate::terrain_cache::Cache,
    pub effects: crate::effects::Effects,
    pub gl: Context,
    world: glow::Program,
    pub(crate) light: crate::lighting::Lighting,
    ui: glow::Program,
    vao: glow::VertexArray,
    buf: glow::Buffer,
    font: glow::Texture,
    widths: [f32; 128],
    pub mesh: Vec<f32>,
    hud: Vec<f32>,
    pub plume: Vec<f32>,
    pub translucent: Vec<f32>,
    pub rect: Rect,
    pub size: Vec2,
    props: [Vec<f32>; 3],
    pub lamps: Vec<(Vec3, Vec3, f32)>,
}
pub(crate) unsafe fn program(gl: &Context, v: &str, f: &str) -> glow::Program {
    let p = gl.create_program().unwrap();
    for (kind, src) in [(glow::VERTEX_SHADER, v), (glow::FRAGMENT_SHADER, f)] {
        let s = gl.create_shader(kind).unwrap();
        gl.shader_source(s, src);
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
    p
}
impl Gfx {
    pub unsafe fn new(gl: Context) -> Self {
        let world = program(&gl, include_str!("world.vert"), include_str!("world.frag"));
        let ui = program(
            &gl,
            r#"#version 330 core
 layout(location=0) in vec2 p;layout(location=1) in vec2 tex;layout(location=2) in vec4 c;
 out vec4 col;out vec2 uv;uniform vec2 size;
 void main(){gl_Position=vec4(p/size*vec2(2.,-2.)+vec2(-1.,1.),0.,1.);col=c;uv=tex;}"#,
            r#"#version 330 core
 in vec4 col;in vec2 uv;uniform sampler2D atlas;out vec4 pixel;
 void main(){pixel=vec4(col.rgb,col.a*(uv.x<0.?1.:texture(atlas,uv).r));}"#,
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
        let read_mesh = |name: &str| {
            std::fs::read(format!("{}/assets/{name}.mesh", env!("CARGO_MANIFEST_DIR")))
                .unwrap()
                .chunks_exact(4)
                .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
                .collect::<Vec<f32>>()
        };
        // Upload one high-res airframe at a time. Wrecks only need panel
        // transforms after the GPU has both sets of indices.
        let mut effects = crate::effects::Effects::new(&gl);
        let frames = AIRFRAMES.map(|name| {
            let mesh = read_mesh(name);
            let mut parts = crate::effects::Effects::fracture(&mesh);
            let mut frame = Airframe::new(&gl, &mesh, &parts, name);
            {
                let low = read_mesh(&format!("{name}_far"));
                frame.far = Some(Box::new(Airframe::new(&gl, &low, &[], name)));
            }
            for part in &mut parts {
                part.tris = Vec::new();
            }
            effects.panels.push(parts);
            frame
        });
        Self {
            distant: [[false; 4]; 4],
            frames,
            cache: Default::default(),
            post: crate::post::Post::new(&gl),
            effects,
            light: crate::lighting::Lighting::new(&gl),
            gl,
            world,
            ui,
            vao,
            buf,
            font,
            widths,
            props: ["repair", "ammo", "missile"].map(read_mesh),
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
        self.rect = rect;
        self.light.biome = 0;
        self.cache.clear_view();
        for frame in &mut self.frames {
            frame.instances.clear();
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
        let [x, y, w, h] = self.rect;
        let v = Mat4::look_at_rh(eye, look, Vec3::Y);
        let p = Mat4::perspective_rh_gl(fov, w as f32 / h as f32, 0.2, 1500.);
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
            g.use_program(Some(self.world));
            let u = |s| g.get_uniform_location(self.world, s);
            g.uniform_matrix_4_f32_slice(u("vp").as_ref(), false, &(p * v).to_cols_array());
            g.uniform_3_f32_slice(u("eye").as_ref(), &eye.to_array());
            g.uniform_3_f32_slice(u("fog").as_ref(), &fog.to_array());
            g.uniform_4_f32(u("rect").as_ref(), x as f32, y as f32, w as f32, h as f32);
            g.uniform_1_f32(u("time").as_ref(), time);
            g.uniform_4_u32_slice(u("bins[0]").as_ref(), &bins);
            g.uniform_4_f32_slice(u("lights[0]").as_ref(), &lights);
            g.uniform_3_f32_slice(u("power[0]").as_ref(), &power);
            let solids = (self.mesh.len() / 14) as i32;
            self.mesh.append(&mut self.translucent);
            let total = self.upload(&self.mesh, &[3, 3, 3, 2, 3]);
            let batch = crate::lighting::Batch {
                frames: &self.frames,
                vao: self.vao,
                cache: &self.cache,
                alpha: solids..total,
                compact: w * h < 520_000,
                time,
            };
            self.light.passes(g, self.world, eye, look, p * v, &batch);
            let view = self.post.begin(g, w, h);
            g.uniform_4_f32(u("rect").as_ref(), 0., 0., w as f32, h as f32);
            batch.draw(g, self.world, Some(&self.light), false);
            g.active_texture(glow::TEXTURE0);
            if !self.plume.is_empty() {
                let n = self.upload(&self.plume, &[3, 3, 3, 2, 3]);
                g.enable(glow::BLEND);
                g.blend_func(glow::SRC_ALPHA, glow::ONE);
                g.depth_mask(false);
                g.draw_arrays(glow::TRIANGLES, 0, n);
                g.depth_mask(true);
                self.plume.clear();
            }
            self.draw_clouds(eye, look, p * v);
            self.post.finish(&self.gl, view, self.rect);
        }
        self.mesh.clear();
        self.lamps.clear();
        p * v
    }
    pub fn flush(&mut self) {
        unsafe {
            let g = &self.gl;
            g.disable(glow::DEPTH_TEST);
            g.enable(glow::BLEND);
            g.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            g.use_program(Some(self.ui));
            g.bind_texture(glow::TEXTURE_2D, Some(self.font));
            g.uniform_2_f32(
                g.get_uniform_location(self.ui, "size").as_ref(),
                self.size.x,
                self.size.y,
            );
            let count = self.upload(&self.hud, &[2, 2, 4]);
            g.draw_arrays(glow::TRIANGLES, 0, count);
        }
        self.hud.clear()
    }
    pub fn segment(&mut self, a: Vec2, b: Vec2, width: f32, c: Vec4) {
        let n = (b - a).normalize_or_zero().perp() * width * 0.5;
        for p in [a + n, a - n, b + n, b + n, a - n, b - n] {
            self.hud.extend([p.x, p.y, -1., -1., c.x, c.y, c.z, c.w]);
        }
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
        self.quad(x, y, w, h, Vec2::NEG_ONE, c)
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
        if let Some(frame) = self.frames.get_mut(id) {
            frame.instances.push((
                Mat4::from_scale_rotation_translation(Vec3::splat(scale), q, pos),
                pose,
                None,
                false,
            ));
            return;
        }
        for v in self.props[id - self.frames.len()].chunks_exact(11) {
            self.mesh
                .extend((pos + q * Vec3::from_slice(v) * scale).to_array());
            self.mesh.extend((q * Vec3::from_slice(&v[3..])).to_array());
            self.mesh.extend_from_slice(&v[6..]);
            self.mesh.extend_from_slice(&v[..3]);
        }
    }
    pub fn missile(&mut self, eye: Vec3, pos: Vec3, dir: Vec3, tint: Vec3, burning: bool) {
        let q = Quat::from_rotation_arc(Vec3::NEG_Z, dir);
        self.missile_pose(eye, pos, q, tint, burning);
    }
    pub fn missile_pose(&mut self, eye: Vec3, pos: Vec3, q: Quat, tint: Vec3, burning: bool) {
        let dir = q * Vec3::NEG_Z;
        for v in self.props[2].chunks_exact(11) {
            let flare = v[8] > 0.5;
            if flare && !burning {
                continue;
            }
            let out = if flare {
                &mut self.plume
            } else {
                &mut self.mesh
            };
            let local = Vec3::from_slice(v);
            out.extend((pos + q * local).to_array());
            if flare {
                // The shell carries the radial direction, axial UV and motor axis.
                let radial = vec3(local.x, local.y, 0.).normalize_or_zero();
                out.extend((q * radial).to_array());
                out.extend(tint.to_array());
                out.extend([-4., v[6], dir.x, dir.y, dir.z]);
            } else {
                out.extend((q * Vec3::from_slice(&v[3..])).to_array());
                out.extend(tint.to_array());
                out.extend([2. + v[9], 0., v[6], v[7], 0.]);
            }
        }
        if burning {
            for (distance, radius, strength) in [(1.22, 0.32, 0.86), (1.60, 0.55, 0.26)] {
                let center = pos - dir * distance;
                let view = (eye - center).normalize_or(Vec3::Z);
                let (x, y) = view.any_orthonormal_pair();
                for (u, v) in [
                    (-1., -1.),
                    (1., -1.),
                    (1., 1.),
                    (-1., -1.),
                    (1., 1.),
                    (-1., 1.),
                ] {
                    self.plume
                        .extend((center + (x * u + y * v) * radius).to_array());
                    self.plume.extend(view.to_array());
                    self.plume.extend(tint.to_array());
                    self.plume.extend([-5., 0., u, v, strength]);
                }
            }
        }
    }
    pub fn face(&mut self, pts: [Vec3; 4], c: Vec3, m: f32, e: f32) {
        let n = (pts[1] - pts[0]).cross(pts[2] - pts[0]).normalize_or_zero();
        for i in [0, 1, 2, 0, 2, 3] {
            self.mesh.extend(pts[i].to_array());
            self.mesh.extend(n.to_array());
            self.mesh.extend([c.x, c.y, c.z, m, e, 0., 0., 0.]);
        }
    }
    pub fn line(&mut self, a: Vec3, b: Vec3, r: f32, c: Vec3, e: f32) {
        let dx = (a - b).normalize_or_zero();
        if dx == Vec3::ZERO {
            return;
        }
        let side = dx.any_orthonormal_vector() * r;
        for d in [side, dx.cross(side)] {
            self.face([a + d, b + d, b - d, a - d], c, 0., e);
        }
    }
}

// The intact fighter shares one indexed mesh across players, mirrors and shadows.
// A second index range per detachable panel references the same vertices.
pub struct Airframe {
    vao: glow::VertexArray,
    opaque: i32,
    glass: i32,
    panels: Vec<(i32, i32)>,
    hinges: Vec<(Vec3, Vec3)>,
    arrow_detail: bool,
    pub(crate) span: f32,
    far: Option<Box<Airframe>>,
    instances: Vec<(Mat4, Vec3, Option<usize>, bool)>,
}
impl Airframe {
    pub(crate) fn use_low(&mut self) {
        self.instances.last_mut().unwrap().3 = true;
    }

    pub(crate) fn piece(&mut self, index: usize, transform: Mat4, heat: f32) {
        self.instances
            .push((transform, vec3(0., 0., -1. - heat), Some(index), false));
    }
    unsafe fn new(g: &Context, mesh: &[f32], parts: &[crate::effects::Panel], name: &str) -> Self {
        let hinges = if name == "arrow" {
            Vec::new()
        } else {
            let data = std::fs::read(format!(
                "{}/assets/{name}.hinges",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap();
            assert_eq!(data.len(), if name == "volt" { 6 } else { 4 } * 24);
            data.chunks_exact(24)
                .map(|record| {
                    let v: [f32; 6] = std::array::from_fn(|j| {
                        f32::from_le_bytes(record[j * 4..j * 4 + 4].try_into().unwrap())
                    });
                    (Vec3::from_slice(&v), Vec3::from_slice(&v[3..]).normalize())
                })
                .collect()
        };
        let vao = g.create_vertex_array().unwrap();
        g.bind_vertex_array(Some(vao));
        let mut unique = std::collections::HashMap::<[u32; 11], u32>::new();
        let mut vertices = Vec::<f32>::new();
        let mut indices = Vec::<u32>::new();
        let mut glass = Vec::<u32>::new();
        let mut original = Vec::with_capacity(mesh.len() / 11);
        for v in mesh.chunks_exact(11) {
            let key = std::array::from_fn(|i| v[i].to_bits());
            let id = *unique.entry(key).or_insert_with(|| {
                let next = vertices.len() / 11;
                vertices.extend_from_slice(v);
                next as u32
            });
            original.push(id);
            if v[9] == 5. {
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
                    let i = start / 11;
                    indices.extend_from_slice(&original[i..i + 3]);
                }
                ((indices.len() - offset) as i32, offset as i32 * 4)
            })
            .collect();
        debug_assert_eq!(
            indices.len(),
            original.len() * if parts.is_empty() { 1 } else { 2 }
        );
        for (target, bytes) in [
            (glow::ARRAY_BUFFER, bytemuck::cast_slice(&vertices)),
            (glow::ELEMENT_ARRAY_BUFFER, bytemuck::cast_slice(&indices)),
        ] {
            g.bind_buffer(target, Some(g.create_buffer().unwrap()));
            g.buffer_data_u8_slice(target, bytes, glow::STATIC_DRAW);
        }
        for (i, count, offset) in [(0, 3, 0), (1, 3, 12), (2, 3, 24), (3, 2, 36), (4, 3, 0)] {
            g.enable_vertex_attrib_array(i);
            g.vertex_attrib_pointer_f32(i, count, glow::FLOAT, false, 44, offset);
        }
        g.bind_vertex_array(None);
        Self {
            vao,
            opaque,
            glass: glass.len() as i32,
            panels,
            hinges,
            arrow_detail: name == "arrow",
            span: mesh.chunks_exact(11).map(|v| v[0].abs()).fold(0., f32::max) * 2.,
            far: None,
            instances: Vec::new(),
        }
    }
    pub unsafe fn draw(
        &self,
        g: &Context,
        program: glow::Program,
        glass: bool,
        maps: Option<[glow::Texture; 3]>,
        auxiliary: bool,
    ) {
        if self.instances.is_empty() {
            return;
        }
        let u = |s| g.get_uniform_location(program, s);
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
        g.uniform_1_i32(u("arrowDetail").as_ref(), self.arrow_detail as i32);
        for (m, pose, part, low) in &self.instances {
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
                let mut matrices = [[0.; 16]; 6];
                for (i, &(origin, axis)) in self.hinges.iter().enumerate() {
                    let angle = match i {
                        0 | 1 => -pose[i],
                        2 | 3 => (pose.x - pose.y) * 0.35,
                        _ => -(pose.x + pose.y) * 0.5,
                    };
                    let q = Quat::from_axis_angle(axis, angle);
                    matrices[i] =
                        Mat4::from_rotation_translation(q, origin - q * origin).to_cols_array();
                }
                g.uniform_matrix_4_f32_slice(
                    controls.as_ref(),
                    false,
                    bytemuck::cast_slice(&matrices[..self.hinges.len()]),
                );
            }
            g.uniform_matrix_4_f32_slice(matrix.as_ref(), false, &m.to_cols_array());
            g.uniform_3_f32_slice(settings.as_ref(), &pose.to_array());
            let (n, off) = if let Some(i) = part {
                self.panels[*i]
            } else if glass {
                (geo.glass, geo.opaque * 4)
            } else {
                (geo.opaque, 0)
            };
            g.draw_elements(glow::TRIANGLES, n, glow::UNSIGNED_INT, off);
        }
        g.uniform_1_i32(u("arrowDetail").as_ref(), 0);
        g.uniform_1_i32(active.as_ref(), 0);
    }
}

#[test]
fn moving_surfaces_have_matching_hinges() {
    for name in &AIRFRAMES[1..] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join(name);
        let bytes = std::fs::read(path.with_extension("hinges")).unwrap();
        let count = if *name == "volt" { 6 } else { 4 };
        assert_eq!(bytes.len(), count * 24);
        let scalar = |part: &[u8]| f32::from_le_bytes(part.try_into().unwrap());
        for (i, record) in bytes.chunks_exact(24).enumerate() {
            let v: [f32; 6] = std::array::from_fn(|n| scalar(&record[4 * n..4 * n + 4]));
            let axis = Vec3::from_slice(&v[3..]);
            assert!((axis.length() - 1.).abs() < 0.0001);
            assert_eq!(v[0] < 0., i % 2 == 0, "{name} side {i}");
            assert!(if (2..4).contains(&i) {
                axis.y > 0.
            } else {
                axis.x > 0.
            });
        }
        for file in [format!("{name}.mesh"), format!("{name}_far.mesh")] {
            let mesh = std::fs::read(path.with_file_name(&file)).unwrap();
            assert_eq!(mesh.len() % 132, 0);
            let mut found = vec![false; count];
            for tri in mesh.chunks_exact(132) {
                let tag = scalar(&tri[40..44]);
                if tag >= 11. {
                    assert_eq!(tag, scalar(&tri[84..88]));
                    assert_eq!(tag, scalar(&tri[128..132]));
                    found[tag as usize - 11] = true;
                }
            }
            assert!(found.iter().all(|&b| b), "{file} missing control surface");
        }
    }
}

#[test]
fn arrow_wing_stencils_keep_the_master_projection() {
    for name in ["arrow", "arrow_far"] {
        let mesh =
            std::fs::read(format!("{}/assets/{name}.mesh", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut sides = [0usize; 2];
        for vertex in mesh.chunks_exact(44) {
            let scalar =
                |i: usize| f32::from_le_bytes(vertex[i * 4..i * 4 + 4].try_into().unwrap());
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
    for name in AIRFRAMES {
        let [near, far] = ["", "_far"].map(|suffix| {
            let file = format!("{name}{suffix}.mesh");
            let data = std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("assets")
                    .join(&file),
            )
            .unwrap();
            assert!(!data.is_empty() && data.len().is_multiple_of(132), "{file}");
            let mut lo = Vec3::splat(f32::INFINITY);
            let mut hi = -lo;
            for vertex in data.chunks_exact(44) {
                let v: [f32; 11] = std::array::from_fn(|i| {
                    f32::from_le_bytes(vertex[4 * i..4 * i + 4].try_into().unwrap())
                });
                assert!(v.iter().all(|x| x.is_finite()), "{file}");
                let p = Vec3::from_slice(&v);
                let normal = Vec3::from_slice(&v[3..]);
                assert!(normal.is_normalized(), "{file} invalid normal at {p}");
                lo = lo.min(p);
                hi = hi.max(p);
            }
            (lo, hi, data.len())
        });
        assert!(far.2 < near.2, "{name} far mesh must be smaller");
        // Catch missing wingtips, noses or tails while allowing simpler profiles.
        assert!(
            near.0.abs_diff_eq(far.0, 0.05) && near.1.abs_diff_eq(far.1, 0.05),
            "{name} LOD bounds differ: {near:?} {far:?}"
        );
    }
}
