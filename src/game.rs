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
pub struct Game {
    pub page: Page,
    pub n: usize,
    pub k: usize,
    pub ships: [usize; 4],
    pub ready: [bool; 4],
    pub clock: f32,
    pub race: Race,
    pub quit: bool,
    choice: usize,
    acc: f32,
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
        Self {
            page: Home,
            n: 1,
            k: 0,
            ships: [0, 1, 2, 3],
            ready: [false; 4],
            clock: 0.,
            race: Race::new(0, 1, [0, 1, 2, 3]),
            quit: false,
            choice: 0,
            acc: 0.,
        }
    }
    pub fn start(&mut self) {
        self.race = Race::new(self.k, self.n, self.ships);
        self.acc = 0.;
        self.page = Fly;
    }
    pub fn action(&mut self, i: usize, a: Action) {
        match self.page {
            Home => {
                self.choice = cycle(self.choice, a, 6);
                match a {
                    Back => self.quit = true,
                    Ok => match self.choice {
                        4 => self.page = Help,
                        5 => self.quit = true,
                        c => {
                            self.n = c + 1;
                            self.page = Course
                        }
                    },
                    _ => {}
                }
            }
            Help => {
                if matches!(a, Back | Ok) {
                    self.page = Home
                }
            }
            Course => {
                self.k = cycle(self.k, a, 4);
                match a {
                    Back => self.page = Home,
                    Ok => {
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
                            self.ships[i] = cycle(self.ships[i], a, 4)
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
                Ok => self.start(),
                Back => {
                    self.page = Home;
                    self.choice = self.n - 1
                }
                _ => {}
            },
        }
    }
    pub fn update(&mut self, dt: f32, inputs: [Input; 4]) {
        self.clock += dt;
        if self.page == Fly {
            self.acc += dt.min(0.2);
            while self.acc >= DT {
                self.race.step(inputs);
                self.acc -= DT;
                if self.race.done() {
                    self.page = Results;
                    break;
                }
            }
        }
    }
    pub fn draw(&self, g: &mut Gfx, w: i32, h: i32) {
        let k = self.k;
        let t = self.clock;
        if matches!(self.page, Hangar | Fly | Pause | Results) {
            for i in 0..self.n {
                let rect = viewport(i, self.n, w, h);
                g.begin(rect, sky(k));
                let Vec2 { x: sw, y: sh } = g.size;
                if self.page == Hangar {
                    let model = self.ships[i];
                    let c = rgb([0x49627a, 0x344964, 0x614154, 0x265465][model]);
                    g.begin(rect, c * 0.7);
                    let q = Quat::from_rotation_y(2.4 + t * 0.39);
                    g.model(model, Vec3::ZERO, q, 1.);
                    for j in 0..80 {
                        let p = |i: f32| vec3(i.cos() * 4.55, -1.1, i.sin() * 4.55);
                        let a = j as f32 * std::f32::consts::TAU / 80.;
                        if j % 10 != 0 {
                            g.line(p(a), p(a + 0.0786), 0.023, ICE.truncate(), 1.4)
                        }
                    }
                    g.lamps.push((vec3(2., 4., 4.), vec3(5., 6., 8.), 12.));
                    g.world(
                        vec3(0., 8., 10.) * (1.5 / (sw / sh)).max(1.),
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
                        &format!("{}    /    0{} ", SHIPS[model].to_uppercase(), model + 1),
                        WHITE,
                    );
                    g.panel(0., sh - 82., sw, 82., INK);
                    g.center(
                        sh - 62.,
                        18.,
                        if self.ready[i] {
                            "READY    /    Confirm to unlock"
                        } else {
                            [
                                "A / D     ENTER to ready",
                                "LEFT / RIGHT     RCTRL to ready",
                                "J / L     O to ready",
                                "NUM4 / NUM6     NUM0 to ready",
                            ][i]
                        },
                        if self.ready[i] { ICE } else { WHITE },
                    );
                    g.center(
                        sh - 29.,
                        12.,
                        "PAD    D-pad to select     /     A to ready     /     B to go back",
                        DIM,
                    );
                } else {
                    let r = &self.race;
                    g.race(r, i);
                    let panel = vec4(0.01, 0.024, 0.046, 0.68);
                    let a = &r.pilots[i];
                    if a.flash > 0. {
                        g.panel(0., 0., sw, sh, vec4(1., 0.1, 0., a.flash))
                    }
                    g.panel(20., 20., 166., 57., panel);
                    g.text(
                        33.,
                        34.,
                        24.,
                        &format!("P{}   {}/{}", i + 1, r.rank(i), r.pilots.len()),
                        WHITE,
                    );
                    g.panel(sw - 190., 20., 170., 57., panel);
                    g.text(sw - 175., 38., 17., &format!("{:03.0} M/S", a.speed), ICE);
                    g.panel(sw * 0.26, 36., sw * 0.48, 6., panel);
                    for (j, b) in r.pilots.iter().enumerate() {
                        g.panel(
                            sw * 0.26 + sw * 0.48 * (-b.p.z / LENGTH[k]) - 3.,
                            31.,
                            7.,
                            16.,
                            if j == i { ICE } else { GOLD },
                        )
                    }
                    g.panel(20., sh - 90., 262., 70., panel);
                    for (j, (label, amount, c)) in [
                        ("BOOST", a.fuel, ICE),
                        ("HULL", a.hull, vec4(0.53, 1., 0.4, 1.)),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let y = sh - 76. + 28. * j as f32;
                        g.text(33., y, 14., label, WHITE);
                        g.panel(112., y + 2., 154., 11., DIM * 0.4);
                        g.panel(112., y + 2., 1.54 * amount, 11., c)
                    }
                    g.panel(sw - 288., sh - 90., 268., 70., panel);
                    g.text(
                        sw - 275.,
                        sh - 76.,
                        15.,
                        &format!("GUN {:02}    MISSILE {}", a.ammo, a.rockets),
                        WHITE,
                    );
                    g.text(
                        sw - 275.,
                        sh - 48.,
                        14.,
                        &if a.flare == 0. {
                            "CHAFF   READY".into()
                        } else {
                            format!("CHAFF   {:.1}s", a.flare)
                        },
                        GOLD,
                    );
                    let limit = rim(k, -a.p.z);
                    let alt = a.p.y;
                    let gauge_y = sh * 0.5 - 70.;
                    g.panel(sw - 88., gauge_y - 25., 68., 190., panel);
                    g.text(
                        sw - 80.,
                        gauge_y - 14.,
                        12.,
                        &format!("{:.0} m", limit),
                        DIM,
                    );
                    for n in 0..=10 {
                        g.panel(
                            sw - 50.,
                            gauge_y + 17. + n as f32 * 10.,
                            if n % 5 == 0 { 18. } else { 9. },
                            2.,
                            DIM,
                        );
                    }
                    let marker = gauge_y + 117. - 100. * alt / limit;
                    g.panel(
                        sw - 78.,
                        marker,
                        48.,
                        4.,
                        if alt < 8. || limit - alt < 9. {
                            GOLD
                        } else {
                            ICE
                        },
                    );
                    g.text(
                        sw - 80.,
                        gauge_y + 134.,
                        14.,
                        &format!("{:.0} m", alt),
                        WHITE,
                    );
                    if r.time < 0. {
                        g.center(sh * 0.32, 60., &format!("{:.0}", (-r.time).ceil()), WHITE)
                    } else if a.end > 0. {
                        g.center(sh * 0.38, 32., "FINISHED", WHITE)
                    } else if r.shots.iter().any(|b| b.target == Some(i)) {
                        g.center(91., 20., "MISSILE   /   CHAFF", GOLD)
                    } else if a.slow > 0. {
                        g.center(91., 18., "HIT   /   RECOVERING", GOLD)
                    } else if a.velocity.z > 0. {
                        g.center(91., 18., "WRONG WAY", GOLD)
                    } else if limit - alt < 10. {
                        g.center(91., 18., "CANYON RIM", GOLD)
                    } else if alt < 8. {
                        g.center(91., 18., "PULL UP", GOLD)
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
                                SHIPS[a.ship],
                                time
                            ),
                            if j == 0 { ICE } else { WHITE },
                        )
                    }
                    g.center(
                        450.,
                        16.,
                        "ENTER   Rematch       /       ESC   Main menu",
                        DIM,
                    )
                }
                g.flush();
            }
            return;
        }
        g.begin([0, 0, w, h], sky(k));
        let sw = g.size.x;
        let sh = g.size.y;
        let s = if self.page == Course {
            105. + (t * 19.) % 2800.
        } else {
            65.
        };
        g.canyon(k, s);
        let eye = point(k, s, 0., if self.page == Course { 39. } else { 24. });
        let dir = vec3(tangent(k, s + 32.), -0.12, -1.).normalize();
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
        g.world(eye, eye + dir, sky(k), t, 1.0);
        if self.page == Course {
            g.panel(0., 0., sw, 84., INK);
            g.text(40., 32., 19., "02    /    SELECT COURSE", ICE);
            g.panel(0., sh - 165., sw, 165., INK);
            g.text(
                40.,
                sh - 137.,
                15.,
                &format!(
                    "0{}   /   04      +      {:.1} KM",
                    k + 1,
                    LENGTH[k] / 1000.
                ),
                GOLD,
            );
            g.text(40., sh - 104., 34., &COURSES[k].to_uppercase(), WHITE);
            g.text(
                40.,
                sh - 42.,
                14.,
                "LEFT / RIGHT    Change       ENTER    Select fighters       ESC    Back",
                DIM,
            );
        } else if self.page == Help {
            g.panel(0., 0., sw, sh, INK);
            g.center(43., 34., "FLIGHT CONTROLS", WHITE);
            g.text(
                48.,
                106.,
                15.,
                "Bank to turn. Climb or dive to clear obstacles. Thrust is automatic.",
                DIM,
            );
            let rows = [
                [
                    "PILOT", "STEER", "BOOST", "GUN", "MISSILE", "CHAFF", "RESET",
                ],
                ["P1", "WASD", "L Shift", "Space", "E", "Q", "R"],
                ["P2", "Arrows", "R Shift", "R Ctrl", "/", ".", "Backspace"],
                ["P3", "IJKL", "U", "O", "P", "H", "Y"],
                [
                    "P4", "Num 8456", "Num 7", "Num 0", "Num 9", "Num 1", "Num 2",
                ],
                ["PAD", "Left stick", "RT", "A", "X", "B", "Y"],
            ];
            for (j, row) in rows.iter().enumerate() {
                for (x, s) in [48., 150., 315., 440., 546., 675., 790.]
                    .into_iter()
                    .zip(row)
                {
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
            g.center(sh - 43., 14., "ENTER   /   Return", GOLD)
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
            g.text(
                42.,
                sh - 36.,
                12.,
                "UP / DOWN    Move      ENTER    Select",
                DIM,
            );
        }
        g.flush();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
            assert_eq!(g.k, 3);
            g.action(0, Ok);
            for i in 0..n {
                assert_eq!(g.page, Hangar);
                g.action(i, Next);
                g.action(i, Ok);
            }
            assert_eq!(g.page, Fly);
            for i in 0..n {
                assert_eq!(g.race.pilots[i].ship, (i + 1) % 4);
                assert_eq!(g.race.rank(i), i + 1);
            }
            g.action(0, Back);
            g.update(1., [Input::default(); 4]);
            assert_eq!(g.race.time, -3.);
            g.action(0, Back);
            g.update(0.1, [Input::default(); 4]);
            assert!(g.race.time > -3.);
            for a in &mut g.race.pilots {
                a.end = 1.;
            }
            g.update(0.1, [Input::default(); 4]);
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
