use crate::render::VIEW_DISTANCE;
// World-space terrain. No track coordinates, waterline or assumptions about
// the orientation or monotonicity of the displaced surface.
use glam::*;
use glow::{Context, HasContext};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Description {
    pub map: PathBuf,
    #[serde(default)]
    pub background: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub water_texture: Option<PathBuf>,
    pub origin: [f32; 3],
    pub spacing: f32,
    pub materials: Vec<Material>,
    #[serde(default)]
    pub camera: Option<Camera>,
    #[serde(default)]
    pub course: crate::editor::Course,
}
#[derive(Deserialize, Serialize, Clone, Copy)]
pub struct Camera {
    pub eye: [f32; 3],
    pub target: [f32; 3],
}
#[derive(Deserialize, Serialize, Clone)]
pub struct Material {
    pub color: PathBuf,
    #[serde(default)]
    pub height: Option<PathBuf>,
    #[serde(default)]
    pub normal: Option<PathBuf>,
    #[serde(default)]
    pub orm: Option<PathBuf>,
    pub metres: f32,
    pub relief: f32,
    #[serde(default)]
    pub fine_normal: f32,
}

impl Description {
    pub fn upgrade_liquid(&mut self) {
        if let Some(color) = self.water_texture.take() {
            let w = &mut self.course.environment.water;
            if w.layers[0].is_none() {
                w.layers[0] = Some(self.materials.len());
                self.materials.push(Material {
                    color,
                    height: None,
                    normal: None,
                    orm: None,
                    metres: w.metres,
                    relief: 0.,
                    fine_normal: 0.,
                });
            }
        }
        let w = &mut self.course.environment.water;
        if std::mem::take(&mut w.kind) == crate::lighting::Liquid::Lava {
            for i in 0..2 {
                if self.course.environment.water.layers[i].is_none() {
                    self.assign_lava(i);
                }
            }
        }
    }
    pub fn assign_lava(&mut self, slot: usize) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/textures/Lava");
        let color = dir.join("4-Lava_Albedo.png");
        let id = self
            .materials
            .iter()
            .position(|m| m.color == color)
            .unwrap_or_else(|| {
                self.materials.push(Material {
                    color,
                    normal: Some(dir.join("4-Lava_NormalGL.png")),
                    height: Some(dir.join("4-Lava_Height.png")),
                    orm: Some(dir.join("4-Lava_ORM.png")),
                    metres: self.course.environment.water.metres,
                    relief: 0.15,
                    fine_normal: 0.,
                });
                self.materials.len() - 1
            });
        self.course.environment.water.layers[slot] = Some(id);
    }
}
impl Material {
    pub fn broken_rocks() -> Self {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/textures/Broken-Rocks");
        Self {
            color: dir.join("2-Broken-Rocks_Albedo.png"),
            normal: Some(dir.join("2-Broken-Rocks_NormalGL.png")),
            height: Some(dir.join("2-Broken-Rocks_Height.png")),
            orm: Some(dir.join("2-Broken-Rocks_ORM.png")),
            metres: 8.,
            relief: 8. * 0.069,
            fine_normal: 0.,
        }
    }

    // One RGBA32F texel per layer, shared by the scene and material swatches.
    fn parameters(&self) -> [f32; 4] {
        let relief = if self.height.is_some() {
            self.relief
        } else {
            0.
        };
        let flags = u8::from(self.normal.is_some()) | (u8::from(self.height.is_some()) << 1);
        [
            self.metres,
            relief,
            flags as f32,
            if self.normal.is_some() {
                self.fine_normal
            } else {
                0.
            },
        ]
    }
}

#[derive(Clone, Default)]
pub struct Grid {
    pub width: usize,
    pub height: usize,
    pub points: Vec<Vec4>,
}
impl Grid {
    pub fn read(path: &Path, origin: Vec3, spacing: f32) -> Result<Self, String> {
        if !origin.is_finite() || !spacing.is_finite() || spacing <= 0. {
            return Err("Invalid terrain origin or spacing".into());
        }
        let image = exr::prelude::read_first_rgba_layer_from_file(
            path,
            |size, _| Self {
                width: size.width(),
                height: size.height(),
                points: vec![Vec4::ZERO; size.area()],
            },
            move |grid, pos, (x, y, z, a): (f32, f32, f32, f32)| {
                let p =
                    origin + vec3(pos.x() as f32, 0., -(pos.y() as f32)) * spacing + vec3(x, y, z);
                grid.points[pos.y() * grid.width + pos.x()] = p.extend(a);
            },
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
        let mut grid = image.layer_data.channel_data.pixels;
        if image.layer_data.channel_data.channels.3.is_none() {
            for p in &mut grid.points {
                p.w = 0.;
            }
        }
        if grid.width < 2 || grid.height < 2 || grid.points.iter().any(|v| !v.is_finite()) {
            return Err("Expected a finite EXR grid of at least 2 by 2".into());
        }
        Ok(grid)
    }
    fn at(&self, x: usize, y: usize) -> Vec3 {
        self.points[y * self.width + x].truncate()
    }
    pub(crate) fn offset(&self, x: usize, y: usize, origin: Vec3, spacing: f32) -> Vec4 {
        let point = self.points[y * self.width + x];
        let rest = origin + vec3(x as f32, 0., -(y as f32)) * spacing;
        (point.truncate() - rest).extend(point.w)
    }

    // The grid stays in world coordinates for collision and editing. Cap
    // temporary offset conversion at roughly one MiB, including full uploads.
    unsafe fn upload_region(
        &self,
        g: &Context,
        lo: [usize; 2],
        hi: [usize; 2],
        origin: Vec3,
        spacing: f32,
    ) {
        let width = hi[0] + 1 - lo[0];
        let rows = (65536 / width).max(1);
        for y in (lo[1]..=hi[1]).step_by(rows) {
            let end = hi[1].min(y + rows - 1);
            let data = self.region([lo[0], y], [hi[0], end], origin, spacing);
            g.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                lo[0] as i32,
                y as i32,
                width as i32,
                (end + 1 - y) as i32,
                glow::RGBA,
                glow::FLOAT,
                glow::PixelUnpackData::Slice(Some(bytemuck::cast_slice(&data))),
            );
        }
    }
    fn region(&self, lo: [usize; 2], hi: [usize; 2], origin: Vec3, spacing: f32) -> Vec<f32> {
        let mut data = Vec::with_capacity((hi[0] + 1 - lo[0]) * (hi[1] + 1 - lo[1]) * 4);
        for y in lo[1]..=hi[1] {
            for x in lo[0]..=hi[0] {
                data.extend(self.offset(x, y, origin, spacing).to_array())
            }
        }
        data
    }
}

