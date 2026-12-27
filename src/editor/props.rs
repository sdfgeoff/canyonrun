use super::*;
use glow::HasContext;
type Vertex = (Vec3, Vec3, Vec3, Vec2);
struct Part {
    vertices: Vec<Vertex>,
    texture: Option<glow::Texture>,
    surface: Option<f32>,
    metal: f32,
    rough: f32,
}
pub struct Model(Vec<Part>);
impl Model {
    pub fn load(g: Option<&glow::Context>, path: &Path) -> Result<Self, String> {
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
                let mut vertices = Vec::with_capacity(ids.len());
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
                        vertices.push((pos[i], n, Vec3::from(col) * color, st.into()));
                    }
                }
                let texture = tex.and_then(|t| {
                    let g = g?;
                    let im = &images[t.texture().source().index()];
                    let channels = match im.format {
                        gltf::image::Format::R8G8B8 => 3,
                        gltf::image::Format::R8G8B8A8 => 4,
                        _ => return None,
                    };
                    let pixels: Vec<_> = im
                        .pixels
                        .chunks_exact(channels)
                        .flat_map(|p| [p[0], p[1], p[2], 255])
                        .collect();
                    unsafe {
                        let tex = g.create_texture().ok()?;
                        g.bind_texture(glow::TEXTURE_2D, Some(tex));
                        g.tex_image_2d(
                            glow::TEXTURE_2D,
                            0,
                            glow::SRGB8_ALPHA8 as i32,
                            im.width as i32,
                            im.height as i32,
                            0,
                            glow::RGBA,
                            glow::UNSIGNED_BYTE,
                            glow::PixelUnpackData::Slice(Some(&pixels)),
                        );
                        g.generate_mipmap(glow::TEXTURE_2D);
                        Some(tex)
                    }
                });
                parts.push(Part {
                    vertices,
                    texture,
                    surface: prim
                        .material()
                        .extras()
                        .as_ref()
                        .and_then(|r| serde_json::from_str::<serde_json::Value>(r.get()).ok())
                        .and_then(|v| v["surface"].as_f64())
                        .map(|s| s as f32),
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
    pub(super) fn collision(&self, item: &Prop, faces: &mut Vec<[Vec3; 3]>) {
        let [x, y, z] = item.rotation.map(f32::to_radians);
        let q = Quat::from_euler(EulerRot::YXZ, y, x, z);
        for part in &self.0 {
            if part.surface == Some(-0.42) {
                continue;
            }
            for tri in part.vertices.chunks_exact(3) {
                faces.push(std::array::from_fn(|i| {
                    Vec3::from(item.pos) + q * tri[i].0 * item.scale
                }))
            }
        }
    }
    pub fn dispose(self, g: &glow::Context) {
        for p in self.0 {
            if let Some(t) = p.texture {
                unsafe { g.delete_texture(t) }
            }
        }
    }
    pub(super) fn draw(&self, g: &mut Gfx, item: &Prop) {
        let [x, y, z] = item.rotation.map(f32::to_radians);
        let q = Quat::from_euler(EulerRot::YXZ, y, x, z);
        for p in &self.0 {
            let start = (g.mesh.len() / 14) as i32;
            for &(v, n, c, uv) in &p.vertices {
                g.mesh
                    .extend((Vec3::from(item.pos) + q * v * item.scale).to_array());
                g.mesh.extend((q * n).to_array());
                g.mesh.extend(c.to_array());
                let m = p.surface.unwrap_or(2.375);
                g.mesh
                    .extend([m, if m < -1. { 2.4 } else { -p.metal }, uv.x, uv.y, p.rough]);
            }
            if let Some(t) = p.texture {
                g.prop_draws.push((start, p.vertices.len() as i32, t))
            }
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
