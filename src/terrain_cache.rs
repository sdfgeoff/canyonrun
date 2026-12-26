// Terrain is immutable in course coordinates. Build one strip of 8 stations
// at a time and keep it resident for nearby split-screen cameras.
use crate::render::Gfx;
use glam::*;
use glow::{Buffer, Context, HasContext, VertexArray};
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct Draw {
    vao: VertexArray,
    vertices: i32,
}
struct Chunk {
    draw: Draw,
    buffer: Buffer,
    used: u64,
    lamps: Vec<(Vec3, Vec3, f32)>,
    translucent: Vec<f32>,
    glow: Vec<f32>,
}
#[derive(Default)]
pub struct Cache {
    generation: u64,
    chunks: HashMap<(usize, i32, i32), Chunk>,
    draws: Vec<(Draw, bool)>,
}
impl Cache {
    pub fn clear_view(&mut self) {
        self.draws.clear();
    }
    pub unsafe fn draw(&self, g: &Context, shadow: bool) {
        for (batch, near) in &self.draws {
            if shadow && !near {
                continue;
            }
            g.bind_vertex_array(Some(batch.vao));
            g.draw_arrays(glow::TRIANGLES, 0, batch.vertices);
        }
    }
}
impl Gfx {
    pub fn strips(&mut self, k: usize, s: f32, reverse: bool) {
        self.cache.generation += 1;
        let now = self.cache.generation;
        let g = &self.gl;
        if now.is_multiple_of(8) {
            self.cache.chunks.retain(|_, c| {
                if now - c.used <= 12 {
                    return true;
                }
                unsafe {
                    g.delete_vertex_array(c.draw.vao);
                    g.delete_buffer(c.buffer);
                }
                false
            });
        }
        let origin = (s / 96.).floor() as i32;
        for ahead in -1..=12 {
            let group = origin + if reverse { -ahead } else { ahead };
            let lod = if k == 0 && crate::vector::bend::active(group * 96) && ahead >= 2 {
                if ahead <= 3 {
                    40
                } else {
                    60
                }
            } else if ahead <= 3 {
                0
            } else if ahead <= 5 {
                40
            } else {
                60
            };
            let key = (k, group, lod);
            if !self.cache.chunks.contains_key(&key) {
                let mesh = std::mem::take(&mut self.mesh);
                let glow = std::mem::take(&mut self.plume);
                let lamps = std::mem::take(&mut self.lamps);
                let mist = std::mem::take(&mut self.translucent);
                for i in group * 8..group * 8 + 8 {
                    self.station(k, i, lod);
                }
                let horizon = self.mesh.len();
                if !crate::vector::active(k, group * 8) {
                    self.horizon(k, group);
                }
                crate::erosion::shade(&mut self.mesh);
                crate::erosion::fracture(&mut self.mesh, horizon, k == 1);
                let (vao, buffer) = unsafe {
                    let g = &self.gl;
                    let vao = g.create_vertex_array().unwrap();
                    let buf = g.create_buffer().unwrap();
                    g.bind_vertex_array(Some(vao));
                    g.bind_buffer(glow::ARRAY_BUFFER, Some(buf));
                    g.buffer_data_u8_slice(
                        glow::ARRAY_BUFFER,
                        bytemuck::cast_slice(&self.mesh),
                        glow::STATIC_DRAW,
                    );
                    let mut offset = 0;
                    for (index, n) in [3, 3, 3, 2, 3].into_iter().enumerate() {
                        g.enable_vertex_attrib_array(index as u32);
                        g.vertex_attrib_pointer_f32(
                            index as u32,
                            n,
                            glow::FLOAT,
                            false,
                            56,
                            offset,
                        );
                        offset += n * 4;
                    }
                    (vao, buf)
                };
                let c = Chunk {
                    draw: Draw {
                        vao,
                        vertices: (self.mesh.len() / 14) as i32,
                    },
                    buffer,
                    used: now,
                    glow: std::mem::replace(&mut self.plume, glow),
                    lamps: std::mem::replace(&mut self.lamps, lamps),
                    translucent: std::mem::replace(&mut self.translucent, mist),
                };
                self.mesh = mesh;
                self.cache.chunks.insert(key, c);
            }
            let c = self.cache.chunks.get_mut(&key).unwrap();
            c.used = now;
            self.cache.draws.push((c.draw, ahead <= 3));
            self.plume.extend_from_slice(&c.glow);
            self.lamps.extend_from_slice(&c.lamps);
            self.translucent.extend_from_slice(&c.translucent);
        }
    }
}
