use super::*;
use crate::render::{Kind, WORLD_LAYOUT, WORLD_STRIDE};
use glow::HasContext;
type Vertex = (Vec3, Vec3, Vec3, Vec2);
#[derive(Default, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Surface {
    Foliage,
    Liquid,
    #[default]
    #[serde(other)]
    Standard,
}
#[derive(Deserialize)]
#[serde(default)]
struct Properties {
    surface: Surface,
    collision: bool,
}
impl Default for Properties {
    fn default() -> Self {
        Self {
            surface: Surface::Standard,
            collision: true,
        }
    }
}
struct Pixels {
    width: i32,
    height: i32,
    rgba: Vec<u8>,
}
struct Buffers {
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    indices: glow::Buffer,
    index_type: u32,
    radius: f32,
}
struct Part {
    pending: [Option<Pixels>; 3],
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    gpu: Option<Buffers>,
    textures: [Option<glow::Texture>; 3],
    properties: Properties,
    metal: f32,
    rough: f32,
}
pub struct Model(Vec<Part>);
impl Model {
    pub fn decode(path: &Path) -> Result<Self, String> {
        let (doc, buffers, images) =
            gltf::import(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let scene = doc
            .default_scene()
            .or_else(|| doc.scenes().next())
            .ok_or("No GLB scene")?;
        let mut queue: Vec<_> = scene.nodes().map(|node| (node, Mat4::IDENTITY)).collect();
        let mut parts = vec![];
        while let Some((node, parent)) = queue.pop() {
            let m = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
            queue.extend(node.children().map(|child| (child, m)));
            let Some(mesh) = node.mesh() else { continue };
            for prim in mesh.primitives() {
                if prim.mode() != gltf::mesh::Mode::Triangles {
                    continue;
                }
                let read = prim.reader(|b| Some(&buffers[b.index()]));
                let Some(pos) = read.read_positions() else {
                    continue;
                };
                let pos: Vec<_> = pos.map(|p| m.transform_point3(p.into())).collect();
                let nm = m.inverse().transpose();
                let normals = read.read_normals().map(|a| {
                    a.map(|n| nm.transform_vector3(n.into()).normalize_or_zero())
                        .collect::<Vec<_>>()
                });
                let cols = read
                    .read_colors(0)
                    .map(|a| a.into_rgb_f32().collect::<Vec<_>>());
                let mat = prim.material().pbr_metallic_roughness();
                let color = Vec3::from_slice(&mat.base_color_factor());
                let tex = mat.base_color_texture();
                let uv = read
                    .read_tex_coords(tex.as_ref().map_or(0, |t| t.tex_coord()))
                    .map(|a| a.into_f32().collect::<Vec<_>>());
                let ids: Vec<_> = read
                    .read_indices()
                    .map(|i| i.into_u32().collect())
                    .unwrap_or_else(|| (0..pos.len() as u32).collect());
                let mut vertices = Vec::new();
                let mut indices = Vec::with_capacity(ids.len());
                // Without authored normals a shared position can have a
                // different face normal on each triangle.
                let mut lookup = HashMap::new();
                for tri in ids.chunks_exact(3) {
                    let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| i as usize);
                    if a.max(b).max(c) >= pos.len() {
                        continue;
                    }
                    let face = (pos[b] - pos[a]).cross(pos[c] - pos[a]).normalize_or_zero();
                    for i in [a, b, c] {
                        let n = normals
                            .as_ref()
                            .and_then(|v| v.get(i))
                            .copied()
                            .unwrap_or(face);
                        let col = cols
                            .as_ref()
                            .and_then(|v| v.get(i))
                            .copied()
                            .unwrap_or([1.; 3]);
                        let st = uv
                            .as_ref()
                            .and_then(|v| v.get(i))
                            .copied()
                            .unwrap_or_default();
                        let key = (i, n.to_array().map(f32::to_bits));
                        indices.push(*lookup.entry(key).or_insert_with(|| {
                            let index = vertices.len() as u32;
                            vertices.push((pos[i], n, Vec3::from(col) * color, st.into()));
                            index
                        }));
                    }
                }
                // The packed ORM map shares UVs with albedo. Keep data maps linear.
                let mr = mat.metallic_roughness_texture();
                let normal = prim.material().normal_texture();
                let set = tex.as_ref().map_or(0, |t| t.tex_coord());
                let channels = [
                    tex.map(|t| t.texture()),
                    mr.filter(|t| t.tex_coord() == set).map(|t| t.texture()),
                    normal.filter(|t| t.tex_coord() == set).map(|t| t.texture()),
                ];
                let mut pending = std::array::from_fn(|_| None);
                for (slot, t) in channels.into_iter().enumerate() {
                    pending[slot] = t.and_then(|t| {
                        let im = &images[t.source().index()];
                        let channels = match im.format {
                            gltf::image::Format::R8G8B8 => 3,
                            gltf::image::Format::R8G8B8A8 => 4,
                            _ => return None,
                        };
                        // glTF leaves red undefined in a standalone metal/roughness map.
                        let packed_ao = prim.material().occlusion_texture().is_some_and(|a| {
                            a.tex_coord() == set
                                && a.texture().source().index() == t.source().index()
                        });
                        let pixels: Vec<_> = im
                            .pixels
                            .chunks_exact(channels)
                            .flat_map(|p| {
                                [
                                    if slot == 1 && !packed_ao { 255 } else { p[0] },
                                    p[1],
                                    p[2],
                                    255,
                                ]
                            })
                            .collect();
                        Some(Pixels {
                            width: im.width as i32,
                            height: im.height as i32,
                            rgba: pixels,
                        })
                    });
                }
                parts.push(Part {
                    gpu: None,
                    indices,
                    vertices,
                    textures: [None; 3],
                    pending,
                    properties: prim
                        .material()
                        .extras()
                        .as_ref()
                        .and_then(|r| serde_json::from_str(r.get()).ok())
                        .unwrap_or_default(),
                    metal: mat.metallic_factor(),
                    rough: mat.roughness_factor(),
                })
            }
        }
        if parts.is_empty() {
            return Err("Expected a static GLB with triangle meshes".into());
        }
        Ok(Self(parts))
    }
    pub fn load(g: &glow::Context, path: &Path) -> Result<Self, String> {
        Self::decode(path)?.upload(g)
    }
    pub fn upload(mut self, g: &glow::Context) -> Result<Self, String> {
        for part in &mut self.0 {
            if let Err(e) = unsafe { part.prepare(g) } {
                self.dispose(g);
                return Err(e);
            }
        }
        Ok(self)
    }
    pub(super) fn liquid_only(&self) -> bool {
        !self.0.is_empty() && self.0.iter().all(Part::is_water)
    }
    pub(super) fn collision(
        &self,
        item: &Prop,
        water: crate::lighting::Water,
        faces: &mut Vec<[Vec3; 3]>,
    ) {
        let [x, y, z] = item.rotation.map(f32::to_radians);
        let q = Quat::from_euler(EulerRot::YXZ, y, x, z);
        for part in &self.0 {
            if !part.properties.collision {
                continue;
            }
            let Some(pos) = part.placement(item, water) else {
                continue;
            };
            for tri in part.indices.chunks_exact(3) {
                faces.push(std::array::from_fn(|i| {
                    pos + q * part.vertices[tri[i] as usize].0 * item.scale
                }))
            }
        }
    }
    pub fn dispose(self, g: &glow::Context) {
        for p in self.0 {
            if let Some(buf) = p.gpu {
                unsafe {
                    g.delete_vertex_array(buf.vao);
                    g.delete_buffer(buf.vertices);
                    g.delete_buffer(buf.indices)
                }
            }
            for t in p.textures.into_iter().flatten() {
                unsafe { g.delete_texture(t) }
            }
        }
    }
    pub(super) fn draw(&self, g: &mut Gfx, item: &Prop) {
        self.place(&mut g.scenery, item, Default::default());
    }
    pub(super) fn place(
        &self,
        scenery: &mut Vec<crate::lighting::Scenery>,
        item: &Prop,
        water: crate::lighting::Water,
    ) {
        let [x, y, z] = item.rotation.map(f32::to_radians);
        let q = Quat::from_euler(EulerRot::YXZ, y, x, z);
        for p in &self.0 {
            let Some(pos) = p.placement(item, water) else {
                continue;
            };
            if let Some(buf) = &p.gpu {
                scenery.push(crate::lighting::Scenery {
                    water: p.is_water(),
                    vao: buf.vao,
                    index_type: buf.index_type,
                    count: p.indices.len() as i32,
                    transform: Mat4::from_scale_rotation_translation(
                        Vec3::splat(item.scale),
                        q,
                        pos,
                    ),
                    radius: buf.radius * item.scale.abs(),
                    textures: p.textures,
                });
                continue;
            }
            debug_assert!(p.vertices.is_empty(), "model drawn before upload");
        }
    }
}
impl Model {
    pub fn preview(&self, g: &mut Gfx, path: &Path, angle: f32) {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = -min;
        for part in &self.0 {
            for &(v, _, _, _) in &part.vertices {
                min = min.min(v);
                max = max.max(v)
            }
        }
        let scale = 6. / (max - min).length().max(0.001);
        let center = (min + max) * 0.5;
        self.draw(
            g,
            &Prop {
                path: path.into(),
                pos: (Quat::from_rotation_y(angle) * (-center) * scale).into(),
                rotation: [0., angle.to_degrees(), 0.],
                scale,
            },
        );
    }
}

