// Local collision and damage structures. No dependency on a graphics context or a skin.
use glam::*;
use std::sync::LazyLock;
pub const REGIONS: usize = 7;
pub const CORE: usize = 0;
pub const WINGS: [usize; 2] = [3, 4];
pub const RIGHT_ENGINE: u32 = 1 << 6;
pub const ALL: u32 = (1 << REGIONS) - 1;
pub struct Node {
    pub p: Vec3,
    pub radius: f32,
    mass: f32,
    region: usize,
}
struct Beam {
    a: usize,
    b: usize,
    stiffness: f32,
    yield_at: f32,
    tear: f32,
}
pub struct Cage {
    pub nodes: Vec<Node>,
    beams: Vec<Beam>,
    pub inertia: Vec3,
    pub centers: [Vec3; REGIONS],
}
pub static CAGES: LazyLock<[Cage; 4]> = LazyLock::new(|| {
    [
        include_str!("../assets/arrow_cage.cage"),
        include_str!("../assets/volt_cage.cage"),
        include_str!("../assets/comet_cage.cage"),
        include_str!("../assets/swift_cage.cage"),
    ]
    .map(Cage::parse)
});

impl Cage {
    fn parse(text: &str) -> Self {
        let mut nodes = Vec::new();
        let mut beams = Vec::new();
        for line in text.lines() {
            let a: Vec<_> = line.split_whitespace().collect();
            let f = |i: usize| a[i].parse::<f32>().unwrap();
            let index = |i: usize| a[i].parse::<usize>().unwrap();
            match a[0] {
                "v" => nodes.push(Node {
                    p: vec3(f(1), f(2), f(3)),
                    radius: f(4),
                    mass: f(5),
                    region: index(6),
                }),
                "e" => beams.push(Beam {
                    a: index(1),
                    b: index(2),
                    stiffness: f(3),
                    yield_at: f(4),
                    tear: f(5),
                }),
                _ => panic!("Invalid cage record {line}"),
            }
        }
        let mut inertia = Vec3::ZERO;
        let mut centers = [Vec3::ZERO; REGIONS];
        let mut masses = [0.; REGIONS];
        for n in &nodes {
            assert!(n.mass > 0. && n.radius > 0. && n.p.is_finite());
            inertia += (Vec3::splat(n.p.length_squared()) - n.p * n.p) * n.mass;
            centers[n.region] += n.p * n.mass;
            masses[n.region] += n.mass;
        }
        for (p, mass) in centers.iter_mut().zip(masses) {
            assert!(mass > 0.);
            *p /= mass;
        }
        inertia /= masses.iter().sum::<f32>();
        for e in &beams {
            assert!(nodes[e.a].p.distance(nodes[e.b].p) > 0.001);
            assert!(e.yield_at > 0. && e.tear > e.yield_at && (0.0..=1.).contains(&e.stiffness));
        }
        Self {
            nodes,
            beams,
            inertia,
            centers,
        }
    }
    pub fn region(&self, p: Vec3) -> usize {
        self.nodes
            .iter()
            .min_by(|a, b| a.p.distance_squared(p).total_cmp(&b.p.distance_squared(p)))
            .unwrap()
            .region
    }
    // One short constraint solve at a fatal contact. Rest lengths can yield.
    // Inter-region links that tear release a section. Free flight stays rigid.
    pub fn crush(&self, hit: Vec3, load: Vec3, radial: bool) -> (u32, [Mat4; REGIONS]) {
        let struck = self.region(hit);
        let mut x: Vec<_> = self
            .nodes
            .iter()
            .map(|n| {
                let d = n.p - hit;
                let force = if radial {
                    d.normalize_or(Vec3::Y) * load.length()
                } else {
                    load
                };
                // A spar carries part of a local hit to its root before the
                // flexible skin folds. Blast loading is distributed already.
                let local = 1. / (1. + d.length_squared() * 1.4);
                let weight = if n.region == struck && !radial {
                    0.38 + 0.62 * local
                } else {
                    local
                };
                n.p + force * weight
            })
            .collect();
        let mut torn = 0;
        let mut lengths = Vec::new();
        for e in &self.beams {
            let (a, b) = (&self.nodes[e.a], &self.nodes[e.b]);
            let rest = a.p.distance(b.p);
            let dist = x[e.a].distance(x[e.b]);
            let strain = dist / rest - 1.;
            if strain.abs() >= e.tear && a.region != b.region {
                let section = if b.region == CORE
                    || (a.region != CORE && hit.distance_squared(a.p) < hit.distance_squared(b.p))
                {
                    a.region
                } else {
                    b.region
                };
                torn |= 1 << section;
                lengths.push(None);
            } else {
                let plastic = (strain.abs() - e.yield_at).max(0.) * strain.signum();
                lengths.push(Some(rest * (1. + plastic.clamp(-0.55, 0.45))));
            }
        }
        for _ in 0..6 {
            for (e, length) in self.beams.iter().zip(&lengths) {
                let Some(l) = length else { continue };
                let d = x[e.b] - x[e.a];
                let adjust = (d - d.normalize_or_zero() * *l) * e.stiffness;
                let share = self.nodes[e.b].mass / (self.nodes[e.a].mass + self.nodes[e.b].mass);
                x[e.a] += adjust * share;
                x[e.b] -= adjust * (1. - share);
            }
        }
        // Transfer a local least-squares fit to each breakaway part. Regularise
        // unsupported axes so linear spars cannot flatten the attached skin.
        let deformation = std::array::from_fn(|region| {
            let c = self.centers[region];
            let mut cov = Mat3::IDENTITY * 0.35;
            let mut delta = Mat3::ZERO;
            let mut shift = Vec3::ZERO;
            let mut mass = 0.;
            for (n, p) in self
                .nodes
                .iter()
                .zip(&x)
                .filter(|(n, _)| n.region == region)
            {
                let r = n.p - c;
                let u = *p - n.p;
                let outer = |v: Vec3| Mat3::from_cols(v * r.x, v * r.y, v * r.z) * n.mass;
                cov += outer(r);
                delta += outer(u);
                shift += u * n.mass;
                mass += n.mass;
            }
            let gradient = delta * cov.inverse();
            let scale = gradient
                .to_cols_array()
                .iter()
                .map(|x| x * x)
                .sum::<f32>()
                .sqrt()
                .max(0.65);
            let basis = Mat3::IDENTITY + gradient * (0.65 / scale);
            Mat4::from_translation(c + shift / mass)
                * Mat4::from_mat3(basis)
                * Mat4::from_translation(-c)
        });
        (torn, deformation)
    }
}

