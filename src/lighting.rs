//! Per-camera sunlight and river reflection. Both passes reuse the scene VBO.
use crate::render::program;
use glam::*;
use glow::*;
const RES: i32 = 1536;
const RW: i32 = 512;
const RH: i32 = 288;

/// Linear RGB. Density is per kilometre, angles are degrees from -Z and the horizon.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Environment {
    pub fog: [f32; 3],
    pub density: f32,
    pub sunlight: [f32; 3],
    pub azimuth: f32,
    pub elevation: f32,
    pub ambient: [f32; 3],
    pub zenith: [f32; 3],
    pub cloud: [f32; 3],
    pub cloud_cover: f32,
    pub eruption: bool,
    pub reflections: bool,
    pub water: Water,
}
#[derive(Clone, Copy, Default, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Liquid {
    #[default]
    Model,
    Water,
    Lava,
}
/// Surface controls shared by liquid placements.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Water {
    pub layers: [Option<usize>; 2],
    pub edge_depth: f32,
    pub level: f32,
    pub flood: bool,
    pub kind: Liquid,
    pub glow: f32,
    pub metres: f32,
    pub speed: f32,
    pub ripples: f32,
    pub foam: f32,
    pub roughness: f32,
}

impl Water {
    pub fn mirror(self) -> Mat4 {
        Mat4::from_translation(Vec3::Y * (2. * self.level)) * Mat4::from_scale(vec3(1., -1., 1.))
    }
    const DEFAULT: Self = Self {
        layers: [None; 2],
        edge_depth: 1.,
        kind: Liquid::Model,
        glow: 1.,
        level: 0.,
        flood: false,
        metres: 12.,
        speed: 1.,
        ripples: 1.,
        foam: 1.,
        roughness: 0.16,
    };
}
impl Default for Water {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl Default for Environment {
    fn default() -> Self {
        Self::legacy(0)
    }
}
impl Environment {
    // Import only. The renderer and editor use independent values.
    pub fn legacy(index: usize) -> Self {
        const OLD: [Environment; 4] = [
            Environment {
                fog: [0.54, 0.355, 0.26],
                density: 1.42,
                sunlight: [6.8, 5.16, 3.58],
                azimuth: -53.13,
                elevation: 40.55,
                ambient: [0.18, 0.29, 0.49],
                zenith: [0.025, 0.32, 0.59],
                cloud: [2.4, 2.1, 1.86],
                cloud_cover: 0.38,
                eruption: false,
                water: Water::DEFAULT,
                reflections: true,
            },
            Environment {
                fog: [0.52, 0.69, 0.94],
                density: 1.42,
                sunlight: [4.1, 4.6, 5.35],
                azimuth: 38.45,
                elevation: 38.47,
                ambient: [0.23, 0.42, 0.66],
                zenith: [0.12, 0.32, 0.66],
                cloud: [2.4, 2.1, 1.86],
                cloud_cover: 0.38,
                eruption: false,
                water: Water::DEFAULT,
                reflections: true,
            },
            Environment {
                fog: [0.53, 0.72, 0.78],
                density: 1.71,
                sunlight: [6.1, 5.82, 4.52],
                azimuth: -135.57,
                elevation: 47.88,
                ambient: [0.22, 0.37, 0.46],
                zenith: [0.083, 0.36, 0.86],
                cloud: [2.4, 2.1, 1.86],
                cloud_cover: 0.38,
                eruption: false,
                water: Water::DEFAULT,
                reflections: true,
            },
            Environment {
                fog: [0.125, 0.088, 0.181],
                density: 2.0,
                sunlight: [2.48, 2.07, 2.32],
                azimuth: 32.37,
                elevation: 28.69,
                ambient: [0.145, 0.142, 0.23],
                zenith: [0.042, 0.026, 0.11],
                cloud: [0.42, 0.21, 0.37],
                cloud_cover: 0.82,
                eruption: true,
                water: Water::DEFAULT,
                reflections: false,
            },
        ];
        OLD.get(index).copied().unwrap_or(OLD[0])
    }
    pub(crate) fn direction(self) -> Vec3 {
        let (x, z) = self.azimuth.to_radians().sin_cos();
        let (y, r) = self.elevation.clamp(0., 89.9).to_radians().sin_cos();
        vec3(r * x, y, -r * z)
    }
}
// Current-frame light integrals for aerial perspective. Reuse the target
// only after each view has finished rendering into the postprocess buffer.
struct Air {
    program: Program,
    vao: VertexArray,
    fb: Framebuffer,
    map: Texture,
}
impl Air {
    const W: i32 = 384;
    const H: i32 = 216;
    unsafe fn new(g: &Context) -> Self {
        let program = program(
            g,
            include_str!("shaders/post.vert"),
            include_str!("shaders/air.frag"),
        );
        let vao = g.create_vertex_array().unwrap();
        let map = texture(g, RGBA8, Self::W, Self::H, None);
        let fb = g.create_framebuffer().unwrap();
        g.bind_framebuffer(FRAMEBUFFER, Some(fb));
        g.framebuffer_texture_2d(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, Some(map), 0);
        assert_eq!(
            g.check_framebuffer_status(FRAMEBUFFER),
            FRAMEBUFFER_COMPLETE
        );
        g.bind_framebuffer(FRAMEBUFFER, None);
        Self {
            program,
            vao,
            fb,
            map,
        }
    }
    unsafe fn integrate(
        &self,
        g: &Context,
        batch: &Batch,
        depth: Texture,
        shadow: Mat4,
        scale: f32,
        eye: Vec3,
    ) {
        let div = if batch.compact { 2 } else { 1 };
        g.bind_framebuffer(FRAMEBUFFER, Some(self.fb));
        g.viewport(0, 0, Self::W / div, Self::H / div);
        g.use_program(Some(self.program));
        let u = |s| g.get_uniform_location(self.program, s);
        g.uniform_matrix_4_f32_slice(
            u("rayFromClip").as_ref(),
            false,
            &batch.ray_from_clip.to_cols_array(),
        );
        g.uniform_3_f32_slice(u("eye").as_ref(), &eye.to_array());
        g.uniform_matrix_4_f32_slice(u("shadowVP").as_ref(), false, &shadow.to_cols_array());
        g.uniform_1_f32(u("shadowScale").as_ref(), scale);
        g.active_texture(TEXTURE2);
        g.bind_texture(TEXTURE_2D, Some(depth));
        g.uniform_1_i32(u("depthMap").as_ref(), 2);
        g.bind_vertex_array(Some(self.vao));
        g.draw_arrays(TRIANGLES, 0, 3);
    }
}

pub struct Lighting {
    pub environment: Environment,
    pub station: f32,
    foliage: Texture,
    noise: Texture,
    detail: Texture,
    aircraft: [[Texture; 3]; 4],
    missile: Texture,
    depth: Texture,
    water: Texture,
    depth_fb: Framebuffer,
    reflection_fb: Framebuffer,
    pub(crate) depth_program: Program,
    air: Air,
    pub(crate) terrain_program: Program,
    pub(crate) liquid_program: Program,
}
unsafe fn texture(g: &Context, fmt: u32, w: i32, h: i32, bytes: Option<&[u8]>) -> Texture {
    let t = g.create_texture().unwrap();
    g.bind_texture(TEXTURE_2D, Some(t));
    let depth = fmt == DEPTH_COMPONENT24;
    g.tex_image_2d(
        TEXTURE_2D,
        0,
        fmt as i32,
        w,
        h,
        0,
        if depth { DEPTH_COMPONENT } else { RGBA },
        if depth { UNSIGNED_INT } else { UNSIGNED_BYTE },
        PixelUnpackData::Slice(bytes),
    );
    g.tex_parameter_i32(TEXTURE_2D, TEXTURE_MIN_FILTER, LINEAR as i32);
    if bytes.is_none() {
        for p in [TEXTURE_WRAP_S, TEXTURE_WRAP_T] {
            g.tex_parameter_i32(TEXTURE_2D, p, CLAMP_TO_EDGE as i32);
        }
    }
    t
}
pub unsafe fn decode_map(g: &Context, data: &[u8], format: u32) -> Texture {
    let mut img = png::Decoder::new(data).read_info().unwrap();
    let mut bytes = vec![0; img.output_buffer_size()];
    let info = img.next_frame(&mut bytes).unwrap();
    if info.color_type == png::ColorType::Rgb {
        bytes = bytes
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect();
    }
    let rock = texture(
        g,
        format,
        info.width as i32,
        info.height as i32,
        Some(&bytes),
    );
    g.generate_mipmap(TEXTURE_2D);
    g.tex_parameter_i32(TEXTURE_2D, TEXTURE_MIN_FILTER, LINEAR_MIPMAP_LINEAR as i32);
    rock
}
impl Lighting {
    pub unsafe fn new(g: &Context, aircraft: [[Texture; 3]; 4], detail: Texture) -> Self {
        let load = |bytes: &[u8]| decode_map(g, bytes, SRGB8_ALPHA8);
        let missile = load(crate::asset::MISSILE.png("base"));
        // Tileable RG random field. Bilinear filtering evaluates value noise
        // with one fetch and two channels give procedural cells their centres.
        let values: Vec<u8> = (0..256 * 256 * 4)
            .map(|i| (crate::scene::rand(i + 153) * 255.) as u8)
            .collect();
        let noise = texture(g, RGBA8, 256, 256, Some(&values));
        let size = crate::foliage::SIZE;
        let foliage = texture(g, RGBA8, size * 3, size, Some(&crate::foliage::atlas()));
        g.generate_mipmap(TEXTURE_2D);
        g.tex_parameter_i32(TEXTURE_2D, TEXTURE_MIN_FILTER, LINEAR_MIPMAP_LINEAR as i32);
        let depth = texture(g, DEPTH_COMPONENT24, RES, RES, None);
        g.tex_parameter_i32(
            TEXTURE_2D,
            TEXTURE_COMPARE_MODE,
            COMPARE_REF_TO_TEXTURE as i32,
        );
        let depth_fb = g.create_framebuffer().unwrap();
        g.bind_framebuffer(FRAMEBUFFER, Some(depth_fb));
        g.framebuffer_texture_2d(FRAMEBUFFER, DEPTH_ATTACHMENT, TEXTURE_2D, Some(depth), 0);
        g.draw_buffer(NONE);
        g.read_buffer(NONE);
        assert_eq!(
            g.check_framebuffer_status(FRAMEBUFFER),
            FRAMEBUFFER_COMPLETE
        );
        let reflection_fb = g.create_framebuffer().unwrap();
        g.bind_framebuffer(FRAMEBUFFER, Some(reflection_fb));
        let water = texture(g, RGBA8, RW, RH, None);
        g.framebuffer_texture_2d(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, Some(water), 0);
        let z = g.create_renderbuffer().unwrap();
        g.bind_renderbuffer(RENDERBUFFER, Some(z));
        g.renderbuffer_storage(RENDERBUFFER, DEPTH_COMPONENT24, RW, RH);
        g.framebuffer_renderbuffer(FRAMEBUFFER, DEPTH_ATTACHMENT, RENDERBUFFER, Some(z));
        assert_eq!(
            g.check_framebuffer_status(FRAMEBUFFER),
            FRAMEBUFFER_COMPLETE
        );
        g.bind_framebuffer(FRAMEBUFFER, None);
        let depth_program = program(
            g,
            include_str!("shaders/world.vert"),
            include_str!("shaders/shadow.frag"),
        );
        Self {
            air: Air::new(g),
            environment: Environment::default(),
            station: 0.,
            foliage,
            noise,
            detail,
            aircraft,
            missile,
            depth,
            water,
            depth_fb,
            reflection_fb,
            depth_program,
            liquid_program: program(
                g,
                include_str!("shaders/world.vert"),
                concat!(
                    include_str!("shaders/common.glsl"),
                    "#define FIELD_PASS\n",
                    include_str!("shaders/field.glsl"),
                    include_str!("shaders/shade.glsl"),
                    include_str!("shaders/lighting.glsl"),
                    include_str!("shaders/fog.glsl"),
                    include_str!("shaders/water.glsl"),
                    include_str!("shaders/liquid.frag"),
                ),
            ),
            terrain_program: program(
                g,
                include_str!("shaders/world.vert"),
                concat!(
                    include_str!("shaders/common.glsl"),
                    "#define FIELD_PASS\n",
                    include_str!("shaders/field.glsl"),
                    include_str!("shaders/shade.glsl"),
                    include_str!("shaders/lighting.glsl"),
                    include_str!("shaders/fog.glsl"),
                    include_str!("shaders/field.frag"),
                ),
            ),
        }
    }
    pub unsafe fn passes(
        &self,
        g: &Context,
        world: Program,
        eye: Vec3,
        look: Vec3,
        vp: Mat4,
        batch: &Batch,
    ) {
        let center = eye + (look - eye).normalize() * 84.;
        let env = self.environment;
        let dir = env.direction();
        // Snap projected centre to texels to reduce crawling under motion.
        let light = Mat4::look_at_rh(dir * 360., Vec3::ZERO, Vec3::Y);
        // Smaller viewports use the lower-left square of the same map.
        let res = if batch.compact { 1024 } else { RES };
        let texel = 324. / res as f32;
        let c = (light.transform_point3(center) / texel).round() * texel;
        let shadow = Mat4::orthographic_rh_gl(-162., 162., -162., 162., 1., 720.)
            * Mat4::from_translation(-c - Vec3::Z * 360.)
            * light;
        g.disable(SCISSOR_TEST);
        g.use_program(Some(self.depth_program));
        g.active_texture(TEXTURE0 + 6);
        g.bind_texture(TEXTURE_2D, Some(self.foliage));
        g.uniform_1_i32(
            g.get_uniform_location(self.depth_program, "leaves")
                .as_ref(),
            6,
        );
        g.uniform_matrix_4_f32_slice(
            g.get_uniform_location(self.depth_program, "vp").as_ref(),
            false,
            &shadow.to_cols_array(),
        );
        g.bind_framebuffer(FRAMEBUFFER, Some(self.depth_fb));
        g.viewport(0, 0, res, res);
        g.clear(DEPTH_BUFFER_BIT);
        g.enable(POLYGON_OFFSET_FILL);
        g.polygon_offset(1.6, 2.);
        g.uniform_1_f32(
            g.get_uniform_location(self.depth_program, "time").as_ref(),
            batch.time,
        );
        g.uniform_1_f32(
            g.get_uniform_location(self.depth_program, "station")
                .as_ref(),
            self.station,
        );
        batch.draw(g, self.depth_program, None, true, shadow, None);
        g.disable(POLYGON_OFFSET_FILL);
        if env.density > 0. {
            self.air
                .integrate(g, batch, self.depth, shadow, res as f32 / RES as f32, eye);
        }
        let far = batch.terrain.and_then(crate::field::Terrain::sun_map);
        g.active_texture(TEXTURE4);
        g.bind_texture(TEXTURE_2D, Some(far.map_or(self.depth, |(tex, _)| tex)));
        for program in [self.terrain_program, self.liquid_program, world] {
            g.use_program(Some(program));
            let u = |s| g.get_uniform_location(program, s);

            g.uniform_1_i32(u("depthMap").as_ref(), 2);
            g.uniform_1_i32(u("farMap").as_ref(), 4);
            g.uniform_1_i32(u("hasFar").as_ref(), far.is_some() as i32);
            if let Some((_, transform)) = far {
                g.uniform_matrix_4_f32_slice(
                    u("farVP").as_ref(),
                    false,
                    &transform.to_cols_array(),
                );
            }
            g.uniform_1_i32(u("airMap").as_ref(), 15);
            g.uniform_1_f32(u("airScale").as_ref(), if batch.compact { 0.5 } else { 1. });
            g.uniform_matrix_4_f32_slice(u("shadowVP").as_ref(), false, &shadow.to_cols_array());
            g.uniform_1_i32(u("leaves").as_ref(), 6);
            g.uniform_1_f32(u("shadowScale").as_ref(), res as f32 / RES as f32);
            g.uniform_1_f32(u("station").as_ref(), self.station);
            for (name, value) in [
                ("sunlight", env.sunlight),
                ("dome", env.ambient),
                ("zenith", env.zenith),
                ("cloudColor", env.cloud),
            ] {
                g.uniform_3_f32_slice(u(name).as_ref(), &value);
            }
            g.uniform_1_f32(u("fogDensity").as_ref(), env.density * 0.001);
            g.uniform_1_f32(u("cloudCover").as_ref(), env.cloud_cover);
            g.uniform_1_i32(u("eruptionEnabled").as_ref(), env.eruption as i32);
            g.uniform_1_f32(u("waterY").as_ref(), env.water.level);
            g.uniform_1_i32(u("reflectWater").as_ref(), env.reflections as i32);
            g.uniform_3_f32_slice(u("sun").as_ref(), &dir.to_array());
        }
        g.active_texture(TEXTURE15);
        g.bind_texture(TEXTURE_2D, Some(self.air.map));
        let u = |s| g.get_uniform_location(world, s);
        for (i, name, t) in [
            (11, "detailAtlas", Some(self.detail)),
            (8, "aircraftBase", None),
            (9, "aircraftOrm", None),
            (10, "aircraftNormal", None),
            (7, "randomField", Some(self.noise)),
            (5, "missilePaint", Some(self.missile)),
            (2, "depthMap", Some(self.depth)),
            (3, "river", None),
        ] {
            g.active_texture(TEXTURE0 + i);
            g.bind_texture(TEXTURE_2D, t);
            g.uniform_1_i32(u(name).as_ref(), i as i32);
        }

        // Compact views use 384x216 of the same reflection target.
        let size = if batch.compact {
            [RW * 3 / 4, RH * 3 / 4]
        } else {
            [RW, RH]
        };
        for program in [self.liquid_program, world] {
            g.use_program(Some(program));
            let u = |s| g.get_uniform_location(program, s);
            let w = env.water;
            g.uniform_1_i32(u("river").as_ref(), 3);
            g.uniform_1_i32(u("randomField").as_ref(), 7);
            g.uniform_1_i32(u("bankHeightMap").as_ref(), 5);
            g.uniform_1_f32(u("edgeDepth").as_ref(), w.edge_depth);

            let [a, b] = w.layers.map(|v| v.map_or(-1, |i| i as i32));
            g.uniform_2_i32(u("liquidLayers").as_ref(), a, b);
            g.uniform_1_i32(u("liquidKind").as_ref(), w.kind as i32);
            g.uniform_1_f32(u("liquidGlow").as_ref(), w.glow);
            g.uniform_1_f32(u("waterPeriod").as_ref(), w.metres.max(0.01));
            g.uniform_4_f32(
                u("waterParams").as_ref(),
                w.speed,
                w.ripples,
                w.foam,
                w.roughness,
            );
            g.uniform_2_f32(u("waterSize").as_ref(), size[0] as f32, size[1] as f32);
        }
        if !env.reflections {
            g.bind_framebuffer(FRAMEBUFFER, None);
            g.active_texture(TEXTURE0);
            g.enable(SCISSOR_TEST);
            return;
        }
        g.bind_framebuffer(FRAMEBUFFER, Some(self.reflection_fb));
        g.viewport(0, 0, size[0], size[1]);
        g.clear(COLOR_BUFFER_BIT | DEPTH_BUFFER_BIT);
        let mirror = env.water.mirror();
        for program in [self.terrain_program, world] {
            g.use_program(Some(program));
            let u = |s| g.get_uniform_location(program, s);
            g.uniform_1_i32(u("reflection").as_ref(), 1);
            g.uniform_matrix_4_f32_slice(u("vp").as_ref(), false, &(vp * mirror).to_cols_array());
            g.uniform_3_f32_slice(u("eye").as_ref(), &mirror.transform_point3(eye).to_array());
        }
        batch.draw(
            g,
            world,
            Some(self),
            true,
            vp * mirror * Mat4::from_translation(Vec3::NEG_Z * eye.z),
            None,
        );
        g.bind_framebuffer(FRAMEBUFFER, None);
        g.bind_texture(TEXTURE_2D, Some(self.water));
        g.active_texture(TEXTURE0);
        g.enable(SCISSOR_TEST);
        for program in [self.terrain_program, world] {
            g.use_program(Some(program));
            let u = |s| g.get_uniform_location(program, s);
            g.uniform_1_i32(u("reflection").as_ref(), 0);
            g.uniform_matrix_4_f32_slice(u("vp").as_ref(), false, &vp.to_cols_array());
            g.uniform_3_f32_slice(u("eye").as_ref(), &eye.to_array());
        }
    }
}

pub struct Scenery {
    pub water: bool,
    pub vao: VertexArray,
    pub count: i32,
    pub transform: Mat4,
    pub radius: f32,
    pub texture: Option<Texture>,
}

// Alpha-blended water sheets and mist must also appear in the river reflection.
pub struct Batch<'a> {
    pub hardware: &'a crate::hardware::Hardware,
    pub scenery: &'a [Scenery],
    pub prop_draws: &'a [(i32, i32, glow::Texture)],
    pub terrain: Option<&'a crate::field::Terrain>,
    pub frames: &'a [crate::render::Airframe; 4],
    pub vao: VertexArray,