impl Part {
    fn placement(&self, item: &Prop, water: crate::lighting::Water) -> Option<Vec3> {
        let mut pos = Vec3::from(item.pos);
        if self.is_water() {
            if water.flood {
                return None;
            }
            pos.y += water.level;
        }
        Some(pos)
    }
    fn is_water(&self) -> bool {
        self.properties.surface == Surface::Liquid
    }
    fn vertex_data(&self) -> Vec<f32> {
        let mut mesh = Vec::with_capacity(self.vertices.len() * WORLD_STRIDE);
        let m = match self.properties.surface {
            Surface::Liquid => Kind::Liquid,
            Surface::Foliage => Kind::Foliage,
            _ => Kind::Prop,
        };
        for &(v, n, c, uv) in &self.vertices {
            mesh.extend(v.to_array());
            mesh.extend(n.to_array());
            mesh.extend(c.to_array());
            mesh.extend([self.metal, 0., uv.x, uv.y, self.rough, m.tag()]);
        }
        mesh
    }
    unsafe fn prepare(&mut self, g: &glow::Context) -> Result<(), String> {
        for (slot, image) in self.pending.iter_mut().enumerate() {
            let Some(im) = image.take() else { continue };
            let tex = g.create_texture()?;
            self.textures[slot] = Some(tex);
            g.bind_texture(glow::TEXTURE_2D, Some(tex));
            g.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                if slot == 0 {
                    glow::SRGB8_ALPHA8
                } else {
                    glow::RGBA8
                } as i32,
                im.width,
                im.height,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&im.rgba)),
            );
            g.generate_mipmap(glow::TEXTURE_2D);
        }
        let data = self.vertex_data();
        let radius = self
            .vertices
            .iter()
            .map(|v| v.0.length_squared())
            .fold(0., f32::max)
            .sqrt();
        let vao = g.create_vertex_array()?;
        let buf = g
            .create_buffer()
            .inspect_err(|_| g.delete_vertex_array(vao))?;
        g.bind_vertex_array(Some(vao));
        g.bind_buffer(glow::ARRAY_BUFFER, Some(buf));
        g.buffer_data_u8_slice(
            glow::ARRAY_BUFFER,
            bytemuck::cast_slice(&data),
            glow::STATIC_DRAW,
        );
        let mut offset = 0;
        for (i, n) in WORLD_LAYOUT.into_iter().enumerate() {
            g.enable_vertex_attrib_array(i as u32);
            g.vertex_attrib_pointer_f32(
                i as u32,
                n,
                glow::FLOAT,
                false,
                (WORLD_STRIDE * 4) as i32,
                offset,
            );
            offset += n * 4;
        }
        let indices = g.create_buffer().inspect_err(|_| {
            g.delete_buffer(buf);
            g.delete_vertex_array(vao)
        })?;
        g.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(indices));
        let (index_type, _) = crate::hardware::upload_indices(g, &self.indices);
        self.gpu = Some(Buffers {
            vao,
            vertices: buf,
            indices,
            index_type,
            radius,
        });
        Ok(())
    }
}

