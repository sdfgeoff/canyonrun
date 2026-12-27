use super::*;
const SIDE: f32 = 124.;
// Equidistant projection centred on the camera. The only singularity
// is the point facing directly away, independent of period or rotation.
fn swatch_uv(n: Vec3) -> Vec2 {
    let front = vec3(0., 3., 8.).normalize();
    let p = vec2(n.x, n.dot(front.cross(Vec3::X)));
    p.normalize_or_zero() * (3. * p.length().atan2(n.dot(front)))
}
impl Editor {
    pub(super) fn preview_tile(&mut self, g: &mut Gfx, h: i32, scale: f32) {
        let top = if self.tool == 0 { ui::ACTIVE_TOP } else { 243. };
        let mut tiles = vec![(self.layer, vec2(16., top), SIDE)];
        if let Some(popup) = &self.popup {
            tiles.extend(popup.spheres())
        }
        for (layer, pos, size) in tiles {
            let side = (size * scale).round() as i32;
            let rect = [
                (pos.x * scale).round() as i32,
                h - side - (pos.y * scale).round() as i32,
                side,
                side,
            ];
            self.draw_tile(g, rect, layer);
        }
    }
    fn draw_tile(&mut self, g: &mut Gfx, rect: [i32; 4], layer: usize) {
        let bg = vec3(0.14, 0.205, 0.26);
        g.begin(rect, bg);

        match self.tool {
            0 => {
                // Use the terrain shader and its actual tile array on a 6 m sphere.
                let t = self.terrain.as_mut().unwrap();
                t.swatch = true;
                let angle = self.turn * 0.35;
                let vertex = |i: f32, j: f32| {
                    let (a, b) = ((i % 48.) * std::f32::consts::TAU / 48.).sin_cos();
                    let (y, r) = ((j / 24. - 0.5) * std::f32::consts::PI).sin_cos();
                    vec3(a * r, y, b * r)
                };
                for j in 0..24 {
                    for i in 0..48 {
                        for (x, y) in [(0, 0), (1, 0), (1, 1), (1, 1), (0, 1), (0, 0)] {
                            let n = vertex((i + x) as f32, (j + y) as f32);
                            g.mesh.extend((n * 3.).to_array());
                            g.mesh.extend(n.to_array());
                            g.mesh.extend((n * 3.).to_array());
                            let uv = swatch_uv(n);
                            g.mesh
                                .extend([-0.29, 0., uv.x + angle * 3., uv.y, layer as f32]);
                        }
                    }
                }
                g.show_field = true;
                std::mem::swap(&mut self.terrain, &mut g.field);
            }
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
        if self.tool != 0 {
            g.lamps.push((vec3(-4., 4., 6.), vec3(4., 5., 7.), 12.));
        }
        g.world(vec3(0., 3., 8.), Vec3::ZERO, bg, 1., 0.91);
        if self.tool == 0 {
            std::mem::swap(&mut self.terrain, &mut g.field);
            self.terrain.as_mut().unwrap().swatch = false;
        }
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
