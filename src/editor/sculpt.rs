use super::*;
#[derive(Clone, Copy)]
pub(super) struct Stroke {
    pub point: Vec3,
    pub normal: Vec3,
    pub start: Vec2,
    pub metres: f32,
    pub right: Vec3,
    pub up: Vec3,
}
impl Stroke {
    fn displacement(self, cursor: Vec2, axis: usize) -> Vec3 {
        let drag = (cursor - self.start) * self.metres;
        match axis {
            0 => self.right * drag.x - self.up * drag.y,
            1 => self.right.cross(self.up) * -drag.y,
            2 => self.normal * -drag.y,
            _ => {
                let a = Vec3::AXES[axis - 3];
                let projection = vec2(self.right.dot(a), -self.up.dot(a));
                a * if projection.length_squared() < 0.05 {
                    -drag.y
                } else {
                    projection.normalize().dot(drag)
                }
            }
        }
    }
}
pub(super) fn weight(offset: Vec3, normal: Vec3, mask: Option<&image::GrayImage>) -> f32 {
    let r = offset.length_squared();
    if r >= 1. {
        return 0.;
    }
    let mut amount = (1. - r).powi(2);
    if let Some(image) = mask {
        let tangent = if normal.y.abs() > 0.94 {
            Vec3::X
        } else {
            Vec3::Y.cross(normal).normalize()
        };
        let uv = vec2(offset.dot(tangent), -offset.dot(normal.cross(tangent))) * 0.5 + 0.5;
        let pixel = uv.clamp(Vec2::ZERO, Vec2::ONE)
            * vec2((image.width() - 1) as f32, (image.height() - 1) as f32);
        amount *= image.get_pixel(pixel.x.round() as u32, pixel.y.round() as u32)[0] as f32 / 255.;
    }
    amount
}
impl Editor {
    pub(super) fn sculpt(&mut self, g: &Gfx, hit: Stroke, cursor: Vec2, dt: f32) {
        if !self.painting {
            self.begin_stroke();
            self.stroke = Some(hit);
        }
        let fixed = matches!(self.brush, 4 | 5);
        let start = self.stroke.unwrap();
        let center = if fixed { start } else { hit };
        let translation = start.displacement(cursor, self.axis);
        let terrain = self.terrain.as_mut().unwrap();
        let Change::Stroke(original) = self.undo.last_mut().unwrap() else {
            return;
        };
        let tiles = if fixed {
            original
                .fixed
                .get_or_insert_with(|| terrain.brush_tiles(center.point, self.radius))
                .clone()
        } else {
            terrain.brush_tiles(center.point, self.radius)
        };
        terrain.grid = Arc::default();
        let grid = Arc::make_mut(&mut self.doc.grid);
        let w = grid.width;
        let mut lo = [w, grid.height];
        let mut hi = [0, 0];
        // Defer writes so smoothing sees an immutable one-vertex halo.
        let mut updates = Vec::new();
        for i in tiles.into_iter().flat_map(|key| Tiles::indices(grid, key)) {
            let source = if fixed {
                original.original(grid, i)
            } else {
                grid.points[i]
            };
            let offset = source.truncate() - center.point;
            let influence = weight(
                offset / self.radius,
                center.normal,
                self.mask.as_ref().map(|m| &m.1),
            );
            if influence <= 0. {
                continue;
            }
            lo[0] = lo[0].min(i % w);
            lo[1] = lo[1].min(i / w);
            hi[0] = hi[0].max(i % w);
            hi[1] = hi[1].max(i / w);
            let step = influence * self.strength * dt;
            let pos = source.truncate();
            let new = match self.brush {
                0 => pos + Vec3::Y * step,
                1 => pos - Vec3::Y * step,
                2 => {
                    let a = &grid.points;
                    if i % w == 0 || i % w == w - 1 || i < w || i + w >= a.len() {
                        continue;
                    }
                    pos.lerp(
                        (a[i - 1] + a[i + 1] + a[i - w] + a[i + w]).truncate() * 0.25,
                        step.min(1.),
                    )
                }
                3 => {
                    if self.mask.is_none() || influence > 0.1 {
                        updates.push((i, source.truncate().extend(self.layer as f32)))
                    }
                    continue;
                }
                4 => pos + translation * influence,
                5 => {
                    start.point
                        + Quat::from_axis_angle(
                            start.normal,
                            (cursor.x - start.start.x) * 0.01 * influence,
                        ) * offset
                }
                6 => pos - offset.normalize_or_zero() * step.min(offset.length()),
                _ => pos - start.normal * (pos - start.point).dot(start.normal) * step.min(1.),
            };
            updates.push((i, new.extend(source.w)))
        }
        for (i, v) in updates {
            original.save(grid, i);
            grid.points[i] = v;
        }
        terrain.grid = self.doc.grid.clone();
        if lo[0] < w {
            unsafe { terrain.refresh(&g.gl, lo, hi, self.brush != 3) }
        }
        self.trim_history();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mask_and_falloff() {
        let mut mask = image::GrayImage::new(3, 3);
        mask.put_pixel(1, 1, image::Luma([255]));
        assert_eq!(weight(Vec3::ZERO, Vec3::Y, Some(&mask)), 1.);
        assert_eq!(weight(Vec3::X * 0.75, Vec3::Y, Some(&mask)), 0.);
        assert_eq!(weight(Vec3::X, Vec3::Y, None), 0.);
        assert_eq!(weight(Vec3::X * 0.5, Vec3::Y, None), 0.5625);
    }
    #[test]
    fn grab_planes() {
        let s = Stroke {
            point: Vec3::ZERO,
            normal: Vec3::X,
            start: vec2(50., 50.),
            metres: 0.5,
            right: Vec3::X,
            up: Vec3::Y,
        };
        let end = vec2(60., 30.);
        for (i, expected) in [
            vec3(5., 10., 0.),
            Vec3::Z * 10.,
            Vec3::X * 10.,
            Vec3::X * 5.,
            Vec3::Y * 10.,
            Vec3::Z * 10.,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(s.displacement(end, i), expected);
            assert_eq!(s.displacement(s.start, i), Vec3::ZERO);
        }
    }
}
