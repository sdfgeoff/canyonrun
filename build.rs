// Bake a signed Euclidean distance atlas once, independent of window size.
use std::{env, fs, path::PathBuf};
const CELL: usize = 128;
const SAMPLE: usize = 4;
const RANGE: i32 = 6;

fn main() {
    println!("cargo:rerun-if-changed=assets/ui.ttf");
    let face =
        fontdue::Font::from_bytes(include_bytes!("assets/ui.ttf") as &[u8], Default::default())
            .unwrap();
    let mut atlas = vec![0u8; CELL * CELL * 16 * 8];
    let mut widths = [0f32; 128];
    for code in 33u8..=126 {
        let (m, bits) = face.rasterize(code as char, 96. * SAMPLE as f32);
        let left = 10 * SAMPLE as i32 + m.xmin;
        let top = 98 * SAMPLE as i32 - m.ymin - m.height as i32;
        let extent = (CELL * SAMPLE) as i32;
        assert!(
            left > 1
                && top > 1
                && (left + m.width as i32) < extent - 1
                && (top + m.height as i32) < extent - 1,
            "glyph {code} clipped"
        );
        let coverage = |x: i32, y: i32| {
            let (u, v) = ((x - left) as usize, (y - top) as usize);
            if u < m.width && v < m.height {
                bits[v * m.width + u] as f32 / 255.
            } else {
                0.
            }
        };
        let mut dist = vec![(RANGE * RANGE) as f32; CELL * CELL];
        // Locate subpixel crossings of the half-coverage contour. Only
        // texels within the stored range of each edge need updating.
        for y in top - 1..(top + m.height as i32) {
            for x in left - 1..(left + m.width as i32) {
                let a = coverage(x, y);
                for (dx, dy) in [(1, 0), (0, 1)] {
                    let b = coverage(x + dx, y + dy);
                    if (a < 0.5) == (b < 0.5) {
                        continue;
                    }
                    let t = (0.5 - a) / (b - a);
                    let edge =
                        |u: i32, d: i32| (u as f32 + 0.5 + t * d as f32) / SAMPLE as f32 - 0.5;
                    let (ex, ey) = (edge(x, dx), edge(y, dy));
                    let span = |v: f32| {
                        (v as i32 - RANGE).max(0)..=(v as i32 + RANGE).min(CELL as i32 - 1)
                    };
                    for j in span(ey) {
                        for i in span(ex) {
                            let d = &mut dist[j as usize * CELL + i as usize];
                            *d = d.min((ex - i as f32).powi(2) + (ey - j as f32).powi(2));
                        }
                    }
                }
            }
        }
        for (idx, d) in dist.into_iter().enumerate() {
            let (x, y) = (idx % CELL, idx / CELL);
            let mid = |p: usize| (p * SAMPLE + SAMPLE / 2) as i32;
            // The atlas texel centre lies between four supersamples.
            let (a, b) = (mid(x), mid(y));
            let inside =
                coverage(a, b) + coverage(a - 1, b) + coverage(a, b - 1) + coverage(a - 1, b - 1)
                    >= 2.;
            let u = code as usize % 16 * CELL + x;
            let v = code as usize / 16 * CELL + y;
            atlas[v * CELL * 16 + u] = (127.5
                + if inside { 1. } else { -1. } * d.sqrt() * 127.5 / RANGE as f32)
                .round() as u8;
        }
    }
    for c in 32u8..=126 {
        widths[c as usize] = face.metrics(c as char, 48.).advance_width;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("ui.sdf"), atlas).unwrap();
    fs::write(out.join("widths.rs"), format!("{widths:?}")).unwrap();
}
