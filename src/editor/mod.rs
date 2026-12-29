mod files;

pub mod runtime;
use std::rc::Rc;
pub(crate) mod preview;
use glow::HasContext;
pub(crate) mod props;
mod sculpt;
mod slide;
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
fn water_model() -> PathBuf {
    files::library(true).join("water.glb")
}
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
    #[serde(skip_serializing_if = "Option::is_none")]
    menu_order: Option<u32>,
    pub environment: crate::lighting::Environment,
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
    menu_order: Option<u32>,
    biome: usize,
    environment: Option<crate::lighting::Environment>,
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
            menu_order: s.menu_order,
            environment: s
                .environment
                .unwrap_or_else(|| crate::lighting::Environment::legacy(s.biome)),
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
}
enum Request {
    Close,
    Menu,
    Open(PathBuf),
    Copy(PathBuf),
    New,
}
pub struct Editor {
    input: ui::Pointer,
    library: Vec<PathBuf>,
    images: Vec<PathBuf>,
    wire: bool,
    show_ceiling: bool,
    popup: Option<ui::Popup>,
    mask: Option<(PathBuf, image::GrayImage, glow::Texture)>,
    stroke: Option<sculpt::Stroke>,
    slide: slide::Slide,
    axis: usize,
    turn: f32,
    panel: Panel,
    environment_group: usize,
    water_tab: bool,
    liquid_slot: Option<usize>,
    selecting: bool,
    sculpt_brush: usize,
    drag: Option<(usize, usize, Vec2)>,

    doc: Doc,
    path: Option<PathBuf>,
    cam: Camera,
    terrain: Option<Terrain>,
    models: HashMap<PathBuf, Rc<props::Model>>,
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
    pub(crate) preview: Option<Box<crate::game::Game>>,
    speed: f32,
    metres: [f32; 2],
    density: f32,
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
fn grid_size(metres: [f32; 2], density: f32) -> Result<[usize; 2], String> {
    // Samples lie on the corners, so N intervals need N + 1 pixels.
    let cells = metres.map(|m| (m as f64 * density as f64).round() as usize);
    if cells.contains(&0) {
        return Err("Increase size or density to fit one cell per axis".into());
    }
    if cells.iter().any(|&n| n >= 16384) {
        return Err("Maximum 16384 samples per side".into());
    }
    let samples = cells.map(|n| n + 1);
    if samples[0] * samples[1] > 8_388_608 {
        return Err("Max 8,388,608 samples".into());
    }
    Ok(samples)
}
impl Editor {
    fn clear_mask(&mut self, g: &Gfx) {
        if let Some((_, _, texture)) = self.mask.take() {
            unsafe { g.gl.delete_texture(texture) }
        }
    }

