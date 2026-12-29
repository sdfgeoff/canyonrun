// Same position, normal, colour, metallic and emission stream as pickup meshes.
use crate::asset::{Model, Vertex};
use crate::render::Gfx;
use glam::*;
use std::sync::LazyLock;
type Shape = LazyLock<Vec<Vertex>>;
macro_rules! shapes {
    ($($id:ident = $name:literal),*) => {
        $(pub static $id:Shape = LazyLock::new(|| {
            Model::new(include_bytes!(concat!("../assets/models/", $name, ".glb"))).expanded()
        });)*
    }
}
shapes!(
    PANEL = "panel",
    CARTRIDGE = "cartridge",
    ROCKET = "missile_icon",
    FLIGHT = "flight_marker",
    LOCK = "lock",
    GAUGE = "gauge",
    BRACKET = "bracket",
    OPEN = "bracket_open",
    SELECT = "selection_ring",
    TRACER = "tracer",
    WAKE = "wake",
    SPARK = "spark",
    CHAFF = "chaff",
    CONTRAIL = "contrail",
    SHARD = "shard",
    SLICE = "fire_slice",
    NOZZLE = "nozzle"
);

impl Gfx {
    pub(crate) fn icon(&mut self, shape: &[Vertex], at: Vec2, scale: Vec2, tint: Vec4, fill: f32) {
        for v in shape {
            let fixed = v[10] > 0.;
            let mut p = vec2(v[0], -v[1]);
            let color = if fixed {
                Vec3::from_slice(&v[6..]).extend(v[10])
            } else {
                p.x *= fill;
                Vec3::from_slice(&v[6..]).extend(1.) * tint
            };
            p = at + p * scale;
            self.hud
                .extend([p.x, p.y, -1., -1., color.x, color.y, color.z, color.w]);
        }
    }
    pub(crate) fn stamp(&mut self, shape: &[Vertex], pos: Vec3, basis: Mat3, power: f32) {
        let normal = basis.inverse().transpose();
        for v in shape {
            let p = Vec3::from_slice(v);
            self.mesh.extend((pos + basis * p).to_array());
            self.mesh.extend(
                (normal * Vec3::from_slice(&v[3..]))
                    .normalize_or_zero()
                    .to_array(),
            );
            self.mesh.extend_from_slice(&v[6..10]);
            self.mesh.push(v[10] * power);
            self.mesh
                .extend(p.extend(crate::render::Kind::Solid.tag()).to_array());
        }
    }
    pub(crate) fn contrail(&mut self, start: Vec3, end: Vec3, a: f32, b: f32) {
        let d = end - start;
        if a.max(b) < 0.001 || d.length_squared() < 1e-10 {
            return;
        }
        let (u, v) = d.normalize().any_orthonormal_pair();
        for vertex in CONTRAIL.iter() {
            let local = Vec3::from_slice(vertex);
            let load = a + (b - a) * local.z;
            let width = 0.035 + 0.070 * load;
            let p = start + d * local.z + (u * local.x + v * local.y) * width;
            self.translucent.extend(p.to_array());
            self.translucent.extend(Vec3::Y.to_array());
            self.translucent.extend_from_slice(&vertex[6..9]);
            self.translucent.extend([0., load]);
            self.translucent
                .extend(local.extend(crate::render::Kind::Contrail.tag()).to_array());
        }
    }
    pub(crate) fn filament(&mut self, shape: &[Vertex], start: Vec3, end: Vec3, width: f32) {
        let d = end - start;
        if d.length_squared() < 1e-10 || width <= 0. {
            return;
        }
        let (u, v) = d.normalize().any_orthonormal_pair();
        self.stamp(shape, start, Mat3::from_cols(u * width, v * width, d), 1.);
    }
    pub(crate) fn strip(
        &mut self,
        shape: &[Vertex],
        points: [Vec3; 2],
        sides: [Vec3; 2],
        tint: Vec3,
        alpha: [f32; 2],
    ) {
        for v in shape {
            let (u, t) = (v[0], v[1]);
            let p = points[0].lerp(points[1], t) + sides[0].lerp(sides[1], t) * u;
            let c = tint * Vec3::from_slice(&v[6..]);
            self.plume.extend(p.to_array());
            self.plume.extend([
                0.,
                1.,
                0.,
                c.x,
                c.y,
                c.z,
                0.,
                0.,
                u,
                alpha[0] + t * (alpha[1] - alpha[0]),
                0.,
                crate::render::Kind::Strip.tag(),
            ]);
        }
    }
}

pub struct Presets {
    pub nozzle: [Vec3; 2],
    pub trail: [Vec3; 2],
    pub widths: [f32; 2],
    pub chaff: (i32, f32, f32),
    pub bursts: [(f32, i32); 3],
}

pub static FX: LazyLock<Presets> = LazyLock::new(|| {
    fn values<const N: usize>(name: &str) -> [f32; N] {
        let mut fields = include_str!("../art/vfx/presets.txt")
            .lines()
            .map(str::split_whitespace)
            .find_map(|mut f| (f.next() == Some(name)).then_some(f))
            .unwrap_or_else(|| panic!("Missing VFX preset {name}"));
        let a = std::array::from_fn(|_| fields.next().unwrap().parse::<f32>().unwrap());
        assert!(
            fields.next().is_none() && a.iter().all(|x| x.is_finite() && *x >= 0.),
            "Bad preset {name}"
        );
        a
    }
    let [count, speed, width] = values("chaff");
    Presets {
        nozzle: ["engine", "burner"].map(|n| Vec3::from_array(values(n))),
        trail: ["trail", "boost_trail"].map(|n| Vec3::from_array(values(n))),
        widths: values("widths"),
        chaff: (count as i32, speed, width),
        bursts: ["missile", "aircraft", "ground"].map(|n| {
            let [r, count] = values(n);
            (r, count as i32)
        }),
    }
});
