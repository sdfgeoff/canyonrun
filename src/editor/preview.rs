use super::*;
const SIDE: f32 = 124.;
// Equidistant projection centred on the camera. The only singularity
// is the point facing directly away, independent of period or rotation.
fn swatch_uv(n: Vec3) -> Vec2 {
    let front = vec3(0., 3., 8.).normalize();
    let p = vec2(n.x, n.dot(front.cross(Vec3::X)));
    p.normalize_or_zero() * (3. * p.length().atan2(n.dot(front)))
}
pub(crate) struct Gallery {
    sphere: crate::hardware::Indexed,
    program: glow::Program,
    tiles: Option<glow::UniformLocation>,
    phase: Option<glow::UniformLocation>,
    screen: Option<glow::UniformLocation>,
}
impl Gallery {
    pub(crate) unsafe fn new(gl: &glow::Context) -> Self {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for j in 0..=24 {
            let (y, r) = ((j as f32 / 24. - 0.5) * std::f32::consts::PI).sin_cos();
            for i in 0..48 {
                let (a, b) = (i as f32 * std::f32::consts::TAU / 48.).sin_cos();
                let n = vec3(a * r, y, b * r);
                let uv = swatch_uv(n);
                vertices.push([n.x, n.y, n.z, uv.x, uv.y]);
                if j < 24 {
                    let l = j * 48 + i;
                    let r = j * 48 + (i + 1) % 48;
                    indices.extend([l, r, r + 48, r + 48, l + 48, l]);
                }
            }
        }
        let sphere = crate::hardware::Indexed::new(gl, &vertices, &indices, &[3, 2]);
        let program = crate::render::program(
            gl,
            include_str!("../shaders/swatch.vert"),
            concat!(
                include_str!("../shaders/common.glsl"),
                include_str!("../shaders/field.glsl"),
                include_str!("../shaders/shade.glsl"),
                include_str!("../shaders/swatch.frag")
            ),
        );
        gl.use_program(Some(program));
        let loc = |name| gl.get_uniform_location(program, name);
        let eye = vec3(0., 3., 8.);
        let vp = Mat4::perspective_rh_gl(0.91, 1., 0.2, 40.)
            * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
        gl.uniform_matrix_4_f32_slice(loc("vp").as_ref(), false, &vp.to_cols_array());
        gl.uniform_3_f32_slice(loc("eye").as_ref(), &eye.to_array());
        Self {
            sphere,
            program,
            tiles: loc("tiles[0]"),
            phase: loc("phase"),
            screen: loc("screen"),
        }
    }
    unsafe fn draw(&self, g: &Gfx, terrain: &Terrain, tiles: &[[f32; 4]], phase: f32) {
        let gl = &g.gl;
        let [_, _, w, h] = g.rect;
        gl.viewport(0, 0, w, h);
        gl.scissor(0, 0, w, h);
        gl.disable(glow::BLEND);
        gl.enable(glow::DEPTH_TEST);
        gl.depth_mask(true);
        gl.clear(glow::DEPTH_BUFFER_BIT);
        gl.use_program(Some(self.program));
        terrain.bind_maps(gl, self.program);
        gl.uniform_2_f32(self.screen.as_ref(), w as f32, h as f32);
        gl.uniform_1_f32(self.phase.as_ref(), phase);
        gl.uniform_4_f32_slice(self.tiles.as_ref(), bytemuck::cast_slice(tiles));
        self.sphere.draw(gl, tiles.len() as i32);
    }
}
impl Editor {
    pub(super) fn preview_tile(&mut self, g: &mut Gfx, h: i32, scale: f32) {
        if self.tool == 0 || self.editing_liquid().is_some() {
            // One active sphere and at most eight gallery entries.
            let mut tiles = [[0.; 4]; 9];
            let mut count = 0;
            let layer = match self.editing_liquid() {
                Some(slot) => self.doc.d.course.environment.water.layers[slot],
                None => Some(self.layer),
            };
            for (layer, pos, size) in layer
                .into_iter()
                .map(|i| (i, vec2(16., ui::ACTIVE_TOP), SIDE))
                .chain(self.popup.iter().flat_map(ui::Popup::spheres))
            {
                let side = (size * scale).round();
                tiles[count] = [
                    (pos.x * scale).round(),
                    h as f32 - side - (pos.y * scale).round(),
                    side,
                    layer as f32,
                ];
                count += 1;
            }
            if count == 0 {
                return;
            }
            unsafe {
                g.gallery.draw(
                    g,
                    self.terrain.as_ref().unwrap(),
                    &tiles[..count],
                    self.turn * 1.05,
                )
            }
            return;
        }
        let side = (SIDE * scale).round() as i32;
        let bg = vec3(0.14, 0.205, 0.26);
        g.begin(
            [
                (16. * scale).round() as i32,
                h - side - (243. * scale).round() as i32,
                side,
                side,
            ],
            bg,
        );
        match self.tool {
            1 => {
                if let Some(p) = &self.asset {
                    if let Some(model) = self.models.get(p) {
                        model.preview(g, p, self.turn);
                    }
                }
            }
            _ => {
                g.model(
                    4 + self.ammo as usize,
                    Vec3::ZERO,
                    Quat::from_rotation_y(self.turn),
                    2.4,
                );
            }
        }
        g.lamps.push((vec3(-4., 4., 6.), vec3(4., 5., 7.), 12.));
        g.world(vec3(0., 3., 8.), Vec3::ZERO, bg, 1., 0.91);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swatch_is_continuous_across_front_meridian() {
        for y in -6..=8 {
            let uv = |x| swatch_uv(vec3(x, y as f32 * 0.1, 1.).normalize());
            assert!(uv(-0.0001).distance(uv(0.0001)) < 0.001);
        }
    }
}
