use crate::{render::Gfx, sim::*};
use glam::*;

const GREEN: Vec4 = vec4(0.37, 1., 0.71, 1.);
const WARN: Vec4 = vec4(1., 0.78, 0.21, 1.);
const DARK: Vec4 = vec4(0., 0.047, 0.052, 0.76);

fn heading(degrees: f32) -> i32 {
    (degrees.round() as i32).rem_euclid(360)
}

impl Gfx {
    fn stroke(&mut self, a: Vec2, b: Vec2, c: Vec4) {
        self.segment(a, b, 4., DARK);
        self.segment(a, b, 2., c);
    }
    // Centre labels on their instrument. Keep a dark keyline on snow and sunlit rock.
    fn label(&mut self, p: Vec2, h: f32, s: &str, c: Vec4) {
        let p = p - vec2(self.text_width(h, s) * 0.5, h * 0.5);
        for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            self.text(p.x + d.x * 1.55, p.y + d.y * 1.55, h, s, DARK);
        }
        self.text(p.x, p.y, h, s, c);
    }

    fn compass(&mut self, angle: f32) {
        let x = self.size.x * 0.5;
        let base = (angle / 5.).floor() as i32;
        for i in base - 5..=base + 5 {
            let dx = (i as f32 * 5. - angle) * 7.;
            if dx.abs() > 175. {
                continue;
            }
            let major = i % 2 == 0;
            self.stroke(
                vec2(x + dx, 43.),
                vec2(x + dx, if major { 29. } else { 36. }),
                GREEN,
            );
            if major {
                self.label(
                    vec2(x + dx, 16.),
                    16.,
                    &format!("{:02}", i.rem_euclid(36)),
                    GREEN,
                );
            }
        }
        for side in [-1., 1.] {
            self.stroke(vec2(x + side * 8., 56.), vec2(x, 46.), GREEN);
        }
        self.label(vec2(x, 69.), 19., &format!("{:03}", heading(angle)), GREEN);
    }

    fn tape(&mut self, p: Vec2, side: f32, value: f32, unit: &str, max: f32) {
        let at = |x: f32, y: f32| p + vec2(x * side, y);
        let base = (value / 5.).floor() as i32;
        for i in base - 4..=base + 4 {
            let v = (i * 5) as f32;
            let y = (value - v) * 5.6;
            if v < 0. || v > max || !(33.0..=115.).contains(&y.abs()) {
                continue;
            }
            self.stroke(at(0., y), at(if i % 2 == 0 { 19. } else { 10. }, y), GREEN);
            if i % 2 == 0 {
                self.label(at(49., y), 17., &(i * 5).to_string(), GREEN);
            }
        }
        let outline = [
            at(0., 0.),
            at(15., -19.),
            at(86., -19.),
            at(86., 19.),
            at(15., 19.),
            at(0., 0.),
        ];
        self.panel(at(50., 0.).x - 35., p.y - 18., 70., 36., DARK * 0.72);
        for edge in outline.windows(2) {
            self.stroke(edge[0], edge[1], GREEN)
        }
        self.label(at(50., 0.), 25., &format!("{value:.0}"), GREEN);
        self.label(at(39., -139.), 17., unit, GREEN);
    }

    fn attitude(&mut self, a: &Pilot, camera: Mat4) {
        // A direction (w=0) projects to the vanishing point of the current trajectory.
        let v = camera * a.velocity.extend(0.);
        if v.w <= 0. {
            return;
        }
        let p = self.size * 0.5 * (Vec2::ONE + vec2(v.x, -v.y) / v.w);
        let pitch = a.velocity.y.atan2(a.velocity.xz().length()).to_degrees();
        let bank = Mat2::from_angle(a.roll);
        for i in -9i32..=9 {
            let y = (pitch - (i * 5) as f32) * 8.;
            if y.abs() > 92. {
                continue;
            }
            for d in [-1., 1.] {
                let at = |x: f32, dy: f32| p + bank * vec2(d * x, y + dy);
                let end = if i == 0 { 117. } else { 86. };
                // Reserve the compass strip during steep climbing turns.
                if at(38., 0.).y.min(at(end + 20., 0.).y) < 94. {
                    continue;
                }
                if i < 0 {
                    for x in [38., 57., 76.] {
                        self.stroke(at(x, 0.), at(x + 10., 0.), GREEN)
                    }
                } else {
                    self.stroke(at(38., 0.), at(end, 0.), GREEN);
                }
                if i != 0 {
                    self.stroke(at(end, 0.), at(end, 9. * i.signum() as f32), GREEN);
                    self.label(at(end + 20., 0.), 15., &(i.abs() * 5).to_string(), GREEN);
                }
            }
        }
        let ring = |i: i32| p + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.) * 10.;
        for width in [5., 2.5] {
            let c = if width > 3. { DARK } else { GREEN };
            for i in 0..24 {
                self.segment(ring(i), ring(i + 1), width, c)
            }
            for d in [Vec2::X, Vec2::NEG_X, Vec2::NEG_Y] {
                self.segment(
                    p + d * 10.,
                    p + d * if d.y == 0. { 29. } else { 21. },
                    width,
                    c,
                );
            }
        }
    }

    pub fn flight_hud(&mut self, r: &Race, i: usize, camera: Mat4) {
        let a = &r.pilots[i];
        let Vec2 { x: w, y: h } = self.size;
        let mid = w * 0.5;
        let limit = rim(r.k, -a.p.z);
        let alt = a.p.y;
        if a.flash > 0. {
            self.panel(0., 0., w, h, vec4(1., 0.1, 0., a.flash))
        }
        self.compass(a.velocity.x.atan2(-a.velocity.z).to_degrees());
        let span = (w * 0.32).min(365.);
        self.tape(
            vec2(mid - span, h * 0.48),
            -1.,
            a.speed,
            "M/S",
            f32::INFINITY,
        );
        self.tape(vec2(mid + span, h * 0.48), 1., alt, "ALT M", limit);
        self.label(
            vec2(mid + span + 40., h * 0.48 + 139.),
            17.,
            &format!("RIM {limit:.0}"),
            GREEN,
        );
        if r.time >= 0. && a.end <= 0. {
            self.attitude(a, camera)
        }
        self.label(
            vec2(92., 33.),
            23.,
            &format!("P{}   {}/{}", i + 1, r.rank(i), r.pilots.len()),
            GREEN,
        );
        let left = (LENGTH[r.k] + a.p.z).max(0.);
        self.label(
            vec2(w - 109., 33.),
            20.,
            &format!("FIN  {left:.0} M"),
            GREEN,
        );
        for (x, y, s, alert) in [
            (
                95.,
                h - 66.,
                format!("{}  {:03.0}", if a.burn { "AB" } else { "FUEL" }, a.fuel),
                a.burn,
            ),
            (95., h - 35., format!("HULL  {:03.0}", a.hull), a.hull < 30.),
            (
                w - 135.,
                h - 66.,
                format!("GUN {:02}    MSL {}", a.ammo, a.rockets),
                false,
            ),
            (
                w - 135.,
                h - 35.,
                if a.flare > 0. {
                    format!("CHAFF  {:.1}", a.flare)
                } else {
                    "CHAFF  RDY".into()
                },
                a.flare > 0.,
            ),
        ] {
            self.label(vec2(x, y), 19., &s, if alert { WARN } else { GREEN });
        }
        if r.time < 0. {
            self.label(
                vec2(mid, h * 0.38),
                60.,
                &format!("{:.0}", (-r.time).ceil()),
                GREEN,
            );
        } else if a.end > 0. {
            self.label(vec2(mid, h * 0.38), 35., "FINISHED", GREEN);
        } else {
            let warning = if r.shots.iter().any(|b| b.target == Some(i)) {
                "MISSILE   /   CHAFF"
            } else if a.slow > 0. {
                "HIT   /   RECOVERING"
            } else if a.velocity.z > 0. {
                "WRONG WAY"
            } else if limit - alt < 10. {
                "CANYON RIM"
            } else if alt < 8. {
                "PULL UP"
            } else {
                return;
            };
            self.label(vec2(mid, h - 44.), 23., warning, WARN);
        }
    }
}

#[test]
fn compass_wraps_at_north() {
    assert_eq!(heading(-1.), 359);
    assert_eq!(heading(359.8), 0);
    assert_eq!(heading(-179.9), 180);
}
