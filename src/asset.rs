//! CanyonRun's glTF profile: one self-contained GLB, one scene per LOD.
//! Geometry is indexed all the way to the GPU. Only small streamed props expand.
use glam::*;
use gltf::{image::Source, Document};
use serde_json::Value;
use std::sync::{LazyLock, OnceLock};

pub type Vertex = [f32; 11];
pub struct Model {
    doc: Document,
    bin: Vec<u8>,
}
pub struct Geometry {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub hinges: Vec<(Vec3, Vec3)>,
}
static CAGES: [OnceLock<crate::cage::Cage>; crate::sim::FIGHTERS] =
    [const { OnceLock::new() }; crate::sim::FIGHTERS];
pub fn cage(i: usize) -> &'static crate::cage::Cage {
    if CAGES[i].get().is_none() {
        Model::plane(i);
    }
    CAGES[i].get().unwrap()
}
static SOCKETS: [OnceLock<[Vec3; 7]>; crate::sim::FIGHTERS] =
    [const { OnceLock::new() }; crate::sim::FIGHTERS];
pub fn sockets(i: usize) -> [Vec3; 7] {
    if let Some(mounts) = SOCKETS[i].get() {
        return *mounts;
    }
    Model::plane(i).mounts()
}
pub static MISSILE: LazyLock<Model> =
    LazyLock::new(|| Model::new(include_bytes!("../assets/models/missile.glb")));
const MOUNTS: [&str; 7] = [
    "Gun exit",
    "Inner R",
    "Inner L",
    "Outer R",
    "Outer L",
    "Exhaust R",
    "Tip R",
];
const CONTROLS: [&str; 6] = [
    "Elevon L",
    "Elevon R",
    "Rudder L",
    "Rudder R",
    "Root flap L",
    "Root flap R",
];

fn extras(e: &gltf::json::Extras) -> Value {
    e.as_ref()
        .map_or(Value::Null, |v| serde_json::from_str(v.get()).unwrap())
}

