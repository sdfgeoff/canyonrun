// A fighter's indexed GLB line mesh is both the contact cage and the beam graph.
use glam::*;

// All nodes have equal mass. Radius is the sweep tolerance for the whole mesh.
pub const RADIUS: f32 = 0.28;
const STIFFNESS: f32 = 0.78;
const YIELD: f32 = 0.047;
const BREAK: f32 = 0.09;

pub struct Cage {
    pub nodes: Vec<Vec3>,
    beams: Vec<[usize; 2]>,
    pub inertia: Vec3,
    root: usize,
}
pub struct Fragment {
    pub pivot: Vec3,
    pub shape: Mat4,
}
pub struct Damage {
    // Fragment zero contains the node nearest the aircraft origin.
    pub owner: Vec<usize>,
    pub fragments: Vec<Fragment>,
    broken: Vec<bool>,
}
impl Damage {
    pub fn attached(&self, i: usize) -> bool {
        self.owner[i] == 0
    }
}

impl Cage {
    pub fn new(nodes: Vec<Vec3>, indices: Vec<u32>) -> Self {
        assert!(!nodes.is_empty() && nodes.iter().all(|p| p.is_finite()));
        assert!(indices.len().is_multiple_of(2));
        let beams = indices
            .chunks_exact(2)
            .map(|pair| {
                let a = pair[0] as usize;
                let b = pair[1] as usize;
                assert!(nodes[a].distance(nodes[b]) > 0.001);
                [a, b]
            })
            .collect::<Vec<_>>();
        let inertia = nodes
            .iter()
            .map(|&p| Vec3::splat(p.length_squared()) - p * p)
            .sum::<Vec3>()
            / nodes.len() as f32;
        let mut cage = Self {
            nodes,
            beams,
            inertia: inertia.max(Vec3::splat(0.01)),
            root: 0,
        };
        cage.root = cage.nearest(Vec3::ZERO);
        assert_eq!(
            cage.components(&vec![false; cage.beams.len()]).1.len(),
            1,
            "disconnected physics mesh"
        );
        cage
    }
    pub fn nearest(&self, p: Vec3) -> usize {
        self.nodes
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
            .unwrap()
            .0
    }
    fn components(&self, broken: &[bool]) -> (Vec<usize>, Vec<Vec<usize>>) {
        assert_eq!(broken.len(), self.beams.len());
        let mut adj = vec![Vec::new(); self.nodes.len()];
        for (&[a, b], &cut) in self.beams.iter().zip(broken) {
            if !cut {
                adj[a].push(b);
                adj[b].push(a);
            }
        }
        let mut owner = vec![usize::MAX; adj.len()];
        let mut groups = vec![];
        for seed in std::iter::once(self.root).chain(0..adj.len()) {
            if owner[seed] != usize::MAX {
                continue;
            }
            let mut group = vec![seed];
            owner[seed] = groups.len();
            let mut i = 0;
            while i < group.len() {
                for &j in &adj[group[i]] {
                    if owner[j] == usize::MAX {
                        owner[j] = groups.len();
                        group.push(j);
                    }
                }
                i += 1;
            }
            groups.push(group);
        }
        (owner, groups)
    }

    // Each surviving connected component gets one fitted transform. The
    // regularizer keeps a thin spar or a single free node well conditioned.
    fn fit(&self, group: &[usize], x: &[Vec3]) -> Fragment {
        let count = group.len() as f32;
        let c = group.iter().map(|&i| self.nodes[i]).sum::<Vec3>() / count;
        let mut cov = Mat3::IDENTITY * 0.35;
        let mut delta = Mat3::ZERO;
        let mut shift = Vec3::ZERO;
        for &i in group {
            let r = self.nodes[i] - c;
            let u = x[i] - self.nodes[i];
            let outer = |v: Vec3| Mat3::from_cols(v * r.x, v * r.y, v * r.z);
            cov += outer(r);
            delta += outer(u);
            shift += u;
        }
        let gradient = delta * cov.inverse();
        let scale = gradient
            .to_cols_array()
            .iter()
            .map(|v| v * v)
            .sum::<f32>()
            .sqrt()
            .max(0.65);
        let basis = Mat3::IDENTITY + gradient * (0.65 / scale);
        let pivot = c + shift / count;
        let shape =
            Mat4::from_translation(pivot) * Mat4::from_mat3(basis) * Mat4::from_translation(-c);
        Fragment { pivot, shape }
    }

