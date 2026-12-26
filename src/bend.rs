// Opt-in Redrock slice. One half-float RGBA texel per 2 m lattice vertex.
// Coordinates are in metres. The final 4 m join the next legacy station.
use super::{column, sample};
use crate::field::Grid;
use crate::{ground::Shore, render::Gfx};
use glam::*;
use std::sync::{Arc, LazyLock};

pub const START: usize = 384;
const END: usize = 896;
const JOIN: usize = 900;
const HALF: usize = 576;
const WIDTH: usize = 2 * HALF + 1;
const WATER: usize = 12;
const TOE: usize = 44;
const CREST: usize = 116;
static ENABLE: LazyLock<bool> = LazyLock::new(|| std::env::var_os("CANYON_BEND").is_some());
pub fn active(s: i32) -> bool {
    (START as i32..JOIN as i32).contains(&s) && *ENABLE
}

// Only this race adapter knows where to pin the shoreline and legacy end
// strips. The terrain renderer and viewer operate on arbitrary grids.
pub const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/art/terrain/redrock.json");
pub static MAP: LazyLock<Arc<Grid>> = LazyLock::new(|| {
    let mut grid = Grid::read(
        std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/art/bend.exr")),
        vec3(-1152., 0., -384.),
        2.,
    )
    .unwrap();
    assert_eq!((grid.width, grid.height), (WIDTH, 257));
    for s in [START, 898, JOIN] {
        let mut points = Vec::with_capacity(WIDTH);
        for i in 0..WIDTH {
            let j = i.abs_diff(HALF);
            let side = if i < HALF { -1. } else { 1. };
            let original = grid.points[((s.min(END) - START) / 2) * WIDTH + i];
            let seam = edge(if s == START { START } else { JOIN }, side, j);
            let pos = if s == 898 {
                original.truncate().lerp(seam, 0.5)
            } else {
                seam
            };
            points.push(pos.extend(original.w));
        }
        if s == START {
            grid.points[..WIDTH].copy_from_slice(&points);
        } else {
            grid.points.extend(points);
            grid.height += 1;
        }
    }
    grid.pin = grid
        .points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let row = i / WIDTH;
            1. - (row.min(grid.height - 1 - row) as f32 / 3.).min(1.) * (p.y / 1.5).clamp(0., 1.)
        })
        .collect();
    Arc::new(grid)
});
fn at(s: usize, side: f32, j: usize) -> Vec4 {
    MAP.points[((s - START) / 2) * WIDTH + if side < 0. { HALF - j } else { HALF + j }]
}
fn edge(s: usize, side: f32, j: usize) -> Vec3 {
    // Match the old edge exactly, including its higher position precision.
    let (first, len, old, count) = match j {
        0..=WATER => (0, WATER, 0, 1),
        13..=TOE => (WATER, TOE - WATER, 1, 29),
        45..=CREST => (TOE, CREST - TOE, 30, 36),
        _ => (CREST, HALF - CREST, 66, 24),
    };
    let cuts = |k: usize| ((k * len) as f32 / count as f32).round_ties_even() as usize;
    let k = ((j - first) * count / len).min(count - 1);
    let t = (j - first - cuts(k)) as f32 / (cuts(k + 1) - cuts(k)) as f32;
    let row = column((s.max(START) / 6) as i32);
    let p = sample(side, row, old + k).lerp(sample(side, row, old + k + 1), t);
    p.truncate()
}
fn quad(s: usize, side: f32, j: usize) -> [Vec3; 4] {
    [(s, j), (s + 2, j), (s + 2, j + 1), (s, j + 1)].map(|(x, y)| at(x, side, y).truncate())
}
pub fn bank(shore: &mut (impl Shore + ?Sized), s: usize) {
    for row in (s..s + 6).step_by(2) {
        for side in [-1., 1.] {
            for j in WATER..TOE {
                shore.ground_face(quad(row, side, j), Vec3::ZERO, -0.23, 0.);
            }
        }
    }
}
pub fn surface(s: f32, y: f32, side: f32) -> Option<(f32, Vec3)> {
    let row = (s.round() as usize) & !1;
    let q = vec2(y, -s);
    for x in [row - 2, row] {
        if !(START..JOIN).contains(&x) {
            continue;
        }
        for j in TOE..CREST {
            let [a, b, c, d] = quad(x, side, j);
            if y < a.y.min(b.y) || y > c.y.max(d.y) {
                continue;
            }
            for (u, v) in [(b - a, c - a), (c - a, d - a)] {
                let uv = Mat2::from_cols(u.yz(), v.yz()).inverse() * (q - a.yz());
                if uv.min_element() >= -1e-5 && uv.element_sum() <= 1.00001 {
                    let n = u.cross(v).normalize();
                    return Some((a.x + u.x * uv.x + v.x * uv.y, -side * n.x.signum() * n));
                }
            }
        }
    }
    None
}
pub fn water(g: &mut Gfx, start: usize, side: f32) {
    if side < 0. {
        let banks = |s| [-1., 1.].map(|d| at(s, d, WATER).truncate());
        for s in (start..start + 12).step_by(2) {
            g.water(0, banks(s), banks(s + 2));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn half_float_grid_and_contact_surface_agree() {
        for side in [-1., 1.] {
            for s in (START..JOIN).step_by(2) {
                assert_eq!(at(s, side, WATER).y, 0.);
                for j in TOE..CREST {
                    let [a, b, c, d] = quad(s, side, j);
                    for (u, v) in [(b, c), (c, d)] {
                        let p = (a + u + v) / 3.;
                        let (x, n) = surface(-p.z, p.y, side).unwrap();
                        assert!(
                            (x - p.x).abs() < 0.003 && n.x * side < 0.,
                            "{side} {s} {j} {p} {x}"
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn race_edges_cannot_move_under_material_displacement() {
        for j in [0, MAP.height - 1] {
            assert!(MAP.pin[j * WIDTH..(j + 1) * WIDTH].iter().all(|&v| v == 1.));
        }
    }
}
