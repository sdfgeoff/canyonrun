use crate::editor::runtime::{self, Track};
use crate::shapes as art;
use crate::{render::*, scene::*, sim::*};
use glam::*;
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Page {
    Home,
    Course,
    Hangar,
    Fly,
    Pause,
    Results,
    Help,
    Editor,
}
use Page::*;
#[derive(Clone, Copy)]
pub enum Action {
    Prev,
    Next,
    Ok,
    Back,
}
use Action::*;
#[derive(Clone, Copy)]
struct Aerial {
    target: usize,
    since: f32,
}
pub struct Game {
    levels: Vec<std::path::PathBuf>,
    load_error: Option<String>,
    aerial: [Option<Aerial>; 4],
    pub page: Page,
    pub n: usize,
    pub k: usize,
    pub ships: [usize; 4],
    pub ready: [bool; 4],
    pub clock: f32,
    pub race: Race,
    pub quit: bool,
    choice: usize,
    pub acc: f32,
}
fn viewport(i: usize, n: usize, w: i32, h: i32) -> Rect {
    let split = n > 1 && !(n == 3 && i == 2);
    let x = if split && i % 2 == 1 { w / 2 } else { 0 };
    let y = if n > 2 && i < 2 { h / 2 } else { 0 };
    [
        x,
        y,
        if split && i.is_multiple_of(2) {
            w / 2
        } else {
            w - x
        },
        if n > 2 && i > 1 { h / 2 } else { h - y },
    ]
}
const INK: Vec4 = vec4(0.023, 0.054, 0.096, 0.91);
const DIM: Vec4 = vec4(0.65, 0.78, 0.85, 1.);
const ICE: Vec4 = vec4(0.24, 0.94, 1., 1.);
const GOLD: Vec4 = vec4(1., 0.69, 0.21, 1.);
const WHITE: Vec4 = Vec4::ONE;
fn cycle(i: usize, a: Action, n: usize) -> usize {
    (i + match a {
        Next => 1,
        Prev => n - 1,
        _ => 0,
    }) % n
}
impl Game {
    pub fn new() -> Self {
        let (index, track) = runtime::catalog()
            .iter()
            .enumerate()
            .find_map(|(i, p)| Track::load(p).ok().map(|track| (i, track)))
            .expect("No readable race level in art/terrain");
        let mut game = Self::with_race(Race::on(track, 1, std::array::from_fn(|i| i % FIGHTERS)));
        game.k = index;
        game
    }
    pub fn playtest(track: std::sync::Arc<Track>) -> Self {
        let mut game = Self::with_race(Race::on(track, 0, std::array::from_fn(|i| i % FIGHTERS)));
        game.page = Fly;
        game.race.approach(-3.);
        game
    }
    fn with_race(race: Race) -> Self {
        Self {
            levels: runtime::catalog(),
            load_error: None,
            aerial: [None; 4],
            page: Home,
            n: 1,
            k: 0,
            ships: std::array::from_fn(|i| i % FIGHTERS),
            ready: [false; 4],
            clock: 0.,
            race,
            quit: false,
            choice: 0,
            acc: 0.,
        }
    }
    pub fn start(&mut self) {
        if !matches!(self.page, Hangar | Pause | Results) && !self.load_course() {
            return;
        }
        self.race = Race::on(self.race.track.clone(), self.n, self.ships);
        self.aerial = [None; 4];
        self.race.approach(-3.);
        self.acc = 0.;
        self.page = Fly;
    }
    fn load_course(&mut self) -> bool {
        match Track::load(&self.levels[self.k]) {
            Result::Ok(track) => {
                self.race = Race::on(track, self.n, self.ships);
                self.load_error = None;
                true
            }
            Err(e) => {
                self.load_error = Some(e);
                false
            }
        }
    }
    pub fn action(&mut self, i: usize, a: Action) {
        match self.page {
            Home => {
                self.choice = cycle(self.choice, a, 7);
                match a {
                    Back => self.quit = true,
                    Ok => match self.choice {
                        4 => self.page = Help,
                        5 => self.page = Editor,
                        6 => self.quit = true,
                        c => {
                            self.n = c + 1;
                            self.levels = runtime::catalog();
                            self.k = self.k.min(self.levels.len() - 1);
                            self.load_course();
                            self.page = Course
                        }
                    },
                    _ => {}
                }
            }
            Editor => {}
            Help => {
                if matches!(a, Back | Ok) {
                    self.page = Home
                }
            }
            Course => {
                if matches!(a, Prev | Next) {
                    self.k = cycle(self.k, a, self.levels.len());
                    self.load_course();
                }
                match a {
                    Back => self.page = Home,
                    Ok => {
                        if self.load_error.is_some() || self.race.track.load_error.get().is_some() {
                            return;
                        }
                        self.page = Hangar;
                        self.ready = [false; 4];
                    }
                    _ => {}
                }
            }
            Hangar => {
                if i >= self.n {
                    return;
                }
                match a {
                    Back => {
                        if self.ready[i] {
                            self.ready[i] = false
                        } else {
                            self.page = Course
                        }
                    }
                    Ok => {
                        self.ready[i] = !self.ready[i];
                        if self.ready[..self.n].iter().all(|x| *x) {
                            self.start()
                        }
                    }
                    _ => {
                        if !self.ready[i] {
                            self.ships[i] = cycle(self.ships[i], a, FIGHTERS)
                        }
                    }
                }
            }
            Fly => {
                if matches!(a, Back) {
                    self.choice = 0;
                    self.page = Pause
                }
            }
            Pause => {
                self.choice = cycle(self.choice, a, 3);
                match a {
                    Back => self.page = Fly,
                    Ok => match self.choice {
                        0 => self.page = Fly,
                        1 => self.start(),
                        _ => {
                            self.page = Home;
                            self.choice = self.n - 1
                        }
                    },
                    _ => {}
                }
            }
            Results => match a {
                Ok if self.choice == 0 => self.start(),
                Back | Ok => {
                    self.page = Home;
                    self.choice = self.n - 1
                }
                Prev | Next => self.choice = cycle(self.choice, a, 2),
            },
        }
    }
    pub fn listener(&self, i: usize) -> (usize, Vec3) {
        if let Some(s) = self.aerial[i] {
            (
                s.target,
                aerial_heading(i, self.race.time - s.since).cross(Vec3::Y),
            )
        } else {
            let p = &self.race.pilots[i];
            (i, p.velocity.cross(Vec3::Y).normalize_or(Vec3::X))
        }
    }
    fn direct_cameras(&mut self) {
        let r = &self.race;
        for (i, shot) in self.aerial[..self.n].iter_mut().enumerate() {
            let end = r.pilots[i].end;
            if end == 0. || r.time - end < FLYAWAY {
                continue;
            }
            // Hold through overtakes. Cut early if our subject crosses the line.
            if shot.is_some_and(|s| r.pilots[s.target].end == 0. && r.time - s.since < 4.) {
                continue;
            }
            let running = |&j: &usize| r.pilots[j].end == 0.;
            let next = (0..r.pilots.len()).filter(running).min_by_key(|&j| {
                if let Some(s) = shot {
                    (j + r.pilots.len() - s.target - 1) % r.pilots.len()
                } else {
                    r.rank(j)
                }
            });
            // With nobody left on course, follow the last departure.
            let target =
                next.unwrap_or_else(|| (0..r.pilots.len()).max_by_key(|&j| r.rank(j)).unwrap());
            if shot.is_none_or(|s| s.target != target) {
                *shot = Some(Aerial {
                    target,
                    since: r.time,
                });
            }
        }
    }
    pub fn update(&mut self, dt: f32, inputs: [Input; 4]) {
        self.clock += dt;
        if self.page == Fly {
            self.acc += dt.min(0.2);
            self.race.frame_start = self.race.tick;
            if self.acc >= DT {
                self.race.begin_frame();
            } else {
                self.race.gun_events.clear();
            }
            while self.acc >= DT {
                self.race.step(inputs);
                self.direct_cameras();
                self.acc -= DT;
                if self.race.done() {
                    self.choice = 0;
                    self.page = Results;
                    break;
                }
            }
        }
    }
    pub fn draw(&self, g: &mut Gfx, w: i32, h: i32) {
        let fog = self.race.track.environment.fog.into();
        let t = self.clock;
        if matches!(self.page, Hangar | Fly | Pause | Results) {
            for i in 0..self.n {
                let rect = viewport(i, self.n, w, h);
                g.begin(rect, fog);
                let Vec2 { x: sw, y: sh } = g.size;
                if self.page == Hangar {
                    let model = self.ships[i];
                    let c = rgb(0x405975);
                    g.begin(rect, c * 0.7);
                    let q = Quat::from_rotation_y(2.4 + t * 0.39);
                    g.model(model, Vec3::ZERO, q, 1.);
                    g.stamp(&art::SELECT, Vec3::ZERO, Mat3::IDENTITY, 1.);
                    g.lamps.push((vec3(2., 4., 4.), vec3(5., 6., 8.), 12.));
                    g.world(
                        vec3(0., 8., 10.) * 1.09 * (1.5 / (sw / sh)).max(1.),
                        Vec3::ZERO,
                        c,
                        t,
                        0.91,
                    );
                    g.panel(0., 0., sw, 86., INK);
                    g.text(
                        28.,
                        17.,
                        15.,
                        &format!("P{}   /   SELECT FIGHTER", i + 1),
                        ICE,
                    );
                    g.text(
                        28.,
                        43.,
                        25.,
                        &format!(
                            "{}    /    0{} ",
                            FLEET[model].name.to_uppercase(),
                            model + 1
                        ),
                        WHITE,
                    );
                    navigation(
                        g,
                        if self.ready[i] { "Unready" } else { "Ready" },
                        self.ready[i],
                    );
                    let stats = FLEET[model].stats;
                    g.panel(0., sh - 88., sw, 88., INK);
                    let width = sw.min(1120.);
                    for (j, (label, value, unit)) in [
                        ("CRUISE", stats.cruise * 3.6, "km/h"),
                        ("AFTERBURNER", stats.burner * 3.6, "km/h"),
                        ("TURN", stats.turn, "deg/s"),
                        ("CLIMB", stats.climb, "m/s"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let x = (sw - width) * 0.5 + width * j as f32 / 4. + 28.;
                        g.text(x, sh - 73., 15., label, ICE);
                        let number = format!("{value:.0}");
                        g.text(x, sh - 47., 27., &number, WHITE);
                        g.text(
                            x + g.text_width(27., &number) + 9.,
                            sh - 39.,
                            16.,
                            unit,
                            DIM,
                        );
                    }
                } else {
                    let r = &self.race;
                    if let Some(shot) = self.aerial[i] {
                        g.race_view(r, i, shot.target, Some(r.time - shot.since));
                    } else {
                        let camera = g.race(r, i);
                        g.flight_hud(r, i, camera);
                    }
                }
                g.panel(0., 0., sw, 2., INK);
                g.panel(0., 0., 2., sh, INK);
                g.flush();
            }
            if self.page == Pause || self.page == Results {
                g.rect = [0, 0, w, h];
                g.size = vec2(w as f32, h as f32) / (h as f32 / 540.);
                unsafe {
                    use glow::HasContext;
                    g.gl.viewport(0, 0, w, h);
                    g.gl.scissor(0, 0, w, h)
                }
                g.panel(0., 0., g.size.x, 540., INK);
                if self.page == Pause {
                    g.center(95., 38., "PAUSED", WHITE);
                    for (j, s) in ["Resume", "Restart", "Main menu"].iter().enumerate() {
                        g.center(
                            204. + j as f32 * 54.,
                            23.,
                            s,
                            if j == self.choice { ICE } else { DIM },
                        )
                    }
                } else {
                    g.center(60., 36., "RACE RESULTS", WHITE);
                    let mut order: Vec<_> = (0..self.race.pilots.len()).collect();
                    order.sort_by_key(|&i| self.race.rank(i));
                    for (j, i) in order.into_iter().enumerate() {
                        let a = &self.race.pilots[i];
                        let time = if a.end > 0. {
                            format!("{:.2}s", a.end)
                        } else {
                            "DNF".into()
                        };
                        g.center(
                            148. + j as f32 * 55.,
                            20.,
                            &format!(
                                "{}    {}{}    /    {}    /    {}",
                                j + 1,
                                if i < self.n { "P" } else { "CPU " },
                                i + 1,
                                FLEET[a.ship].name,
                                time
                            ),
                            if j == 0 { ICE } else { WHITE },
                        )
                    }
                    for (j, label) in ["Rematch", "Main menu"].iter().enumerate() {
                        g.center(
                            398. + j as f32 * 43.,
                            21.,
                            label,
                            if self.choice == j { ICE } else { DIM },
                        );
                    }
                }
                g.flush();
            }
            return;
        }
        g.begin([0, 0, w, h], fog);
        let sw = g.size.x;
        let sh = g.size.y;
        let track = &self.race.track;
        let s = if self.page == Course {
            (105. + t * 19.) % track.length.min(2800.)
        } else {
            65f32.min(track.length)
        };
        let (mut eye, forward) = track.at(s);
        eye.y += if self.page == Course { 5. } else { -5. };
        let dir = (forward - Vec3::Y * 0.12).normalize_or(Vec3::NEG_Z);
        track.draw(g, eye, eye + dir, t);
        if self.page != Course {
            let q = Quat::from_rotation_y(-dir.x.atan2(-dir.z));
            let p = eye + q * vec3(4.6, -1.15, -11.);
            g.model(
                0,
                p,
                q * Quat::from_rotation_y(2.26 + 0.12 * t.sin())
                    * Quat::from_rotation_x(-0.57)
                    * Quat::from_rotation_z(0.28),
                1.,
            );
            g.lamps.push((p + Vec3::Y * 3., vec3(5., 5., 6.), 9.));
        }
        g.world(eye, eye + dir, fog, t, 1.0);
        if self.page == Course {
            g.panel(0., 0., sw, 84., INK);
            g.text(40., 32., 19., "02    /    SELECT COURSE", ICE);
            navigation(g, "Select", false);
            g.panel(0., sh - 132., sw, 132., INK);
            g.text(
                40.,
                sh - 106.,
                15.,
                &format!(
                    "{:02}   /   {:02}      +      {:.1} KM",
                    self.k + 1,
                    self.levels.len(),
                    track.length / 1000.
                ),
                GOLD,
            );
            if let Some(err) = self.load_error.as_ref().or_else(|| track.load_error.get()) {
                g.text(40., sh - 72., 13., err, GOLD)
            } else {
                g.text(
                    40.,
                    sh - 72.,
                    34.,
                    &self.levels[self.k]
                        .file_stem()
                        .unwrap()
                        .to_string_lossy()
                        .to_uppercase(),
                    WHITE,
                )
            }
        } else if self.page == Help {
            g.panel(0., 0., sw, sh, INK);
            g.center(43., 34., "CONTROLS", WHITE);
            g.panel(30., 34., 101., 40., ICE);
            g.text(56., 46., 15., "Back", INK);
            g.text(
                48.,
                106.,
                15.,
                "Bank to turn. Climb or dive to clear obstacles. Thrust is automatic.",
                DIM,
            );
            let rows = [
                ["PILOT", "STEER", "BOOST", "GUN", "MISSILE", "CHAFF"],
                ["P1", "WASD", "L Shift", "Space", "E", "Q"],
                ["P2", "Arrows", "R Shift", "R Ctrl", "/", "."],
                ["P3", "IJKL", "U", "O", "P", "H"],
                ["P4", "Num 8456", "Num 7", "Num 0", "Num 9", "Num 1"],
                ["PAD", "Left stick", "RT", "A", "X", "B"],
            ];
            for (j, row) in rows.iter().enumerate() {
                for (x, s) in [48., 170., 355., 490., 626., 785.].into_iter().zip(row) {
                    g.text(
                        x,
                        160. + j as f32 * 39.,
                        14.,
                        s,
                        if j == 0 { ICE } else { WHITE },
                    );
                }
            }
            g.text(
                48.,
                410.,
                15.,
                "ESC / START    Pause       +       F11    Fullscreen",
                DIM,
            );
            g.text(
                48.,
                450.,
                15.,
                "Orange refills ammo. Green repairs hull. Release boost to recharge.",
                WHITE,
            );
            g.center(sh-47.,14.,"Menu     Steer / D-pad to move     Gun / A to select or ready     Chaff / B to go back",GOLD);
            g.center(
                sh - 24.,
                13.,
                "Enter selects or readies P1     /     Esc goes back",
                WHITE,
            )
        } else {
            g.panel(0., 0., 416., sh, INK);
            g.panel(42., 46., 46., 5., GOLD);
            g.text(42., 70., 40., "CANYON", WHITE);
            g.text(42., 119., 40., "RUN", ICE);
            g.text(42., 177., 12., "COMBAT RACING    /    LOCAL", DIM);
            for (j, s) in [
                "Solo  +  3 rivals",
                "2 players",
                "3 players",
                "4 players",
                "Controls",
                "Map editor",
                "Quit",
            ]
            .iter()
            .enumerate()
            {
                let y = 219. + j as f32 * 43.;
                if self.choice == j {
                    g.panel(38., y, 335., 38., ICE)
                }
                g.text(
                    52.,
                    y + 11.,
                    16.,
                    s,
                    if self.choice == j { INK } else { WHITE },
                )
            }
        }
        g.flush();
    }
}
fn nav(size: Vec2) -> [(Vec2, f32, &'static str, Action); 4] {
    let x = size.x;
    [
        (vec2(x - 428., 23.), 88., "Back", Action::Back),
        (vec2(x - 330., 23.), 65., "<", Action::Prev),
        (vec2(x - 255., 23.), 65., ">", Action::Next),
        (vec2(x - 180., 23.), 155., "Select", Action::Ok),
    ]
}
fn navigation(g: &mut Gfx, confirm: &str, ready: bool) {
    for (p, w, label, a) in nav(g.size) {
        let select = matches!(a, Action::Ok);
        let name = if select { confirm } else { label };
        g.panel(
            p.x,
            p.y,
            w,
            39.,
            if select {
                if ready {
                    GOLD
                } else {
                    ICE
                }
            } else {
                vec4(0.09, 0.17, 0.23, 1.)
            },
        );
        g.text(
            p.x + (w - g.text_width(15., name)) * 0.5,
            p.y + 12.,
            15.,
            name,
            if select { INK } else { WHITE },
        );
    }
}
impl Game {
    pub fn pointer(&mut self, w: i32, h: i32, pos: Vec2, click: bool) {
        if w <= 0 || h <= 0 || matches!(self.page, Fly | Editor) {
            return;
        }
        let hit = |p: Vec2, x: f32, y: f32, w: f32, h: f32| {
            p.x >= x && p.x < x + w && p.y >= y && p.y < y + h
        };
        let scale = (w as f32 / 950.).min(h as f32 / 540.);
        let p = pos / scale;
        match self.page {
            Home => {
                for j in 0..7 {
                    if hit(p, 38., 219. + j as f32 * 43., 335., 38.) {
                        self.choice = j;
                        if click {
                            self.action(0, Action::Ok)
                        }
                        return;
                    }
                }
            }
            Pause | Results => {
                let p = pos * (540. / h as f32);
                let (n, y, step) = if self.page == Pause {
                    (3, 204., 54.)
                } else {
                    (2, 398., 43.)
                };
                for j in 0..n {
                    if hit(
                        p,
                        (w as f32 * 270. / h as f32) - 130.,
                        y + step * j as f32 - 9.,
                        260.,
                        40.,
                    ) {
                        self.choice = j;
                        if click {
                            self.action(0, Action::Ok)
                        }
                        return;
                    }
                }
            }
            Help if click && hit(p, 30., 34., 101., 40.) => self.action(0, Action::Back),
            Hangar | Course if click => {
                let n = if self.page == Hangar { self.n } else { 1 };
                for i in 0..n {
                    let [x, y, rw, rh] = viewport(i, n, w, h);
                    let scale = (rw as f32 / 950.).min(rh as f32 / 540.);
                    let local = (pos - vec2(x as f32, (h - y - rh) as f32)) / scale;
                    for (at, width, _, a) in nav(vec2(rw as f32, rh as f32) / scale) {
                        if hit(local, at.x, at.y, width, 39.) {
                            self.action(i, a);
                            return;
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pointer_follows_each_player_at_odd_sizes() {
        let (w, h) = (1281, 721);
        let scale = (w as f32 / 950.).min(h as f32 / 540.);
        for n in 1..=4 {
            let mut game = Game::new();
            game.pointer(w, h, vec2(120., 235. + (n - 1) as f32 * 43.) * scale, true);
            assert_eq!(game.n, n);
            assert_eq!(game.page, Course);
            game.pointer(w, h, vec2(w as f32 - 220. * scale, 40. * scale), true);
            assert_eq!(game.k, 1);
            game.pointer(w, h, vec2(w as f32 - 80. * scale, 40. * scale), true);
            assert_eq!(game.page, Hangar);
            for i in 0..n {
                let [x, y, rw, rh] = viewport(i, n, w, h);
                let s = (rw as f32 / 950.).min(rh as f32 / 540.);
                let button =
                    |offset: f32| vec2((x + rw) as f32 - offset * s, (h - y - rh) as f32 + 40. * s);
                let before = game.ships[i];
                game.pointer(w, h, button(219.), true);
                assert_eq!(game.ships[i], (before + 1) % FIGHTERS);
                game.pointer(w, h, button(75.), true);
            }
            assert_eq!(game.page, Fly);
            game.action(0, Action::Back);
            game.pointer(w, h, vec2(w as f32 / 2., 320. * h as f32 / 540.), true);
            assert_eq!(game.page, Home);
        }
    }
    #[test]
    fn aerial_handoffs() {
        for n in 1..=4 {
            let mut g = Game::new();
            g.n = n;
            g.start();
            g.race.time = 30.;
            g.race.pilots[0].end = 30.;
            g.race.time += FLYAWAY - DT;
            g.direct_cameras();
            assert!(g.aerial[0].is_none());
            g.race.time += DT;
            g.direct_cameras();
            let first = g.aerial[0].unwrap().target;
            assert_ne!(first, 0);
            assert!(g.aerial[1..].iter().all(Option::is_none));
            assert!(!g.race.done());
            if g.race.pilots.len() > 2 {
                g.race.time += 4.;
                g.direct_cameras();
                let second = g.aerial[0].unwrap().target;
                assert_ne!(first, second);
                g.race.pilots[second].end = g.race.time;
                g.direct_cameras();
                assert_ne!(g.aerial[0].unwrap().target, second);
            }
            for a in &mut g.race.pilots[1..] {
                a.end = g.race.time;
            }
            assert_eq!(g.race.done(), n == 1);
            g.race.time += FLYAWAY;
            assert!(g.race.done());
            g.start();
            assert!(g.aerial.iter().all(Option::is_none));
        }
    }
    #[test]
    fn menu_to_race() {
        for n in 1..=4 {
            let mut g = Game::new();
            for _ in 1..n {
                g.action(0, Next)
            }
            g.action(0, Ok);
            assert_eq!(g.n, n);
            g.action(0, Prev);
            assert_eq!(g.k, g.levels.len() - 1);
            g.action(0, Ok);
            for i in 0..n {
                assert_eq!(g.page, Hangar);
                g.action(i, Next);
                g.action(i, Ok);
            }
            assert_eq!(g.page, Fly);
            for i in 0..n {
                assert_eq!(g.race.pilots[i].ship, (i + 1) % FIGHTERS);
                assert_eq!(g.race.rank(i), i + 1);
            }
            g.action(0, Back);
            g.update(1., [Input::default(); 4]);
            assert_eq!(g.race.time, -3.);
            g.action(0, Back);
            g.update(0.1, [Input::default(); 4]);
            assert!(g.race.time > -3.);
            g.race.time = 1.;
            for a in &mut g.race.pilots {
                a.end = 1.;
            }
            g.update(0.1, [Input::default(); 4]);
            assert_eq!(g.page, Fly);
            for _ in 0..26 {
                g.update(0.1, [Input::default(); 4]);
            }
            assert_eq!(g.page, Results);
            g.action(0, Back);
            assert_eq!(g.page, Home);
        }
    }
    #[test]
    fn odd_window_coverage() {
        for n in 1..=4 {
            let mut counts = [0; 101 * 57];
            for i in 0..n {
                let [x, y, w, h] = viewport(i, n, 101, 57);
                for j in y..y + h {
                    for k in x..x + w {
                        counts[(101 * j + k) as usize] += 1
                    }
                }
            }
            assert!(counts.iter().all(|&v| v == 1));
        }
    }
}