mod flow;
mod sun;
pub(crate) const TILE: usize = 32;
#[derive(Clone, Copy)]
struct Patch {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    min: Vec3,
    max: Vec3,
}
// Clip against the displaced bounds, not the flat grid. The radial distance
// check handles far range without subtracting nearly equal projection rows.
pub(crate) fn planes(clip: Mat4) -> [Vec4; 6] {
    let [x, y, z, w] = clip.transpose().to_cols_array_2d().map(Vec4::from);
    [
        w + x,
        w - x,
        w + y,
        w - y,
        w + z,
        if w.truncate() == Vec3::ZERO {
            w - z
        } else {
            Vec4::W
        },
    ]
}
// Each octave has a stationary half followed by a morphing half.
// Limit neighbours to half an octave apart. When a tile reaches the next
// stride, its coarser neighbour therefore cannot have started another morph.
const HALF: usize = 128;
const OCTAVE: usize = 2 * HALF;
const MAX_LEVEL: usize = 4;
const TARGET_PX: f32 = 12.;
// A candidate parent spans 16..8 pixels over one octave. Morph over
// the second half (12..8), keeping the first half for edge balancing.
fn lod(pixels_per_cell: f32) -> usize {
    let mut parent = pixels_per_cell * 2.;
    let end = TARGET_PX * (2. / 3.);
    for level in 0..MAX_LEVEL {
        if parent > end {
            let progress = (2. - parent / end).clamp(0., 1.);
            return level * OCTAVE + (progress * OCTAVE as f32) as usize;
        }
        parent *= 2.;
    }
    MAX_LEVEL * OCTAVE
}

#[derive(Clone, Copy)]
pub(crate) struct TerrainView {
    eye: Vec3,
    clip: Mat4,
    height: i32,
    projection_scale: f32,
    corner_cos: f32,
}
impl TerrainView {
    pub(crate) fn new(eye: Vec3, view: Mat4, projection: Mat4, height: i32) -> Self {
        let corner = vec3(projection.x_axis.x.recip(), projection.y_axis.y.recip(), 1.);
        Self {
            eye,
            clip: projection * view,
            height,
            projection_scale: 0.5 * projection.y_axis.y.abs(),
            corner_cos: corner.length_recip(),
        }
    }
    fn level(&self, t: &Patch, spacing: f32) -> usize {
        // Clip W is positive camera depth. Use nominal cell size even on
        // folded ground, but measure depth at the nearest displaced corner.
        let forward = self.clip.row(3).truncate();
        let nearest = Vec3::select(forward.cmpge(Vec3::ZERO), t.min, t.max);
        // The most oblique visible ray gives a lower bound on depth.
        // This keeps off-screen shadow casters behind the eye from all
        // selecting full detail, without jumping at the frustum edge.
        let depth = forward
            .dot(nearest - self.eye)
            .max(t.distance(self.eye) * self.corner_cos);
        let focal = self.projection_scale * self.height as f32;
        lod(focal * spacing / depth.max(0.2))
    }
}
fn stride(level: usize) -> usize {
    1 << (level / OCTAVE)
}
fn phase(level: usize, other: usize) -> u8 {
    let start = level / OCTAVE * OCTAVE + HALF;
    // Reach the exact parent before replacing the index buffer.
    let t = level.max(other).saturating_sub(start);
    if t >= HALF - 1 {
        HALF as u8
    } else {
        t as u8
    }
}
impl Patch {
    fn visible(&self, planes: &[Vec4; 6]) -> bool {
        planes.iter().all(|p| {
            let n = p.truncate();
            let corner = Vec3::select(n.cmpge(Vec3::ZERO), self.max, self.min);
            n.dot(corner) + p.w >= -0.01
        })
    }
    fn bounds(grid: &Grid) -> Vec<Self> {
        let mut out = Vec::new();
        for y in (0..grid.height - 1).step_by(TILE) {
            for x in (0..grid.width - 1).step_by(TILE) {
                let w = TILE.min(grid.width - 1 - x);
                let h = TILE.min(grid.height - 1 - y);
                let mut min = grid.at(x, y);
                let mut max = min;
                for j in y..=y + h {
                    for i in x..=x + w {
                        let p = grid.at(i, j);
                        min = min.min(p);
                        max = max.max(p);
                    }
                }
                out.push(Self {
                    x,
                    y,
                    w,
                    h,
                    min,
                    max,
                });
            }
        }
        out
    }
    fn distance(&self, eye: Vec3) -> f32 {
        eye.distance(eye.clamp(self.min, self.max))
    }
}

// Distance in patches from the original sheet. At either side of a join
// this is identical, including at corners and on partial end patches.
fn copy_depth(i: usize, cols: usize, count: usize, copy: IVec2) -> usize {
    let depth = |x, n, side| match side {
        -2 => 2 * (n - 1) - x,
        -1 => x,
        1 => n - 1 - x,
        2 => n - 1 + x,
        _ => 0,
    };
    depth(i % cols, cols, copy.x) + depth(i / cols, count / cols, copy.y)
}
fn copy_bounds(patches: &[Patch], i: usize, cols: usize, copy: IVec2) -> Patch {
    let mut p = patches[i];
    // Conservative bounds on the curved mirror plane for this row/column.
    // Two reflections translate by twice the local span, even on a bent edge.
    let axis = |lo: f32, hi: f32, side: i32, a: &Patch, b: &Patch, k: usize| {
        let (near, far) = if side < 0 { (a, b) } else { (b, a) };
        if side.abs() == 1 {
            (2. * near.min[k] - hi, 2. * near.max[k] - lo)
        } else {
            (
                lo + 2. * (near.min[k] - far.max[k]),
                hi + 2. * (near.max[k] - far.min[k]),
            )
        }
    };
    if copy.x != 0 {
        let row = i - i % cols;
        (p.min.x, p.max.x) = axis(
            p.min.x,
            p.max.x,
            copy.x,
            &patches[row],
            &patches[row + cols - 1],
            0,
        );
    }
    if copy.y != 0 {
        let col = i % cols;
        (p.min.z, p.max.z) = axis(
            p.min.z,
            p.max.z,
            copy.y,
            &patches[col],
            &patches[patches.len() - cols + col],
            2,
        );
    }
    p
}

