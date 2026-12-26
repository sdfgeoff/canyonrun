use crate::ground::Shore;
// All distances are world metres. Sample by absolute course station so the
// same ledges meet at chunk boundaries in every player's view.
use crate::{
    render::Gfx,
    scene::{rand, rgb},
    sim::*,
};
use glam::*;

pub fn stone(k: usize) -> Vec3 {
    rgb([0xce441e, 0x6495ba, 0x46534b, 0x282238][k])
}

pub fn edge(k: usize, i: i32, side: f32, level: usize) -> Vec3 {
    let s = i as f32 * 12.;
    let key = i + side as i32 * 3124;
    let slab = level / 3;
    let seam = level % 3;
    let layer = slab as i32 * 157;
    let joint = rand(key.div_euclid(3) * 83 + layer);
    let mass = rand(key.div_euclid(6) * 41);
    let strut = rand(key * 7);
    let inset = [0., 3.6, 1.4][seam] * joint;
    let retreat = (slab as f32 * 0.32).powi(2) * (1. + mass * 4.);
    let x = width(k, s) + 0.1 + 1.75 * strut + joint * 2.4 + inset + retreat;
    let crest = rim(k, s) * (0.68 + mass * 0.52) + rand(key.div_euclid(2)) * 9.;
    let y = if level == 0 {
        -3.
    } else {
        let h = [0., 0.14, 0.43, 0.68, 0.84, 1.][slab];
        crest * (h + [0., 0.037, 0.061][seam]) + rand(key + layer) * 1.1
    };
    point(k, s, side * x, y)
}

impl Gfx {
    pub fn cliff(&mut self, k: usize, i: i32, side: f32) {
        let stone = stone(k);
        let key = i + side as i32 * 3124;
        let mut prev = [edge(k, i, side, 0), edge(k, i + 1, side, 0)];
        for l in 1..=15 {
            let next = [edge(k, i, side, l), edge(k, i + 1, side, l)];
            let mut c = stone * (0.69 + 0.35 * rand(l as i32 * 17 + key.div_euclid(6)));
            if k == 1 && l > 13 {
                c = Vec3::splat(0.87)
            }
            self.face([prev[0], prev[1], next[1], next[0]], c, -0.1, 0.);
            prev = next;
        }
        let ridge = |j: i32| {
            let s = j as f32 * 12.;
            point(
                k,
                s,
                side * (width(k, s) + 68.),
                rim(k, s) * 0.55 + rand((j + key - i).div_euclid(7)) * 29.,
            )
        };
        self.face([prev[0], prev[1], ridge(i + 1), ridge(i)], stone, -0.1, 0.);
        // Buttresses split the long walls into overlapping outcrops. Steps
        // are tied to bedding planes, with a narrower crown above the rim.
        if i.rem_euclid(3) == 0 {
            let s = i as f32 * 12.;
            let r = 9. + rand(key) * 13.;
            let height = rim(k, s) * (0.32 + 1.13 * rand(key + 23));
            let mut last = [Vec3::ZERO; 9];
            for (l, (h, w)) in [
                (-0.05, 1.),
                (0.3, 0.98),
                (0.36, 0.84),
                (0.7, 0.79),
                (0.73, 0.7),
                (0.96, 0.67),
                (1., 0.55),
            ]
            .into_iter()
            .enumerate()
            {
                let ring = std::array::from_fn(|j| {
                    let a = (j as f32 / 8. - 0.5) * 3.65;
                    let t = s + r * a.sin() * w * 1.17;
                    let x = width(k, t) + r * (1. - a.cos() * w) + rand(key * 71 + j as i32) * 1.5;
                    point(k, t, side * x, h * height + rand(key * 27 + j as i32) * 2.)
                });
                if l > 0 {
                    for j in 0..8 {
                        self.face(
                            [last[j], last[j + 1], ring[j + 1], ring[j]],
                            stone * (0.7 + 0.29 * rand(key + l as i32)),
                            -0.1,
                            0.,
                        );
                    }
                }
                last = ring;
            }
            for j in 1..7 {
                self.face([last[0], last[j], last[j + 1], last[0]], stone, -0.1, 0.);
            }
        }
    }

