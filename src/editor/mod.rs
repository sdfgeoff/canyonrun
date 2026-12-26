mod files;
mod import;
mod props;
use crate::{
    field::{Camera, Description, Grid, Material, Terrain},
    render::Gfx,
};
mod ui;
use glam::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};
type Point = [f32; 3];
#[derive(Clone, Serialize, Deserialize)]
struct Prop {
    path: PathBuf,
    pos: Point,
    rotation: Point,
    scale: f32,
}
#[derive(Clone, Serialize, Deserialize)]
struct DropSite {
    pos: Point,
    ammo: bool,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Course {
    ceiling: f32,
    approach: Vec<Point>,
    route: Vec<Point>,
    departure: Vec<Point>,
    pickups: Vec<DropSite>,
    props: Vec<Prop>,
}
impl Default for Course {
    fn default() -> Self {
        Self {
            ceiling: 160.,
            approach: vec![],
            route: vec![],
            departure: vec![],
            pickups: vec![],
            props: vec![],
        }
    }
}
impl Course {
    fn flight(&self) -> Vec<Vec3> {
        self.approach
            .iter()
            .copied()
            .map(Vec3::from)
            .chain(
                self.route
                    .iter()
                    .map(|p| vec3(p[0], p[1].min(self.ceiling), p[2])),
            )
            .chain(self.departure.iter().copied().map(Vec3::from))
            .collect()
    }
}
fn sample(path: &[Vec3], mut dist: f32) -> Option<(Vec3, Vec3)> {
    for pair in path.windows(2) {
        let seg = pair[1] - pair[0];
        let length = seg.length();
        if length < 0.001 {
            continue;
        }
        if dist <= length {
            return Some((pair[0] + seg * (dist / length), seg / length));
        }
        dist -= length
    }
    None
}
#[derive(Clone)]
struct Doc {
    d: Description,
    grid: Arc<Grid>,
}
const TOOLS: [&str; 6] = [
    "Terrain",
    "Assets",
    "Pickups",
    "Approach",
    "Route",
    "Departure",
];
enum Request {
    Menu,
    Open(PathBuf),
    Track(usize),
    New,
}
pub struct Editor {
    input: ui::Pointer,
    panel: usize,
    drag: Option<(usize, Vec2)>,
    mode: usize,
    doc: Doc,
    path: Option<PathBuf>,
    cam: Camera,
    terrain: Option<Terrain>,
    models: HashMap<PathBuf, props::Model>,
    asset: Option<PathBuf>,
    tool: usize,
    brush: usize,
    layer: usize,
    radius: f32,
    strength: f32,
    height: f32,
    selected: Option<usize>,
    ammo: bool,
    painting: bool,
    undo: Vec<Doc>,
    redo: Vec<Doc>,
    dirty: bool,
    pending: Option<Request>,
    pub exit: bool,
    status: String,
    preview: Option<f32>,
    speed: f32,
    dimensions: [usize; 2],
    spacing: f32,
}
fn preset(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("art/terrain")
        .join(format!("{name}.json"))
}
fn label(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
impl Editor {
    pub fn new(g: &Gfx) -> Result<Self, String> {
        let path = preset("highland");
        let doc = files::load(&path)?;
        let t = unsafe {
            Terrain::build(&g.gl, Path::new("."), doc.d.clone(), Some(doc.grid.clone()))?
        };
        let mut ed = Self {
            input: Default::default(),
            panel: 0,
            drag: None,
            mode: 0,
            doc,
            path: Some(path),
            cam: t.camera,
            terrain: Some(t),
            models: HashMap::new(),
            asset: None,
            tool: 0,
            brush: 0,
            layer: 0,
            radius: 20.,
            strength: 15.,
            height: 20.,
            selected: None,
            ammo: true,
            painting: false,
            undo: vec![],
            redo: vec![],
            dirty: false,
            pending: None,
            exit: false,
            status: "Ready".into(),
            preview: None,
            speed: 75.,
            dimensions: [257, 513],
            spacing: 2.,
        };
        ed.models_for(g, &ed.doc.d.course.clone())?;
        Ok(ed)
    }
    fn import(&mut self, g: &Gfx, path: &Path) -> Result<(), String> {
        if !self.models.contains_key(path) {
            self.models
                .insert(path.to_owned(), props::Model::load(&g.gl, path)?);
        }
        Ok(())
    }
    fn models_for(&mut self, g: &Gfx, c: &Course) -> Result<(), String> {
        for p in &c.props {
            self.import(g, &p.path)?
        }
        Ok(())
    }
    pub fn dispose(mut self, g: &Gfx) {
        if let Some(t) = self.terrain.take() {
            unsafe { t.dispose(&g.gl) }
        }
        for model in self.models.into_values() {
            model.dispose(&g.gl)
        }
    }
    fn replace(&mut self, g: &Gfx, doc: Doc) -> Result<(), String> {
        self.models_for(g, &doc.d.course)?;
        let t = unsafe {
            Terrain::build(&g.gl, Path::new("."), doc.d.clone(), Some(doc.grid.clone()))?
        };
        if let Some(old) = self.terrain.replace(t) {
            unsafe { old.dispose(&g.gl) }
        }
        self.doc = doc;
        self.selected = None;
        self.drag = None;
        self.mode = 0;
        self.painting = false;
        self.layer = self.layer.min(self.doc.d.materials.len() - 1);
        Ok(())
    }
    fn remember(&mut self, prev: Doc) {
        self.undo.push(prev);
        let limit = (128_000_000 / (self.doc.grid.points.len() * 16)).clamp(1, 32);
        if self.undo.len() > limit {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
        self.status = "Edited".into();
    }
    fn history(&mut self, g: &Gfx, undo: bool) -> Result<(), String> {
        let prev = self.doc.clone();
        if let Some(doc) = if undo {
            self.undo.last()
        } else {
            self.redo.last()
        } {
            self.replace(g, doc.clone())?;
            if undo {
                self.undo.pop();
                self.redo.push(prev)
            } else {
                self.redo.pop();
                self.undo.push(prev)
            }
            self.dirty = true;
        }
        Ok(())
    }
    fn request(&mut self, g: &Gfx, r: Request) -> Result<(), String> {
        if self.dirty {
            self.pending = Some(r);
            return Ok(());
        }
        match r {
            Request::Menu => {
                self.exit = true;
                return Ok(());
            }
            Request::Open(p) => {
                self.replace(g, files::load(&p)?)?;
                self.path = Some(p)
            }
            Request::Track(k) => {
                self.replace(g, import::track(k)?)?;
                self.path = None;
                self.dirty = true;
                self.tool = 4;
                self.height = 20.;
            }
            Request::New => {
                let [width, height] = self.dimensions;
                if width * height > 4_000_000 {
                    return Err("Choose at most four million samples".into());
                }
                let mut d = self.doc.d.clone();
                d.course = Course::default();
                d.spacing = self.spacing;
                d.camera = None;
                d.origin = [-(width as f32 - 1.) * d.spacing * 0.5, 0., 0.];
                let points = (0..width * height)
                    .map(|i| {
                        (Vec3::from(d.origin)
                            + vec3((i % width) as f32, 0., -((i / width) as f32)) * d.spacing)
                            .extend(0.)
                    })
                    .collect();
                self.replace(
                    g,
                    Doc {
                        d,
                        grid: Arc::new(Grid {
                            width,
                            height,
                            points,
                            pin: vec![],
                        }),
                    },
                )?;
                self.path = None;
                self.dirty = true;
            }
        }
        self.cam = self.terrain.as_ref().unwrap().camera;
        self.undo.clear();
        self.redo.clear();
        self.preview = None;
        self.status = "Ready".into();
        Ok(())
    }
    fn save(&mut self, as_new: bool) -> Result<(), String> {
        let path = if as_new || self.path.is_none() {
            let Some(mut p) = files::dialog("Save vector map", "*.json", true)? else {
                return Ok(());
            };
            if p.extension().is_none() {
                p.set_extension("json");
                if p.exists() {
                    return Err(
                        "Choose the existing .json explicitly to confirm replacement".into(),
                    );
                }
            }
            if p.extension().is_none_or(|e| e != "json") {
                return Err("Use a .json filename".into());
            }
            p
        } else {
            self.path.clone().unwrap()
        };
        self.doc.d.camera = Some(self.cam);
        files::save(&self.doc, &path)?;
        self.status = format!("Saved {}", path.display());
        self.path = Some(path);
        self.dirty = false;
        Ok(())
    }
    pub fn close(&mut self) {
        if self.dirty {
            self.pending = Some(Request::Menu)
        } else {
            self.exit = true
        }
    }
    fn apply(&mut self, g: &Gfx, p: Vec3, dt: f32) {
        if !self.painting {
            self.remember(self.doc.clone());
            self.painting = true;
        }
        // Drop the renderer's read-only reference during a stroke. Only the
        // first dab has to clone positions for the undo snapshot.
        let t = self.terrain.as_mut().unwrap();
        t.grid = Arc::new(Grid {
            width: 0,
            height: 0,
            points: vec![],
            pin: vec![],
        });
        let grid = Arc::make_mut(&mut self.doc.grid);
        let w = grid.width;
        let src = (self.brush == 2).then(|| grid.points.clone());
        let mut lo = [w, grid.height];
        let mut hi = [0, 0];
        for (i, v) in grid.points.iter_mut().enumerate() {
            let r = v.truncate().distance(p) / self.radius;
            if r >= 1. {
                continue;
            }
            lo[0] = lo[0].min(i % w);
            lo[1] = lo[1].min(i / w);
            hi[0] = hi[0].max(i % w);
            hi[1] = hi[1].max(i / w);
            let amount = (1. - r * r).powi(2) * self.strength * dt;
            match self.brush {
                0 => v.y += amount,
                1 => v.y -= amount,
                2 => {
                    if i % w != 0 && i % w != w - 1 && i >= w && i + w < src.as_ref().unwrap().len()
                    {
                        let a = src.as_ref().unwrap();
                        let center = (a[i - 1] + a[i + 1] + a[i + w] + a[i - w]) * 0.25;
                        *v = v.lerp(center.with_w(v.w), amount.min(1.));
                    }
                }
                3 => v.w = self.layer as f32,
                4 => v.x += amount,
                5 => v.x -= amount,
                6 => v.z += amount,
                _ => v.z -= amount,
            }
        }
        let t = self.terrain.as_mut().unwrap();
        t.grid = self.doc.grid.clone();
        if lo[0] < w {
            unsafe { t.refresh(&g.gl, lo, hi, self.brush == 3) }
        }
    }
    fn place(&mut self, p: Vec3, moving: bool) {
        let prev = self.doc.clone();
        let c = &mut self.doc.d.course;
        let pos = (p + Vec3::Y * self.height).to_array();
        if let Some(i) = self.selected.filter(|_| moving) {
            match self.tool {
                1 => c.props[i].pos = pos,
                2 => c.pickups[i].pos = pos,
                t => c.path(t)[i] = pos,
            }
        } else {
            self.selected = Some(match self.tool {
                1 => {
                    let Some(path) = self.asset.clone() else {
                        self.status = "Import or select a GLB first".into();
                        return;
                    };
                    c.props.push(Prop {
                        path,
                        pos,
                        rotation: [0.; 3],
                        scale: 1.,
                    });
                    c.props.len() - 1
                }
                2 => {
                    c.pickups.push(DropSite {
                        pos,
                        ammo: self.ammo,
                    });
                    c.pickups.len() - 1
                }
                t => {
                    let path = c.path(t);
                    path.push(pos);
                    path.len() - 1
                }
            })
        }
        self.remember(prev)
    }
    pub fn render(
        &mut self,
        g: &mut Gfx,
        w: i32,
        h: i32,
        dt: f32,
        keys: &std::collections::HashSet<winit::keyboard::KeyCode>,
    ) {
        let mut view = self.cam;
        let mut jet = None;
        if let Some(d) = self.preview {
            let path = self.doc.d.course.flight();
            if let Some((p, dir)) = sample(&path, d) {
                let f = sample(&path, d + 12.).map_or(dir, |(q, _)| (q - p).normalize_or(dir));
                view = Camera {
                    eye: (p - f * 23. + Vec3::Y * 7.).into(),
                    target: (p + f * 12.).into(),
                };
                jet = Some((p, f));
                self.preview = Some(d + self.speed * dt);
            } else {
                self.preview = None
            }
        } else if self.pending.is_none() && !keys.is_empty() {
            self.cam.fly(keys, dt);
            view = self.cam
        }
        std::mem::swap(&mut g.field, &mut self.terrain);
        view.begin(g, w, h);
        if let Some((p, f)) = jet {
            g.model(0, p, Quat::from_rotation_arc(Vec3::NEG_Z, f), 1.);
        }
        for site in &self.doc.d.course.pickups {
            g.model(4 + site.ammo as usize, site.pos.into(), Quat::IDENTITY, 3.4)
        }
        for item in &self.doc.d.course.props {
            self.models[&item.path].draw(g, item)
        }
        let vp = g.world(
            view.eye.into(),
            view.target.into(),
            crate::scene::sky(0),
            1.,
            1.,
        );
        std::mem::swap(&mut g.field, &mut self.terrain);
        let scale = (w as f32 / 1120.).min(h as f32 / 680.);
        g.size = vec2(w as f32, h as f32) / scale;
        self.interface(
            g,
            vp,
            dt,
            scale,
            keys.contains(&winit::keyboard::KeyCode::ShiftLeft),
        );
        g.flush();
    }
}
impl Course {
    fn path(&mut self, t: usize) -> &mut Vec<Point> {
        match t {
            3 => &mut self.approach,
            4 => &mut self.route,
            _ => &mut self.departure,
        }
    }
    fn position(&self, t: usize, i: usize) -> Point {
        match t {
            1 => self.props[i].pos,
            2 => self.pickups[i].pos,
            3 => self.approach[i],
            4 => self.route[i],
            _ => self.departure[i],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn route_limits_and_transitions() {
        let course = Course {
            ceiling: 45.,
            approach: vec![[0., 100., 0.]],
            route: vec![[0., 90., 0.], [0., 45., 0.], [3., 45., -4.]],
            departure: vec![[3., 99., -4.]],
            ..Course::default()
        };
        let path = course.flight();
        assert_eq!(path[0].y, 100.);
        assert_eq!(path[1].y, 45.);
        assert_eq!(path[4].y, 99.);
        let (p, d) = sample(&path, 57.5).unwrap();
        assert_eq!(p, vec3(1.5, 45., -2.));
        assert!(d.is_normalized());
        assert!(sample(&path, 120.).is_none());
    }
    #[test]
    fn map_round_trip() {
        let mut doc = files::load(&preset("highland")).unwrap();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("test-map-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("my course.json");
        let p = vec4(-383.5, 10.25, 255.5, 1.5);
        Arc::make_mut(&mut doc.grid).points[0] = p;
        let prop = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/finish.glb");
        doc.d.course.props.push(Prop {
            path: prop.clone(),
            pos: [2., 45., 1.],
            rotation: [12., 56., 0.],
            scale: 0.8,
        });
        doc.d.course.pickups.push(DropSite {
            pos: [10., 13., 3.],
            ammo: true,
        });
        doc.d.course.approach.push([1., 2., 3.]);
        doc.d.course.route.push([3., 4., 5.]);
        doc.d.course.departure.push([4., 5., 6.]);
        doc.d.materials[0].metres = 23.;
        files::save(&doc, &path).unwrap();
        doc.d.course.ceiling = 94.;
        files::save(&doc, &path).unwrap();
        let loaded = files::load(&path).unwrap();
        assert_eq!(loaded.grid.points[0], p);
        assert_eq!(loaded.d.materials[0].color, doc.d.materials[0].color);
        assert_eq!(loaded.d.materials[0].metres, 23.);
        assert_eq!(loaded.d.course.props[0].path, prop);
        assert_eq!(
            serde_json::to_value(&loaded.d.course).unwrap(),
            serde_json::to_value(&doc.d.course).unwrap()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
