//! Static geometry, one small instance stream per type and camera.
//! The same instance data feeds the sun, reflection and opaque passes.
use crate::asset::{Geometry, Model, MISSILE};
use glam::*;
use glow::{Context, HasContext};

pub struct Indexed {
    vao: glow::VertexArray,
    count: i32,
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
        assert_eq!(layout.iter().sum::<i32>(), N as i32);
        let vao = g.create_vertex_array().unwrap();
        g.bind_vertex_array(Some(vao));
        for (target, data) in [
            (glow::ARRAY_BUFFER, bytemuck::cast_slice(vertices)),
            (glow::ELEMENT_ARRAY_BUFFER, bytemuck::cast_slice(indices)),
        ] {
            g.bind_buffer(target, Some(g.create_buffer().unwrap()));
            g.buffer_data_u8_slice(target, data, glow::STATIC_DRAW);
        }
        let mut offset = 0;
        for (i, &size) in layout.iter().enumerate() {
            g.enable_vertex_attrib_array(i as u32);
            g.vertex_attrib_pointer_f32(i as u32, size, glow::FLOAT, false, 4 * N as i32, offset);
            offset += size * 4;
        }
        Self {
            vao,
            count: indices.len() as i32,
        }
    }
    pub unsafe fn draw(&self, g: &Context, n: i32) {
        g.bind_vertex_array(Some(self.vao));
        g.draw_elements_instanced(glow::TRIANGLES, self.count, glow::UNSIGNED_INT, 0, n);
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
pub struct Hardware([Group; COUNT]);

fn missile(burning: bool) -> Geometry {
    let mut geo = MISSILE.geometry(0);
    geo.indices
        .retain(|&i| (geo.vertices[i as usize][8] > 0.5) == burning);
    geo
}
impl Hardware {
    pub unsafe fn new(g: &Context) -> Self {
        macro_rules! load {
            ($name:literal) => {
                Model::new(include_bytes!(concat!("../assets/models/", $name, ".glb"))).geometry(0)
            };
        }
        let groups = [
            load!("repair"),
            load!("ammo"),
            load!("timing_pylon"),
            load!("start"),
            load!("finish"),
            load!("go"),
            load!("hold"),
            missile(false),
            missile(true),
            load!("missile_glow"),
        ];
        Self(groups.map(|geo| {
            let mesh = Indexed::new(g, &geo.vertices, &geo.indices, &[3, 3, 3, 2]);
            let buffer = g.create_buffer().unwrap();
            g.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            for i in 0..5 {
                g.enable_vertex_attrib_array(i + 5);
                g.vertex_attrib_pointer_f32(i + 5, 4, glow::FLOAT, false, 80, 16 * i as i32);
                g.vertex_attrib_divisor(i + 5, 1);
            }
            Group {
                mesh,
                buffer,
                instances: Vec::new(),
            }
        }))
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
    pub unsafe fn draw(&self, g: &Context, program: glow::Program, additive: bool) {
        let flag = g.get_uniform_location(program, "hardware");
        g.uniform_1_i32(flag.as_ref(), 1);
        let (opaque, gas) = self.0.split_at(Motor as usize);
        for group in if additive { gas } else { opaque } {
            if !group.instances.is_empty() {
                group.mesh.draw(g, group.instances.len() as i32)
            }
        }
        g.uniform_1_i32(flag.as_ref(), 0);
    }
}

#[test]
fn flare_and_shell_partition_the_source_triangles() {
    let total = MISSILE.geometry(0).indices.len();
    let shell = missile(false);
    let flare = missile(true);
    assert_eq!(shell.indices.len() + flare.indices.len(), total);
    for mesh in [shell, flare] {
        assert!(!mesh.indices.is_empty());
        assert!(mesh.indices.len().is_multiple_of(3));
    }
}
