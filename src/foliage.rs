use crate::scene::rand;
use glam::*;

pub const SIZE: i32 = 512;
pub fn atlas() -> Vec<u8> {
    let mut pixels = vec![0; (SIZE * SIZE * 12) as usize];
    let mut leaf = |p: Vec2, w: f32, h: f32, angle: f32, light: f32| {
        let axis = Vec2::from_angle(angle);
        let r = w.max(h).ceil() as i32;
        for y in (p.y as i32 - r).max(0)..=(p.y as i32 + r).min(SIZE - 1) {
            for x in (p.x as i32 - r).max(0)..=(p.x as i32 + r).min(3 * SIZE - 1) {
                let delta = vec2(x as f32, y as f32) - p;
                let u = delta.dot(axis) / w;
                let v = delta.perp_dot(axis) / h;
                if u * u + v.abs() > 1. {
                    continue;
                }
                let start = ((y * 3 * SIZE + x) * 4) as usize;
                let shade = light * (if v > 0. { 1. } else { 0.71 }) * (1. - u.abs() * 0.24);
                pixels[start..start + 4].copy_from_slice(&[
                    (shade * 246.) as u8,
                    (shade * 202.) as u8,
                    (shade * 133.) as u8,
                    255,
                ]);
            }
        }
    };
    // Successively smaller sprays with leaves above their own occluded core.
    for i in 0..126 {
        let seed = i * 2089;
        let angle = rand(seed) * std::f32::consts::TAU;
        let d = rand(seed + 1).sqrt();
        let center = vec2(258., 244.) + Vec2::from_angle(angle) * d * vec2(177., 172.);
        let r = 27. + rand(seed + 2) * 45.;
        let light = (0.37 + rand(seed + 3) * 0.84) * (0.6 + center.y / 515.);
        for j in 0..89 {
            let key = seed + 8 * j + 5;
            let a = rand(key) * std::f32::consts::TAU;
            let dist = rand(key + 1).sqrt();
            let p = center + Vec2::from_angle(a) * dist * r;
            let h = light * (0.3 + rand(key + 3) * 0.7 + (p.y - center.y) / r * 0.29);
            leaf(
                p,
                5. + rand(key + 4) * 11.,
                2. + rand(key + 5) * 5.,
                a + rand(key + 6) - 0.5,
                h,
            );
        }
    }
    for i in 0..18 {
        let seed = i * 7919;
        let x = 539. + rand(seed) * 459.;
        let end = rand(seed + 1) * 350. + 6.;
        for j in 0..105 {
            let t = j as f32 / 104.;
            let p = vec2(x + 10. * (t * 9. + i as f32).sin(), 512. - t * (512. - end));
            leaf(p, 5., 1.6, 1.57, 0.34);
            let key = seed + j * 41;
            if rand(key) > 0.24 {
                let sign = if j % 2 == 0 { 1. } else { -1. };
                leaf(
                    p + vec2(sign * 6., -4.),
                    7. + rand(key + 3) * 12.,
                    5.,
                    -sign * rand(key + 1),
                    0.29 + rand(key + 2) * 0.78,
                );
            }
        }
    }
    // Third cell: narrow, staggered leaflets feather the palm outline.
    for j in 0..48 {
        let x = 1034. + j as f32 * 10.;
        for side in [-1., 1.] {
            let key = j * 183 + side as i32;
            let length = 158. + rand(key) * 78.;
            let sweep = 19. + rand(key + 1) * 32.;
            let end = vec2(sweep, side * length);
            leaf(
                vec2(x, 256.) + end * 0.49,
                end.length() * 0.518,
                7. + rand(key + 3) * 6.,
                end.to_angle(),
                0.47 + rand(key + 4) * 0.84,
            );
        }
    }
    leaf(vec2(1280., 256.), 256., 17., 0., 1.);
    pixels
}