// Earliest contact in relative space, including movement by the other ship.
fn contact(offset: Vec3, travel: Vec3, radius: f32) -> Option<f32> {
    let c = offset.length_squared() - radius * radius;
    if c <= 0. {
        return Some(0.);
    }
    let b = offset.dot(travel);
    let disc = b * b - travel.length_squared() * c;
    if b >= 0. || disc < 0. {
        return None;
    }
    let t = c / (-b + disc.sqrt());
    (t <= 1.).then_some(t)
}
impl Cage {
    // Sweep the round against node spheres and the shafts between them.
    // The node spheres cover both end caps of each finite cylinder.
    pub fn contact(&self, origin: Vec3, ray: Vec3, extra: f32) -> Option<f32> {
        let t = self
            .nodes
            .iter()
            .filter_map(|n| contact(origin - n.p, ray, n.radius + extra));
        let shafts = self.beams.iter().filter_map(|e| {
            let a = &self.nodes[e.a];
            let b = &self.nodes[e.b];
            let axis = b.p - a.p;
            let p = origin - a.p;
            let u = axis.normalize();
            let t = contact(
                p - u * p.dot(u),
                ray - u * ray.dot(u),
                a.radius.min(b.radius) + extra,
            )?;
            (0.0..=axis.length_squared())
                .contains(&(p + t * ray).dot(axis))
                .then_some(t)
        });
        t.chain(shafts).min_by(f32::total_cmp)
    }
    pub fn links(&self) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
        self.beams
            .iter()
            .map(|e| (self.nodes[e.a].p, self.nodes[e.b].p))
    }
}
#[test]
fn wing_strikes() {
    for (i, cage) in CAGES.iter().enumerate() {
        for (side, region) in [(-1., 3), (1., 4)] {
            let hit = cage
                .nodes
                .iter()
                .max_by(|a, b| (side * a.p.x).total_cmp(&(side * b.p.x)))
                .unwrap()
                .p;
            let (mask, skin) = cage.crush(hit, vec3(-side * 0.83, 0., 0.39), false);
            assert!(skin.iter().all(|m| m.is_finite() && m.determinant() > 0.));
            assert_ne!(mask & (1 << region), 0, "{i} {side} {mask}");
            assert_eq!(mask & (1 << (7 - region)), 0);
        }
    }
}

#[test]
fn narrow_spar_and_near_miss() {
    for c in CAGES.iter() {
        let tip = c
            .nodes
            .iter()
            .max_by(|a, b| a.p.x.total_cmp(&b.p.x))
            .unwrap()
            .p;
        let ray = Vec3::Y * 8.;
        let t = c.contact(tip - Vec3::Y * 4., ray, 0.).unwrap();
        assert!((0.44..0.5).contains(&t));
        assert!(c.contact(tip - Vec3::Y * 4. + Vec3::X, ray, 0.).is_none());
        let (a, b) = c.links().nth(4).unwrap();
        assert!(c.contact((a + b) * 0.5 - Vec3::Y * 4., ray, 0.).is_some());
    }
}
