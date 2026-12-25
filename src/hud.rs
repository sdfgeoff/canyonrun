use crate::{render::Gfx, sim::*};
use glam::*;

const GREEN: Vec4 = vec4(0.37, 1., 0.71, 1.);
const WARN: Vec4 = vec4(1., 0.78, 0.21, 1.);
const DARK: Vec4 = vec4(0., 0.047, 0.052, 0.76);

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

    fn flight_path(&mut self, a: &Pilot, camera: Mat4) {
        // A direction (w=0) projects to the vanishing point of the current trajectory.
        let v = camera * a.velocity.extend(0.);
        if v.w <= 0. {
            return;
        }
        let p = self.size * 0.5 * (Vec2::ONE + vec2(v.x, -v.y) / v.w);
        let ring = |i: i32| p + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.) * 7.;
        for width in [5., 2.5] {
            let c = if width > 3. { DARK } else { GREEN };
            for i in 0..24 {
                self.segment(ring(i), ring(i + 1), width, c)
            }
            for d in [Vec2::X, Vec2::NEG_X, Vec2::NEG_Y] {
                self.segment(
                    p + d * 7.,
                    p + d * if d.y == 0. { 20. } else { 14. },
                    width,
                    c,
                );
            }
        }
    }

    fn stores(&mut self, a: &Pilot) {
        let y = self.size.y - 34.;
        let right = self.size.x - 46.;
        for i in 0..8 {
            let x = right - 101. - i as f32 * 15.;
            let n = (a.ammo - 10 * i).clamp(0, 10);
            let c = if n == 0 {
                DARK
            } else if n < 10 {
                WARN
            } else {
                GREEN
            };
            // Cartridge case, pointed nose and rim.
            for (pad, col) in [(1.7, DARK), (0., c)] {
                self.panel(
                    x - 4. - pad,
                    y - 4. - pad,
                    8. + 2. * pad,
                    12. + 2. * pad,
                    col,
                );
                self.panel(
                    x - 4.5 - pad,
                    y + 10. - pad,
                    9. + 2. * pad,
                    2.5 + 2. * pad,
                    col,
                );
                for j in 0..4 {
                    let r = 1. + j as f32 * 0.8 + pad;
                    self.panel(
                        x - r,
                        y - 13. + j as f32 * 2. - pad,
                        2. * r,
                        2. + 2. * pad,
                        col,
                    );
                }
            }
        }
        for i in 0..4 {
            let p = vec2(right - i as f32 * 23., y);
            let c = if i < a.rockets { GREEN } else { DARK };
            for (pad, col) in [(3., DARK), (0., c)] {
                self.segment(p - Vec2::Y * 15., p + Vec2::Y * 14., 5. + pad, col);
                for d in [-1., 1.] {
                    for (y, w) in [(-7., 6.), (5., 8.)] {
                        self.segment(p + vec2(0., y), p + vec2(d * w, y + 8.), 3. + pad, col);
                    }
                }
            }
        }
        // Afterburner reserve, empty segments remain visible against bright terrain.
        for i in 0..10 {
            let x = 38. + i as f32 * 17.;
            let fill = (a.fuel * 0.1 - i as f32).clamp(0., 1.);
            self.panel(x - 2., y - 10., 17., 20., DARK);
            self.panel(
                x,
                y - 8.,
                13. * fill,
                16.,
                if a.burn { WARN } else { GREEN },
            );
        }
    }

    fn lock_square(&mut self, camera: Mat4, target: Vec3) {
        let v = camera * target.extend(1.);
        if v.w <= 0. {
            return;
        }
        let p = self.size * 0.5 * (Vec2::ONE + vec2(v.x, -v.y) / v.w);
        let r = (self.size.y * 3.5 / v.w).clamp(17., 65.);
        let p = p.clamp(Vec2::splat(r + 4.), self.size - Vec2::splat(r + 4.));
        for d in [-r, r] {
            self.stroke(p + vec2(-r, d), p + vec2(r, d), WARN);
            self.stroke(p + vec2(d, -r), p + vec2(d, r), WARN);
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
        self.label(
            vec2(58., 34.),
            25.,
            &format!("{}/{}", r.rank(i), r.pilots.len()),
            GREEN,
        );
        if a.end > 0. {
            self.label(vec2(mid, h * 0.38), 35., "FINISHED", GREEN);
            return;
        }
        self.label(
            vec2(w - 104., 34.),
            20.,
            &format!("{:.0} KM/H", a.speed * 3.6),
            GREEN,
        );
        if let Some(wreck) = a.wreck {
            let msg = if let Some(at) = wreck.impact {
                format!("RESPAWN  {:.1}", 1. - (r.tick - at) as f32 * DT)
            } else {
                "CONTROL LOST".into()
            };
            self.label(vec2(mid, 35.), 23., &msg, WARN);
            return;
        }
        if r.time >= 0. {
            if let Some(j) = r.missile_lock(i) {
                self.lock_square(camera, r.pilots[j].p);
            }
            self.flight_path(a, camera);
        }

        // Group the ship and weapon state at the edges. Only expand for damage or cooldown.
        for (x, side, expanded) in [(21., 1., a.hull < 100.), (w - 21., -1., a.flare > 0.)] {
            let top = vec2(x, h - if expanded { 81. } else { 51. });
            let bottom = vec2(x, h - 16.);
            self.stroke(top, bottom, GREEN);
            for p in [top, bottom] {
                self.stroke(p, p + vec2(side * 10., 0.), GREEN);
            }
        }
        self.stores(a);
        if a.hull < 100. {
            self.label(
                vec2(119., h - 64.),
                19.,
                &format!("HULL  {:.0}", a.hull),
                if a.hull < 30. { WARN } else { GREEN },
            );
        }
        if a.flare > 0. {
            self.label(
                vec2(w - 146., h - 64.),
                19.,
                &format!("CHAFF  {:.1}s", a.flare),
                WARN,
            );
        }
        if r.time < 0. {
            self.label(
                vec2(mid, h * 0.38),
                60.,
                &format!("{:.0}", (-r.time).ceil()),
                GREEN,
            );
        } else {
            let warning = if r.shots.iter().any(|b| b.target == Some(i)) {
                if a.flare > 0. {
                    "MISSILE"
                } else {
                    "MISSILE   /   CHAFF"
                }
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
            self.label(vec2(mid, 35.), 23., warning, WARN);
        }
    }
}
