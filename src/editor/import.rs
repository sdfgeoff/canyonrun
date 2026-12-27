// The race generator produces extra scenery independently of the base surface.
// Import a copy of the surface and flight plan, never mutate procedural tracks.
use super::*;
use crate::{
    landscape::{banks, edge},
    sim::*,
};

pub(super) fn track(k: usize) -> Result<Doc, String> {
    let mut d = files::load(&preset(if k == 0 { "redrock" } else { "highland" }))?.d;
    let end = LENGTH[k];
    let grid = if k == 0 {
        d.origin = [-135., 0., 1536.];
        d.spacing = 1.5;
        crate::vector::editor_grid()
    } else {
        d.origin = [-192., 0., 960.];
        d.spacing = 6.;
        let width = 65;
        let height = (end as usize + 1920) / 6 + 1;
        let mut points = Vec::with_capacity(width * height);
        for row in 0..height {
            let j = row as i32 - 160;
            let station = j as f32 * 6.;
            let shore = banks(k, j);
            let mid = shore[0].lerp(shore[1], 0.5);
            for x in 0..width {
                let n = x.abs_diff(32);
                let r = usize::from(x >= 32);
                let side = if r == 0 { -1. } else { 1. };
                let cliff = |level| {
                    let i = j.div_euclid(2);
                    edge(k, i, side, level)
                        .lerp(edge(k, i + 1, side, level), j.rem_euclid(2) as f32 * 0.5)
                };
                let p = match n {
                    0..=8 => mid.lerp(shore[r], n as f32 / 8.),
                    9..=12 => shore[r].lerp(
                        point(k, station, side * width_at(k, station), 1.5),
                        (n - 8) as f32 * 0.25,
                    ),
                    13..=27 => cliff(n - 12),
                    _ => cliff(15) + Vec3::X * side * (n - 27) as f32 * 30.,
                };
                let layer = if n <= 12 {
                    1.
                } else if k == 2 && n >= 26 {
                    0.
                } else {
                    2.
                };
                points.push(p.extend(layer))
            }
        }
        if k == 1 {
            d.materials[2].tint = [2.5, 3.5, 4.5]
        }
        if k == 3 {
            d.materials[1].tint = [1.3, 0.26, 0.07]
        }
        Grid {
            width,
            height,
            points,
            pin: vec![],
        }
    };
    let pickups = Race::new(k, 1, [0, 1, 2, 3])
        .drops
        .into_iter()
        .map(|p| DropSite {
            pos: p.p.into(),
            ammo: p.ammo,
        })
        .collect();
    let mut approach: Vec<Point> = (1..=10)
        .rev()
        .map(|i| {
            let u = i as f32 / 10.;
            point(k, -3. * CRUISE * u, 0., 22. + 164. * u * u * (3. - 2. * u)).into()
        })
        .collect();
    let route: Vec<Point> = (0..=end as usize)
        .step_by(60)
        .map(|s| point(k, s as f32, 0., 22.).into())
        .collect();
    let departure: Vec<Point> = (1..=10)
        .map(|i| {
            let s = 64. * i as f32;
            point(k, end + s, 0., 22. + 0.42 * s).into()
        })
        .collect();
    let start = approach.len();
    approach.extend(route);
    let finish = Some(approach.len() - 1);
    approach.extend(departure);
    d.course = Course {
        ceiling: rim(k, 0.),
        start,
        finish,
        route: approach,
        pickups,
        props: vec![],
    };
    d.camera = Some(Camera {
        eye: point(k, -70., 0., 54.).into(),
        target: point(k, 160., 0., 20.).into(),
    });
    Ok(Doc {
        d,
        grid: Arc::new(grid),
    })
}
fn width_at(k: usize, s: f32) -> f32 {
    width(k, s)
}