const SPAN: usize = 16;
fn span_bounds(patches: &[Patch], cols: usize, copy: IVec2) -> Vec<Patch> {
    (0..patches.len())
        .step_by(SPAN)
        .map(|start| {
            let mut bounds = copy_bounds(patches, start, cols, copy);
            for i in start + 1..(start + SPAN).min(patches.len()) {
                let t = copy_bounds(patches, i, cols, copy);
                bounds.min = bounds.min.min(t.min);
                bounds.max = bounds.max.max(t.max);
            }
            bounds
        })
        .collect()
}

// The same diagonal at every step lets a 2x2 group collapse to the
// parent triangle pair, including truncated cells at the map edges.
fn indices(w: usize, h: usize, step: usize) -> Vec<u16> {
    let id = |x, y| (y * (w + 1) + x) as u16;
    let mut out = vec![];
    for y in (0..h).step_by(step) {
        for x in (0..w).step_by(step) {
            let (r, b) = ((x + step).min(w), (y + step).min(h));
            out.extend([id(x, y), id(r, y), id(r, b), id(x, y), id(r, b), id(x, b)]);
        }
    }
    out
}
fn neighbours(i: usize, cols: usize, n: usize) -> [Option<usize>; 4] {
    [
        i.checked_sub(cols),
        (!(i + 1).is_multiple_of(cols) && i + 1 < n).then_some(i + 1),
        (i + cols < n).then_some(i + cols),
        (!i.is_multiple_of(cols)).then(|| i - 1),
    ]
}
fn balance(levels: &mut [usize], cols: usize) {
    // A constraint travels at least one tile per pass, even on folded maps.
    for _ in 0..2 * MAX_LEVEL {
        let mut changed = false;
        for i in 0..levels.len() {
            for j in neighbours(i, cols, levels.len()).into_iter().flatten() {
                if levels[i] > levels[j] + HALF {
                    levels[i] = levels[j] + HALF;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}
struct Instance {
    index: usize,
    copy: IVec2,
    morph: u8,
    edges: [u8; 4],
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pass {
    Main,
    Reflection,
    Sun,
}

// One index list for every combination of tile dimensions and LOD.
struct Topology {
    ebo: glow::Buffer,
    count: i32,
    tiles: [Vec<Instance>; 2],
}
pub struct Terrain {
    sun: Option<sun::Sun>,
    flow: flow::Flow,
    pub grid: Arc<Grid>,
    patches: Vec<Patch>,
    // Bounds for short spans of repeated terrain, shared by all views.
    spans: BTreeMap<(i32, i32), Vec<Patch>>,
    spacing: f32,
    textures: [glow::Texture; 5],
    environment: crate::lighting::Environment,
    origin: Vec3,
    vao: glow::VertexArray,
    levels: Vec<usize>,
    topology: BTreeMap<(usize, usize, usize), Topology>,
    pub camera: Camera,
    pub wire: bool,
    pub repeat: bool,
    pub ceiling: Option<f32>,
    backdrop: Option<glow::Texture>,
}
impl Terrain {
    pub unsafe fn load(
        g: &Context,
        path: &Path,
        supplied: Option<Arc<Grid>>,
    ) -> Result<Self, String> {
        let desc: Description =
            serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        let root = path.parent().unwrap_or(Path::new("."));
        Self::build(g, root, desc, supplied)
    }
    pub unsafe fn build(
        g: &Context,
        root: &Path,
        desc: Description,
        supplied: Option<Arc<Grid>>,
    ) -> Result<Self, String> {
        let mut desc = desc;
        desc.upgrade_liquid();
        let grid = match supplied {
            Some(grid) => grid,
            None => Arc::new(Grid::read(
                &root.join(desc.map),
                desc.origin.into(),
                desc.spacing,
            )?),
        };
        let count = desc.materials.len();
        if desc
            .course
            .environment
            .water
            .layers
            .iter()
            .flatten()
            .any(|&i| i >= count)
        {
            return Err("Liquid material outside palette".into());
        }
        if count == 0 || count > g.get_parameter_i32(glow::MAX_ARRAY_TEXTURE_LAYERS) as usize {
            return Err("Invalid material layer count".into());
        }
        let limit = g.get_parameter_i32(glow::MAX_TEXTURE_SIZE) as usize;
        if grid.width.max(grid.height) > limit {
            return Err(format!("Map exceeds this GPU's {limit} texel limit"));
        }
        if let Some((i, p)) = grid
            .points
            .iter()
            .enumerate()
            .find(|(_, p)| p.w < 0. || p.w > (count - 1) as f32)
        {
            return Err(format!(
                "Material {} at ({},{}) outside 0..{}",
                p.w,
                i % grid.width,
                i / grid.width,
                count - 1
            ));
        }
        let mut layers = Vec::new();
        let mut details = vec![];
        let mut orm_maps = vec![];
        let mut params = Vec::new();
        for mat in desc.materials {
            if mat.metres <= 0.
                || !mat.metres.is_finite()
                || mat.relief < 0.
                || !mat.relief.is_finite()
                || !(0.0..=1.).contains(&mat.fine_normal)
            {
                return Err("Invalid texture scale, relief or fine normal strength".into());
            }
            let open =
                |p: &Path| image::open(root.join(p)).map_err(|e| format!("{}: {e}", p.display()));
            let mut tex = open(&mat.color)?.to_rgba8();
            // Alpha stores explicit height only. Discard any source opacity.
            if let Some(p) = &mat.height {
                let heights = open(p)?
                    .resize_exact(
                        tex.width(),
                        tex.height(),
                        image::imageops::FilterType::Triangle,
                    )
                    .into_luma8();
                for (pixel, h) in tex.pixels_mut().zip(heights.pixels()) {
                    pixel[3] = h[0];
                }
            } else {
                for pixel in tex.pixels_mut() {
                    pixel[3] = 0;
                }
            }
            let sample = |p: &Option<PathBuf>| -> Result<_, String> {
                p.as_ref()
                    .map(|path| {
                        open(path).map(|im| {
                            im.resize_exact(
                                tex.width(),
                                tex.height(),
                                image::imageops::FilterType::Triangle,
                            )
                            .into_rgb8()
                        })
                    })
                    .transpose()
            };
            let normal = sample(&mat.normal)?;
            let orm = sample(&mat.orm)?;
            details.push(image::GrayAlphaImage::from_fn(
                tex.width(),
                tex.height(),
                |x, y| {
                    let n = normal
                        .as_ref()
                        .map(|im| im.get_pixel(x, y).0)
                        .unwrap_or([128, 128, 255]);
                    image::LumaA([n[0], n[1]])
                },
            ));
            orm_maps.push(image::RgbaImage::from_fn(
                tex.width(),
                tex.height(),
                |x, y| {
                    let o = orm
                        .as_ref()
                        .map(|im| im.get_pixel(x, y).0)
                        .unwrap_or([128, 255, 0]); // Neutral AO, no glow, fully rough dielectric.
                    image::Rgba([o[0], o[1], o[2], 255])
                },
            ));
            layers.push(tex);
            let data = mat.parameters();
            params.extend(data);
        }
        let res = layers
            .iter()
            .map(|t| t.width().max(t.height()))
            .max()
            .unwrap()
            .min(1024);
        let sky = desc
            .background
            .map(|path| {
                image::open(root.join(path))
                    .map(|im| im.into_rgba8())
                    .map_err(|e| e.to_string())
            })
            .transpose()?;
        if sky
            .as_ref()
            .is_some_and(|im| im.width().max(im.height()) as usize > limit)
        {
            return Err("Background exceeds GPU limits".into());
        }
        unsafe fn make_array<P: image::Pixel<Subpixel = u8> + 'static>(
            g: &Context,
            res: u32,
            layers: Vec<image::ImageBuffer<P, Vec<u8>>>,
            format: u32,
        ) -> Result<glow::Texture, String> {
            let channels = match P::CHANNEL_COUNT {
                2 => glow::RG,
                4 => glow::RGBA,
                _ => unreachable!(),
            };
            let count = layers.len();
            let array = g.create_texture()?;
            g.bind_texture(glow::TEXTURE_2D_ARRAY, Some(array));
            g.tex_image_3d(
                glow::TEXTURE_2D_ARRAY,
                0,
                format as i32,
                res as i32,
                res as i32,
                count as i32,
                0,
                channels,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            let alignment = g.get_parameter_i32(glow::UNPACK_ALIGNMENT);
            g.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            for (i, t) in layers.into_iter().enumerate() {
                let data = if t.dimensions() == (res, res) {
                    t
                } else {
                    image::imageops::resize(&t, res, res, image::imageops::FilterType::Triangle)
                };
                g.tex_sub_image_3d(
                    glow::TEXTURE_2D_ARRAY,
                    0,
                    0,
                    0,
                    i as i32,
                    res as i32,
                    res as i32,
                    1,
                    channels,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(data.as_raw())),
                );
            }
            g.pixel_store_i32(glow::UNPACK_ALIGNMENT, alignment);
            g.generate_mipmap(glow::TEXTURE_2D_ARRAY);
            g.tex_parameter_i32(
                glow::TEXTURE_2D_ARRAY,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR_MIPMAP_LINEAR as i32,
            );
            Ok(array)
        }
        let array = make_array(g, res, layers, glow::SRGB8_ALPHA8)?;
        let detail = make_array(g, res, details, glow::RG8)?;
        let upload = |w: usize,
                      h: usize,
                      fmt: u32,
                      channels: u32,
                      data: Option<&[f32]>|
         -> Result<_, String> {
            let t = g.create_texture()?;
            g.bind_texture(glow::TEXTURE_2D, Some(t));
            g.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                fmt as i32,
                w as i32,
                h as i32,
                0,
                channels,
                glow::FLOAT,
                glow::PixelUnpackData::Slice(data.map(bytemuck::cast_slice)),
            );
            for param in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                g.tex_parameter_i32(glow::TEXTURE_2D, param, glow::NEAREST as i32);
            }
            Ok(t)
        };
        let origin = Vec3::from(desc.origin);
        let map = upload(grid.width, grid.height, glow::RGBA16F, glow::RGBA, None)?;
        grid.upload_region(
            g,
            [0, 0],
            [grid.width - 1, grid.height - 1],
            origin,
            desc.spacing,
        );
        let textures = [
            array,
            map,
            upload(1, count, glow::RGBA32F, glow::RGBA, Some(&params))?,
            detail,
            make_array(g, res, orm_maps, glow::RGBA8)?,
        ];
        let patches = Patch::bounds(&grid);
        let p = grid.at(grid.width / 2, grid.height / 2);
        let camera = desc.camera.unwrap_or(Camera {
            eye: (p + vec3(0., 60., 90.)).to_array(),
            target: p.to_array(),
        });
        if camera.eye == camera.target {
            return Err("Eye and target must differ".into());
        }
        let upload = |im: image::RgbaImage, wrap| -> Result<_, String> {
            let tex = g.create_texture()?;
            g.bind_texture(glow::TEXTURE_2D, Some(tex));
            g.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::SRGB8_ALPHA8 as i32,
                im.width() as i32,
                im.height() as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(im.as_raw())),
            );
            g.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, wrap as i32);
            g.generate_mipmap(glow::TEXTURE_2D);
            Ok(tex)
        };
        let backdrop = sky.map(|im| upload(im, glow::CLAMP_TO_EDGE)).transpose()?;
        Ok(Self {
            environment: desc.course.environment,
            wire: false,
            repeat: false,
            ceiling: None,
            backdrop,

            grid,
            patches,
            spans: Default::default(),
            spacing: desc.spacing,
            textures,
            camera,
            origin,
            vao: g.create_vertex_array()?,
            sun: None,
            flow: Default::default(),
            levels: Vec::new(),
            topology: Default::default(),
        })
    }
    pub unsafe fn prepare(
        &mut self,
        g: &Context,
        camera: TerrainView,
        env: crate::lighting::Environment,
        reflection_height: i32,
    ) {
        self.prepare_flow(g, env.water);
        self.prepare_grid(g, Some(camera), false);
        if env.reflections {
            self.environment.water.level = env.water.level;
            let reflected = env.water.mirror();
            let mirror = TerrainView {
                eye: reflected.transform_point3(camera.eye),
                clip: camera.clip * reflected,
                height: reflection_height,
                ..camera
            };
            self.prepare_grid(g, Some(mirror), true);
        }
    }
    // The cached sun depth map always uses the native grid.
    unsafe fn prepare_grid(&mut self, g: &Context, camera: Option<TerrainView>, mirror: bool) {
        let eye = camera.map_or(Vec3::ZERO, |c| c.eye);
        let clip = camera.map_or(Mat4::IDENTITY, |c| c.clip);
        g.bind_vertex_array(Some(self.vao));
        for topology in self.topology.values_mut() {
            topology.tiles[mirror as usize].clear()
        }
        let cols = (self.grid.width - 1).div_ceil(TILE);
        let levels = &mut self.levels;
        levels.clear();
        levels.extend(
            self.patches
                .iter()
                .map(|t| camera.as_ref().map_or(0, |c| c.level(t, self.spacing))),
        );
        balance(levels, cols);
        let view = planes(clip);

        // Keep the editor canvas and the cached full-resolution sun map finite.
        let rings = |n: usize| {
            if !self.repeat || camera.is_none() {
                0
            } else if (n - 1) as f32 * self.spacing < 2100. {
                2
            } else {
                1
            }
        };
        let (nx, ny) = (rings(self.grid.width), rings(self.grid.height));
        for y in -ny..=ny {
            for x in -nx..=nx {
                let copy = ivec2(x, y);
                let level = |i: usize| {
                    levels[i].max(HALF * copy_depth(i, cols, levels.len(), copy).min(2 * MAX_LEVEL))
                };
                // Test whole spans before visiting individual tiles, including
                // the reflected camera. A span encloses its displaced copies.
                let spans = self
                    .spans
                    .entry((x, y))
                    .or_insert_with(|| span_bounds(&self.patches, cols, copy));
                let visible = |t: &Patch| {
                    if camera.is_none() {
                        return true;
                    }
                    let d = t.distance(eye);
                    d <= VIEW_DISTANCE
                        && (t.visible(&view) || (!mirror && d <= 550.))
                        && (!mirror || t.max.y >= self.environment.water.level + 0.05)
                };
                for (k, span) in spans.iter().enumerate() {
                    if !visible(span) {
                        continue;
                    }
                    let start = k * SPAN;
                    for i in start..(start + SPAN).min(self.patches.len()) {
                        let t = copy_bounds(&self.patches, i, cols, copy);
                        if !visible(&t) {
                            continue;
                        }
                        let l = level(i);
                        let step = stride(l);
                        let morph = phase(l, l);
                        let edges =
                            neighbours(i, cols, levels.len()).map(|j| phase(l, j.map_or(l, level)));
                        self.topology
                            .entry((step, t.w, t.h))
                            .or_insert_with(|| {
                                let data = indices(t.w, t.h, step);
                                let ebo = g.create_buffer().unwrap();
                                g.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
                                g.buffer_data_u8_slice(
                                    glow::ELEMENT_ARRAY_BUFFER,
                                    bytemuck::cast_slice(&data),
                                    glow::STATIC_DRAW,
                                );
                                Topology {
                                    ebo,
                                    count: data.len() as i32,
                                    tiles: Default::default(),
                                }
                            })
                            .tiles[mirror as usize]
                            .push(Instance {
                                index: i,
                                copy,
                                morph,
                                edges,
                            });
                    }
                }
            }
        }
    }
    pub(crate) unsafe fn bind_maps(&self, g: &Context, program: &crate::render::Shader) {
        self.flow.bind(g, program);
        for (i, name) in [
            "fieldTiles",
            "fieldMap",
            "fieldParams",
            "fieldDetail",
            "fieldOrm",
        ]
        .iter()
        .enumerate()
        {
            let unit = [12, 13, 14, 11, 1][i];
            g.active_texture(glow::TEXTURE0 + unit);
            g.bind_texture(
                if i == 0 || i >= 3 {
                    glow::TEXTURE_2D_ARRAY
                } else {
                    glow::TEXTURE_2D
                },
                Some(self.textures[i]),
            );
            g.uniform_1_i32(program.loc(name).as_ref(), unit as i32);
        }
        g.active_texture(glow::TEXTURE0);
    }
    pub unsafe fn draw(
        &self,
        g: &Context,
        program: &crate::render::Shader,
        pass: Pass,
        clip: Mat4,
    ) {
        self.bind_maps(g, program);
        if let Some(t) = self.backdrop {
            g.bind_texture(glow::TEXTURE_2D, Some(t))
        }
        let frustum = planes(clip);
        let cols = (self.grid.width - 1).div_ceil(TILE);
        g.bind_vertex_array(Some(self.vao));
        let tile_loc = program.loc("fieldTile[0]");
        let active = program.loc("terrainPass");
        g.uniform_1_i32(active.as_ref(), 1);
        g.uniform_4_f32_slice(
            program.loc("gridRest").as_ref(),
            &self.origin.extend(self.spacing).to_array(),
        );
        let draw = || {
            let mut batch = [[0i32; 4]; 128];
            // Fine patches first so nearby terrain can occlude distant fragments.
            for (&(step, _, _), topology) in &self.topology {
                let mut n = 0;
                let submit = |tiles: &[[i32; 4]]| {
                    g.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(topology.ebo));
                    g.uniform_4_i32_slice(tile_loc.as_ref(), bytemuck::cast_slice(tiles));
                    g.draw_elements_instanced(
                        glow::TRIANGLES,
                        topology.count,
                        glow::UNSIGNED_SHORT,
                        0,
                        tiles.len() as i32,
                    );
                };
                for &Instance {
                    index: i,
                    copy,
                    morph,
                    edges,
                } in &topology.tiles[(pass == Pass::Reflection) as usize]
                {
                    let t = &self.patches[i];
                    // The camera and sun see different subsets of the repeated terrain.
                    if pass != Pass::Reflection
                        && !copy_bounds(&self.patches, i, cols, copy).visible(&frustum)
                    {
                        continue;
                    }
                    batch[n] = [
                        t.x as i32,
                        t.y as i32,
                        // Vertex shader decodes width, height, copy, stride and phase.
                        (t.w as i32 + 1)
                            | (t.h as i32) << 6
                            | (copy.x + 2 + 5 * (copy.y + 2)) << 12
                            | (step as i32) << 17
                            | (morph as i32) << 22,
                        i32::from_le_bytes(edges),
                    ];
                    n += 1;
                    if n == batch.len() {
                        submit(&batch);
                        n = 0;
                    }
                }
                if n > 0 {
                    submit(&batch[..n])
                }
            }
        };
        draw();
        if self.wire && pass == Pass::Main {
            let loc = program.loc("wireOverlay");
            g.uniform_1_i32(loc.as_ref(), 1);
            g.enable(glow::POLYGON_OFFSET_LINE);
            g.polygon_offset(-1., -1.);
            g.polygon_mode(glow::FRONT_AND_BACK, glow::LINE);
            draw();
            g.polygon_mode(glow::FRONT_AND_BACK, glow::FILL);
            g.disable(glow::POLYGON_OFFSET_LINE);
            g.uniform_1_i32(loc.as_ref(), 0);
        }
        g.uniform_1_i32(active.as_ref(), 0);
    }
    pub fn has_background(&self) -> bool {
        self.backdrop.is_some()
    }
}

