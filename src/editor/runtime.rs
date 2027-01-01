// Shared, immutable snapshot for a race or an editor playtest.
use super::*;
use crate::sim::Pickup;
pub fn catalog() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("art/terrain");
    let mut entries: Vec<_> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if path.extension()? != "json" {
                return None;
            }
            let d: Description = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
            (d.course.end() > d.course.start)
                .then_some((d.course.menu_order.unwrap_or(u32::MAX), path))
        })
        .collect();
    entries.sort();
    entries.into_iter().map(|(_, p)| p).collect()
}
pub struct Track {
    // Collision borrows these vertices during load. GPU upload consumes
    // the decoded pixels once, on the thread owning the GL context.
    pending: std::sync::Mutex<HashMap<PathBuf, props::Model>>,
    doc: Doc,
    route: Vec<Vec3>,
    distances: Vec<f32>,
    pub load_error: std::sync::OnceLock<String>,
    pub length: f32,
    pub ceiling: f32,
    pub environment: crate::lighting::Environment,
    bounds: Vec<Node>,
    objects: Vec<[Vec3; 3]>,
}
struct Node {
    lo: Vec3,
    hi: Vec3,
    skip: usize,
    leaf: Leaf,
}
enum Leaf {
    Branch,
    Grid([usize; 4]),
    Faces(usize, usize),
}
impl Track {
    pub fn load(path: &Path) -> Result<Arc<Self>, String> {
        let doc = files::load(path)?;
        if doc.d.materials.is_empty()
            || doc.d.materials.iter().any(|m| {
                !m.color.is_file()
                    || [m.height.as_ref(), m.normal.as_ref(), m.orm.as_ref()]
                        .into_iter()
                        .flatten()
                        .any(|p| !p.is_file())
            })
            || doc.d.background.as_ref().is_some_and(|p| !p.is_file())
        {
            return Err("Missing level texture".into());
        }
        let mut models = HashMap::new();
        let plane = doc.d.course.environment.water.flood.then(water_model);
        for path in doc.d.course.model_paths(plane.as_ref()) {
            if !models.contains_key(path) {
                models.insert(path.to_owned(), Rc::new(props::Model::decode(path)?));
            }
        }
        let track = Self::build(&doc, &models)?;
        *track.pending.lock().unwrap() = models
            .into_iter()
            .map(|(p, m)| (p, Rc::into_inner(m).unwrap()))
            .collect();
        Ok(track)
    }
    pub fn standard(k: usize) -> Arc<Self> {
        #[cfg(test)]
        {
            static MAPS: std::sync::LazyLock<Vec<std::sync::OnceLock<Arc<Track>>>> =
                std::sync::LazyLock::new(|| {
                    catalog()
                        .iter()
                        .map(|_| std::sync::OnceLock::new())
                        .collect()
                });
            MAPS[k]
                .get_or_init(|| Self::load(&catalog()[k]).unwrap())
                .clone()
        }
        #[cfg(not(test))]
        Self::load(&catalog()[k]).unwrap()
    }
    pub(super) fn build(
        doc: &Doc,
        models: &HashMap<PathBuf, Rc<props::Model>>,
    ) -> Result<Arc<Self>, String> {
        let c = &doc.d.course;
        if c.end() <= c.start {
            return Err("Set distinct start and finish nodes".into());
        }
        let route = c.flight();
        let mut distances = vec![0.];
        for ab in route.windows(2) {
            let len = ab[0].distance(ab[1]);
            if len < 0.001 {
                return Err("Separate coincident route nodes".into());
            }
            distances.push(distances.last().unwrap() + len);
        }
        let start = distances[c.start];
        for d in &mut distances {
            *d -= start
        }
        let mut t = Self {
            pending: Default::default(),
            load_error: Default::default(),
            length: distances[c.end()],
            route,
            distances,
            ceiling: c.ceiling,
            environment: c.environment,
            doc: doc.clone(),
            bounds: vec![],
            objects: vec![],
        };
        t.grid_node(0, 0, doc.grid.width - 1, doc.grid.height - 1);
        for item in &c.props {
            models[&item.path].collision(item, c.environment.water, &mut t.objects);
        }
        if !t.objects.is_empty() {
            t.object_node(0, t.objects.len())
        }
        Ok(Arc::new(t))
    }
    pub fn drops(&self) -> Vec<Pickup> {
        self.doc
            .d
            .course
            .pickups
            .iter()
            .map(|d| Pickup {
                p: d.pos.into(),
                ammo: d.ammo,
                delay: 0.,
            })
            .collect()
    }
    pub fn at(&self, d: f32) -> (Vec3, Vec3) {
        let i = self
            .distances
            .partition_point(|&x| x < d || (x == d && d != self.length))
            .clamp(1, self.route.len() - 1);
        let dir = (self.route[i] - self.route[i - 1]).normalize();
        (self.route[i - 1] + dir * (d - self.distances[i - 1]), dir)
    }
    pub fn approach(&self, u: f32, cruise: f32) -> (Vec3, Vec3) {
        let start = self.doc.d.course.start;
        if start == 0 || u <= 0. {
            return self.at(-3. * cruise * u);
        }
        // Keep the three-second countdown and reach the line at this ship's cruise speed.
        let ratio = 3. * cruise / -self.distances[0];
        let d = self.distances[0] * (ratio * u / (1. - u + ratio * u));
        let i = self.distances[..=start]
            .partition_point(|&x| x < d)
            .clamp(1, start);
        // Hermite segments share unit tangents, including the first racing heading.
        let edge = |k: usize| (self.route[k + 1] - self.route[k]).normalize();
        let tangent = |k: usize| {
            if k == 0 || k == start {
                edge(k)
            } else {
                (edge(k - 1) + edge(k)).normalize_or(edge(k))
            }
        };
        let length = self.distances[i] - self.distances[i - 1];
        let t = (d - self.distances[i - 1]) / length;
        let a = self.route[i - 1];
        let delta = self.route[i] - a;
        let b = tangent(i - 1) * length;
        let end = tangent(i) * length;
        let c = 3. * delta - 2. * b - end;
        let e = b + end - 2. * delta;
        (
            a + t * (b + t * (c + t * e)),
            (b + t * (2. * c + 3. * t * e)).normalize_or(edge(i - 1)),
        )
    }
    pub fn departure(&self, d: f32) -> Vec3 {
        let extra = (d - self.distances.last().unwrap()).max(0.);
        self.at(d).0 + Vec3::Y * extra * 0.42
    }
    pub fn project(&self, p: Vec3, last: f32) -> f32 {
        // Search only adjacent segments so crossing a hairpin cannot skip the route.
        let mut best = f32::INFINITY;
        let mut result = last;
        let lo = self
            .distances
            .partition_point(|&x| x < last - 32.)
            .saturating_sub(1)
            .max(self.doc.d.course.start);
        for i in lo..self.doc.d.course.end() {
            let d = self.distances[i];
            if d > last + 32. {
                break;
            }
            let v = self.route[i + 1] - self.route[i];
            let f = ((p - self.route[i]).dot(v) / v.length_squared()).clamp(0., 1.);
            let dist = p.distance_squared(self.route[i] + v * f);
            if dist < best {
                best = dist;
                result = d + f * v.length()
            }
        }
        result.min(self.length)
    }
    fn node(&mut self) -> usize {
        let i = self.bounds.len();
        self.bounds.push(Node {
            lo: Vec3::splat(f32::INFINITY),
            hi: Vec3::splat(f32::NEG_INFINITY),
            skip: i + 1,
            leaf: Leaf::Branch,
        });
        i
    }
    fn branch(&mut self, i: usize, j: usize) {
        self.bounds[i].lo = self.bounds[i + 1].lo.min(self.bounds[j].lo);
        self.bounds[i].hi = self.bounds[i + 1].hi.max(self.bounds[j].hi);
        self.bounds[i].skip = self.bounds.len()
    }
    fn grid_node(&mut self, x: usize, y: usize, w: usize, h: usize) {
        let i = self.node();
        if w <= 4 && h <= 4 {
            let n = &mut self.bounds[i];
            n.leaf = Leaf::Grid([x, y, w, h]);
            for r in y..=y + h {
                for col in x..=x + w {
                    let p = self.doc.grid.points[r * self.doc.grid.width + col].truncate();
                    n.lo = n.lo.min(p);
                    n.hi = n.hi.max(p);
                }
            }
            return;
        }
        let (a, b) = if w > h { (w / 2, 0) } else { (0, h / 2) };
        self.grid_node(x, y, if a > 0 { a } else { w }, if b > 0 { b } else { h });
        let j = self.bounds.len();
        self.grid_node(x + a, y + b, w - a, h - b);
        self.branch(i, j)
    }
    fn object_node(&mut self, a: usize, b: usize) {
        let i = self.node();
        let n = &mut self.bounds[i];
        for &p in self.objects[a..b].iter().flatten() {
            n.lo = n.lo.min(p);
            n.hi = n.hi.max(p)
        }
        if b - a <= 12 {
            n.leaf = Leaf::Faces(a, b);
            return;
        }
        let axis = (n.hi - n.lo).max_position();
        let m = (a + b) / 2;
        self.objects[a..b].select_nth_unstable_by(m - a, |a, b| a[0][axis].total_cmp(&b[0][axis]));
        self.object_node(a, m);
        let j = self.bounds.len();
        self.object_node(m, b);
        self.branch(i, j)
    }
    pub fn near_floor(&self, p: Vec3, height: f32) -> bool {
        self.sweep(p, p - Vec3::Y * height, 0.)
            .is_some_and(|(_, n)| n.y > 0.01)
    }
    pub fn sweep(&self, p: Vec3, end: Vec3, r: f32) -> Option<(f32, Vec3)> {
        let lo = p.min(end) - r;
        let hi = p.max(end) + r;
        let mut best = 1.01;
        let mut normal = Vec3::ZERO;
        let mut test = |[a, b, c]: [Vec3; 3]| {
            let u = b - a;
            let v = c - a;
            let mut n = u.cross(v).normalize_or_zero();
            let mut h = n.dot(p - a);
            if h < 0. {
                n = -n;
                h = -h
            }
            let speed = n.dot(p - end);
            if h > r && speed <= 0. {
                return;
            }
            let t = if h <= r { 0. } else { (h - r) / speed };
            if t > 1. || t >= best {
                return;
            }
            let q = p.lerp(end, t) - a;
            let cross = u.cross(v);
            let s = q.cross(v).dot(cross);
            let f = u.cross(q).dot(cross);
            if s >= 0. && f >= 0. && s + f <= cross.length_squared() && n != Vec3::ZERO {
                best = t;
                normal = n
            }
        };
        let mut i = 0;
        let grid = &self.doc.grid;
        while i < self.bounds.len() {
            let n = &self.bounds[i];
            if lo.cmpgt(n.hi).any() || hi.cmplt(n.lo).any() {
                i = n.skip;
                continue;
            }
            match n.leaf {
                Leaf::Branch => {}
                Leaf::Grid([x, y, w, h]) => {
                    for row in y..y + h {
                        for col in x..x + w {
                            let a = row * grid.width + col;
                            let b = a + grid.width;
                            let [a, b, c, d] =
                                [a, a + 1, b + 1, b].map(|j| grid.points[j].truncate());
                            test([a, b, c]);
                            test([a, c, d])
                        }
                    }
                }
                Leaf::Faces(a, b) => {
                    for &face in &self.objects[a..b] {
                        test(face)
                    }
                }
            }
            i += 1;
        }
        let water = self.environment.water;
        if water.flood {
            let y = water.level + r;
            if p.y <= y {
                return Some((0., Vec3::Y));
            }
            if end.y <= y {
                let t = (p.y - y) / (p.y - end.y);
                if t < best {
                    return Some((t, Vec3::Y));
                }
            }
        }
        (best <= 1.).then_some((best, normal))
    }
}
impl Track {
    pub fn draw(self: &Arc<Self>, g: &mut Gfx, eye: Vec3, look: Vec3, time: f32) {
        if self.load_error.get().is_some() {
            return;
        }
        if !g
            .field
            .as_ref()
            .is_some_and(|t| Arc::ptr_eq(&t.grid, &self.doc.grid))
        {
            let result = unsafe {
                Terrain::build(
                    &g.gl,
                    Path::new("."),
                    self.doc.d.clone(),
                    Some(self.doc.grid.clone()),
                )
            };
            let t = match result {
                Ok(t) => t,
                Err(e) => {
                    let _ = self.load_error.set(e);
                    return;
                }
            };
            if let Some(old) = g.field.replace(t) {
                unsafe { old.dispose(&g.gl) }
            }
            g.placement_cache = Default::default();
            for m in g.scene_models.drain().map(|(_, m)| m) {
                if let Ok(m) = Rc::try_unwrap(m) {
                    m.dispose(&g.gl)
                }
            }
            let mut pending = std::mem::take(&mut *self.pending.lock().unwrap());
            let plane = self.environment.water.flood.then(water_model);
            for path in self.doc.d.course.model_paths(plane.as_ref()) {
                if g.scene_models.contains_key(path) {
                    continue;
                }
                // Re-entering a previously evicted track can require another decode.
                let result = match pending.remove(path) {
                    Some(m) => m.upload(&g.gl),
                    None => props::Model::load(&g.gl, path),
                };
                match result {
                    Ok(model) => {
                        g.scene_models.insert(path.to_owned(), Rc::new(model));
                    }
                    Err(e) => {
                        let _ = self.load_error.set(format!("{}: {e}", path.display()));
                        return;
                    }
                }
            }
        }
        g.field.as_mut().unwrap().repeat = true;
        let models = std::mem::take(&mut g.scene_models);
        let course = &self.doc.d.course;
        if !g.placement_cache.0.ptr_eq(&Arc::downgrade(self)) {
            let mut parts = Vec::new();
            for item in &course.props {
                if let Some(model) = models.get(&item.path) {
                    model.place(&mut parts, item, course.environment.water);
                }
            }
            parts.sort_by_key(|part| part.vao);
            g.placement_cache = (Arc::downgrade(self), parts);
        }
        g.scenery.extend(g.placement_cache.1.iter().filter(|p| {
            eye.distance_squared(p.transform.w_axis.truncate())
                <= crate::render::VIEW_DISTANCE.powi(2)
        }));
        course.scene(
            g,
            &models,
            Camera {
                eye: eye.into(),
                target: look.into(),
            },
            time >= 0.,
            time,
            false,
        );
        g.scene_models = models;
    }
}
impl Course {
    fn model_paths<'a>(&'a self, plane: Option<&'a PathBuf>) -> impl Iterator<Item = &'a PathBuf> {
        self.props.iter().map(|p| &p.path).chain(plane)
    }
    pub(super) fn scene(
        &self,
        g: &mut Gfx,
        models: &HashMap<PathBuf, Rc<props::Model>>,
        camera: Camera,
        launched: bool,
        time: f32,
        editing: bool,
    ) {
        use crate::hardware::Kind::*;
        let eye = Vec3::from(camera.eye);
        camera.sky(g);
        g.light.environment = self.environment;
        if editing {
            for item in &self.props {
                if eye.distance_squared(item.pos.into()) > crate::render::VIEW_DISTANCE.powi(2) {
                    continue;
                }
                if let Some(m) = models.get(&item.path) {
                    m.place(&mut g.scenery, item, self.environment.water)
                }
            }
            g.scenery.sort_by_key(|part| part.vao);
        }
        if self.environment.water.flood {
            let path = water_model();
            if let Some(m) = models.get(&path) {
                m.draw(
                    g,
                    &Prop {
                        path,
                        pos: [eye.x, self.environment.water.level, eye.z],
                        rotation: [0.; 3],
                        scale: crate::render::VIEW_DISTANCE / 64.,
                    },
                );
            }
        }
        if editing {
            for d in &self.pickups {
                if eye.distance(d.pos.into()) < 450. {
                    g.pickup(d.pos.into(), d.ammo, time)
                }
            }
        }
        if self.end() > self.start {
            for i in [self.start, self.end()] {
                let p = Vec3::from(self.route[i]);
                if eye.distance(p) > crate::render::VIEW_DISTANCE {
                    continue;
                }
                let f = if i == self.start {
                    Vec3::from(self.route[i + 1]) - p
                } else {
                    p - Vec3::from(self.route[i - 1])
                };
                let right = f.cross(Vec3::Y).normalize_or(Vec3::X);
                let basis = Mat3::from_cols(right, Vec3::Y, right.cross(Vec3::Y));
                let height = (self.ceiling - p.y + 28.).max(30.) / 44.;
                let base = p - Vec3::Y * 28.;
                let scale = basis * Mat3::from_diagonal(vec3(1., height, 1.));
                for side in [-50., 50.] {
                    g.hardware.gate(Pylon, base + right * side, scale);
                }
                if i == self.start {
                    g.hardware
                        .gate(if launched { Go } else { Hold }, base, scale);
                }
                g.hardware
                    .gate(if i == self.start { Start } else { Finish }, base, scale);
            }
        }
        if let Some(y) = g.field.as_ref().and_then(|t| t.ceiling) {
            let center = eye.with_y(y);
            for (x, z) in [
                (-1., -1.),
                (1., -1.),
                (1., 1.),
                (1., 1.),
                (-1., 1.),
                (-1., -1.),
            ] {
                g.translucent
                    .extend((center + vec3(x, 0., z) * 780.).to_array());
                g.translucent.extend([
                    0.,
                    1.,
                    0.,
                    1.,
                    1.,
                    1.,
                    0.,
                    0.,
                    0.,
                    0.,
                    0.,
                    crate::render::Kind::Ceiling.tag(),
                ]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Input, Race};
    fn level(points: &[Vec3]) -> Doc {
        let mut doc = Editor::new().doc;
        doc.d.course.route = points.iter().copied().map(|v| v.to_array()).collect();
        doc.grid = Arc::new(Grid {
            width: 2,
            height: 2,
            points: vec![
                vec4(-200., 0., 200., 0.),
                vec4(1500., 0., 200., 0.),
                vec4(-200., 0., -200., 0.),
                vec4(1500., 0., -200., 0.),
            ],
        });
        doc
    }
    #[test]
    fn ai_boosts_on_a_straight_but_lifts_before_the_bend() {
        for bend in [false, true] {
            let mut doc = level(&[
                vec3(-160., 30., 0.),
                vec3(0., 30., 0.),
                vec3(300., 30., 0.),
                vec3(850., 30., if bend { 180. } else { 0. }),
                vec3(1200., 30., 0.),
            ]);
            doc.d.course.start = 1;
            doc.d.course.finish = Some(3);
            let mut race = Race::on(Track::build(&doc, &HashMap::new()).unwrap(), 0, [0; 4]);
            race.approach(0.);
            race.time = 3.;
            race.step(Default::default());
            assert_eq!(race.pilots[1].burn, !bend);
        }
    }
    #[test]
    fn caldera_fault_flight_path() {
        let map = Track::load(&preset("Caldera Fault")).unwrap();
        // Follow the alternate channels in metre steps, then check that
        // projection has caught up at the rejoin despite the lateral detour.
        for (start, end, offset) in [(1100, 3200, 227.), (12000, 13600, -191.)] {
            let mut previous = None;
            let mut progress = 0.;
            for station in start - 60..=end + 60 {
                let z = station as f32;
                let i = map.route.partition_point(|p| -p.z < z);
                let (a, b) = (map.route[i - 1], map.route[i]);
                let center = a.lerp(b, (z + a.z) / (a.z - b.z));
                let u = ((station - start) as f32 / (end - start) as f32).clamp(0., 1.);
                let point = center + Vec3::X * offset * (u * std::f32::consts::PI).sin().powi(2);
                if let Some(last) = previous {
                    assert!(
                        map.sweep(last, point, 8.).is_none(),
                        "branch at {station} m"
                    );
                } else {
                    progress = map.distances[i - 1] + a.distance(center);
                }
                progress = map.project(point, progress);
                previous = Some(point);
            }
            assert!(map.at(progress).0.distance(previous.unwrap()) < 1.);
        }
        check_flight(map);
    }
    #[test]
    fn sunbreak_flooded_flight_path() {
        let map = Track::load(&preset("Sunbreak Gorge")).unwrap();
        assert!(map.environment.water.flood);
        assert_eq!(map.environment.water.level, 0.);
        assert!(map
            .doc
            .d
            .course
            .props
            .iter()
            .all(|p| !p.path.ends_with("water.glb")));
        check_flight(map);
    }
    #[test]
    fn standard_flight_paths() {
        for k in 0..catalog().len() {
            check_flight(Track::standard(k));
        }
    }
    fn check_flight(map: Arc<Track>) {
        for item in map.drops() {
            let p = item.p;
            assert!(
                map.sweep(p + Vec3::Z * 5., p - Vec3::Z * 5., 3.).is_none(),
                "pickup at {p:?}"
            );
        }
        for pair in map.route.windows(2) {
            assert!(map.sweep(pair[0], pair[1], 8.).is_none(), "{pair:?}");
        }
        let mut preview = crate::game::Game::playtest(map);
        for _ in 0..(180. / crate::sim::DT) as usize {
            preview.update(crate::sim::DT, [Input::default(); 4]);
            if preview.race.done() {
                return;
            }
        }
        panic!("AI race failed to finish");
    }
    #[test]
    fn eastbound_preview_and_race_use_same_markers() {
        let mut doc = level(&[
            vec3(-160., 78., 0.),
            vec3(0., 30., 0.),
            vec3(540., 30., 0.),
            vec3(1040., 30., 0.),
            vec3(1700., 240., 0.),
        ]);
        doc.d.course.start = 1;
        doc.d.course.finish = Some(3);
        let map = Track::build(&doc, &HashMap::new()).unwrap();
        let mut preview = crate::game::Game::playtest(map.clone());
        let mut player = Race::on(map, 2, [0; 4]);
        player.approach(0.);
        assert_eq!(player.pilots[0].velocity, Vec3::X * crate::sim::CRUISE);
        for _ in 0..1200 {
            preview.update(crate::sim::DT, [Input::default(); 4]);
            if !player.done() {
                player.step([Input::default(); 4]);
            }
        }
        assert!(player.done());
        assert!(preview.race.done());
        for a in &preview.race.pilots {
            assert!(a.p.x > 1040. && a.p.y > 30.)
        }
    }
    #[test]
    fn sweep_intersects_grid_in_both_directions() {
        let map = Track::build(&level(&[Vec3::Y, Vec3::ONE]), &HashMap::new()).unwrap();
        for dir in [Vec3::Y, Vec3::NEG_Y] {
            let (t, n) = map.sweep(dir * 12., -dir * 12., 0.).unwrap();
            assert_eq!(t, 0.5);
            assert_eq!(n, dir);
        }
    }
    #[test]
    fn clearance_moves_with_liquid_level() {
        for y in [-35., 20.] {
            let mut doc = level(&[Vec3::Y, Vec3::ONE]);
            doc.d.course.environment.water.level = y;
            doc.d.course.environment.water.flood = true;
            let t = Track::build(&doc, &HashMap::new()).unwrap();
            assert!(t.near_floor(vec3(9000., y + 7., 0.), 8.));
            assert!(!t.near_floor(vec3(9000., y + 9., 0.), 8.));
        }
    }
    #[test]
    fn flood_surface_matches_mirror_and_collision() {
        let mut doc = level(&[Vec3::Y, Vec3::ONE]);
        let w = &mut doc.d.course.environment.water;
        w.level = 5.;
        w.flood = true;
        assert_eq!(w.mirror().transform_point3(Vec3::Y * 6.), Vec3::Y * 4.);
        let track = Track::build(&doc, &HashMap::new()).unwrap();
        for x in [0., 9000.] {
            let start = vec3(x, 12., 0.);
            assert_eq!(
                track.sweep(start, start - Vec3::Y * 12., 1.),
                Some((0.5, Vec3::Y))
            );
            assert!(track.sweep(start, start - Vec3::Y * 5., 1.).is_none());
        }
    }
    #[test]
    fn reject_degenerate_race() {
        for route in [vec![], vec![Vec3::ZERO], vec![Vec3::ONE; 2]] {
            assert!(Track::build(&level(&route), &HashMap::new()).is_err())
        }
    }
    #[test]
    fn passing_a_nearby_return_leg_does_not_skip_a_bend() {
        let map = Track::build(
            &level(&[
                Vec3::ZERO,
                Vec3::X * 900.,
                vec3(900., 0., 20.),
                Vec3::Z * 20.,
            ]),
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(map.project(vec3(80., 0., 19.), 78.), 80.);
    }
}
