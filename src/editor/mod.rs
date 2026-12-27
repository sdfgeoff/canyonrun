mod files;
mod import;
mod preview;
mod props;
mod sculpt;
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
#[serde(from = "StoredCourse")]
pub struct Course {
    ceiling: f32,
    route: Vec<Point>,
    start: usize,
    finish: Option<usize>,
    pickups: Vec<DropSite>,
    props: Vec<Prop>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct StoredCourse {
    ceiling: Option<f32>,
    approach: Vec<Point>,
    route: Vec<Point>,
    departure: Vec<Point>,
    start: usize,
    finish: Option<usize>,
    pickups: Vec<DropSite>,
    props: Vec<Prop>,
}
impl From<StoredCourse> for Course {
    fn from(s: StoredCourse) -> Self {
        let mut route = s.approach;
        let start = route.len() + s.start.min(s.route.len());
        route.extend(s.route);
        let finish = s
            .finish
            .or_else(|| (!s.departure.is_empty()).then(|| route.len().saturating_sub(1)));
        route.extend(s.departure);
        let mut c = Self {
            ceiling: s.ceiling.unwrap_or(160.),
            route,
            start,
            finish,
            pickups: s.pickups,
            props: s.props,
        };
        c.normalize_markers();
        c
    }
}
impl Default for Course {
    fn default() -> Self {
        StoredCourse::default().into()
    }
}
impl Course {
    fn end(&self) -> usize {
        self.finish.unwrap_or(self.route.len().saturating_sub(1))
    }
    fn normalize_markers(&mut self) {
        let last = self.route.len().saturating_sub(1);
        self.start = self.start.min(last.saturating_sub(1));
        if last == 0 {
            self.finish = None
        }
        if let Some(end) = &mut self.finish {
            *end = (*end).clamp(self.start + 1, last)
        }
    }
    fn remove_node(&mut self, i: usize) {
        self.route.remove(i);
        if self.start > i {
            self.start -= 1
        }
        if let Some(end) = &mut self.finish {
            if *end > i {
                *end -= 1
            }
        }
        self.normalize_markers()
    }
    fn flight(&self) -> Vec<Vec3> {
        self.route
            .iter()
            .enumerate()
            .map(|(i, &point)| {
                let mut p = Vec3::from(point);
                if (self.start..=self.end()).contains(&i) {
                    p.y = p.y.min(self.ceiling)
                }
                p
            })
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
#[derive(PartialEq, Eq)]
enum Panel {
    Tools,
    Hidden,
    New,
    Import,
    Settings,
}
enum Request {
    Close,
    Menu,
    Open(PathBuf),
    Track(usize),
    New,
}
pub struct Editor {
    input: ui::Pointer,
    library: Vec<PathBuf>,
    images: Vec<PathBuf>,
    wire: bool,
    show_ceiling: bool,
    popup: Option<ui::Popup>,
    mask: Option<(PathBuf, image::GrayImage)>,
    stroke: Option<sculpt::Stroke>,
    axis: usize,
    turn: f32,
    panel: Panel,
    selecting: bool,
    sculpt_brush: usize,
    drag: Option<(usize, usize, Vec2)>,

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
    pub fn new() -> Self {
        let doc = Doc {
            d: Description {
                map: PathBuf::new(),
                origin: [0.; 3],
                spacing: 2.,
                camera: None,
                background: None,
                course: Course::default(),
                materials: vec![Material {
                    color: Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/textures/scree.png"),
                    normal: None,
                    orm: None,
                    height: None,
                    metres: 8.,
                    roughness: 0.86,
                    relief: 0.17,
                    tint: [1.; 3],
                }],
            },
            grid: Arc::new(Grid {
                width: 0,
                height: 0,
                points: vec![],
                pin: vec![],
            }),
        };
        Self {
            input: Default::default(),
            library: files::models(),
            images: files::images(),
            wire: false,
            show_ceiling: false,
            popup: None,
            mask: None,
            stroke: None,
            axis: 0,
            turn: 0.,
            panel: Panel::Tools,
            selecting: false,
            sculpt_brush: 0,
            drag: None,

            doc,
            path: None,
            cam: Camera {
                eye: [0.; 3],
                target: [0., 0., -1.],
            },
            terrain: None,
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
        }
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
            Request::Close => {
                std::mem::replace(self, Self::new()).dispose(g);
                return Ok(());
            }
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
            }
            Request::New => {
                let [width, height] = self.dimensions;
                if width * height > 4_000_000 {
                    return Err("Choose at most four million samples".into());
                }
                let mut d = self.doc.d.clone();
                d.course = Course::default();
                d.background = None;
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
        self.panel = Panel::Tools;
        self.selecting = false;
        self.tool = if self.doc.d.course.route.is_empty() {
            0
        } else {
            4
        };
        self.height = 20.;
        self.layer = 0;
        self.brush = 0;
        self.sculpt_brush = 0;
        self.stroke = None;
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
        self.popup = None;
        self.preview = None;
        if self.dirty {
            self.pending = Some(Request::Menu)
        } else {
            self.exit = true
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
                _ => c.route[i] = pos,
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
                _ => {
                    let path = &mut c.route;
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
        if self.terrain.is_none() {
            let sky = crate::scene::sky(0);
            g.begin([0, 0, w, h], sky);
            g.canyon(0, 65.);
            g.world(
                crate::sim::point(0, 65., 0., 24.),
                crate::sim::point(0, 120., 0., 22.),
                sky,
                1.,
                1.,
            );
            let scale = (w as f32 / 1120.).min(h as f32 / 680.);
            g.size = vec2(w as f32, h as f32) / scale;
            self.interface(g, Mat4::IDENTITY, dt, scale, false);
            g.flush();
            return;
        }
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
        self.turn += dt * 0.48;
        let t = self.terrain.as_mut().unwrap();
        t.wire = self.wire && self.preview.is_none();
        t.ceiling =
            (self.show_ceiling && self.preview.is_none()).then_some(self.doc.d.course.ceiling);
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
        if let Some(y) = g.field.as_ref().and_then(|t| t.ceiling) {
            let center = Vec3::from(view.eye).with_y(y);
            for (x, z) in [
                (-1., -1.),
                (1., -1.),
                (1., 1.),
                (1., 1.),
                (-1., 1.),
                (-1., -1.),
            ] {
                let p = center + vec3(x, 0., z) * 780.;
                g.translucent.extend(p.to_array());
                g.translucent
                    .extend([0., 1., 0., 1., 1., 1., -0.34, 0., 0., 0., 0.]);
            }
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
        if self.preview.is_none()
            && self.pending.is_none()
            && self.panel == Panel::Tools
            && (matches!(self.tool, 1 | 2) && !self.selecting || self.tool == 0 && self.brush == 3)
        {
            self.preview_tile(g, h, scale);
        }
    }
}
impl Course {
    fn position(&self, t: usize, i: usize) -> Point {
        match t {
            1 => self.props[i].pos,
            2 => self.pickups[i].pos,
            _ => self.route[i],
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
            start: 1,
            finish: Some(3),
            route: vec![
                [0., 100., 0.],
                [0., 90., 0.],
                [0., 45., 0.],
                [3., 45., -4.],
                [3., 99., -4.],
            ],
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
    fn legacy_route_becomes_marked_path() {
        let mut c: Course = serde_json::from_str(
            r#"{"approach":[[0,100,0]],"route":[[1,5,0],[2,6,0]],"departure":[[3,90,0]]}"#,
        )
        .unwrap();
        assert_eq!((c.route.len(), c.start, c.end()), (4, 1, 2));
        let json = serde_json::to_value(&c).unwrap();
        assert!(json.get("approach").is_none() && json.get("departure").is_none());
        c.remove_node(0);
        assert_eq!((c.start, c.end()), (0, 1));
        c.remove_node(1);
        assert_eq!((c.start, c.end()), (0, 1));
        c.remove_node(0);
        c.remove_node(0);
        assert_eq!((c.start, c.finish), (0, None));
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
        let prop = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/models/finish.glb");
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
        doc.d.course.route.push([1., 2., 3.]);
        doc.d.course.route.push([3., 4., 5.]);
        doc.d.course.route.push([4., 5., 6.]);
        doc.d.course.finish = Some(1);
        doc.d.materials[0].metres = 23.;
        doc.d.background = Some(doc.d.materials[0].color.clone());
        files::save(&doc, &path).unwrap();
        doc.d.course.ceiling = 94.;
        files::save(&doc, &path).unwrap();
        let loaded = files::load(&path).unwrap();
        assert_eq!(loaded.grid.points[0], p);
        assert_eq!(loaded.d.materials[0].color, doc.d.materials[0].color);
        assert_eq!(loaded.d.materials[0].metres, 23.);
        assert_eq!(loaded.d.background, doc.d.background);
        assert_eq!(loaded.d.course.props[0].path, prop);
        assert_eq!(
            serde_json::to_value(&loaded.d.course).unwrap(),
            serde_json::to_value(&doc.d.course).unwrap()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
