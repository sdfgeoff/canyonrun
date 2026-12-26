// One XYZ displacement image for Redrock. Each scanline is a complete
// section from ridge to ridge. LOD skips sections along the flight path,
// retaining every sample on the shared ends of adjacent strips.
use crate::{ground::Shore, landscape, render::Gfx, scene::rgb, sim::*};
use glam::*;
use std::sync::LazyLock;

#[path = "bend.rs"]
pub(crate) mod bend;
const ROWS: usize = 181;
const COLS: usize = 9217;
const START: f32 = -1536.;
const END: f32 = 12288.;
const DX: f32 = 1.5;
struct Map {
    samples: Vec<Vec4>,
    arches: Vec<i32>,
}
static MAP: LazyLock<Map> = LazyLock::new(|| {
    let mut reader = png::Decoder::new(&include_bytes!("../assets/redrock.png")[..])
        .read_info()
        .unwrap();
    let mut bytes = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut bytes).unwrap();
    assert_eq!(
        (info.width, info.height, info.bit_depth, info.color_type),
        (
            ROWS as u32,
            COLS as u32,
            png::BitDepth::Sixteen,
            png::ColorType::Rgba
        )
    );
    let arches = reader
        .info()
        .uncompressed_latin1_text
        .iter()
        .find(|c| c.keyword == "Arches")
        .unwrap()
        .text
        .split(',')
        .filter(|v| !v.is_empty())
        .map(|v| v.parse().unwrap())
        .collect();
    let samples = bytes
        .chunks_exact(8)
        .enumerate()
        .map(|(n, p)| {
            let i = n / ROWS;
            let j = n % ROWS;
            let value = |b: usize| u16::from_be_bytes([p[b], p[b + 1]]) as f32;
            let delta = (vec3(value(0), value(2), value(4)) - 32768.) / vec3(32., 64., 256.);
            let pos = vec3(10. * (j as f32 - 90.), 0., -START - DX * i as f32) + delta;
            pos.extend(value(6) / 65535.)
        })
        .collect();
    Map { samples, arches }
});
pub fn active(k: usize, i: i32) -> bool {
    k == 0 && (-128..1024).contains(&i)
}
pub fn span(i: i32) -> bool {
    MAP.arches.contains(&i)
}
const TOE: usize = 30;
const CREST: usize = 66;
fn sample(side: f32, i: usize, j: usize) -> Vec4 {
    MAP.samples[i * ROWS + if side < 0. { 90 - j } else { 90 + j }]
}
pub fn banks(i: usize) -> [Vec3; 2] {
    [-1., 1.].map(|side| sample(side, i, 1).truncate())
}
pub fn column(j: i32) -> usize {
    ((j + 256) * 4) as usize
}
fn quad(side: f32, i: usize, j: usize, step: usize) -> [Vec4; 4] {
    [(i, j), (i + step, j), (i + step, j + 1), (i, j + 1)].map(|(x, y)| sample(side, x, y))
}
// Reuse the exact near shoreline triangles in the collision strip cache.
pub fn bank_collision(shore: &mut (impl Shore + ?Sized), j: i32) {
    if bend::active(j * 6) {
        return bend::bank(shore, (j * 6) as usize);
    }
    let first = column(j);
    for i in first..first + 4 {
        for side in [-1., 1.] {
            for row in 1..TOE {
                shore.ground_face(
                    quad(side, i, row, 1).map(Vec4::truncate),
                    Vec3::ZERO,
                    -0.23,
                    0.,
                );
            }
        }
    }
}
fn stride(lod: i32) -> usize {
    match lod {
        0 => 1,
        40 => 2,
        _ => 8,
    }
}
// Both sides of a cache boundary use the complete section. Thin the
// interiors only, retaining the shoreline, cliff toe and skyline.
fn next_row(col: usize, row: usize, step: usize) -> usize {
    if col.is_multiple_of(64) || step == 1 || row == 0 {
        return row + 1;
    }
    let limit = if row < TOE {
        TOE
    } else if row < CREST {
        CREST
    } else {
        ROWS / 2
    };
    (row + step.min(3)).min(limit)
}
fn triangles(col: usize, step: usize, mut emit: impl FnMut([(usize, usize); 3])) {
    let end = col + step;
    let (mut left, mut right) = (0, 0);
    while left < ROWS / 2 || right < ROWS / 2 {
        let a = (col, left);
        let b = (end, right);
        let l = next_row(col, left, step);
        let r = next_row(end, right, step);
        // Zip neighbouring sections together, keeping the collision
        // diagonal on all full-resolution quads.
        if right < ROWS / 2 && (left == ROWS / 2 || r <= l) {
            right = r;
            emit([a, b, (end, right)]);
        } else {
            left = l;
            emit([a, b, (col, left)]);
        }
    }
}
pub fn draw(g: &mut Gfx, i: i32, side: f32, lod: i32) {
    if bend::active(i * 12) {
        return bend::water(g, (i * 12) as usize, side);
    }
    let first = column(i * 2);
    let step = stride(lod);
    let stone = landscape::stone(0);
    for col in (first..first + 8).step_by(step) {
        if side < 0. {
            g.water(0, banks(col), banks(col + step));
        }
        triangles(col, step, |indices| {
            let tri = indices.map(|(i, j)| sample(side, i, j));
            let (base, material) = if indices[0].1.min(indices[1].1) < TOE {
                (rgb(0x91572e), -0.22)
            } else {
                (stone, -0.11)
            };
            let [u, v, w] = tri.map(Vec4::truncate);
            let normal = (v - u).cross(w - u).normalize_or_zero();
            for p in tri {
                g.mesh.extend(p.truncate().to_array());
                g.mesh.extend(normal.to_array());
                g.mesh.extend((base * (0.5 + 0.85 * p.w)).to_array());
                g.mesh.extend([material, 0., 0., 0., 0.]);
            }
        });
    }
}
// At most two candidate cells along the course (each vertex moves < half
// a column). Intersect their triangles in the station/height projection.
fn surface(s: f32, y: f32, side: f32) -> Option<(f32, Vec3)> {
    if bend::active(s.floor() as i32) {
        return bend::surface(s, y, side);
    }
    original_surface(s, y, side)
}
fn original_surface(s: f32, y: f32, side: f32) -> Option<(f32, Vec3)> {
    let col = ((s - START) / DX).round() as usize;
    let q = vec2(y, -s);
    for i in col.saturating_sub(1)..=(col.min(COLS - 2)) {
        let at = |x, j| sample(side, x, j).truncate();
        let (mut a, mut b) = (at(i, TOE), at(i + 1, TOE));
        for j in TOE + 1..=CREST {
            let (c, d) = (at(i + 1, j), at(i, j));
            if y >= a.y.min(b.y) && y <= c.y.max(d.y) {
                for (u, v) in [(b - a, c - a), (c - a, d - a)] {
                    let uv = Mat2::from_cols(u.yz(), v.yz()).inverse() * (q - a.yz());
                    if uv.min_element() >= -1e-5 && uv.element_sum() <= 1.00001 {
                        let n = u.cross(v).normalize();
                        return Some((a.x + u.x * uv.x + v.x * uv.y, -side * n.x.signum() * n));
                    }
                }
            }
            (a, b) = (d, c);
        }
    }
    None
}
pub fn wall(k: usize, s: f32, y: f32, side: f32) -> f32 {
    if k == 0 && (START..=END).contains(&s) {
        if let Some((x, _)) = surface(s, y, side) {
            return x;
        }
    }
    center(k, s) + side * width(k, s)
}
pub fn hit(k: usize, p: Vec3, r: f32) -> Option<Vec3> {
    let s = -p.z;
    let offset = p.x - center(k, s);
    let side = offset.signum();
    if k == 0 && (START..=END).contains(&s) {
        if let Some((x, n)) = surface(s, p.y, side) {
            return ((x - p.x) * side <= r).then_some(n);
        }
    }
    (offset.abs() >= width(k, s) - r).then(|| {
        let slope = tangent(k, s) + side * (width(k, s + 1.) - width(k, s - 1.)) * 0.5;
        vec3(-side, 0., -side * slope).normalize()
    })
}

