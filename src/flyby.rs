// Deterministic steering for a view of each course. No time, camera or
// simulation overrides in the game itself. stdout is reserved for RGBA.
use crate::{game::Game, render::Gfx, sim::*};
use glam::*;
use glow::HasContext;
use std::io::Write;

pub fn course() -> Option<usize> {
    std::env::var("CANYON_COURSE").ok().map(|s| {
        s.parse()
            .ok()
            .filter(|&k| k < crate::editor::runtime::catalog().len())
            .expect("CANYON_COURSE must be a valid catalog index")
    })
}

pub fn setup(k: usize, n: usize) -> Game {
    let mut game = Game::new();
    game.n = n;
    game.k = k;
    game.ships = [0, 2, 1, 3];
    game.ships.rotate_left(k % 4);
    game.start();
    game.race.approach(0.);
    game.race.time = 1.;
    for (i, a) in game.race.pilots.iter_mut().enumerate() {
        a.trail.clear();
        a.distance = 64. * i as f32;
        a.p = game.race.track.at(a.distance).0.with_y(33.) + Vec3::X * [26., -10., 5., -16.][i];
        a.velocity = Vec3::NEG_Z * FLEET[a.ship].stats.cruise;
        a.speed = FLEET[a.ship].stats.cruise;
    }
    game
}
pub fn advance(game: &mut Game) {
    let mut inputs = [Input::default(); 4];
    for (i, (a, b)) in game.race.pilots.iter().zip(&mut inputs).enumerate() {
        let phase = game.race.time * 1.38 + i as f32 * 2.4;
        let angle =
            (game.race.track.at(a.distance + 147.).0.x + phase.cos() * 13. - a.p.x).atan2(147.);
        b.x = (angle - a.velocity.x.atan2(-a.velocity.z)) * 6.8 + a.roll * 0.32;
        b.y = (39. + 3. * phase.sin() - a.p.y) * 0.08;
    }
    game.update(1. / 60., inputs);
}
pub fn finish_pass(k: usize) -> Game {
    let mut game = Game::new();
    game.k = k;
    game.start();
    game.race.time = 40.5;
    let s = game.race.track.length - 155.;
    for (i, a) in game.race.pilots.iter_mut().enumerate() {
        let t = s - 55. * i as f32;
        a.trail.clear();
        a.distance = t;
        let (p, dir) = game.race.track.at(t);
        a.p = p.with_y(30.) + dir.cross(Vec3::Y) * i as f32 * 7.;
        a.speed = FLEET[a.ship].stats.cruise;
        a.velocity = dir * a.speed;
        a.roll = 0.;
    }
    game
}
pub fn record(g: &mut Gfx, w: i32, h: i32) {
    let split = std::env::var_os("CANYON_SPLIT").is_some();
    let mut game = setup(course().unwrap_or(0), if split { 4 } else { 2 });
    let bookends = std::env::var_os("CANYON_BOOKENDS").is_some();
    if bookends {
        game.n = 1;
        game.start();
    }
    let mut buf = vec![0; (w * h * 4) as usize];
    let mut out = std::io::stdout().lock();
    for frame in 0..450 {
        if bookends {
            if frame == 241 {
                game = finish_pass(game.k);
            }
            game.update(1. / 60., [Input::default(); 4]);
        } else {
            advance(&mut game);
        }
        if split || bookends {
            game.draw(g, w, h);
        } else {
            g.begin([0, 0, w, h], game.race.track.environment.fog.into());
            g.race(&game.race, 0);
            g.flush();
        }
        unsafe {
            g.gl.read_pixels(
                0,
                0,
                w,
                h,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut buf)),
            );
            assert_eq!(g.gl.get_error(), glow::NO_ERROR);
        }
        out.write_all(&buf).unwrap();
    }
}

#[test]
fn flight_checks_cover_two_kilometres_without_respawn() {
    for k in 0..crate::editor::runtime::catalog().len() {
        for n in [2, 4] {
            let mut game = setup(k, n);
            for _ in 0..480 {
                advance(&mut game);
                for a in &game.race.pilots {
                    assert!(a.wreck.is_none(), "course {k} at {:?}", a.p);
                }
            }
            assert!(game.race.pilots[0].progress() > 2000.);
        }
    }
}