#[test]
fn landmark_materials_keep_their_maps_and_uvs() {
    for name in ["aqueduct", "arch", "tower", "ice", "spire"] {
        let path = files::library(true).join(format!("{name}.glb"));
        let glb = gltf::Gltf::open(&path).unwrap();
        let solid = glb
            .meshes()
            .flat_map(|mesh| mesh.primitives())
            .find(|p| {
                p.material()
                    .pbr_metallic_roughness()
                    .base_color_texture()
                    .is_some()
            })
            .expect("missing textured stone or ice");
        let mat = solid.material();
        let orm = mat
            .pbr_metallic_roughness()
            .metallic_roughness_texture()
            .unwrap();
        assert_eq!(
            orm.texture().index(),
            mat.occlusion_texture().unwrap().texture().index()
        );
        assert!(mat.normal_texture().is_some(), "{name}");
        let reader = solid.reader(|_| glb.blob.as_deref());
        let mut uv = reader.read_tex_coords(0).unwrap().into_f32();
        let first = uv.next().unwrap();
        assert!(uv.any(|p| p != first), "{name} has collapsed UVs");
    }
}

#[test]
fn collision_is_independent_of_surface() {
    for surface in ["foliage", "liquid", "standard", "unknown"] {
        let mut value = serde_json::json!({"surface":surface});
        assert!(
            serde_json::from_value::<Properties>(value.clone())
                .unwrap()
                .collision
        );
        value["collision"] = false.into();
        assert!(
            !serde_json::from_value::<Properties>(value)
                .unwrap()
                .collision
        );
    }
}

#[test]
fn arch_reuses_vertices_without_changing_the_triangle_stream() {
    let path = files::library(true).join("arch.glb");
    let model = Model::decode(&path).unwrap();
    let doc = gltf::Gltf::open(&path).unwrap();
    let mut shared = false;
    for (part, primitive) in model
        .0
        .iter()
        .zip(doc.meshes().flat_map(|m| m.primitives()))
    {
        let reader = primitive.reader(|_| doc.blob.as_deref());
        let ids = reader
            .read_indices()
            .unwrap()
            .into_u32()
            .collect::<Vec<_>>();
        let uv = reader
            .read_tex_coords(0)
            .unwrap()
            .into_f32()
            .collect::<Vec<_>>();
        assert_eq!(part.indices.len(), ids.len());
        shared |= part.vertices.len() < ids.len();
        for (&index, id) in part.indices.iter().zip(ids) {
            assert_eq!(part.vertices[index as usize].3.to_array(), uv[id as usize]);
        }
    }
    assert!(shared);
}