impl Camera {
    pub fn fly(&mut self, keys: &std::collections::HashSet<winit::keyboard::KeyCode>, dt: f32) {
        use winit::keyboard::KeyCode::*;
        let axis = |a, b| keys.contains(&a) as i32 as f32 - keys.contains(&b) as i32 as f32;
        let mut eye = Vec3::from(self.eye);
        let look = (Vec3::from(self.target) - eye).normalize();
        let yaw = look.x.atan2(-look.z) + axis(ArrowRight, ArrowLeft) * dt * 1.35;
        let pitch = (look.y.clamp(-1., 1.).asin() + axis(ArrowUp, ArrowDown) * dt * 1.35)
            .clamp(-1.569, 1.569);
        let dir = vec3(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            -yaw.cos() * pitch.cos(),
        );
        let right = vec3(yaw.cos(), 0., yaw.sin());
        let speed = if keys.contains(&ShiftLeft) { 225. } else { 34. };
        eye += (dir * axis(KeyW, KeyS) + right * axis(KeyD, KeyA) + Vec3::Y * axis(KeyE, KeyQ))
            * speed
            * dt;
        self.eye = eye.into();
        self.target = (eye + dir * 10.).into();
    }
    pub fn draw(self, g: &mut crate::render::Gfx, w: i32, h: i32) {
        self.begin(g, w, h);
        if let Some(field) = &g.field {
            g.light.environment = field.environment;
        }
        g.world(
            self.eye.into(),
            self.target.into(),
            g.light.environment.fog.into(),
            1.,
            1.,
        );
        g.flush();
    }
    pub fn begin(self, g: &mut crate::render::Gfx, w: i32, h: i32) {
        g.begin([0, 0, w, h], crate::scene::sky());
        self.sky(g);
    }
    pub fn sky(self, g: &mut crate::render::Gfx) {
        let eye = Vec3::from(self.eye);
        g.show_field = true;
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            let (x, y) = axis.any_orthonormal_pair();
            for side in [-1., 1.] {
                let corners = [-x - y, x - y, x + y, y - x].map(|d| eye + (d + side * axis) * 800.);
                g.face(corners, Vec3::ONE, crate::render::Kind::Sky);
            }
        }
    }
}