    pub fn horizon(&mut self, k: usize, group: i32) {
        // Layered ridges and rock towers beyond the playable rim.
        for side in [-1., 1.] {
            for row in 0..3 {
                let spacing = [54., 98., 161.][row];
                let station = |g: i32| (g as f32 * 96. / spacing).ceil() as i32;
                for i in station(group)..station(group + 1) {
                    let seed = i * 239 + side as i32 * 13 + row as i32 * 877;
                    let t = i as f32 * spacing;
                    let h = (0.53 + rand(seed) * 0.8) * [114., 194., 295.][row];
                    let r = spacing * (0.34 + rand(seed + 1) * 0.41);
                    let p = point(
                        k,
                        t,
                        side * (94. + r * 1.25 + row as f32 * 133. + rand(seed + 2) * 42.),
                        -12.,
                    );
                    let mut prev = [Vec3::ZERO; 14];
                    for (l, (y, w)) in [
                        (0., 1.4),
                        (0.49, 0.88),
                        (0.59, if k == 2 { 0.83 } else { 0.62 }),
                        (0.8, if k == 1 { 0.45 } else { 0.61 }),
                        (0.94, if k == 1 { 0.18 } else { 0.43 }),
                        (
                            1.,
                            if k == 1 {
                                0.06
                            } else if k == 2 {
                                0.23
                            } else {
                                0.39
                            },
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let ring = std::array::from_fn(|j| {
                            let a = j as f32 * std::f32::consts::TAU / 14.;
                            let d = w * r * (0.61 + rand(seed + j as i32) * 0.56);
                            p + vec3(
                                d * a.cos(),
                                h * y * (0.92 + rand(seed + 31 + j as i32) * 0.064),
                                d * a.sin(),
                            )
                        });
                        if l > 0 {
                            let c = if k == 1 && l >= 3 {
                                Vec3::ONE
                            } else {
                                stone(k)
                            };
                            for j in 0..14 {
                                let b = (j + 1) % 14;
                                self.face([prev[j], prev[b], ring[b], ring[j]], c, -0.1, 0.);
                            }
                        }
                        prev = ring;
                    }
                }
            }
        }
    }
}

// Shoreline samples also provide a signed distance to the water shader.
// Offsetting the channel independently of the course leaves alternating bars.
pub fn banks(k: usize, j: i32) -> [Vec3; 2] {
    if crate::vector::active(k, j.div_euclid(2)) {
        return crate::vector::banks(crate::vector::column(j));
    }
    let t = j as f32 * 6.;
    let w = width(k, t);
    let phase = t / 42. + k as f32;
    let half =
        w * ([0.44, 0.55, 0.71, 0.46][k] + 0.091 * (phase * 1.36).sin() + 0.043 * (t / 11.).cos());
    let bend = (w - half - 4.) * (0.69 * phase.sin() + 0.24 * (phase * 2.3).cos());
    [-1., 1.].map(|side| {
        point(
            k,
            t,
            bend + side * (half + rand(j * 71 + side as i32) * 2.),
            0.,
        )
    })
}
impl Gfx {
    pub fn channel(&mut self, k: usize, i: i32, step: i32) {
        for j in i * 2..i * 2 + 2 {
            let a = banks(k, j);
            let b = banks(k, j + 1);
            self.water(k, a, b);
            self.shore(k, j, step);
        }
    }
    pub fn water(&mut self, k: usize, a: [Vec3; 2], b: [Vec3; 2]) {
        let water = rgb([0x034845, 0x04253c, 0x024039, 0xff2704][k]);
        // Q contains the distances to each bank in metres.
        for (pair, index) in [(a, 0), (a, 1), (b, 1), (a, 0), (b, 1), (b, 0)] {
            let span = pair[1].x - pair[0].x;
            self.mesh.extend(pair[index].to_array());
            self.mesh.extend([
                0.,
                1.,
                0.,
                water.x,
                water.y,
                water.z,
                -1.,
                if k == 3 { 2.4 } else { 0. },
                if index == 0 { 0. } else { span },
                if index == 0 { span } else { 0. },
                0.,
            ]);
        }
    }
}

impl Gfx {
    // Fractured ice tongues retreat outwards at the snow line. A shared back
    // wall closes the deep slots between adjacent tilted faces.
    pub fn glacier(&mut self, i: i32, side: f32, near: bool) {
        let s = i as f32 * 12.;
        let key = i * 31 + side as i32 * 753;
        let high = (0.72 + rand(i.div_euclid(5) + side as i32 * 11) * 0.52) * rim(1, s);
        let at = |s: f32, x: f32, y: f32| point(1, s, side * (width(1, s) + x), y);
        let lo = at(s, 23., -2.);
        let hi = at(s + 12., 23., -2.);
        self.face(
            [
                lo,
                hi,
                hi + Vec3::Y * rim(1, s + 12.) * 0.62,
                lo + Vec3::Y * rim(1, s) * 0.62,
            ],
            rgb(0x164667),
            -0.13,
            0.,
        );
        for j in 0..3 {
            let seed = key + j * 199;
            let rear = j == 2;
            let t = s + 6. * j as f32 + rand(seed + 29) * 3.;
            let h = high * (0.38 + 0.68 * rand(seed)) * if rear { 1.51 } else { 1. };
            let d = if rear {
                13.
            } else {
                4.8 + 4.1 * rand(seed + 18)
            };
            let lean = (rand(seed + 1) - 0.53) * h * 0.25;
            let center = at(t, d + if rear { 11. } else { 0.7 }, 0.);
            let tint = rgb(0x4eabdb) * (0.41 + rand(seed + 5) * 0.49);
            let mut last = [Vec3::ZERO; 8];
            for (level, (width, y)) in [
                (1., -0.05),
                (0.91, 0.32),
                (1., 0.56),
                (0.83, 0.88),
                (0.68, 0.96),
                (0.39, 1.),
            ]
            .into_iter()
            .enumerate()
            {
                let ring = std::array::from_fn(|l| {
                    let a = l as f32 * std::f32::consts::FRAC_PI_4 + rand(seed + 2);
                    let offset = (rand(seed + l as i32) * 0.16 - 0.08) * y;
                    let width =
                        width * (0.82 + 0.36 * rand(seed + l as i32 * 239 + level as i32 * 751));
                    center
                        + vec3(
                            side * (d * width * a.cos() + y * y * 6.),
                            h * (y + offset),
                            lean * y + d * width * a.sin(),
                        )
                });
                let c = if level >= 4 { Vec3::splat(0.86) } else { tint };
                if level > 0 {
                    for l in 0..8 {
                        let b = (l + 1) % 8;
                        self.face([last[l], last[b], ring[b], ring[l]], c, -0.13, 0.);
                    }
                }
                last = ring;
            }
            for l in 1..7 {
                self.face(
                    [last[0], last[l], last[l + 1], last[0]],
                    Vec3::ONE,
                    -0.13,
                    0.,
                );
            }
        }
        if !near {
            return;
        }
        for j in 0..4 {
            let seed = key + j * 133;
            let bank = banks(1, 2 * i)[(side > 0.) as usize];
            let radius = 0.51 + rand(seed).powi(2) * 4.61;
            let p = bank
                + vec3(
                    -side * rand(seed + 2) * 22.,
                    0.03 + radius * 0.055,
                    rand(seed + 3) * 11.,
                );
            let v = |x: i32| {
                let angle = (x % 7) as f32 * std::f32::consts::TAU / 7.;
                p + vec3(angle.cos(), 0., angle.sin()) * (0.54 + rand(seed + x % 7) * 0.47) * radius
            };
            for l in 0..7 {
                let a = v(l);
                let b = v(l + 1);
                self.face([a, b, p, p], Vec3::splat(0.82), -0.18, 0.);
                self.face([a, b, b - Vec3::Y, a - Vec3::Y], rgb(0x5198bc), -0.18, 0.);
            }
        }
    }
}
