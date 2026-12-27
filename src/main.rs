mod asset;
mod audio;
mod cage;
mod caldera;
mod editor;
mod effects;
mod erosion;
mod field;
mod flyby;
mod foliage;
mod game;
mod ground;
mod hud;
mod landmarks;
mod landscape;
mod lighting;
mod post;
mod render;
mod scene;
mod shapes;
mod sim;
mod terrain_cache;
mod vector;
mod wreck;
use game::{Action, Game, Page};
use gilrs::{Axis, Button as B, EventType, GamepadId, Gilrs};
use glow::HasContext;
use glutin::{
    config::ConfigTemplateBuilder,
    context::{ContextApi, ContextAttributesBuilder, Version},
    display::GetGlDisplay,
    prelude::*,
    surface::{SurfaceAttributesBuilder, SwapInterval, WindowSurface},
};
use glutin_winit::DisplayBuilder;
use render::Gfx;
use sim::Input;
use std::{collections::HashSet, num::NonZeroU32, time::Instant};
use winit::{
    event::{ElementState, Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    keyboard::{KeyCode::*, PhysicalKey},
    raw_window_handle::HasWindowHandle,
    window::{Fullscreen, Window},
};
const KEYS: [[winit::keyboard::KeyCode; 8]; 4] = [
    [KeyA, KeyD, KeyW, KeyS, ShiftLeft, Space, KeyE, KeyQ],
    [
        ArrowLeft,
        ArrowRight,
        ArrowUp,
        ArrowDown,
        ShiftRight,
        ControlRight,
        Slash,
        Period,
    ],
    [KeyJ, KeyL, KeyI, KeyK, KeyU, KeyO, KeyP, KeyH],
    [
        Numpad4, Numpad6, Numpad8, Numpad5, Numpad7, Numpad0, Numpad9, Numpad1,
    ],
];
fn menu_key(key: winit::keyboard::KeyCode, game: &mut Game) {
    if game.page == Page::Fly {
        if let Some(i) = [KeyR, Backspace, KeyY, Numpad2]
            .iter()
            .position(|&k| k == key)
        {
            game.race.recover(i);
        }
    }
    if key == Escape {
        game.action(0, Action::Back);
        return;
    }
    if key == Enter {
        game.action(0, Action::Ok);
        return;
    }
    for (i, keys) in KEYS.iter().enumerate() {
        if let Some(j) = keys.iter().position(|k| *k == key) {
            let a = match j {
                0 | 2 => Action::Prev,
                1 | 3 => Action::Next,
                5 => Action::Ok,
                7 => Action::Back,
                _ => return,
            };
            game.action(if game.n == 1 { 0 } else { i }, a);
        }
    }
}
struct Pads {
    gil: Option<Gilrs>,
    slots: [Option<GamepadId>; 4],
}
impl Pads {
    fn inputs(&mut self, game: &mut Game, held: &HashSet<winit::keyboard::KeyCode>) -> [Input; 4] {
        let mut inp = KEYS.map(|keys| {
            let b = keys.map(|k| held.contains(&k));
            Input {
                x: b[1] as i32 as f32 - b[0] as i32 as f32,
                y: b[2] as i32 as f32 - b[3] as i32 as f32,
                boost: b[4],
                gun: b[5],
                missile: b[6],
                chaff: b[7],
            }
        });
        let Some(g) = &mut self.gil else { return inp };
        while let Some(e) = g.next_event() {
            if e.event == EventType::Disconnected {
                if self.slots.contains(&Some(e.id)) && game.page == Page::Fly {
                    game.action(0, Action::Back)
                }
                continue;
            }
            if let EventType::ButtonPressed(b, _) = e.event {
                let mut slot = self.slots.iter().position(|s| *s == Some(e.id));
                if slot.is_none() {
                    slot = (0..4).find(|&i| {
                        !(game.page == Page::Hangar && game.ready[i])
                            && self.slots[i].is_none_or(|id| !g.gamepad(id).is_connected())
                    });
                    if let Some(i) = slot {
                        self.slots[i] = Some(e.id)
                    }
                }
                let Some(i) = slot else { continue };
                if b == B::North && game.page == Page::Fly {
                    game.race.recover(i);
                    continue;
                }
                let a = match b {
                    B::DPadLeft | B::DPadUp => Action::Prev,
                    B::DPadRight | B::DPadDown => Action::Next,
                    B::South => Action::Ok,
                    B::East if game.page != Page::Fly => Action::Back,
                    B::Start if matches!(game.page, Page::Fly | Page::Pause) => Action::Back,
                    B::Start => Action::Ok,
                    _ => continue,
                };
                game.action(i, a);
            }
        }
        for (i, id) in self.slots.iter().enumerate() {
            if let Some(id) = id {
                let pad = g.gamepad(*id);
                if !pad.is_connected() {
                    continue;
                }
                let u = &mut inp[i];
                let axis = |a| {
                    let v = pad.value(a);
                    if v.abs() < 0.14 {
                        0.
                    } else {
                        v
                    }
                };
                u.x += axis(Axis::LeftStickX);
                u.y += axis(Axis::LeftStickY);
                u.gun |= pad.is_pressed(B::South);
                u.boost |= pad.is_pressed(B::RightTrigger2) || pad.is_pressed(B::RightTrigger);
                u.missile |= pad.is_pressed(B::West);
                u.chaff |= pad.is_pressed(B::East);
            }
        }
        inp
    }
}
fn nz(n: u32) -> NonZeroU32 {
    NonZeroU32::new(n.max(1)).unwrap()
}
fn capture(g: &mut Gfx, w: i32, h: i32, camera: Option<field::Camera>) {
    std::fs::create_dir_all("captures").unwrap();
    let mut game = Game::new();
    game.clock = 0.3;
    let save = |g: &Gfx, name: &str| {
        let mut bytes = vec![0; (w * h * 4) as usize];
        unsafe {
            g.gl.read_pixels(
                0,
                0,
                w,
                h,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut bytes)),
            );
            assert_eq!(g.gl.get_error(), glow::NO_ERROR)
        }
        let img: Vec<u8> = bytes
            .chunks_exact(w as usize * 4)
            .rev()
            .flatten()
            .copied()
            .collect();
        let mut enc = png::Encoder::new(
            std::fs::File::create(format!("captures/{name}.png")).unwrap(),
            w as u32,
            h as u32,
        );
        enc.set_color(png::ColorType::Rgba);
        enc.write_header().unwrap().write_image_data(&img).unwrap();
    };
    if let Some(c) = camera {
        c.draw(g, w, h);
        save(g, "terrain");
        return;
    }
    if std::env::var_os("CANYON_BEND_TEST").is_some() {
        use glam::*;
        for (name, s, x, y) in [
            ("low", 530., -10., 8.),
            ("lip", 570., 20., 17.),
            ("high", 460., 0., 44.),
            ("beach", 606., -22., 5.),
        ] {
            let mut r = sim::Race::new(0, 1, [0; 4]);
            r.time = 3.;
            r.pilots.truncate(1);
            let a = &mut r.pilots[0];
            a.p = sim::point(0, s, x, y);
            a.speed = sim::CRUISE;
            a.velocity = vec3(sim::tangent(0, s), 0., -1.).normalize() * a.speed;
            a.roll = -0.16;
            g.begin([0, 0, w, h], scene::sky(0));
            g.race(&r, 0);
            g.flush();
            save(g, name);
        }
        game.n = 4;
        game.start();
        game.race.time = 3.;
        for (i, a) in game.race.pilots.iter_mut().enumerate() {
            let s = 530. + i as f32 * 16.;
            a.p = sim::point(0, s, (i as f32 - 1.5) * 10., 18. + 4. * i as f32);
            a.speed = sim::CRUISE;
            a.velocity = vec3(sim::tangent(0, s), 0., -1.).normalize() * a.speed;
        }
        for _ in 0..16 {
            game.draw(g, w, h);
        }
        save(g, "four");
        unsafe {
            g.gl.finish();
            let mut times = Vec::new();
            let q = g.gl.create_query().unwrap();
            for _ in 0..60 {
                g.gl.begin_query(glow::TIME_ELAPSED, q);
                game.draw(g, w, h);
                g.gl.end_query(glow::TIME_ELAPSED);
                times.push(g.gl.get_query_parameter_u32(q, glow::QUERY_RESULT) as f64 / 1e6);
            }
            g.gl.delete_query(q);
            assert_eq!(g.gl.get_error(), glow::NO_ERROR);
            times.sort_by(f64::total_cmp);
            println!(
                "{} {w}x{h} four views median {:.2} ms p95 {:.2} ms",
                g.gl.get_parameter_string(glow::RENDERER),
                times[30],
                times[56]
            );
        }
        return;
    }
    // Project the independent simulation structures over the actual game models.
    for i in 0..4 {
        let cage = asset::cage(i);
        use glam::*;
        let bg = scene::rgb(0x152231);
        let x = i as i32 % 2 * w / 2;
        let y = (1 - i as i32 / 2) * h / 2;
        g.begin([x, y, w / 2, h / 2], bg);
        let center = vec3(0., 0., if i == 3 { -0.25 } else { -0.9 });
        g.model(i, Vec3::ZERO, Quat::IDENTITY, 1.);
        let vp = g.world(center + vec3(0., 26., 0.002), center, bg, 0., 0.386);
        let size = g.size;
        let project = |v| {
            let p = vp.project_point3(v);
            (vec2(p.x, -p.y) + Vec2::ONE) * size * 0.5
        };
        let ink = vec4(0.018, 0.04, 0.072, 1.);
        for (a, b) in cage.links() {
            let a = project(a);
            let b = project(b);
            let d = (b - a).normalize_or_zero().perp();
            for (width, color) in [(3.8, ink), (1.65, vec4(0.13, 0.92, 1., 1.))] {
                for v in shapes::PANEL.iter() {
                    let p = a.lerp(b, v[0]) + d * (v[1] + 0.5) * width;
                    g.hud
                        .extend([p.x, p.y, -1., -1., color.x, color.y, color.z, color.w]);
                }
            }
        }
        for n in &cage.nodes {
            let p = project(*n);
            g.panel(p.x - 5., p.y - 5., 10., 10., ink);
            g.panel(p.x - 3., p.y - 3., 6., 6., vec4(1., 0.8, 0.18, 1.));
        }
        g.text(36., 39., 24., sim::SHIPS[i], Vec4::ONE);
        g.flush();
    }
    save(g, "cages");
    // Repeatable chase-camera samples for landscape comparisons.
    if std::env::var_os("CANYON_VIEWS").is_some() {
        for k in 0..4 {
            let mut race = sim::Race::new(k, 1, [0, 1, 2, 3]);
            race.time = 3.;
            race.pilots.truncate(1);
            for (label, s, x, y, heading) in [
                ("", 74., -17., 34., 0.11),
                (
                    "ruin",
                    530.,
                    0.,
                    43.,
                    (sim::center(k, 720.) - sim::center(k, 530.)) / 190.,
                ),
                ("bend", 570., 10., 24., sim::tangent(k, 570.)),
                ("low", 1365., -4., 10., sim::tangent(k, 1365.)),
                ("skim", 102., sim::width(k, 102.) - 11., 25., 0.05),
            ] {
                let a = &mut race.pilots[0];
                a.p = sim::point(k, s, x, y);
                a.speed = sim::CRUISE;
                a.velocity = glam::vec3(heading, 0., -1.).normalize() * a.speed;
                a.roll = -0.28;
                g.begin([0, 0, w, h], scene::sky(k));
                g.race(&race, 0);
                g.flush();
                save(g, &format!("view{k}{label}"));
            }
        }
        return;
    }
    g.begin([0, 0, w, h], scene::rgb(0x182433));
    g.missile_preview();
    save(g, "missiles");
    for (i, angle) in [90f32, 30., 0.].into_iter().enumerate() {
        let x = w * i as i32 / 3;
        g.begin([x, 0, w * (i as i32 + 1) / 3 - x, h], scene::rgb(0x182433));
        g.nozzle_preview(angle.to_radians());
    }
    save(g, "nozzle");
    let snap = |game: &Game, g: &mut Gfx, name: &str| {
        game.draw(g, w, h);
        save(g, name);
    };
    for (name, bank) in [("level", 0.), ("medium", 0.62), ("hard", 1.)] {
        let mut demo = Game::new();
        demo.start();
        demo.race.approach(0.);
        demo.race.time = 1.;
        let mut inputs = [Input::default(); 4];
        inputs[0].x = bank;
        for _ in 0..46 {
            demo.update(sim::DT, inputs);
        }
        snap(&demo, g, &format!("tips-{name}"));
    }
    for (case, dx) in [("graze", 0.25), ("wall", 0.8)] {
        let mut demo = Game::new();
        demo.start();
        demo.race.approach(0.);
        demo.race.time = 1.;
        let a = &mut demo.race.pilots[0];
        a.p = glam::vec3(48., 35., 0.);
        a.velocity = glam::vec3(dx, 0., -1.).normalize() * sim::CRUISE;
        a.speed = sim::CRUISE;
        let mut age = 0;
        for _ in 0..140 {
            demo.update(sim::DT, [Input::default(); 4]);
            if demo.race.pilots[0].wreck.is_some() {
                if [6, 14, 24, 40, 65].contains(&age) {
                    snap(&demo, g, &format!("{case}-{age}"));
                }
                age += 1;
            }
        }
    }
    for (name, missile) in [("gun", false), ("aircraft", true)] {
        let mut demo = Game::new();
        demo.n = 2;
        demo.start();
        demo.race.approach(0.);
        demo.race.time = 1.;
        demo.race.pilots[1].p = demo.race.pilots[0].p + glam::vec3(0., 0., -95.);

        for a in &mut demo.race.pilots {
            a.velocity = glam::Vec3::NEG_Z * sim::CRUISE;
            a.speed = sim::CRUISE;
        }
        let mut u = [Input::default(); 4];
        u[0].missile = missile;
        u[0].gun = !missile;
        for _ in 0..224 {
            demo.race.step(u);
            u[0].missile = false;
            if let Some(b) = demo.race.bursts.first() {
                u[0].gun = false;
                let age = demo.race.tick - b.tick;
                if [6, 24, 56, 99, 180].contains(&age) {
                    snap(&demo, g, &format!("{name}-{age}"));
                }
            }
        }
    }
    snap(&game, g, "home");
    game.action(0, Action::Ok);
    snap(&game, g, "course");
    game.action(0, Action::Ok);
    snap(&game, g, "ship");
    game.action(0, Action::Ok);
    snap(&game, g, "start");
    for _ in 0..180 {
        game.race.step([Input::default(); 4]);
    }
    snap(&game, g, "dive");
    for _ in 0..180 {
        game.race.step([Input::default(); 4]);
    }
    snap(&game, g, "launch");

    let mut finish = flyby::finish_pass(0);
    snap(&finish, g, "finish");
    for frame in 0..188 {
        finish.update(1. / 60., [Input::default(); 4]);
        if [44, 75, 114, 175].contains(&frame) {
            snap(&finish, g, &format!("exit-{frame}"));
        }
    }
    for n in [1, 2, 4] {
        let mut game = flyby::setup(0, n);
        game.race.time = 40.;
        game.race.pilots[0].end = 39.;
        for _ in 0..123 {
            flyby::advance(&mut game);
        }
        snap(&game, g, &format!("aerial-{n}"));
    }
    let mut pickups = Game::new();
    pickups.start();
    pickups.race.approach(0.);
    let player = pickups.race.pilots[0].p;
    for (i, d) in pickups.race.drops.iter_mut().take(2).enumerate() {
        d.p = player + glam::vec3(if i == 0 { 6. } else { -6. }, 5., -8.);
    }
    snap(&pickups, g, "pickups");
    for _ in 0..110 {
        game.race.step([Input::default(); 4]);
    }
    snap(&game, g, "solo");
    // Controlled pass with a rival in the missile cone and the cannon firing.
    let saved = std::mem::replace(&mut game.race, sim::Race::new(0, 2, game.ships));
    game.race.time = 1.;
    game.race.pilots[1].p = game.race.pilots[0].p + glam::vec3(12., 5., -48.);
    let mut attack = [Input::default(); 4];
    attack[0].gun = true;
    attack[1].boost = true;
    for _ in 0..13 {
        game.update(1. / 60., attack);
    }
    snap(&game, g, "combat");
    game.race = saved;
    for _ in 0..118 {
        game.race.step(
            [Input {
                y: 1.,
                x: 0.28,
                ..Default::default()
            }; 4],
        );
    }
    snap(&game, g, "climb");
    game.page = Page::Help;
    snap(&game, g, "help");
    game.n = 4;
    game.ready = [false; 4];
    game.page = Page::Hangar;
    snap(&game, g, "hangar");
    game.k = 1;
    game.start();
    for _ in 0..445 {
        game.race.step(
            [Input {
                boost: true,
                ..Default::default()
            }; 4],
        );
    }
    snap(&game, g, "split");
    game.action(0, Action::Back);
    snap(&game, g, "pause");
    for n in 2..=3 {
        game.n = n;
        game.k = n;
        game.start();
        for _ in 0..514 {
            game.race.step([Input::default(); 4]);
        }
        snap(&game, g, &format!("race{n}"));
    }
    for (i, p) in game.race.pilots.iter_mut().enumerate() {
        p.end = 54. + i as f32;
    }
    game.update(0.02, [Input::default(); 4]);
    snap(&game, g, "results");
}
#[allow(deprecated)]
fn main() {
    let stress = std::env::args().any(|a| a == "--blast-test");
    let smoke = stress || std::env::args().any(|a| a == "--smoke");
    let flight = std::env::args().any(|a| a == "--flyby");
    let test = std::env::args().any(|s| s == "--capture");
    let solo = smoke && std::env::args().any(|a| a == "--solo");
    let size = if (smoke || test) && std::env::args().any(|a| a == "--1080p") {
        (1920, 1080)
    } else {
        (1280, 720)
    };
    let el = EventLoop::new().unwrap();
    let attrs = Window::default_attributes()
        .with_visible(!(smoke || test || flight))
        .with_title("CanyonRun")
        .with_inner_size(winit::dpi::PhysicalSize::new(size.0, size.1));
    let (win, cfg) = DisplayBuilder::new()
        .with_window_attributes(Some(attrs))
        .build(
            &el,
            ConfigTemplateBuilder::new()
                .with_depth_size(24)
                .with_alpha_size(8),
            |cs| cs.min_by_key(|c| c.num_samples()).unwrap(),
        )
        .unwrap();
    let win = win.unwrap();
    let raw = win.window_handle().unwrap().as_raw();
    let d = cfg.display();
    let sz = win.inner_size();
    let attr = ContextAttributesBuilder::new()
        .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
        .build(Some(raw));
    let surf = unsafe {
        d.create_window_surface(
            &cfg,
            &SurfaceAttributesBuilder::<WindowSurface>::new().build(
                raw,
                nz(sz.width),
                nz(sz.height),
            ),
        )
        .unwrap()
    };
    let ctx = unsafe { d.create_context(&cfg, &attr).unwrap() }
        .make_current(&surf)
        .unwrap();
    let _ = surf.set_swap_interval(&ctx, SwapInterval::Wait(nz(1)));
    let mut g = unsafe {
        Gfx::new(glow::Context::from_loader_function(|s| {
            d.get_proc_address(&std::ffi::CString::new(s).unwrap())
        }))
    };
    let mut args = std::env::args().skip(1);
    let mut camera = None;
    if args.any(|a| a == "--terrain") {
        let path = args.next().unwrap_or_default();
        let field = unsafe { field::Terrain::load(&g.gl, std::path::Path::new(&path), None) }
            .unwrap_or_else(|e| {
                eprintln!("Cannot load terrain {path}: {e}");
                std::process::exit(2)
            });
        camera = Some(field.camera);
        g.field = Some(field);
    } else if vector::bend::active(vector::bend::START as i32) {
        g.field = Some(
            unsafe {
                field::Terrain::load(
                    &g.gl,
                    std::path::Path::new(vector::bend::FILE),
                    Some(vector::bend::MAP.clone()),
                )
            }
            .expect("Redrock terrain"),
        );
    }
    if flight {
        return flyby::record(&mut g, sz.width as i32, sz.height as i32);
    }
    if test {
        return capture(&mut g, sz.width as i32, sz.height as i32, camera);
    }
    let mut game = Game::new();
    let audio = if smoke || camera.is_some() {
        None
    } else {
        audio::Audio::open()
            .map_err(|e| eprintln!("Audio unavailable: {e}"))
            .ok()
    };
    let mut pads = Pads {
        gil: Gilrs::new()
            .map_err(|e| eprintln!("Gamepads unavailable: {e}"))
            .ok(),
        slots: [None; 4],
    };
    let mut held = HashSet::new();
    let mut last = Instant::now();
    let mut frames = 0;
    let mut start = Instant::now();
    if smoke {
        for key in [
            ArrowDown,
            ArrowDown,
            ArrowDown,
            Enter,
            ArrowRight,
            Enter,
            Enter,
            ControlRight,
            KeyO,
            Numpad0,
        ] {
            menu_key(key, &mut game);
        }
        assert_eq!(game.page, Page::Fly);
        assert_eq!(game.n, 4);
        println!(
            "{}x{}, {} views, {}",
            sz.width,
            sz.height,
            if solo { 1 } else { 4 },
            unsafe { g.gl.get_parameter_string(glow::RENDERER) }
        );
        if solo {
            game.n = 1;
            game.start();
        }
        if let Some(k) = flyby::course() {
            game.k = k;
            game.start();
        }
        game.race.approach(0.);
    }
    let mut cursor = glam::Vec2::splat(-1.);
    let mut editing: Option<editor::Editor> = None;
    el.set_control_flow(ControlFlow::Poll);
    el.run(move |event, el| match event {
        Event::AboutToWait => win.request_redraw(),
        Event::WindowEvent { event, .. } => {
            if game.page == Page::Editor {
                if editing.is_none() {
                    held.clear();
                    if let Some(audio) = &audio {
                        audio.idle()
                    }
                    match editor::Editor::new(&g) {
                        Ok(ed) => editing = Some(ed),
                        Err(e) => {
                            eprintln!("Editor: {e}");
                            game.page = Page::Home;
                            return;
                        }
                    }
                }
                let ed = editing.as_mut().unwrap();
                ed.event(&event);
                match event {
                    WindowEvent::CloseRequested => ed.close(),
                    WindowEvent::Resized(s) => surf.resize(&ctx, nz(s.width), nz(s.height)),
                    WindowEvent::Focused(false) => held.clear(),
                    WindowEvent::KeyboardInput { event, .. } => {
                        if let PhysicalKey::Code(key) = event.physical_key {
                            if event.state == ElementState::Released {
                                held.remove(&key);
                            } else {
                                held.insert(key);
                            }
                        }
                    }
                    WindowEvent::RedrawRequested => {
                        let s = win.inner_size();
                        let now = Instant::now();
                        let dt = (now - last).as_secs_f32().min(0.08);
                        last = now;
                        if s.width > 4 && s.height > 4 {
                            ed.render(&mut g, s.width as i32, s.height as i32, dt, &held);
                            surf.swap_buffers(&ctx).unwrap();
                        }
                    }
                    _ => {}
                }
                if ed.exit {
                    let ed = editing.take().unwrap();
                    ed.dispose(&g);
                    held.clear();
                    game.page = Page::Home;
                }
                return;
            }
            match event {
                WindowEvent::CursorMoved { position, .. } => {
                    cursor = glam::vec2(position.x as f32, position.y as f32);
                    let s = win.inner_size();
                    game.pointer(s.width as i32, s.height as i32, cursor, false);
                }
                WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    button,
                    ..
                } if camera.is_none() => {
                    let s = win.inner_size();
                    match button {
                        winit::event::MouseButton::Left => {
                            game.pointer(s.width as i32, s.height as i32, cursor, true)
                        }
                        winit::event::MouseButton::Right if game.page != Page::Home => {
                            game.action(0, Action::Back)
                        }
                        _ => {}
                    }
                }
                WindowEvent::CloseRequested => el.exit(),
                WindowEvent::Focused(false) => {
                    held.clear();
                    if game.page == Page::Fly {
                        game.action(0, Action::Back)
                    }
                }
                WindowEvent::KeyboardInput { event, .. } => {
                    if let PhysicalKey::Code(key) = event.physical_key {
                        if event.state == ElementState::Pressed {
                            if held.insert(key) {
                                if key == F11 {
                                    win.set_fullscreen(if win.fullscreen().is_some() {
                                        None
                                    } else {
                                        Some(Fullscreen::Borderless(None))
                                    })
                                } else if let Some(c) = camera.as_mut() {
                                    match key {
                                        Escape => el.exit(),
                                        KeyR => *c = g.field.as_ref().unwrap().camera,
                                        _ => {}
                                    }
                                } else {
                                    menu_key(key, &mut game)
                                }
                            }
                        } else {
                            held.remove(&key);
                        }
                    }
                }
                WindowEvent::Resized(s) => surf.resize(&ctx, nz(s.width), nz(s.height)),
                WindowEvent::RedrawRequested => {
                    let now = Instant::now();
                    let dt = (now - last).as_secs_f32();
                    last = now;
                    if let Some(c) = camera.as_mut() {
                        let s = win.inner_size();
                        if s.width > 4 && s.height > 4 {
                            if !held.is_empty() {
                                c.fly(&held, dt.min(0.1));
                            }
                            c.draw(&mut g, s.width as i32, s.height as i32);
                            surf.swap_buffers(&ctx).unwrap();
                        }
                        return;
                    }
                    let mut inputs = pads.inputs(&mut game, &held);
                    if smoke {
                        if frames == 5 {
                            start = now
                        }
                        if frames == 125 {
                            unsafe {
                                g.gl.finish();
                                assert_eq!(g.gl.get_error(), glow::NO_ERROR);
                            }
                            println!(
                                "120 frames, no swap: {:.2} ms/frame",
                                start.elapsed().as_secs_f64() * 1000. / 120.
                            );
                            el.exit();
                            return;
                        }
                        for (j, u) in inputs.iter_mut().enumerate() {
                            u.gun = true;
                            u.missile = true;
                            u.boost = j % 2 == 0;
                            u.x = if frames < 25 { 0. } else { 0.6 };
                        }
                        frames += 1;
                    }
                    if game.quit {
                        el.exit();
                        return;
                    }
                    if stress && frames == 6 {
                        let r = &mut game.race;
                        for a in &mut r.pilots {
                            a.hit(100., r.tick, &mut r.bursts);
                        }
                    }
                    game.update(if smoke { 1. / 60. } else { dt }, inputs);
                    if game.page == Page::Fly {
                        if let Some(audio) = &audio {
                            audio.submit(&game, now);
                        }
                    }
                    if game.page != Page::Fly {
                        if let Some(audio) = &audio {
                            audio.idle()
                        }
                    }
                    let s = win.inner_size();
                    if s.width > 4 && s.height > 4 {
                        game.draw(&mut g, s.width as i32, s.height as i32);
                        if !smoke {
                            surf.swap_buffers(&ctx).unwrap()
                        }
                    }
                }
                _ => {}
            }
        }
        _ => {}
    })
    .unwrap()
}