impl Terrain {
    pub unsafe fn dispose(self, g: &Context) {
        self.flow.dispose(g);
        if let Some(sun) = self.sun {
            sun.dispose(g)
        }
        if let Some(t) = self.backdrop {
            g.delete_texture(t)
        }
        for t in self.textures {
            g.delete_texture(t)
        }
        for t in self.topology.into_values() {
            g.delete_buffer(t.ebo);
        }
        g.delete_vertex_array(self.vao);
    }
    pub unsafe fn update_layer(&mut self, g: &Context, i: usize, m: &Material) {
        let data = m.parameters();
        g.bind_texture(glow::TEXTURE_2D, Some(self.textures[2]));
        g.tex_sub_image_2d(
            glow::TEXTURE_2D,
            0,
            0,
            i as i32,
            1,
            1,
            glow::RGBA,
            glow::FLOAT,
            glow::PixelUnpackData::Slice(Some(bytemuck::cast_slice(&data))),
        );
    }
    // Neighbour normals are reconstructed by the vertex shader on every draw.
    pub unsafe fn refresh(&mut self, g: &Context, lo: [usize; 2], hi: [usize; 2], geometry: bool) {
        if geometry {
            self.spans.clear();
            self.flow.dirty = Some(std::time::Instant::now());
        }
        for p in &mut self.patches {
            // Adjacent samples also contribute to the displacement normal.
            if p.x > hi[0] + 1 || p.y > hi[1] + 1 || p.x + p.w + 1 < lo[0] || p.y + p.h + 1 < lo[1]
            {
                continue;
            }
            if geometry {
                if let Some(s) = &mut self.sun {
                    s.changed(p)
                }
                p.min = Vec3::splat(f32::INFINITY);
                p.max = -p.min;
                for y in p.y..=p.y + p.h {
                    for x in p.x..=p.x + p.w {
                        let q = self.grid.at(x, y);
                        p.min = p.min.min(q);
                        p.max = p.max.max(q);
                    }
                }
                if let Some(s) = &mut self.sun {
                    s.changed(p)
                }
            }
        }
        g.bind_texture(glow::TEXTURE_2D, Some(self.textures[1]));
        self.grid
            .upload_region(g, lo, hi, self.origin, self.spacing);
    }
    // Each vertex has one owner, even where patch bounds overlap.
    pub(crate) fn brush_tiles(&self, center: Vec3, radius: f32) -> Vec<[usize; 2]> {
        brush_tiles(&self.patches, &self.grid, center, radius)
    }
    pub fn pick(&self, o: Vec3, d: Vec3) -> Option<(Vec3, Vec3, usize)> {
        let mut seed = 0;
        let mut normal = Vec3::Y;
        let mut best = VIEW_DISTANCE;
        for p in &self.patches {
            let a = (p.min - o) / d;
            let b = (p.max - o) / d;
            if a.min(b).max_element().max(0.) > a.max(b).min_element().min(best) {
                continue;
            }
            for y in p.y..p.y + p.h {
                for x in p.x..p.x + p.w {
                    let a = self.grid.at(x, y);
                    let b = self.grid.at(x + 1, y + 1);
                    for c in [self.grid.at(x + 1, y), self.grid.at(x, y + 1)] {
                        let u = b - a;
                        let v = c - a;
                        let h = d.cross(v);
                        let det = u.dot(h);
                        if det.abs() < 1e-7 {
                            continue;
                        }
                        let q = o - a;
                        let i = q.dot(h) / det;
                        let j = d.dot(q.cross(u)) / det;
                        let t = v.dot(q.cross(u)) / det;
                        if i >= 0. && j >= 0. && i + j <= 1. && t > 0. && t < best {
                            best = t;
                            seed = y * self.grid.width + x;
                            normal = u.cross(v).normalize() * det.signum();
                        }
                    }
                }
            }
        }
        (best < VIEW_DISTANCE).then_some((o + d * best, normal, seed))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn material_channels_are_independent() {
        let mut m: Material = serde_json::from_str(
            r#"{"color":"rock.png","metres":5,"relief":0.75,"roughness":0.4,"tint":[1.8,1.0,0.2]}"#,
        )
        .unwrap();
        let saved = serde_json::to_value(&m).unwrap();
        assert!(saved.get("roughness").is_none() && saved.get("tint").is_none());
        assert_eq!(m.parameters(), [5., 0., 0., 0.]);
        m.orm = Some("orm.png".into());
        assert_eq!(m.parameters(), [5., 0., 0., 0.]);
        m.normal = Some("normal.png".into());
        assert_eq!(m.parameters(), [5., 0., 1., 0.]);
        m.fine_normal = 0.35;
        m.height = Some("height.png".into());
        assert_eq!(m.parameters(), [5., 0.75, 3., 0.35]);
        m.normal = None;
        assert_eq!(m.parameters(), [5., 0.75, 2., 0.]);
    }
    #[test]
    fn non_emissive_terrain_orm_stays_below_glow_threshold() {
        for bytes in [
            include_bytes!("../assets/textures/basalt/Basalt_ORM.png").as_slice(),
            include_bytes!("../assets/textures/sandstone/Sandstone_ORM.png").as_slice(),
        ] {
            let orm = image::load_from_memory(bytes).unwrap().into_rgb8();
            assert_eq!(orm.pixels().map(|p| p[0]).max(), Some(128));
        }
    }
    #[test]
    fn partial_upload_uses_absolute_grid_coordinates() {
        let origin = vec3(-87., 32., 100.);
        let grid = Grid {
            width: 35,
            height: 4,
            points: (0..140)
                .map(|i| {
                    let x = (i % 35) as f32;
                    let y = (i / 35) as f32;
                    let rest = origin + vec3(x, 0., -y) * 2.;
                    (rest + vec3(-y, x * 0.5, y * 0.25)).extend(1.25)
                })
                .collect(),
        };
        let region = grid.region([31, 1], [34, 3], origin, 2.);
        assert_eq!(region.len(), 4 * 3 * 4);
        for (i, p) in region.chunks_exact(4).enumerate() {
            let x = 31. + (i % 4) as f32;
            let y = 1. + (i / 4) as f32;
            assert_eq!(p, [-y, x * 0.5, y * 0.25, 1.25]);
        }
    }
    #[test]
    fn span_culling_encloses_bent_repeated_tiles() {
        let grid = Grid {
            width: 137,
            height: 117,
            points: (0..137 * 117)
                .map(|i| {
                    let x = (i % 137) as f32;
                    let y = (i / 137) as f32;
                    vec4(
                        x + 12. * y.sin(),
                        (x - y).sin() * 17.,
                        -y + x.cos() * 15.,
                        0.,
                    )
                })
                .collect(),
        };
        let tiles = Patch::bounds(&grid);
        let cols = (grid.width - 1).div_ceil(TILE);
        for x in -2..=2 {
            for y in -2..=2 {
                let copy = ivec2(x, y);
                let spans = span_bounds(&tiles, cols, copy);
                for i in 0..tiles.len() {
                    let p = copy_bounds(&tiles, i, cols, copy);
                    let outer = spans[i / SPAN];
                    assert!(outer.min.cmple(p.min).all() && outer.max.cmpge(p.max).all());
                }
            }
        }
    }
    #[test]
    fn mirrored_copies_share_the_edge_stride() {
        for cols in [1, 2, 3, 6] {
            for y in -2..=2 {
                for (x, edge) in [(-2, cols - 1), (-1, 0), (0, cols - 1), (1, 0)] {
                    let depth = |x| copy_depth(edge, cols, cols * 3, ivec2(x, y));
                    assert_eq!(depth(x), depth(x + 1));
                }
            }
        }
    }
    #[test]
    fn distant_tiles_and_lod() {
        let clip = Mat4::perspective_rh_gl(1., 1., 0.2, VIEW_DISTANCE);
        let mut tile = Patch {
            x: 0,
            y: 0,
            w: 32,
            h: 32,
            min: vec3(-20., -10., -5000.),
            max: vec3(20., 10., -4936.),
        };
        assert!(tile.visible(&planes(clip)));
        tile.min.z = 10.;
        tile.max.z = 20.;
        assert!(!tile.visible(&planes(clip)));
        tile.min.z = -10.;
        assert!(tile.visible(&planes(clip)));
        assert_eq!(
            [4.01, 4., 2.01, 2., 1.01, 1., 0.51, 0.5].map(|d| stride(lod(d))),
            [1, 2, 2, 4, 4, 8, 8, 16]
        );
    }
    #[test]
    fn terrain_detail_follows_projected_cell_size() {
        let view = |w: i32, h: i32, fov| {
            TerrainView::new(
                Vec3::ZERO,
                Mat4::IDENTITY,
                Mat4::perspective_rh_gl(fov, w as f32 / h as f32, 0.2, VIEW_DISTANCE),
                h,
            )
        };
        let fov = crate::scene::FOV;
        let mut patch = Patch {
            x: 0,
            y: 0,
            w: TILE,
            h: TILE,
            min: vec3(-24., -4., -248.),
            max: vec3(24., 4., -200.),
        };
        let level = |c: TerrainView| c.level(&patch, 1.5);
        let full = level(view(1920, 1080, fov));
        let half = level(view(960, 540, fov));
        assert_eq!(stride(full), 1);
        assert_eq!(half, full + OCTAVE);
        assert_eq!(level(view(960, 1080, fov)), full);
        assert!(level(view(960, 540, 1.25)) > half);
        assert_eq!(level(view(480, 270, fov)), half + OCTAVE);
        assert_eq!(view(1920, 1080, fov).level(&patch, 0.75), half);
        patch.w = 7;
        patch.h = 3;
        assert_eq!(view(960, 540, fov).level(&patch, 1.5), half);
        patch.max.z = 0.;
        assert_eq!(view(960, 540, fov).level(&patch, 1.5), 0);
    }
    #[test]
    fn pixel_morph_band() {
        for step in [1, 2, 4, 8] {
            let level = |px: f32| lod(px / (2 * step) as f32);
            let amount = |px| phase(level(px), level(px));
            assert_eq!(amount(12.), 0);
            assert_eq!(amount(10.), 64);
            assert_eq!(amount(8.01), 128);
            assert_eq!(stride(level(8.)), step * 2);
        }
    }
    #[test]
    fn all_steps_cover_partial_tiles_without_cracks() {
        for (w, h) in [(32, 32), (31, 29), (17, 32), (32, 3), (1, 2), (13, 7)] {
            for step in [1usize, 2, 4, 8, 16] {
                let mut edges = std::collections::HashMap::new();
                let mut area = 0;
                let p =
                    |i: u16| ivec2((i as usize % (w + 1)) as i32, (i as usize / (w + 1)) as i32);
                for tri in indices(w, h, step).chunks_exact(3) {
                    let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
                    let cross = (b - a).perp_dot(c - a);
                    assert!(cross > 0);
                    area += cross;
                    for i in 0..3 {
                        let (a, b) = (tri[i], tri[(i + 1) % 3]);
                        *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                    }
                }
                assert_eq!(area as usize, 2 * w * h);
                let mut perimeter = 0usize;
                for ((a, b), n) in edges {
                    if n == 1 {
                        let a = p(a);
                        let b = p(b);
                        let (start, end, limit) = if a.x == b.x {
                            (a.y.min(b.y), a.y.max(b.y), h)
                        } else {
                            (a.x.min(b.x), a.x.max(b.x), w)
                        };
                        assert_eq!(start as usize % step, 0);
                        assert_eq!(end as usize, (start as usize + step).min(limit));
                        assert!(
                            (a.x == b.x && (a.x == 0 || a.x == w as i32))
                                || (a.y == b.y && (a.y == 0 || a.y == h as i32))
                        );
                        perimeter += 1;
                    } else {
                        assert_eq!(n, 2);
                    }
                }
                assert_eq!(
                    perimeter,
                    (0..4)
                        .map(|i| if i % 2 == 0 { w } else { h }.div_ceil(step))
                        .sum::<usize>()
                );
            }
        }
    }
    #[test]
    fn morph_matches_next_mesh_even_at_partial_edges() {
        for step in [1, 2, 4, 8] {
            for (w, h) in [(32, 32), (29, 31), (1, 7), (32, 3), (17, 32)] {
                let parent = |i: u16| {
                    let snap = |x: usize, end| if x == end { x } else { x & !step };
                    let x = snap(i as usize % (w + 1), w);
                    let y = snap(i as usize / (w + 1), h);
                    (y * (w + 1) + x) as u16
                };
                let mut folded = Vec::new();
                for tri in indices(w, h, step).chunks_exact(3) {
                    let [a, b, c] = [parent(tri[0]), parent(tri[1]), parent(tri[2])];
                    if a != b && b != c && a != c {
                        folded.extend([a, b, c]);
                    }
                }
                assert_eq!(folded, indices(w, h, 2 * step));
            }
        }
    }

    #[test]
    fn shared_edges_agree_through_every_transition() {
        for a in 0..=MAX_LEVEL * OCTAVE {
            for b in a..=(a + HALF).min(MAX_LEVEL * OCTAVE) {
                if stride(a) == stride(b) {
                    assert_eq!(phase(a, b), phase(b, a));
                } else {
                    assert_eq!(stride(a) * 2, stride(b));
                    assert_eq!(phase(a, b), HALF as u8);
                    assert_eq!(phase(b, a), 0);
                }
            }
            if a % OCTAVE == OCTAVE - 1 {
                assert_eq!(phase(a, a), HALF as u8);
            }
        }
    }
    #[test]
    fn balance_and_triangle_budget() {
        let mut levels = [4 * OCTAVE; 10];
        levels[9] = 0;
        balance(&mut levels, 10);
        assert_eq!(levels.map(stride), [16, 16, 8, 8, 4, 4, 2, 2, 1, 1]);
        assert_eq!(indices(32, 32, 8).len() / 3, 32);
    }
    #[test]
    fn displaced_bounds_use_all_three_world_axes() {
        let mut grid = Grid {
            width: 2,
            height: 2,
            points: vec![Vec4::ZERO; 4],
        };
        grid.points[3] = vec4(1200., 80., -400., 0.);
        let tile = &Patch::bounds(&grid)[0];
        assert_eq!(tile.distance(vec3(1200., 80., -400.)), 0.);
        assert_eq!(tile.distance(vec3(1200., 91., -400.)), 11.);
    }
}

fn brush_tiles(patches: &[Patch], grid: &Grid, center: Vec3, radius: f32) -> Vec<[usize; 2]> {
    let mut tiles = Vec::new();
    for p in patches.iter().filter(|p| p.distance(center) <= radius) {
        let last_x = p.x + TILE == grid.width - 1;
        let last_y = p.y + TILE == grid.height - 1;
        tiles.push([p.x, p.y]);
        if last_x {
            tiles.push([p.x + TILE, p.y]);
        }
        if last_y {
            tiles.push([p.x, p.y + TILE]);
        }
        if last_x && last_y {
            tiles.push([p.x + TILE, p.y + TILE]);
        }
    }
    tiles
}

#[test]
fn brush_finds_both_sides_of_fold_and_last_row() {
    let grid = Grid {
        width: 129,
        height: 65,
        points: (0..129 * 65)
            .map(|i| vec4(((i % 129) as f32 - 64.).abs(), (i / 129) as f32, 0., 0.))
            .collect(),
    };
    let p = Patch::bounds(&grid);
    for center in [vec3(32., 32., 0.), vec3(64., 64., 0.)] {
        let blocks = brush_tiles(&p, &grid, center, 1.5);
        for (i, v) in grid.points.iter().enumerate() {
            if v.truncate().distance(center) < 1.5 {
                let owner = [i % 129 / TILE * TILE, i / 129 / TILE * TILE];
                assert_eq!(blocks.iter().filter(|&&b| b == owner).count(), 1);
            }
        }
    }
}
