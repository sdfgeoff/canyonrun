//! Static geometry, one small instance stream per type and camera.
//! The same instance data feeds the sun, reflection and opaque passes.
use crate::asset::{Geometry, Model, MISSILE};
use glam::*;
use glow::{Context, HasContext};

// Return the GL type and byte stride for draw offsets.
pub(crate) unsafe fn upload_indices(g: &Context, indices: &[u32]) -> (u32, i32) {
    if indices.iter().all(|&i| i <= u16::MAX as u32) {
        let compact: Vec<_> = indices.iter().map(|&i| i as u16).collect();
        g.buffer_data_u8_slice(
            glow::ELEMENT_ARRAY_BUFFER,
            bytemuck::cast_slice(&compact),
            glow::STATIC_DRAW,
        );
        (glow::UNSIGNED_SHORT, 2)
    } else {
        g.buffer_data_u8_slice(
            glow::ELEMENT_ARRAY_BUFFER,
            bytemuck::cast_slice(indices),
            glow::STATIC_DRAW,
        );
        (glow::UNSIGNED_INT, 4)
    }
}
pub struct Indexed {
    vao: glow::VertexArray,
    count: i32,
    index_type: u32,
    start: i32,
}
impl Indexed {
    pub unsafe fn new<const N: usize>(
        g: &Context,
        vertices: &[[f32; N]],
        indices: &[u32],
        layout: &[i32],
    ) -> Self
    where
        [f32; N]: bytemuck::Pod,
    {
        let [mesh] = Self::ranges(g, vertices, indices, layout, [indices.len()]);
        mesh
    }
    // Ranges share immutable buffers. Each gets its own VAO so the
    // per-instance attributes never have to be rebound during a race.
    unsafe fn ranges<const N: usize, const K: usize>(
        g: &Context,
        vertices: &[[f32; N]],
        indices: &[u32],
        layout: &[i32],
        ends: [usize; K],
    ) -> [Self; K]
    where
        [f32; N]: bytemuck::Pod,
    {
        assert_eq!(layout.iter().sum::<i32>(), N as i32);
        let vbo = g.create_buffer().unwrap();
        let ebo = g.create_buffer().unwrap();
        g.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        g.buffer_data_u8_slice(
            glow::ARRAY_BUFFER,
            bytemuck::cast_slice(vertices),
            glow::STATIC_DRAW,
        );
        let mut start = 0;
        let vaos = ends.map(|end| {
            assert!(start <= end && end <= indices.len());
            let range = start..end;
            start = end;
            (g.create_vertex_array().unwrap(), range)
        });
        g.bind_vertex_array(Some(vaos[0].0));
        g.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
        let (index_type, stride) = upload_indices(g, indices);
        vaos.map(|(vao, range)| {
            g.bind_vertex_array(Some(vao));
            g.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
            let mut offset = 0;
            for (i, &size) in layout.iter().enumerate() {
                g.enable_vertex_attrib_array(i as u32);
                g.vertex_attrib_pointer_f32(
                    i as u32,
                    size,
                    glow::FLOAT,
                    false,
                    4 * N as i32,
                    offset,
                );
                offset += size * 4;
            }
            Self {
                vao,
                index_type,
                count: range.len() as i32,
                start: range.start as i32 * stride,
            }
        })
    }
    pub unsafe fn draw(&self, g: &Context, n: i32) {
        g.bind_vertex_array(Some(self.vao));
        g.draw_elements_instanced(glow::TRIANGLES, self.count, self.index_type, self.start, n);
    }
}

#[derive(Clone, Copy)]
#[repr(usize)]
pub enum Kind {
    Repair,
    Ammo,
    Pylon,
    Start,
    Finish,
    Go,
    Hold,
    Missile,
    Motor,
    Glow,
}
use Kind::*;
const COUNT: usize = Glow as usize + 1;
struct Group {
    mesh: Indexed,
    buffer: glow::Buffer,
    instances: Vec<[f32; 20]>,
}
impl Group {
    unsafe fn bind_instances(&self, g: &Context) {
        g.bind_vertex_array(Some(self.mesh.vao));
        g.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
        for i in 0..5 {
            g.enable_vertex_attrib_array(i + 5);
            g.vertex_attrib_pointer_f32(i + 5, 4, glow::FLOAT, false, 80, 16 * i as i32);
            g.vertex_attrib_divisor(i + 5, 1);
        }
    }
}
pub struct Hardware([Group; COUNT]);