    pub alpha: std::ops::Range<i32>,
    pub compact: bool,
    pub ray_from_clip: Mat4,
    pub time: f32,
}
impl Batch<'_> {
    pub unsafe fn draw(
        &self,
        g: &Context,
        program: Program,
        lighting: Option<&Lighting>,
        auxiliary: bool,
        clip: Mat4,
        view: Option<&crate::post::Target>,
    ) {
        let shadow = lighting.is_none();
        let fighters = |glass| {
            for (i, frame) in self.frames.iter().enumerate() {
                frame.draw(
                    g,
                    program,
                    glass,
                    lighting.map(|l| l.aircraft[i]),
                    auxiliary,
                );
            }
            // Restore the unit used by the reflection target before returning.
            g.active_texture(if shadow { TEXTURE6 } else { TEXTURE3 });
        };
        // The array sampler must never alias a 2D sampler, even on a
        // frame with no terrain draws.
        g.uniform_1_i32(g.get_uniform_location(program, "fieldTiles").as_ref(), 12);
        if !shadow {
            g.uniform_1_i32(
                g.get_uniform_location(program, "hasBackdrop").as_ref(),
                self.terrain.is_some_and(|t| t.has_background()) as i32,
            );
        }
        let draw_scenery = |program: Program, liquid: bool| {
            let planes = crate::field::planes(clip).map(|p| p / p.truncate().length().max(1e-8));
            let model = g.get_uniform_location(program, "propModel[0]");
            let flag = g.get_uniform_location(program, "propTexture");
            let active = g.get_uniform_location(program, "placed");
            g.uniform_1_i32(active.as_ref(), 1);
            g.active_texture(TEXTURE8);
            // Match propModel in world.vert. A small batch leaves room for
            // fieldTile and control matrices on OpenGL 3.3 implementations.
            let mut matrices = [[0f32; 16]; 16];
            for group in self.scenery.chunk_by(|a, b| a.vao == b.vao) {
                let part = &group[0];
                if (liquid && !part.water)
                    || (!liquid && part.water && (auxiliary || self.terrain.is_some()))
                {
                    continue;
                }
                let mut n = 0;
                let submit = |data: &[[f32; 16]]| {
                    g.uniform_matrix_4_f32_slice(model.as_ref(), false, bytemuck::cast_slice(data));
                    g.draw_arrays_instanced(TRIANGLES, 0, part.count, data.len() as i32);
                };
                g.bind_vertex_array(Some(part.vao));
                if !shadow && !liquid {
                    let texture = part.texture;
                    g.uniform_1_i32(flag.as_ref(), texture.is_some() as i32);
                    if texture.is_some() {
                        g.bind_texture(TEXTURE_2D, texture)
                    }
                }
                for instance in group {
                    if planes
                        .iter()
                        .any(|p| p.dot(instance.transform.w_axis) < -instance.radius)
                    {
                        continue;
                    }
                    matrices[n] = instance.transform.to_cols_array();
                    n += 1;
                    if n == matrices.len() {
                        submit(&matrices);
                        n = 0;
                    }
                }
                if n > 0 {
                    submit(&matrices[..n]);
                }
            }
            g.uniform_1_i32(flag.as_ref(), 0);
            g.uniform_1_i32(active.as_ref(), 0);
        };
        if let Some(t) = self.terrain {
            if let Some(l) = lighting {
                let field = l.terrain_program;
                g.use_program(Some(field));
                let bank = view.filter(|_| self.scenery.iter().any(|p| p.water));
                if let Some(target) = bank {
                    target.record_bank(g);
                }
                g.uniform_1_f32(
                    g.get_uniform_location(field, "editCeiling").as_ref(),
                    t.ceiling.unwrap_or(1e8),
                );
                // Clip the mirrored terrain at the waterline before fragment shading.
                if auxiliary {
                    g.enable(CLIP_DISTANCE0);
                }
                t.draw(
                    g,
                    field,
                    if auxiliary {
                        crate::field::Pass::Reflection
                    } else {
                        crate::field::Pass::Main
                    },
                    clip,
                );
                if auxiliary {
                    g.disable(CLIP_DISTANCE0);
                }
                if let Some(target) = bank {
                    target.sample_bank(g);
                    // The parallax surface can lie behind the plane even when the mesh
                    // is in front. The shader tests that surface before writing liquid depth.
                    g.depth_func(ALWAYS);
                    let liquid = l.liquid_program;
                    g.use_program(Some(liquid));
                    t.bind_maps(g, liquid);
                    draw_scenery(liquid, true);
                    g.depth_func(LESS);
                    g.active_texture(TEXTURE5);
                    g.bind_texture(TEXTURE_2D, Some(l.missile));
                    g.active_texture(TEXTURE0);
                }
                g.use_program(Some(program));
            } else {
                t.draw(g, program, crate::field::Pass::Sun, clip);
            }
        }

        if !self.scenery.is_empty() {
            draw_scenery(program, false);
        }
        self.hardware.draw(g, program, false);
        g.bind_vertex_array(Some(self.vao));
        let transparent = &self.alpha;
        let mut first = 0;
        if !shadow && !self.prop_draws.is_empty() {
            let flag = g.get_uniform_location(program, "propTexture");
            g.active_texture(TEXTURE8);
            for &(start, count, t) in self.prop_draws {
                g.draw_arrays(TRIANGLES, first, start - first);
                g.bind_texture(TEXTURE_2D, Some(t));
                g.uniform_1_i32(flag.as_ref(), 1);
                g.draw_arrays(TRIANGLES, start, count);
                g.uniform_1_i32(flag.as_ref(), 0);
                first = start + count;
            }
        }
        g.draw_arrays(TRIANGLES, first, transparent.start - first);
        fighters(false);
        if !shadow {
            g.bind_vertex_array(Some(self.vao));
            g.enable(BLEND);
            g.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
            g.depth_mask(false);
            g.draw_arrays(
                TRIANGLES,
                transparent.start,
                transparent.end - transparent.start,
            );
            fighters(true);
            g.depth_mask(true);
            g.disable(BLEND);
        }
    }
}