    // Resolve a point load or a radial shock. A follow-up impact can break
    // more links in the surviving body but can never weld old ones together.
    pub fn crush(&self, hit: Vec3, load: Vec3, radial: bool, prior: Option<&Damage>) -> Damage {
        let mut broken = prior.map_or_else(|| vec![false; self.beams.len()], |p| p.broken.clone());
        let mut x: Vec<_> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, &p)| {
                if prior.is_some_and(|d| !d.attached(i)) {
                    return p;
                }
                let d = p - hit;
                let force = if radial {
                    d.normalize_or(Vec3::Y) * load.length()
                } else {
                    load
                };
                p + force / (1. + d.length_squared() * if radial { 0.35 } else { 1.4 })
            })
            .collect();
        let mut rest = Vec::with_capacity(self.beams.len());
        for (k, &[a, b]) in self.beams.iter().enumerate() {
            let length = self.nodes[a].distance(self.nodes[b]);
            let strain = x[a].distance(x[b]) / length - 1.;
            broken[k] |= strain.abs() >= BREAK;
            let plastic = (strain.abs() - YIELD).max(0.) * strain.signum();
            rest.push(length * (1. + plastic));
        }
        for _ in 0..6 {
            for (k, &[a, b]) in self.beams.iter().enumerate() {
                if broken[k] {
                    continue;
                }
                let d = x[b] - x[a];
                let adjust = (d - d.normalize_or_zero() * rest[k]) * (STIFFNESS * 0.5);
                x[a] += adjust;
                x[b] -= adjust;
            }
        }
        let (owner, groups) = self.components(&broken);
        let fragments = groups
            .iter()
            .map(|g| {
                let mut f = self.fit(g, &x);
                if let Some(old) = prior {
                    let previous = old.fragments[old.owner[g[0]]].shape;
                    f.shape = previous * f.shape;
                    f.pivot = previous.transform_point3(f.pivot);
                }
                f
            })
            .collect();
        Damage {
            owner,
            fragments,
            broken,
        }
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
            .filter_map(|n| contact(origin - *n, ray, RADIUS + extra));
        let shafts = self.beams.iter().filter_map(|e| {
            let a = self.nodes[e[0]];
            let b = self.nodes[e[1]];
            let axis = b - a;
            let p = origin - a;
            let u = axis.normalize();
            let t = contact(p - u * p.dot(u), ray - u * ray.dot(u), RADIUS + extra)?;
            (0.0..=axis.length_squared())
                .contains(&(p + t * ray).dot(axis))
                .then_some(t)
        });
        t.chain(shafts).min_by(f32::total_cmp)
    }
    pub fn links(&self) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
        self.beams
            .iter()
            .map(|e| (self.nodes[e[0]], self.nodes[e[1]]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset::cage;
    #[test]
    fn wing_stays_attached_until_last_alternate_path_fails() {
        for i in 0..crate::sim::FIGHTERS {
            let c = cage(i);
            // Exercise the actual GLB graph. These indices identify the
            // left spar, its two roots and the three engine braces.
            let mut cuts = vec![false; c.beams.len()];
            for (j, [a, b]) in [[9, 0], [10, 1], [10, 11], [9, 12], [16, 12]]
                .into_iter()
                .enumerate()
            {
                let k = c
                    .beams
                    .iter()
                    .position(|e| *e == [a, b] || *e == [b, a])
                    .unwrap();
                cuts[k] = true;
                let (owner, groups) = c.components(&cuts);
                assert_eq!(groups.len(), if j == 4 { 2 } else { 1 });
                assert_eq!(owner[7] == 0, j != 4);
                assert_eq!(owner[20], 0);
            }
        }
    }
    #[test]
    fn a_cut_inside_a_wing_can_release_just_the_tip() {
        for i in 0..crate::sim::FIGHTERS {
            let c = cage(i);
            let cuts = c
                .beams
                .iter()
                .map(|edge| edge.contains(&7))
                .collect::<Vec<_>>();
            let (owner, groups) = c.components(&cuts);
            assert_eq!(groups.len(), 2);
            assert_eq!(groups[owner[7]], vec![7]);
            assert_eq!(owner[8], 0);
        }
    }
    #[test]
    fn wing_strikes() {
        for i in 0..crate::sim::FIGHTERS {
            let c = cage(i);
            for side in [-1., 1.] {
                let tip = c.nearest(Vec3::X * side * 100.);
                let opposite = c.nearest(Vec3::X * (-side) * 100.);
                let d = c.crush(c.nodes[tip], vec3(-side * 0.83, 0., 0.39), false, None);
                assert!(d
                    .fragments
                    .iter()
                    .all(|f| f.shape.is_finite() && f.shape.determinant() > 0.));
                assert!(d.attached(opposite));
                // A tip can retain a diagonal brace even when its neighbours break.
                let detached: Vec<_> = c
                    .nodes
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| !d.attached(*j))
                    .collect();
                assert!(!detached.is_empty());
                assert!(detached.iter().all(|(_, p)| p.x * side > 0.));
                for (k, &[a, b]) in c.beams.iter().enumerate() {
                    if !d.broken[k] {
                        assert_eq!(d.owner[a], d.owner[b]);
                    }
                }
                let second = c.crush(Vec3::ZERO, Vec3::Y * 1.6, true, Some(&d));
                for (j, _) in detached {
                    assert!(!second.attached(j));
                }
            }
        }
    }
    #[test]
    fn narrow_spar_and_near_miss() {
        for ship in 0..crate::sim::FIGHTERS {
            let c = cage(ship);
            let tip = c.nodes[c.nearest(Vec3::X * 100.)];
            let ray = Vec3::Y * 8.;
            let t = c.contact(tip - Vec3::Y * 4., ray, 0.).unwrap();
            assert!((0.44..0.5).contains(&t));
            assert!(c.contact(tip - Vec3::Y * 4. + Vec3::X, ray, 0.).is_none());
            let (a, b) = c.links().nth(4).unwrap();
            assert!(c.contact((a + b) * 0.5 - Vec3::Y * 4., ray, 0.).is_some());
        }
    }
}