pub(crate) fn editor_grid() -> crate::field::Grid {
    crate::field::Grid {
        width: ROWS,
        height: COLS,
        points: MAP.samples.clone(),
        pin: vec![],
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_resolution_contacts_follow_both_displaced_walls() {
        for side in [-1., 1.] {
            for i in 0..COLS - 1 {
                for j in TOE..CREST {
                    let at = |x, y| sample(side, x, y).truncate();
                    let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                    for (u, v) in [(b, c), (c, d)] {
                        let p = (a + u + v) / 3.;
                        let (x, n) = original_surface(-p.z, p.y, side).unwrap();
                        assert!((x - p.x).abs() < 0.003, "{side} {i} {j} {p} {x}");
                        assert!(n.x * side < 0.);
                    }
                }
            }
        }
    }
    #[test]
    fn fly_below_and_strike_the_overhang() {
        let s = 617.;
        let lower = wall(0, s, 16., 1.);
        let upper = wall(0, s, 25., 1.);
        assert!(lower - upper > 12.);
        let x = (upper + lower) * 0.5;
        assert!(!solid(0, vec3(x, 16., -s), 0.3));
        assert!(solid(0, vec3(x, 25., -s), 0.3));
        assert!(
            (180..230).any(|h| hit(0, vec3(x, h as f32 / 10., -s), 0.).is_some_and(|n| n.y < -0.8))
        );
    }
    #[test]
    fn both_routes_clear_at_burner_speed() {
        let mut race = Race::new(0, 1, [0; 4]);
        let jet = &mut race.pilots[0];
        for offset in [-15., 29.] {
            let mut s = 480.;
            jet.p = point(0, s, offset, 19.);
            while s < 768. {
                let start = jet.p;
                s += 686. * DT;
                jet.p = point(0, s, offset, 19.);
                assert!(
                    crate::wreck::sweep(0, start, jet.rot(), jet).is_none(),
                    "{s} {offset}"
                );
            }
        }
    }
    #[test]
    fn embedded_boulder_blocks_only_below_its_surface() {
        // Use the actual active bank mesh for the contact point.
        let mut points = Vec::new();
        struct Probe<'a>(&'a mut Vec<Vec3>);
        impl Shore for Probe<'_> {
            fn ground_face(&mut self, [a, b, c, _]: [Vec3; 4], _: Vec3, _: f32, _: f32) {
                self.0.push((a + b + c) / 3.);
            }
        }
        for i in 80..128 {
            bank_collision(&mut Probe(&mut points), i);
        }
        for p in points {
            if p.y > 3. {
                assert!(crate::ground::hit(0, p - Vec3::Y * 0.05, 0.).is_some());
                assert!(crate::ground::hit(0, p + Vec3::Y * 0.05, 0.).is_none());
                return;
            }
        }
        panic!("missing raised bank rock on bend");
    }
    #[test]
    fn every_detail_level_samples_the_same_strip_edges() {
        for lod in [0, 40, 60] {
            let step = stride(lod);
            for i in (0..64).step_by(step) {
                let mut area = 0;
                triangles(i, step, |[(x, y), (u, v), (s, t)]| {
                    let twice = (u - x) * if s == x { t - y } else { t - v };
                    assert!(twice > 0);
                    area += twice;
                    if u == s && s == 64 {
                        assert_eq!(t - v, 1);
                    }
                    if x == s && x == 0 {
                        assert_eq!(t - y, 1);
                    }
                    for row in [1, TOE, CREST] {
                        assert!(!(y.min(v) < row && t > row));
                    }
                });
                assert_eq!(area, step * 2 * (ROWS / 2));
            }
            let cols: Vec<_> = (0..COLS).step_by(stride(lod)).collect();
            for seam in (0..COLS).step_by(64) {
                assert!(cols.contains(&seam));
            }
        }
    }
}