impl Model {
    fn unpack(file: gltf::Gltf) -> Self {
        Self {
            doc: file.document,
            bin: file.blob.expect("expected embedded buffer"),
        }
    }
    pub fn new(bytes: &[u8]) -> Self {
        Self::unpack(gltf::Gltf::from_slice(bytes).expect("invalid GLB"))
    }
    // Keep only the sockets and cage on the CPU after uploading each fighter.
    pub fn plane(i: usize) -> Self {
        let name = crate::sim::FLEET[i].model;
        let path = format!("{}/assets/models/{name}.glb", env!("CARGO_MANIFEST_DIR"));
        let plane = Self::unpack(gltf::Gltf::open(&path).unwrap_or_else(|e| panic!("{path}: {e}")));
        CAGES[i].get_or_init(|| plane.physics());
        SOCKETS[i].get_or_init(|| plane.mounts());
        plane
    }
    fn physics(&self) -> crate::cage::Cage {
        let node = self
            .doc
            .default_scene()
            .unwrap()
            .nodes()
            .find(|n| n.name() == Some("Physics"))
            .expect("missing Physics mesh");
        let transform = Mat4::from_cols_array_2d(&node.transform().matrix());
        let mesh = node.mesh().unwrap();
        assert_eq!(mesh.primitives().len(), 1);
        let prim = mesh.primitives().next().unwrap();
        assert_eq!(prim.mode(), gltf::mesh::Mode::Lines);
        let read = prim.reader(|b| (b.index() == 0).then_some(self.bin.as_slice()));
        let points = read
            .read_positions()
            .unwrap()
            .map(|p| transform.transform_point3(p.into()))
            .collect();
        crate::cage::Cage::new(points, read.read_indices().unwrap().into_u32().collect())
    }
    pub fn mounts(&self) -> [Vec3; 7] {
        MOUNTS.map(|name| {
            let n = self
                .doc
                .default_scene()
                .unwrap()
                .nodes()
                .find(|n| n.name() == Some(name))
                .unwrap_or_else(|| panic!("missing socket {name}"));
            n.transform().decomposed().0.into()
        })
    }
    pub fn png(&self, channel: &str) -> &[u8] {
        let image = self
            .doc
            .images()
            .find(|i| i.name() == Some(channel))
            .unwrap_or_else(|| panic!("missing map {channel}"));
        let Source::View {
            view,
            mime_type: "image/png",
        } = image.source()
        else {
            panic!("expected embedded PNG")
        };
        &self.bin[view.offset()..view.offset() + view.length()]
    }
    pub fn geometry(&self, lod: usize) -> Geometry {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut controls = [None; 6];
        let scene = self.doc.scenes().nth(lod).unwrap();
        for node in scene.nodes() {
            let Some(mesh) = node.mesh() else { continue };
            if node.name() == Some("Physics") {
                continue;
            }
            let matrix = Mat4::from_cols_array_2d(&node.transform().matrix());
            let normal = Mat3::from_mat4(matrix).inverse().transpose();
            let meta = extras(node.extras());
            let mut tag = 0.;
            if let Some(role) = meta["control"].as_str() {
                let i = CONTROLS
                    .iter()
                    .position(|&r| r == role)
                    .expect("unknown control");
                let axis: [f32; 3] = serde_json::from_value(meta["axis"].clone()).unwrap();
                assert!(controls[i].is_none(), "duplicate control {role}");
                controls[i] = Some((
                    matrix.w_axis.truncate(),
                    matrix.transform_vector3(axis.into()).normalize(),
                ));
                tag = (11 + i) as f32;
            }
            for prim in mesh.primitives() {
                assert_eq!(prim.mode(), gltf::mesh::Mode::Triangles);
                let reader =
                    prim.reader(|buffer| (buffer.index() == 0).then_some(self.bin.as_slice()));
                let material = prim.material();
                let info = extras(material.extras());
                let pbr = material.pbr_metallic_roughness();
                let [r, g, b, _] = pbr.base_color_factor();
                let r = info["glow_radius"].as_f64().map_or(r, |x| x as f32);
                let glow = info["glow"].as_f64().unwrap_or(0.) as f32;
                let radiance = info["radiance"].as_f64().unwrap_or(0.) as f32;
                let glass = material.alpha_mode() == gltf::material::AlphaMode::Blend;
                let mut uv = reader.read_tex_coords(0).map(|v| v.into_f32());
                let offset = vertices.len() as u32;
                for (p, n) in reader
                    .read_positions()
                    .unwrap()
                    .zip(reader.read_normals().unwrap())
                {
                    let p = matrix.transform_point3(p.into());
                    let n = normal * Vec3::from(n);
                    let data = if let Some(coords) = &mut uv {
                        let [u, v] = coords.next().unwrap();
                        if pbr.metallic_roughness_texture().is_some() {
                            [
                                u,
                                v,
                                radiance,
                                if glass {
                                    crate::render::Kind::Glass
                                } else {
                                    crate::render::Kind::Airframe
                                }
                                .tag(),
                                tag,
                            ]
                        } else {
                            [
                                u,
                                v,
                                if info["flare"] == true { 1. } else { 0. },
                                pbr.metallic_factor(),
                                0.,
                            ]
                        }
                    } else {
                        [r, g, b, pbr.metallic_factor(), glow]
                    };
                    vertices.push([
                        p.x, p.y, p.z, n.x, n.y, n.z, data[0], data[1], data[2], data[3], data[4],
                    ]);
                }
                indices.extend(
                    reader
                        .read_indices()
                        .unwrap()
                        .into_u32()
                        .map(|i| i + offset),
                );
            }
        }
        let count = controls.iter().flatten().count();
        let hinges = controls[..count]
            .iter()
            .map(|v| v.expect("missing hinge"))
            .collect();
        Geometry {
            vertices,
            indices,
            hinges,
        }
    }
    pub fn expanded(&self) -> Vec<Vertex> {
        let geo = self.geometry(0);
        geo.indices
            .into_iter()
            .map(|i| geo.vertices[i as usize])
            .collect()
    }
}

#[test]
fn fighter_scenes_share_sockets_and_keep_controls_separate() {
    for i in 0..crate::sim::FIGHTERS {
        let model = Model::plane(i);
        assert_eq!(model.doc.default_scene().unwrap().index(), 0);
        assert_eq!(model.doc.scenes().len(), 2);
        let mut shared = None;
        for scene in model.doc.scenes() {
            let mut sockets = Vec::new();
            let mut meshes = 0;
            for node in scene.nodes() {
                assert_eq!(node.children().count(), 0);
                if node.name() == Some("Physics") {
                    assert!(node.mesh().is_some());
                    sockets.push(node.index());
                } else if node.mesh().is_some() {
                    meshes += 1;
                } else {
                    sockets.push(node.index());
                }
            }
            assert!(meshes > 1);
            assert_eq!(sockets.len(), MOUNTS.len() + 1);
            sockets.sort_unstable();
            assert_eq!(shared.get_or_insert(sockets.clone()), &sockets);
            assert_eq!(model.geometry(scene.index()).hinges.len(), meshes - 1);
        }
    }
}
