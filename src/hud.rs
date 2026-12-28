use crate::shapes as art;
use crate::{render::Gfx, sim::*};
use glam::*;

const GREEN: Vec4 = vec4(0.37, 1., 0.71, 1.);
const WARN: Vec4 = vec4(1., 0.78, 0.21, 1.);
const DARK: Vec4 = vec4(0., 0.047, 0.052, 0.76);

impl Gfx {
    // Centre labels on their instrument. Keep a dark keyline on snow and sunlit rock.
    fn label(&mut self, p: Vec2, h: f32, s: &str, c: Vec4) {
        let p = p - vec2(self.text_width(h, s) * 0.5, h * 0.5);
        for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            self.text(p.x + d.x * 1.55, p.y + d.y * 1.55, h, s, DARK);
        }
        self.text(p.x, p.y, h, s, c);
    }

    fn gun_sight(&mut self, a: &Pilot, camera: Mat4) {
        // Fixed 100 m sight accounts for the chase camera and off-centre muzzle.
        let bore = a.p + a.rot() * (SOCKETS[a.ship][0] + Vec3::NEG_Z * 100.);
        let v = camera * bore.extend(1.);
        if v.w <= 0. {
            return;
        }
        let p = self.size * 0.5 * (Vec2::ONE + vec2(v.x, -v.y) / v.w);
        self.icon(&art::FLIGHT, p, Vec2::ONE, GREEN, 1.);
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
            self.icon(&art::CARTRIDGE, vec2(x, y), Vec2::ONE, c, 1.);
        }
        for i in 0..4 {
            let p = vec2(right - i as f32 * 23., y);
            let c = if i < a.rockets { GREEN } else { DARK };
            self.icon(&art::ROCKET, p, Vec2::ONE, c, 1.);
        }
        // Afterburner reserve, empty segments remain visible against bright terrain.
        for i in 0..10 {
            let x = 38. + i as f32 * 17.;
            let fill = (a.fuel * 0.1 - i as f32).clamp(0., 1.);
            self.icon(
                &art::GAUGE,
                vec2(x, y),
                Vec2::ONE,
                if a.burn { WARN } else { GREEN },
                fill,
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
        self.icon(&art::LOCK, p, Vec2::splat(r / 30.), WARN, 1.);
    }
    pub fn flight_hud(&mut self, r: &Race, i: usize, camera: Mat4) {
        let a = &r.pilots[i];
        let Vec2 { x: w, y: h } = self.size;
        let mid = w * 0.5;
        let limit = r.track.ceiling;
        let alt = a.p.y;
        if r.time < 0. {
            self.label(
                vec2(mid, h * 0.18),
                53.,
                &format!("{:.0}", (-r.time).ceil()),
                GREEN,
            );
            return;
        }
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
            self.label(
                vec2(mid, h * 0.86),
                25.,
                &format!("FINISHED    {:.2} s", a.end),
                GREEN,
            );
            return;
        }
        self.label(
            vec2(w - 104., 34.),
            20.,
            &format!("{:.0} KM/H", a.speed * 3.6),
            GREEN,
        );
        if let Some(wreck) = &a.wreck {
            let msg = if let Some(at) = wreck.impact {
                format!("RESPAWN  {:.1}", 1. - (r.tick - at) as f32 * DT)
            } else {
                "CONTROL LOST".into()
            };
            self.label(vec2(mid, 35.), 23., &msg, WARN);
            return;
        }
        if let Some(j) = r.missile_lock(i) {
            self.lock_square(camera, r.pilots[j].p);
        }
        self.gun_sight(a, camera);

        // Group the ship and weapon state at the edges. Only expand for damage or cooldown.
        for (x, side, expanded) in [(21., 1., a.hull < 100.), (w - 21., -1., a.flare > 0.)] {
            self.icon(
                if expanded { &art::OPEN } else { &art::BRACKET },
                vec2(x, h - 16.),
                vec2(side, 1.),
                GREEN,
                1.,
            );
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
        let incoming = r.shots.iter().any(|b| b.target == Some(i));
        let threat = if incoming {
            Some((
                if a.flare > 0. {
                    "MISSILE INBOUND"
                } else {
                    "MISSILE  /  CHAFF"
                },
                vec4(1., 0.28, 0.14, 1.),
            ))
        } else if (0..r.pilots.len()).any(|j| j != i && r.missile_lock(j) == Some(i)) {
            Some(("LOCKED", WARN))
        } else {
            None
        };
        if let Some((text, color)) = threat {
            let y = h * 0.22;
            let half = self.text_width(22., text) * 0.5 + 14.;
            self.panel(mid - half, y - 17., half * 2., 34., DARK);
            self.label(vec2(mid, y), 22., text, color);
        }
        if a.chaff_active() {
            self.label(
                vec2(mid, h * 0.31),
                19.,
                if a.jamming() {
                    "CHAFF ACTIVE"
                } else {
                    "CHAFF FAILED"
                },
                if a.jamming() { GREEN } else { WARN },
            );
        }
        let warning = if a.velocity.dot(r.track.at(a.distance).1) < 0. {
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