fn missile() -> (Geometry, usize) {
    let mut geo = MISSILE.geometry(0);
    let mut motor = Vec::new();
    geo.indices.retain(|&i| {
        if geo.vertices[i as usize][8] > 0.5 {
            motor.push(i);
            false
        } else {
            true
        }
    });
    let split = geo.indices.len();
    geo.indices.extend(motor);
    (geo, split)
}
impl Hardware {
    pub unsafe fn new(g: &Context) -> Self {
        macro_rules! load {
            ($name:literal) => {
                Model::new(include_bytes!(concat!("../assets/models/", $name, ".glb"))).geometry(0)
            };
        }
        let (rocket, split) = missile();
        let layout = &[3, 3, 3, 2];
        let [shell, motor] = Indexed::ranges(
            g,
            &rocket.vertices,
            &rocket.indices,
            layout,
            [split, rocket.indices.len()],
        );
        let mesh = |geo: Geometry| Indexed::new(g, &geo.vertices, &geo.indices, layout);
        let groups = [
            mesh(load!("repair")),
            mesh(load!("ammo")),
            mesh(load!("timing_pylon")),
            mesh(load!("start")),
            mesh(load!("finish")),
            mesh(load!("go")),
            mesh(load!("hold")),
            shell,
            motor,
            mesh(load!("missile_glow")),
        ];
        let groups = groups.map(|mesh| {
            let buffer = g.create_buffer().unwrap();

            let group = Group {
                mesh,
                buffer,
                instances: Vec::new(),
            };
            group.bind_instances(g);
            group
        });
        Self(groups)
    }
    pub fn push(&mut self, kind: Kind, transform: Mat4, tint: Vec3) {
        let mut data = [0.; 20];
        data[..16].copy_from_slice(&transform.to_cols_array());
        let mode = match kind {
            Missile => crate::render::Kind::Missile.tag(),
            Motor => crate::render::Kind::Motor.tag(),
            Glow => crate::render::Kind::Glow.tag(),
            _ => 0.,
        };
        data[16..].copy_from_slice(&tint.extend(mode).to_array());
        self.0[kind as usize].instances.push(data);
    }
    pub fn gate(&mut self, kind: Kind, pos: Vec3, basis: Mat3) {
        let mut m = Mat4::from_mat3(basis);
        m.w_axis = pos.extend(1.);
        self.push(kind, m, Vec3::ONE);
    }
    pub fn clear(&mut self) {
        for group in &mut self.0 {
            group.instances.clear();
        }
    }
    pub unsafe fn upload(&self, g: &Context) {
        for group in &self.0 {
            if group.instances.is_empty() {
                continue;
            }
            g.bind_buffer(glow::ARRAY_BUFFER, Some(group.buffer));
            g.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                bytemuck::cast_slice(&group.instances),
                glow::STREAM_DRAW,
            );
        }
    }
    pub fn burning(&self) -> bool {
        !self.0[Motor as usize].instances.is_empty()
    }
    pub unsafe fn draw(&self, g: &Context, program: &crate::render::Shader, additive: bool) {
        let flag = program.loc("hardware");
        g.uniform_1_i32(flag.as_ref(), 1);
        let (opaque, gas) = self.0.split_at(Motor as usize);
        for group in if additive { gas } else { opaque } {
            if !group.instances.is_empty() {
                group.mesh.draw(g, group.instances.len() as i32);
            }
        }
        g.uniform_1_i32(flag.as_ref(), 0);
    }
}

#[test]
fn flare_and_shell_partition_the_source_triangles() {
    let total = MISSILE.geometry(0).indices.len();
    let (geo, split) = missile();
    assert_eq!(geo.indices.len(), total);
    assert!(split > 0 && split < total && split.is_multiple_of(3));
    for (k, &i) in geo.indices.iter().enumerate() {
        assert_eq!(geo.vertices[i as usize][8] > 0.5, k >= split);
    }
}