    pub fn new() -> Self {
        let doc = Doc {
            d: Description {
                map: PathBuf::new(),
                origin: [0.; 3],
                spacing: 2.,
                camera: None,
                background: None,
                water_texture: None,
                course: Course::default(),
                materials: vec![Material::broken_rocks()],
            },
            grid: Arc::new(Grid {
                width: 0,
                height: 0,
                points: vec![],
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
            slide: Default::default(),
            axis: 0,
            turn: 0.,
            panel: Panel::Tools,
            environment_group: 0,
            water_tab: false,
            liquid_slot: None,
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
            speed: 1.,
            // A 1024 × 8192 grid has one fewer interval per axis.
            metres: [1023. * 2., 8191. * 2.],
            density: 0.5,
        }
    }
    fn import(&mut self, g: &Gfx, path: &Path) -> Result<(), String> {
        if !self.models.contains_key(path) {
            self.models.insert(
                path.to_owned(),
                Rc::new(props::Model::load(Some(&g.gl), path)?),
            );
        }
        Ok(())
    }
    fn models_for(&mut self, g: &Gfx, c: &Course) -> Result<(), String> {
        if c.environment.water.flood {
            self.import(g, &water_model())?;
        }
        for p in &c.props {
            self.import(g, &p.path)?
        }
        Ok(())
    }
    pub fn dispose(mut self, g: &Gfx) {
        self.clear_mask(g);
        if let Some(t) = self.terrain.take() {
            unsafe { t.dispose(&g.gl) }
        }
        self.preview = None;
        for model in self.models.into_values() {
            if let Ok(m) = Rc::try_unwrap(model) {
                m.dispose(&g.gl)
            }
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
        self.slide = Default::default();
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
            Request::Copy(p) => {
                self.replace(g, files::load(&p)?)?;
                self.path = None;
                self.dirty = true;
            }
            Request::New => {
                let [width, height] = grid_size(self.metres, self.density)?;
                let mut d = self.doc.d.clone();
                d.course = Course::default();
                d.background = None;
                d.spacing = self.density.recip();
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
            let sky = crate::scene::sky();
            g.begin([0, 0, w, h], sky);
            if let Some(t) = &g.field {
                let cam = t.camera;
                cam.draw(g, w, h)
            }
            let scale = (w as f32 / 1120.).min(h as f32 / 680.);
            g.size = vec2(w as f32, h as f32) / scale;
            self.interface(g, Mat4::IDENTITY, dt, scale, false);
            g.flush();
            return;
        }
        if self.preview.is_none() && self.pending.is_none() && !keys.is_empty() {
            self.cam.fly(keys, dt)
        }
        self.turn += dt * 0.48;
        let t = self.terrain.as_mut().unwrap();
        t.wire = self.wire && self.preview.is_none();
        t.ceiling =
            (self.show_ceiling && self.preview.is_none()).then_some(self.doc.d.course.ceiling);
        std::mem::swap(&mut g.field, &mut self.terrain);
        let vp = if let Some(game) = &mut self.preview {
            std::mem::swap(&mut g.scene_models, &mut self.models);
            game.update(dt * self.speed, [crate::sim::Input::default(); 4]);
            game.draw(g, w, h);
            std::mem::swap(&mut g.scene_models, &mut self.models);
            if game.page == crate::game::Page::Results {
                self.preview = None;
                self.status = "Race finished".into()
            }
            Mat4::IDENTITY
        } else {
            let c = &self.doc.d.course;
            g.begin([0, 0, w, h], c.environment.fog.into());
            c.scene(g, &self.models, self.cam, true, self.turn / 0.48, true);
            g.world(
                self.cam.eye.into(),
                self.cam.target.into(),
                c.environment.fog.into(),
                self.turn / 0.48,
                crate::scene::FOV,
            )
        };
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
            && (matches!(self.tool, 1 | 2) && !self.selecting
                || self.tool == 0 && self.brush == 3
                || self.editing_liquid().is_some())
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
    fn environment_import_and_round_trip() {
        let mut c: Course = serde_json::from_str(r#"{"biome":3}"#).unwrap();
        assert_eq!(c.environment, crate::lighting::Environment::legacy(3));
        let old: Course = serde_json::from_str(r#"{"environment":{"reflections":false}}"#).unwrap();
        assert!(!old.environment.reflections);
        assert_eq!(old.environment.water, crate::lighting::Water::default());
        c.environment.water = crate::lighting::Water {
            layers: [Some(2), Some(1)],
            edge_depth: 1.25,
            kind: crate::lighting::Liquid::Water,
            level: 12.,
            flood: true,
            flow_map: true,
            metres: 12.,
            heading: 90.,
            speed: -0.5,
            ripples: 0.1,
            foam: 0.0,
            roughness: 0.35,
        };
        c.environment.reflections = true;
        c.environment.fog = [0.2, 0.4, 0.65];
        c.environment.azimuth = 65.;
        let json = serde_json::to_value(&c).unwrap();
        assert!(json.get("biome").is_none());
        let saved: Course = serde_json::from_value(json).unwrap();
        assert_eq!(saved.environment, c.environment);
    }
    #[test]
    fn bundled_maps_and_new_levels_have_complete_materials() {
        let check = |m: &Material, root: &Path| {
            for path in [
                &m.color,
                m.normal.as_ref().unwrap(),
                m.height.as_ref().unwrap(),
                m.orm.as_ref().unwrap(),
            ] {
                assert!(root.join(path).is_file(), "Missing {}", path.display());
            }
        };
        check(&Editor::new().doc.d.materials[0], Path::new("."));
        for path in runtime::catalog()
            .into_iter()
            .chain(["highland", "redrock"].map(preset))
        {
            let data: Description = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            for material in &data.materials {
                check(material, path.parent().unwrap());
            }
        }
    }
    #[test]
    fn default_grid() {
        let editor = Editor::new();
        assert_eq!(editor.density.recip(), 2.);
        assert_eq!(
            grid_size(editor.metres, editor.density).unwrap(),
            [1024, 8192]
        );
        assert!(grid_size([2048., 16382.], 0.5).is_err());
    }
    #[test]
    fn metres_to_grid() {
        assert_eq!(grid_size([512., 1024.], 0.5).unwrap(), [257, 513]);
        assert_eq!(grid_size([10., 8.], 2.).unwrap(), [21, 17]);
        assert!(grid_size([1., 1.], 0.1).is_err());
        assert!(grid_size([16384., 1.], 1.).is_err());
    }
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
    fn migrate_liquid_defaults_to_shared_layers() {
        let mut d = Editor::new().doc.d;
        d.course.environment.water =
            serde_json::from_str(r#"{"kind":"Model","glow":4.0}"#).unwrap();
        d.upgrade_liquid();
        assert_eq!(
            d.course.environment.water,
            crate::lighting::Water::default()
        );
        d.course.environment.water =
            serde_json::from_str(r#"{"kind":"Lava","layers":[null,0],"metres":17.0,"glow":2.0}"#)
                .unwrap();
        let count = d.materials.len();
        d.upgrade_liquid();
        d.upgrade_liquid();
        assert_eq!(d.course.environment.water.layers, [Some(count), Some(0)]);
        assert_eq!(d.materials[count].metres, 17.);
        assert!(d.materials[count].orm.as_ref().unwrap().is_file());
        let saved = serde_json::to_value(d.course.environment.water).unwrap();
        assert!(saved.get("glow").is_none() && saved.get("kind").is_none());
        d.assign_lava(1);
        assert_eq!(d.course.environment.water.layers, [Some(count); 2]);
        assert_eq!(d.materials.len(), count + 1);
    }
    #[test]
    fn upgrade_single_liquid_texture_once() {
        let mut d = Editor::new().doc.d;
        d.water_texture = Some("river.png".into());
        d.course.environment.water.metres = 17.;
        let count = d.materials.len();
        d.upgrade_liquid();
        d.upgrade_liquid();
        assert_eq!(d.materials.len(), count + 1);
        assert_eq!(d.course.environment.water.layers, [Some(count), None]);
        assert_eq!(d.materials[count].color, Path::new("river.png"));
        assert_eq!(d.materials[count].metres, 17.);
        assert!(d.water_texture.is_none());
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
        doc.d.materials.push(doc.d.materials[0].clone());
        doc.d.course.environment.water.layers = [Some(1), Some(0)];
        doc.d.course.environment.water.edge_depth = 2.75;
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
