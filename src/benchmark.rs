// Full-route test. Use the normal game and HUD, driving every pilot by AI.
// Wait once per frame so time includes CPU simulation, submission and GPU work.
use crate::{
    editor::runtime,
    game::{Game, Page},
    render::Gfx,
};
use glow::HasContext;
use std::time::Instant;

pub fn run(g: &mut Gfx, width: i32, height: i32, solo: bool) {
    assert_eq!((width, height), (1920, 1080));
    eprintln!("{width}x{height} {}", unsafe {
        g.gl.get_parameter_string(glow::RENDERER)
    });
    println!("map,views,frame,distance,ms");
    let layouts: &[usize] = if solo {
        &[1]
    } else if std::env::args().any(|a| a == "--all-layouts") {
        &[1, 2, 3, 4]
    } else {
        &[1, 4]
    };
    let selected = crate::flyby::course();
    for (index, path) in runtime::catalog().into_iter().enumerate() {
        if selected.is_some_and(|i| i != index) {
            continue;
        }
        let track = runtime::Track::load(&path).unwrap();
        let name = path.file_stem().unwrap().to_string_lossy();
        for &views in layouts {
            let mut game = Game::playtest(track.clone());
            game.n = views;
            for _ in 0..8 {
                game.draw(g, width, height);
            }
            unsafe {
                g.gl.finish();
            }
            let mut times = Vec::new();
            for frame in 0..10800 {
                let start = Instant::now();
                game.update(1. / 60., Default::default());
                game.draw(g, width, height);
                unsafe {
                    g.gl.finish();
                }
                let ms = start.elapsed().as_secs_f64() * 1000.;
                times.push(ms);
                println!(
                    "{index},{views},{frame},{:.1},{ms:.4}",
                    game.race.pilots[0].distance
                );
                if game.page != Page::Fly {
                    break;
                }
            }
            assert_eq!(game.page, Page::Results);
            assert!(track.load_error.get().is_none());
            unsafe {
                assert_eq!(g.gl.get_error(), glow::NO_ERROR);
            }
            times.sort_by(f64::total_cmp);
            let n = times.len();
            let mean = times.iter().sum::<f64>() / n as f64;
            let slow = times.iter().filter(|&&t| t > 1000. / 30.).count();
            eprintln!(
                "{name} {views} views {n} frames {:.1} fps, mean {mean:.2}, p95 {:.2}, p99 {:.2} ms, {slow} above 33.33 ms",
                1000./mean,times[n*95/100],times[n*99/100]
            );
        }
    }
}
