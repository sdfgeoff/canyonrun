use super::*;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
const INK: Vec4 = vec4(0.023, 0.054, 0.096, 0.97);
const TILE: Vec4 = vec4(0.072, 0.132, 0.19, 1.);
const ICE: Vec4 = vec4(0.24, 0.94, 1., 1.);
const GOLD: Vec4 = vec4(1., 0.69, 0.21, 1.);
const DIM: Vec4 = vec4(0.61, 0.74, 0.82, 1.);
const WHITE: Vec4 = Vec4::ONE;
const AXES: [Vec4; 3] = [
    vec4(1., 0.31, 0.23, 1.),
    vec4(0.42, 1., 0.36, 1.),
    vec4(0.19, 0.61, 1., 1.),
];
const COLORS: [Vec4; 6] = [WHITE, WHITE, AXES[1], GOLD, ICE, AXES[0]];
const WIDTH: f32 = 300.;
const TOP: f32 = 52.;
const FOOT: f32 = 32.;
#[derive(Clone, Copy, Default)]
pub(super) struct Pointer {
    pos: Vec2,
    delta: Vec2,
    click: bool,
    left: bool,
    right: bool,
    scroll: f32,
    origin: Vec2,
}
struct Ui<'a> {
    g: &'a mut Gfx,
    p: Pointer,
    shift: bool,
}
fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_graphic() { c } else { ' ' })
        .collect()
}
fn line(g: &mut Gfx, a: Vec2, b: Vec2, w: f32, c: Vec4) {
    let n = (b - a).normalize_or_zero().perp() * w * 0.5;
    for p in [a - n, b - n, b + n, b + n, a + n, a - n] {
        g.hud.extend([p.x, p.y, -1., -1., c.x, c.y, c.z, c.w])
    }
}
fn ring(g: &mut Gfx, p: Vec2, r: f32, c: Vec4) {
    let mut prev = p + Vec2::X * r;
    for i in 1..=40 {
        let q = p + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 40.) * r;
        line(g, prev, q, 2., c);
        prev = q;
    }
}
fn contains(p: Vec2, x: f32, y: f32, w: f32, h: f32) -> bool {
    p.x >= x && p.x < x + w && p.y >= y && p.y < y + h
}
impl Ui<'_> {
    fn text(&mut self, x: f32, y: f32, s: &str, c: Vec4) {
        self.g.text(x, y, 11.5, &clean(s), c)
    }
    fn button(&mut self, x: f32, y: f32, w: f32, name: &str, on: bool) -> bool {
        let hover = contains(self.p.pos, x, y, w, 28.);
        let bg = if on {
            ICE
        } else if hover {
            vec4(0.13, 0.34, 0.42, 1.)
        } else {
            TILE
        };
        self.g.panel(x, y, w, 28., bg);
        let mut s = clean(name);
        let h = ((w - 9.) / self.g.text_width(1., &s)).clamp(9., 11.5);
        while !s.is_empty() && self.g.text_width(h, &s) > w - 8. {
            s.pop();
        }
        self.g.text(
            x + (w - self.g.text_width(h, &s)) * 0.5,
            y + (28. - h) * 0.5,
            h,
            &s,
            if on { INK } else { WHITE },
        );
        hover && self.p.click
    }
    fn adjust(
        &mut self,
        y: f32,
        name: &str,
        v: &mut f32,
        step: f32,
        range: std::ops::RangeInclusive<f32>,
    ) -> bool {
        self.text(16., y + 7., name, DIM);
        let minus = self.button(132., y, 28., "-", false);
        let plus = self.button(256., y, 28., "+", false);
        let drag = self.p.left && contains(self.p.origin, 164., y, 88., 28.);
        self.button(164., y, 88., &format!("{v:.2}"), drag);
        let mut delta = plus as i32 as f32 - minus as i32 as f32;
        if drag {
            delta += self.p.delta.x * 0.3
        }
        if contains(self.p.pos, 132., y, 152., 28.) {
            delta += self.p.scroll
        }
        let old = *v;
        if delta != 0. {
            *v = (*v + delta * step * if self.shift { 10. } else { 1. })
                .clamp(*range.start(), *range.end());
        }
        old != *v
    }
    fn cycle(&mut self, y: f32, name: &str, index: &mut usize, n: usize) -> bool {
        if n == 0 {
            return false;
        }
        let a = self.button(16., y, 32., "<", false);
        let b = self.button(252., y, 32., ">", false);
        self.button(52., y, 196., name, false);
        if a || b {
            *index = (*index + if a { n - 1 } else { 1 }) % n;
        }
        a || b
    }
}
impl Editor {
    pub fn event(&mut self, e: &WindowEvent) {
        let p = &mut self.input;
        match e {
            WindowEvent::CursorMoved { position, .. } => {
                let q = vec2(position.x as f32, position.y as f32);
                p.delta += q - p.pos;
                p.pos = q;
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = *state == ElementState::Pressed;
                if down {
                    p.origin = p.pos;
                    p.delta = Vec2::ZERO
                }
                match button {
                    MouseButton::Left => {
                        p.left = down;
                        p.click |= down
                    }
                    MouseButton::Right => p.right = down,
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                p.scroll += match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 48.,
                }
            }
            WindowEvent::Focused(false) => {
                p.left = false;
                p.right = false;
                p.click = false;
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !event.repeat
                    && event.physical_key == winit::keyboard::KeyCode::Escape =>
            {
                if self.pending.is_some() {
                    self.pending = None
                } else if self.panel != 0 {
                    self.panel = 0
                } else if self.preview.is_some() {
                    self.preview = None
                } else {
                    self.close()
                }
            }
            _ => {}
        }
    }
    pub(super) fn interface(&mut self, g: &mut Gfx, vp: Mat4, dt: f32, scale: f32, shift: bool) {
        let mut p = self.input;
        p.pos /= scale;
        p.delta /= scale;
        p.origin /= scale;
        self.input.click = false;
        self.input.scroll = 0.;
        self.input.delta = Vec2::ZERO;
        let mut ui = Ui { g, p, shift };
        if let Err(e) = self.draw_ui(&mut ui, vp, dt) {
            self.status = e;
        }
        let size = ui.g.size;
        ui.g.panel(0., size.y - FOOT, size.x, FOOT, INK);
        ui.text(15., size.y - 23., &self.status, GOLD);
        if self.status.len() < 43 {
            ui.text(
                size.x - 687.,
                size.y - 23.,
                "WASD  Fly     Q/E  Height     Right drag  Look     Wheel  Dolly     Shift  Fast",
                DIM,
            );
        }
    }
    fn draw_ui(&mut self, u: &mut Ui, vp: Mat4, dt: f32) -> Result<(), String> {
        let size = u.g.size;
        if self.pending.is_some() {
            let x = size.x / 2. - 180.;
            let y = size.y / 2. - 65.;
            u.g.panel(x, y, 360., 130., INK);
            u.text(x + 22., y + 26., "Discard unsaved edits?", WHITE);
            if u.button(x + 22., y + 72., 151., "Keep editing", true) {
                self.pending = None
            }
            if u.button(x + 185., y + 72., 151., "Discard", false) {
                self.dirty = false;
                let r = self.pending.take().unwrap();
                if let Err(e) = self.request(u.g, r) {
                    self.dirty = true;
                    return Err(e);
                }
            }
            return Ok(());
        }
        if self.panel == 0 && self.preview.is_none() {
            self.viewport(u, vp, dt)
        }
        u.g.panel(0., 0., size.x, TOP, INK);
        u.g.panel(15., 12., 4., 28., GOLD);
        u.g.text(30., 19., 13., "MAP EDITOR", ICE);
        if u.button(165., 12., 66., "Menu", false) {
            self.close()
        }
        if u.button(237., 12., 60., "New", self.panel == 1) {
            self.panel = if self.panel == 1 { 0 } else { 1 };
            u.p.click = false;
        }
        if u.button(303., 12., 65., "Open", false) {
            if let Some(p) = files::dialog("Open vector map", "*.json", false)? {
                self.request(u.g, Request::Open(p))?
            }
        }
        if u.button(374., 12., 105., "Import race", self.panel == 2) {
            self.panel = if self.panel == 2 { 0 } else { 2 };
            u.p.click = false;
        }
        if u.button(485., 12., 64., "Save", false) {
            self.save(false)?
        }
        if u.button(555., 12., 82., "Save as", false) {
            self.save(true)?
        }
        if u.button(651., 12., 62., "Undo", false) {
            self.history(u.g, true)?
        }
        if u.button(719., 12., 62., "Redo", false) {
            self.history(u.g, false)?
        }
        if u.button(size.x - 296., 12., 86., "Reset view", false) {
            self.cam = self.terrain.as_ref().unwrap().camera
        }
        if u.button(
            size.x - 204.,
            12.,
            106.,
            if self.preview.is_some() {
                "Stop"
            } else {
                "Fly route"
            },
            true,
        ) {
            if self.preview.is_some() {
                self.preview = None
            } else if sample(&self.doc.d.course.flight(), 0.).is_some() {
                self.preview = Some(0.);
                self.panel = 0
            } else {
                return Err("Add at least two flight points first".into());
            }
        }
        if u.button(
            size.x - 92.,
            12.,
            78.,
            &format!("{} m/s", self.speed),
            false,
        ) {
            self.speed = match self.speed as i32 {
                75 => 150.,
                150 => 278.,
                278 => 25.,
                _ => 75.,
            }
        }
        if self.preview.is_some() && self.panel == 0 {
            return Ok(());
        }
        u.g.panel(0., TOP, WIDTH, size.y - TOP - FOOT, INK);
        if self.panel == 1 {
            u.text(16., 72., "NEW GRID   /   Current palette", ICE);
            for (i, name) in ["Columns", "Rows"].iter().enumerate() {
                let mut n = self.dimensions[i] as f32;
                if u.adjust(112. + i as f32 * 36., name, &mut n, 4., 3.0..=16384.) {
                    self.dimensions[i] = n.round() as usize
                }
            }
            u.adjust(184., "Spacing m", &mut self.spacing, 0.25, 0.1..=100.);
            if u.button(16., 240., 128., "Create", true) {
                self.panel = 0;
                self.request(u.g, Request::New)?
            }
            if u.button(150., 240., 134., "Cancel", false) {
                self.panel = 0
            }
            return Ok(());
        }
        if self.panel == 2 {
            u.text(16., 72., "IMPORT A RACE COPY", ICE);
            u.text(16., 100., "Terrain, flight paths and pickups", DIM);
            for (k, name) in crate::sim::COURSES.iter().enumerate() {
                if u.button(16., 136. + 36. * k as f32, 268., name, false) {
                    self.panel = 0;
                    self.request(u.g, Request::Track(k))?
                }
            }
            if u.button(16., 298., 268., "Cancel", false) {
                self.panel = 0
            }
            return Ok(());
        }
        let name = self.path.as_deref().map(label).unwrap_or("Untitled".into());
        u.text(
            16.,
            68.,
            &format!(
                "{}{}",
                name.chars().take(28).collect::<String>(),
                if self.dirty { " *" } else { "" }
            ),
            WHITE,
        );
        u.text(
            16.,
            90.,
            &format!(
                "{} x {}    /    {} m grid",
                self.doc.grid.width, self.doc.grid.height, self.doc.d.spacing
            ),
            DIM,
        );
        let prev = self.doc.clone();
        if u.adjust(
            115.,
            "Ceiling Y m",
            &mut self.doc.d.course.ceiling,
            1.,
            -32000.0..=32000.,
        ) {
            self.remember(prev)
        }
        let group = match self.tool {
            0 => 0,
            1 | 2 => 1,
            _ => 2,
        };
        for (i, name) in ["SCULPT", "OBJECTS", "ROUTE"].iter().enumerate() {
            if u.button(16. + 91. * i as f32, 154., 86., name, group == i) && group != i {
                self.select_tool([0, 1, 4][i]);
            }
        }
        if self.tool == 0 {
            if u.button(16., 189., 131., "Brush", !self.materials_tab) {
                self.materials_tab = false
            }
            if u.button(153., 189., 131., "Materials", self.materials_tab) {
                self.images = files::images();
                self.materials_tab = true;
                self.brush = 3
            }
        } else {
            let (first, count) = if self.tool < 3 { (1, 2) } else { (3, 3) };
            let width = 273. / count as f32;
            for (i, name) in TOOLS.iter().enumerate().skip(first).take(count) {
                if u.button(
                    16. + (i - first) as f32 * width,
                    189.,
                    width - 5.,
                    name,
                    self.tool == i,
                ) {
                    self.select_tool(i)
                }
            }
        }
        u.g.panel(16., 231., 268., 1., TILE);
        if self.tool == 0 {
            if u.button(16., 243., 84., "Wire", self.wire) {
                self.wire = !self.wire
            }
            if u.button(106., 243., 86., "Ceiling", self.show_ceiling) {
                self.show_ceiling = !self.show_ceiling
            }
            if u.button(198., 243., 86., "Sky...", self.doc.d.background.is_some()) {
                let mut next = self.doc.clone();
                next.d.background = if u.shift {
                    None
                } else if let Some(path) = files::dialog(
                    "Sky panorama (2:1)",
                    "*.png *.jpg *.jpeg *.PNG *.JPG",
                    false,
                )? {
                    Some(path)
                } else {
                    return Ok(());
                };
                let prev = self.doc.clone();
                self.replace(u.g, next)?;
                self.remember(prev);
            }
            if self.materials_tab {
                self.materials(u)
            } else {
                self.brush_settings(u)
            }
        } else {
            self.objects(u)
        }
    }
    fn select_tool(&mut self, i: usize) {
        self.tool = i;
        self.selected = None;
        self.height = if i == 1 { 0. } else { 20. };
        self.mode = 0;
        self.drag = None;
        if i == 1 {
            self.library = files::models();
        }
    }
    fn brush_settings(&mut self, u: &mut Ui) -> Result<(), String> {
        for (i, name) in [
            "Raise", "Lower", "Smooth", "Paint", "Grab", "Twist", "Pinch", "Flatten",
        ]
        .iter()
        .enumerate()
        {
            if u.button(
                16. + 68. * (i % 4) as f32,
                286. + 33. * (i / 4) as f32,
                64.,
                name,
                self.brush == i,
            ) {
                self.brush = i
            }
        }
        u.adjust(361., "Radius m", &mut self.radius, 1., 0.5..=500.);
        match self.brush {
            4 => {
                for (i, name) in ["View", "Depth", "Normal", "X", "Y", "Z"]
                    .iter()
                    .enumerate()
                {
                    if u.button(
                        16. + 91. * (i % 3) as f32,
                        396. + 33. * (i / 3) as f32,
                        86.,
                        name,
                        self.axis == i,
                    ) {
                        self.axis = i
                    }
                }
            }
            3 => {
                let name = label(&self.doc.d.materials[self.layer].color);
                u.cycle(399., &name, &mut self.layer, self.doc.d.materials.len());
            }
            5 => u.text(16., 406., "Drag sideways to twist.", DIM),
            _ => {
                u.adjust(396., "Strength", &mut self.strength, 1., 1.0..=200.);
            }
        }
        u.text(16., 477., "BRUSH MASK", GOLD);
        if u.button(16., 505., 131., "Soft round", self.mask.is_none()) {
            self.mask = None
        }
        if u.button(153., 505., 131., "Texture...", self.mask.is_some()) {
            if let Some(p) = files::dialog("Brush mask", "*.png *.jpg *.jpeg *.PNG *.JPG", false)? {
                let im = image::open(&p).map_err(|e| e.to_string())?.to_luma_alpha8();
                let gray = image::GrayImage::from_fn(im.width(), im.height(), |x, y| {
                    let [l, a] = im.get_pixel(x, y).0;
                    image::Luma([(l as u16 * a as u16 / 255) as u8])
                });
                self.mask = Some((p, gray))
            }
        }
        if let Some((path, mask)) = &self.mask {
            for y in 0..24 {
                for x in 0..24 {
                    let gray = mask.get_pixel(x * mask.width() / 24, y * mask.height() / 24)[0]
                        as f32
                        / 255.;
                    u.g.panel(
                        16. + x as f32 * 3.,
                        544. + y as f32 * 3.,
                        3.,
                        3.,
                        Vec3::splat(gray).extend(1.),
                    )
                }
            }
            u.text(
                98.,
                555.,
                &label(path).chars().take(18).collect::<String>(),
                WHITE,
            );
            u.text(98., 582., "White applies fully.", DIM);
        } else {
            u.text(16., 558., "Drag over the terrain.", DIM);
            u.text(16., 584., "Shift-click Sky to reset.", DIM);
        }
        Ok(())
    }
    fn materials(&mut self, u: &mut Ui) -> Result<(), String> {
        u.text(151., 288., "SURFACE", GOLD);
        u.text(16., 463., "BASE COLOUR LIBRARY", GOLD);
        let filter = "*.png *.jpg *.jpeg *.PNG *.JPG";
        let mut next = self.doc.clone();
        let mut reload = false;
        let m = &mut next.d.materials[self.layer];
        let mut textures = self.images.clone();
        if !textures.contains(&m.color) {
            textures.push(m.color.clone())
        }
        let mut index = textures.iter().position(|p| *p == m.color).unwrap();
        if u.cycle(482., &label(&m.color), &mut index, textures.len()) {
            m.color = textures[index].clone();
            reload = true;
        }

        if u.button(150., 314., 134., "+ Material", false) {
            if let Some(color) = files::dialog("Base colour", filter, false)? {
                next.d.materials.push(Material {
                    color,
                    normal: None,
                    orm: None,
                    height: None,
                    metres: 10.,
                    relief: 0.15,
                    roughness: 1.,
                    tint: [1.; 3],
                });
                reload = true;
            }
        }
        let m = &self.doc.d.materials[self.layer];
        let text = format!("{:02}   {}", self.layer, label(&m.color));
        if u.cycle(424., &text, &mut self.layer, self.doc.d.materials.len()) {
            self.brush = 3
        }
        let m = &mut next.d.materials[self.layer];
        for (i, (name, set)) in [
            ("Colour", true),
            ("Height", m.height.is_some()),
            ("Normal", m.normal.is_some()),
            ("ORM", m.orm.is_some()),
        ]
        .into_iter()
        .enumerate()
        {
            if u.button(
                150. + (i % 2) as f32 * 69.,
                349. + (i / 2) as f32 * 33.,
                65.,
                name,
                set,
            ) {
                if i != 0 && u.shift {
                    *match i {
                        1 => &mut m.height,
                        2 => &mut m.normal,
                        _ => &mut m.orm,
                    } = None;
                    reload = true;
                } else if let Some(p) = files::dialog(name, filter, false)? {
                    match i {
                        0 => m.color = p,
                        1 => m.height = Some(p),
                        2 => m.normal = Some(p),
                        _ => m.orm = Some(p),
                    }
                    reload = true
                }
            }
        }
        let mut changed = u.adjust(520., "Tile size m", &mut m.metres, 0.25, 0.1..=1000.);
        changed |= u.adjust(553., "Relief m", &mut m.relief, 0.02, 0.0..=8.);
        changed |= u.adjust(586., "Roughness", &mut m.roughness, 0.02, 0.0..=1.);

        u.text(16., 628., "Shift-click a map to clear it.", DIM);
        if changed || reload {
            let prev = self.doc.clone();
            if reload {
                self.replace(u.g, next)?;
                if self.doc.d.materials.len() > prev.d.materials.len() {
                    self.layer = self.doc.d.materials.len() - 1;
                    self.brush = 3;
                }
            } else {
                unsafe {
                    self.terrain
                        .as_mut()
                        .unwrap()
                        .update_layer(&u.g.gl, self.layer, m)
                }
                self.doc = next;
            }
            self.remember(prev);
        }
        Ok(())
    }
    fn objects(&mut self, u: &mut Ui) -> Result<(), String> {
        if self.tool == 1 {
            u.text(150., 249., "MODEL LIBRARY", GOLD);
            if u.button(150., 280., 134., "+ Import GLB", false) {
                if let Some(p) = files::dialog("Add static model", "*.glb *.GLB", false)? {
                    self.import(u.g, &p)?;
                    self.asset = Some(p);
                    self.selected = None;
                }
            }
            let mut assets = self.library.clone();
            for p in self.models.keys() {
                if !assets.contains(p) {
                    assets.push(p.clone())
                }
            }
            if !assets.is_empty() {
                let mut i = assets
                    .iter()
                    .position(|p| Some(p) == self.asset.as_ref())
                    .unwrap_or_else(|| {
                        assets
                            .iter()
                            .position(|p| label(p) == "timing_pylon.glb")
                            .unwrap_or(0)
                    });
                u.cycle(376., &label(&assets[i]), &mut i, assets.len());
                let changed = self.asset.as_ref() != Some(&assets[i]);
                self.asset = Some(assets[i].clone());
                if changed {
                    self.import(u.g, &assets[i])?;
                }
            }
        } else if self.tool == 2 {
            if u.button(150., 267., 134., "Ammo", self.ammo) {
                self.ammo = true
            }
            if u.button(150., 305., 134., "Health", !self.ammo) {
                self.ammo = false
            }
        } else {
            u.text(16., 249., "FLIGHT PLAN", COLORS[self.tool]);
            u.text(16., 279., "Click terrain to append a point.", DIM);
        }
        let dy = if self.tool == 1 {
            94.
        } else if self.tool == 2 {
            58.
        } else {
            0.
        };
        u.adjust(318. + dy, "Offset m", &mut self.height, 1., -1000.0..=2000.);
        let t = self.tool;
        let n = self.doc.d.course.len(t);
        u.text(
            16.,
            365. + dy,
            &format!("{}   /   {}", TOOLS[t].to_uppercase(), n),
            GOLD,
        );
        if n > 0 {
            let mut i = self.selected.unwrap_or(n - 1);
            let title = self.selected.map_or("Select item".into(), |i| {
                format!("{:03}    /    {n:03}", i + 1)
            });
            if u.cycle(391. + dy, &title, &mut i, n) {
                self.selected = Some(i)
            }
            if self.selected.is_none() && contains(u.p.pos, 52., 391. + dy, 196., 28.) && u.p.click
            {
                self.selected = Some(0)
            }
        }
        if let Some(i) = self.selected.filter(|&i| i < n) {
            let prev = self.doc.clone();
            let c = &mut self.doc.d.course;
            let pos = Vec3::from(c.position(t, i));
            let mut changed = false;
            if t == 1 {
                for (j, name) in ["Move", "Rotate", "Scale"].iter().enumerate() {
                    if u.button(16. + 91. * j as f32, 430. + dy, 86., name, self.mode == j) {
                        self.mode = j
                    }
                }
            } else if t == 2 {
                let site = &mut c.pickups[i];
                if u.button(
                    16.,
                    430. + dy,
                    268.,
                    if site.ammo {
                        "Change to health"
                    } else {
                        "Change to ammo"
                    },
                    false,
                ) {
                    site.ammo = !site.ammo;
                    changed = true;
                }
            } else {
                for (k, j) in [i.saturating_sub(1), (i + 1).min(n - 1)]
                    .into_iter()
                    .enumerate()
                {
                    if u.button(
                        16. + 137. * k as f32,
                        430. + dy,
                        131.,
                        ["Earlier", "Later"][k],
                        false,
                    ) {
                        c.path(t).swap(i, j);
                        self.selected = Some(j);
                        changed = true;
                    }
                }
            }
            if u.button(16., 467. + dy, 131., "Focus", false) {
                self.cam = Camera {
                    eye: (pos + vec3(0., 15., 34.)).into(),
                    target: pos.into(),
                }
            }
            if u.button(153., 467. + dy, 131., "Delete", false) {
                match t {
                    1 => {
                        c.props.remove(i);
                    }
                    2 => {
                        c.pickups.remove(i);
                    }
                    _ => {
                        c.path(t).remove(i);
                    }
                }
                self.selected = None;
                changed = true
            }
            if changed {
                self.remember(prev)
            }
            u.text(
                16.,
                504. + dy,
                &format!("X {:.1}   Y {:.1}   Z {:.1}", pos.x, pos.y, pos.z),
                WHITE,
            );
            if t == 4 && pos.y > self.doc.d.course.ceiling {
                u.text(16., 538., "Above ceiling - preview limited", GOLD)
            }
        }
        if t >= 3 {
            u.text(16., 575., "Click to place or select.", DIM);
            u.text(16., 597., "Drag a handle to transform.", DIM);
        }
        u.text(16., 619., "Shift-click terrain to relocate.", DIM);
        Ok(())
    }
    fn viewport(&mut self, u: &mut Ui, vp: Mat4, dt: f32) {
        let size = u.g.size;
        let p = u.p;

        let inside = |v: Vec2| contains(v, WIDTH, TOP, size.x - WIDTH, size.y - TOP - FOOT);
        let hover = inside(p.pos);
        let click = hover && p.click;
        let eye = Vec3::from(self.cam.eye);
        let dir = (Vec3::from(self.cam.target) - eye).normalize();
        if p.right && inside(p.origin) {
            let yaw = dir.x.atan2(-dir.z) + p.delta.x * 0.004;
            let pitch = (dir.y.asin() - p.delta.y * 0.004).clamp(-1.569, 1.569);
            self.cam.target = (eye
                + vec3(
                    yaw.sin() * pitch.cos(),
                    pitch.sin(),
                    -yaw.cos() * pitch.cos(),
                ) * 10.)
                .into()
        }
        if hover && p.scroll != 0. {
            let movement = dir * p.scroll * if u.shift { 50. } else { 6. };
            self.cam.eye = (eye + movement).into();
            self.cam.target = (Vec3::from(self.cam.target) + movement).into();
        }
        let project = |q: Vec3| {
            let a = vp * q.extend(1.);
            (a.w > 0.21 && a.w < 1500.).then(|| size * 0.5 * (Vec2::ONE + vec2(a.x, -a.y) / a.w))
        };
        let mut hit = None;
        let mut best = 12.;
        let mut shown: Vec<Vec2> = vec![];
        let mut last = None;
        let c = &self.doc.d.course;
        for t in [3, 4, 5, 1, 2] {
            for i in 0..c.len(t) {
                let point = project(c.position(t, i).into());
                if let Some(q) = point {
                    let col = COLORS[t];
                    if let Some(a) = last.filter(|_| t >= 3) {
                        line(u.g, a, q, 2., col)
                    }
                    if self.tool == t && q.distance(p.pos) < best {
                        best = q.distance(p.pos);
                        hit = Some(i)
                    }
                    if shown.iter().all(|p| p.distance(q) > 24.)
                        || self.tool == t && self.selected == Some(i)
                    {
                        shown.push(q);
                        ring(u.g, q, if self.tool == t { 6. } else { 3. }, INK);
                        ring(u.g, q, if self.tool == t { 5. } else { 2. }, col);
                        if self.tool == t {
                            u.text(q.x + 9., q.y - 15., &(i + 1).to_string(), col)
                        }
                    }
                }
                if t >= 3 {
                    last = point
                }
            }
        }
        if !p.left {
            self.painting = false;
            self.drag = None
        }
        if let Some(i) = self.selected {
            let point = Vec3::from(c.position(self.tool, i));
            if let Some(q) = project(point) {
                ring(u.g, q, 10., WHITE);
                let radius = 2. * (point - eye).dot(dir) * (0.5f32).tan() / size.y * 74.;
                let mut handle = None;
                let mut nearest = 10.;
                if self.mode == 2 {
                    let end = q + vec2(62., -62.);
                    line(u.g, q, end, 3., GOLD);
                    u.g.panel(end.x - 6., end.y - 6., 12., 12., GOLD);
                    if p.pos.distance(end) < 13. {
                        handle = Some((0, vec2(1., -1.) / 124.))
                    }
                } else {
                    for axis in 0..3 {
                        let v = Vec3::AXES[axis];
                        let color = AXES[axis];
                        let mut segment = |a: Vec2, b: Vec2, tangent: Vec2| {
                            let d = b - a;
                            let near = a + d
                                * ((p.pos - a).dot(d) / d.length_squared().max(0.001))
                                    .clamp(0., 1.);
                            let dist = near.distance(p.pos);
                            if dist < nearest && p.pos.distance(q) > 9. {
                                nearest = dist;
                                handle = Some((axis, tangent))
                            }
                            line(u.g, a, b, 5., INK);
                            line(u.g, a, b, 3., color);
                        };
                        if self.mode == 0 {
                            if let Some(end) = project(point + v * radius) {
                                let d = end - q;
                                if d.length() > 5. {
                                    segment(q, end, d * radius / d.length_squared());
                                    u.g.panel(end.x - 5., end.y - 5., 10., 10., color);
                                    u.text(end.x + 7., end.y - 6., ["X", "Y", "Z"][axis], WHITE);
                                }
                            }
                        } else {
                            let [a, b] = [Vec3::AXES[(axis + 1) % 3], Vec3::AXES[(axis + 2) % 3]];
                            let step = std::f32::consts::TAU / 64.;
                            let pt = |i: i32| {
                                let (s, c) = (step * i as f32).sin_cos();
                                project(point + radius * (a * c + b * s))
                            };
                            for j in 0..64 {
                                if let (Some(a), Some(b)) = (pt(j), pt(j + 1)) {
                                    let d = b - a;
                                    segment(
                                        a,
                                        b,
                                        d * step.to_degrees() / d.length_squared().max(5.),
                                    )
                                }
                            }
                        }
                    }
                }
                if let Some((axis, delta)) = handle {
                    ring(u.g, p.pos, 7., WHITE);
                    if click {
                        self.remember(self.doc.clone());
                        self.drag = Some((axis, delta));
                    }
                }
            }
            if let Some((axis, delta)) = self.drag {
                let change = p.delta.dot(delta);
                let c = &mut self.doc.d.course;
                match self.mode {
                    1 => {
                        let [x, y, z] = c.props[i].rotation.map(f32::to_radians);
                        let q = Quat::from_axis_angle(Vec3::AXES[axis], change.to_radians())
                            * Quat::from_euler(EulerRot::YXZ, y, x, z);
                        let (y, x, z) = q.to_euler(EulerRot::YXZ);
                        c.props[i].rotation = [x, y, z].map(f32::to_degrees);
                    }
                    2 => c.props[i].scale = (c.props[i].scale * change.exp()).clamp(0.001, 1000.),
                    _ => c.position_mut(self.tool, i)[axis] += change,
                }
                return;
            }
        }
        if let Some(i) = hit.filter(|_| click) {
            self.selected = Some(i);
            return;
        }
        if self.tool == 0 && matches!(self.brush, 4 | 5) && p.left && self.painting {
            if let Some(stroke) = self.stroke {
                line(u.g, stroke.start, p.pos, 2., GOLD);
                ring(u.g, p.pos, 8., WHITE);
                self.sculpt(u.g, stroke, p.pos, dt);
            }
            return;
        }
        if !hover || p.right {
            return;
        }
        let xy = (p.pos / size - 0.5) * 2.;
        let ray = (vp.inverse().project_point3(vec3(xy.x, -xy.y, 0.)) - eye).normalize();
        if let Some((pos, normal)) = self.terrain.as_ref().unwrap().pick(eye, ray) {
            if self.tool == 0 {
                let r = self.radius * size.y / (2. * (0.5f32).tan() * (pos - eye).dot(dir));
                ring(u.g, p.pos, r, WHITE);
                if click || (p.left && inside(p.origin)) {
                    let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
                    self.sculpt(
                        u.g,
                        sculpt::Stroke {
                            point: pos,
                            normal,
                            start: p.pos,
                            metres: self.radius / r,
                            right,
                            up: right.cross(dir),
                        },
                        p.pos,
                        dt.max(0.008),
                    )
                }
            } else {
                if let Some(q) = project(pos + Vec3::Y * self.height) {
                    line(u.g, p.pos, q, 1., WHITE);
                    ring(u.g, q, 6., COLORS[self.tool])
                }
                if click {
                    if self.tool == 1
                        && !self
                            .asset
                            .as_ref()
                            .is_some_and(|p| self.models.contains_key(p))
                    {
                        self.status = "Select a valid model first".into()
                    } else {
                        self.place(pos, u.shift)
                    }
                }
            }
        }
    }
}
impl Course {
    fn len(&self, t: usize) -> usize {
        match t {
            1 => self.props.len(),
            2 => self.pickups.len(),
            3 => self.approach.len(),
            4 => self.route.len(),
            _ => self.departure.len(),
        }
    }
    fn position_mut(&mut self, t: usize, i: usize) -> &mut Point {
        match t {
            1 => &mut self.props[i].pos,
            2 => &mut self.pickups[i].pos,
            _ => &mut self.path(t)[i],
        }
    }
}
