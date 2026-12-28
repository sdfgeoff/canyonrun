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
const LEVEL_TOOL: usize = 3;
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
    popup: Option<Popup>,
    choice: Option<(&'static str, usize)>,
}
pub(super) struct Popup {
    x: f32,
    id: &'static str,
    items: Vec<String>,
    y: f32,
    offset: usize,
    index: usize,
}
const ROWS: usize = 12;
const GALLERY: &str = "Material gallery";
const COLS: usize = 4;
const PAGE: usize = COLS * 2;
const CELL: f32 = 128.;
const SWATCH: f32 = 112.;
pub(super) const ACTIVE_TOP: f32 = 216.;

impl Popup {
    fn gallery(items: Vec<String>, index: usize) -> Self {
        Self {
            x: 16.,
            y: ACTIVE_TOP + 140.,
            id: GALLERY,
            items,
            offset: index / PAGE * PAGE,
            index,
        }
    }
    fn cards(&self) -> impl Iterator<Item = (usize, Vec2)> + '_ {
        (self.offset..self.items.len().min(self.offset + PAGE))
            .enumerate()
            .map(|(j, i)| {
                (
                    i,
                    vec2(
                        self.x + (j % COLS) as f32 * CELL,
                        self.y + (j / COLS) as f32 * 120.,
                    ),
                )
            })
    }
    pub(super) fn spheres(&self) -> impl Iterator<Item = (usize, Vec2, f32)> + '_ {
        self.cards()
            .filter(|_| self.id == GALLERY)
            .map(|(i, p)| (i, p + vec2(6., 2.), SWATCH))
    }
    fn footer(&self) -> f32 {
        self.y + 120. * self.items.len().min(PAGE).div_ceil(COLS) as f32
    }
    fn gallery_width(&self) -> f32 {
        CELL * self.items.len().clamp(1, COLS) as f32 - 4.
    }
    fn draw_gallery(&self, u: &mut Ui) {
        let w = self.gallery_width();
        let y = self.footer();
        u.g.panel(
            self.x - 8.,
            self.y - 8.,
            w + 16.,
            y - self.y + 44.,
            INK.with_w(1.),
        );
        for (i, p) in self.cards() {
            let selected = i == self.index;
            let hover = contains(u.p.pos, p.x, p.y, CELL - 4., 116.);
            let c = if selected {
                ICE
            } else if hover {
                GOLD
            } else {
                TILE
            };
            u.g.panel(p.x, p.y, CELL - 4., 116., c);
            u.g.panel(p.x + 2., p.y + 2., CELL - 8., SWATCH, TILE);
        }
        if self.items.len() > PAGE {
            u.button(self.x, y, w - 164., "+   New material", false);
            u.button(self.x + w - 156., y, 32., "<", false);
            u.text(
                self.x + w - 107.,
                y + 8.,
                &format!(
                    "{} / {}",
                    self.offset / PAGE + 1,
                    self.items.len().div_ceil(PAGE)
                ),
                DIM,
            );
            u.button(self.x + w - 32., y, 32., ">", false);
        } else {
            u.button(self.x, y, w, "+   New material", false);
        }
    }
    fn navigate(&mut self, p: Pointer) -> bool {
        let mut delta = -p.scroll.round() as isize;
        if self.id != GALLERY {
            self.offset = self
                .offset
                .saturating_add_signed(delta)
                .min(self.items.len().saturating_sub(ROWS));
            return false;
        }
        let right = self.x + self.gallery_width();
        let mut arrow = false;
        if p.click && self.items.len() > PAGE {
            for (x, d) in [(right - 156., -1), (right - 32., 1)] {
                if contains(p.pos, x, self.footer(), 32., 28.) {
                    delta = d;
                    arrow = true;
                }
            }
        }
        let pages = self.items.len().div_ceil(PAGE) as isize;
        self.offset =
            ((self.offset / PAGE) as isize + delta.signum()).rem_euclid(pages) as usize * PAGE;
        arrow
    }
    fn row(&self, p: Vec2) -> Option<usize> {
        if self.id == GALLERY {
            let w = self.gallery_width() - if self.items.len() > PAGE { 164. } else { 0. };
            if contains(p, self.x, self.footer(), w, 28.) {
                return Some(self.items.len());
            }
            return self
                .cards()
                .find(|(_, q)| contains(p, q.x, q.y, CELL - 4., 116.))
                .map(|(i, _)| i);
        }
        if !contains(
            p,
            self.x,
            self.y,
            260.,
            (self.items.len().min(ROWS) as f32) * 30.,
        ) {
            return None;
        }
        Some(self.offset + ((p.y - self.y) / 30.) as usize)
    }
    fn draw(&self, u: &mut Ui) {
        if self.id == GALLERY {
            return self.draw_gallery(u);
        }
        let n = self.items.len().min(ROWS);
        let x = self.x;
        u.g.panel(x - 6., self.y - 6., 272., n as f32 * 30. + 12., INK);
        for (j, item) in self.items.iter().enumerate().skip(self.offset).take(n) {
            u.button(
                x,
                self.y + (j - self.offset) as f32 * 30.,
                260.,
                item,
                j == self.index,
            );
        }
        if self.items.len() > ROWS {
            let h = ROWS as f32 * 30. / self.items.len() as f32;
            u.g.panel(
                x + 261.,
                self.y + h * self.offset as f32,
                4.,
                h * ROWS as f32,
                GOLD,
            )
        }
    }
}
impl Ui<'_> {
    fn commands(&mut self, id: &'static str, x: f32, items: &[&str]) -> Option<usize> {
        if self.button(
            x,
            12.,
            88.,
            id,
            self.popup.as_ref().is_some_and(|p| p.id == id),
        ) {
            self.popup = Some(Popup {
                id,
                x,
                y: TOP + 6.,
                offset: 0,
                index: usize::MAX,
                items: items.iter().map(|v| v.to_string()).collect(),
            })
        }
        self.choice.filter(|(name, _)| *name == id).map(|(_, i)| i)
    }
    fn menu(
        &mut self,
        id: &'static str,
        y: f32,
        index: usize,
        items: Vec<String>,
    ) -> Option<usize> {
        if items.is_empty() {
            return None;
        }
        let label = items.get(index).map_or("Select...", String::as_str);
        if self.button(
            16.,
            y,
            268.,
            &format!("{id}    /    {label}    "),
            self.popup.as_ref().is_some_and(|p| p.id == id),
        ) {
            let count = items.len().min(ROWS);
            self.popup = Some(Popup {
                x: WIDTH + 8.,
                id,
                y: y.min(self.g.size.y - FOOT - 10. - 30. * count as f32),
                index,
                offset: index.saturating_sub(count / 2).min(items.len() - count),
                items,
            });
        }
        let c = if self.popup.as_ref().is_some_and(|p| p.id == id) {
            INK
        } else {
            ICE
        };
        line(self.g, vec2(265., y + 11.), vec2(270., y + 16.), 2., c);
        line(self.g, vec2(270., y + 16.), vec2(275., y + 11.), 2., c);
        self.choice.filter(|(name, _)| *name == id).map(|(_, i)| i)
    }
    fn image_menu(
        &mut self,
        id: &'static str,
        y: f32,
        clicked: bool,
        images: &[PathBuf],
        current: Option<&Path>,
    ) -> Result<Option<Option<PathBuf>>, String> {
        if clicked {
            if self.shift && id != "Colour" {
                return Ok(Some(None));
            }
            let root = files::library(false);
            let mut items: Vec<_> = images
                .iter()
                .map(|p| {
                    p.strip_prefix(&root)
                        .unwrap_or(p)
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
            items.push("Browse...".into());
            if id != "Colour" {
                items.push("Clear".into())
            }
            let index = images
                .iter()
                .position(|p| Some(p.as_path()) == current)
                .unwrap_or(usize::MAX);
            self.popup = Some(Popup {
                x: WIDTH + 8.,
                id,
                offset: 0,
                index,
                y: y.min(self.g.size.y - FOOT - 10. - 30. * items.len().min(ROWS) as f32),
                items,
            });
        }
        if let Some((_, i)) = self.choice.filter(|(name, _)| *name == id) {
            return Ok(if i == images.len() {
                files::dialog(id, "*.png *.jpg *.jpeg *.PNG *.JPG", false)?.map(Some)
            } else {
                Some(images.get(i).cloned())
            });
        }
        Ok(None)
    }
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
                if self.popup.take().is_some() {
                    return;
                }
                if self.pending.is_some() {
                    self.pending = None
                } else if self.panel != Panel::Tools {
                    self.panel = Panel::Tools
                } else if self.preview.is_some() {
                    self.preview = None
                } else if self.terrain.is_some() {
                    self.panel = Panel::Hidden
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
        let mut popup = self.popup.take();
        let mut choice = None;
        let cursor = p.pos;
        if let Some(list) = popup.as_mut() {
            if !list.navigate(p) && (p.click || p.right) {
                if p.click {
                    choice = list
                        .row(cursor)
                        .filter(|&i| i < list.items.len() || list.id == GALLERY)
                        .map(|i| (list.id, i));
                }
                popup = None;
                self.input.left = false;
            }
            p = Pointer {
                pos: Vec2::splat(-1.),
                ..Default::default()
            };
        }
        let mut ui = Ui {
            g,
            p,
            shift,
            popup,
            choice,
        };
        if let Err(e) = self.draw_ui(&mut ui, vp, dt) {
            self.status = e;
        }
        self.popup = ui.popup.take();
        if let Some(menu) = &self.popup {
            ui.p.pos = cursor;
            menu.draw(&mut ui);
        }
        if self.preview.is_some() {
            return;
        }
        let size = ui.g.size;
        ui.g.panel(0., size.y - FOOT, size.x, FOOT, INK);
        ui.text(15., size.y - 23., &self.status, GOLD);
        if self.terrain.is_some() && self.status.len() < 43 {
            ui.text(
                size.x - 687.,
                size.y - 23.,
                "WASD  Fly     Q/E  Height     Right drag  Look     Wheel  Dolly     Shift  Fast",
                DIM,
            );
        }
    }
    fn open_copy(&mut self, g: &Gfx) -> Result<(), String> {
        if let Some(p) = files::dialog("Open a copy", "*.json", false)? {
            self.request(g, Request::Copy(p))?
        }
        Ok(())
    }
    fn open_dialog(&mut self, g: &Gfx) -> Result<(), String> {
        if let Some(p) = files::dialog("Open level", "*.json", false)? {
            self.request(g, Request::Open(p))?
        }
        Ok(())
    }
    fn confirm(&mut self, u: &mut Ui) -> Result<(), String> {
        let x = u.g.size.x / 2. - 210.;
        let y = u.g.size.y / 2. - 70.;
        u.g.panel(x, y, 420., 140., INK);
        u.text(
            x + 22.,
            y + 30.,
            "Save changes to the current level?",
            WHITE,
        );
        let save = u.button(x + 22., y + 82., 120., "Save", true);
        let discard = u.button(x + 150., y + 82., 120., "Discard", false);
        if u.button(x + 278., y + 82., 120., "Cancel", false) {
            self.pending = None;
        } else if save || discard {
            if save {
                self.save(false)?;
                if self.dirty {
                    return Ok(());
                }
            }
            self.dirty = false;
            let r = self.pending.take().unwrap();
            if let Err(e) = self.request(u.g, r) {
                self.dirty = discard;
                return Err(e);
            }
        }
        Ok(())
    }
    fn picker(&mut self, u: &mut Ui) -> Result<(), String> {
        let x = u.g.size.x * 0.5 - 188.;
        let y = u.g.size.y * 0.5 - 166.;
        u.g.panel(x, y, 376., 332., INK);
        u.g.panel(x, y, 376., 4., GOLD);
        u.text(x + 32., y + 34., "CANYONRUN", ICE);
        u.g.text(x + 32., y + 60., 22., "LEVEL EDITOR", WHITE);
        for (i, name) in ["New level", "Open level...", "Open a copy", "Exit editor"]
            .iter()
            .enumerate()
        {
            if u.button(x + 32., y + 117. + i as f32 * 46., 312., name, i == 1) {
                match i {
                    0 => self.panel = Panel::New,
                    1 => self.open_dialog(u.g)?,
                    2 => self.open_copy(u.g)?,
                    _ => self.close(),
                }
            }
        }
        Ok(())
    }
    fn toolbar(&mut self, u: &mut Ui) -> Result<(), String> {
        let size = u.g.size;
        u.g.panel(0., 0., size.x, TOP, INK);
        u.g.panel(15., 12., 4., 28., GOLD);
        let name = self.path.as_deref().map(label).unwrap_or("Untitled".into());
        u.text(
            30.,
            19.,
            &format!(
                "{}{}",
                name.chars().take(25).collect::<String>(),
                if self.dirty { " *" } else { "" }
            ),
            WHITE,
        );
        if let Some(i) = u.commands(
            "File",
            308.,
            &[
                "New level",
                "Open level...",
                "Open a copy",
                "Save",
                "Save as...",
                "Close level",
            ],
        ) {
            self.preview = None;
            match i {
                0 => self.panel = Panel::New,
                1 => self.open_dialog(u.g)?,
                2 => self.open_copy(u.g)?,
                3 | 4 => self.save(i == 4)?,
                _ => self.request(u.g, Request::Close)?,
            }
            return Ok(());
        }
        if let Some(i) = u.commands("Edit", 402., &["Undo", "Redo"]) {
            self.preview = None;
            self.history(u.g, i == 0)?
        }
        if let Some(i) = u.commands(
            "View",
            496.,
            &[
                if self.wire {
                    "Hide wireframe"
                } else {
                    "Show wireframe"
                },
                if self.show_ceiling {
                    "Hide ceiling grid"
                } else {
                    "Show ceiling grid"
                },
                "Reset camera",
            ],
        ) {
            self.preview = None;
            match i {
                0 => self.wire = !self.wire,
                1 => self.show_ceiling = !self.show_ceiling,
                _ => self.cam = self.terrain.as_ref().unwrap().camera,
            }
        }
        if let Some(i) = u.commands("Preview", 590., &["Fly route", "0.25x", "0.5x", "1x", "2x"]) {
            match i {
                0 => {
                    let level = runtime::Track::build(&self.doc, &self.models)?;
                    let game = crate::game::Game::playtest(level);
                    self.preview = Some(Box::new(game));
                    self.panel = Panel::Tools
                }

                _ => self.speed = [0.25, 0.5, 1., 2.][i - 1],
            }
        }
        if u.button(
            798.,
            12.,
            132.,
            if self.panel == Panel::Tools {
                "Hide tools"
            } else {
                "Show tools"
            },
            false,
        ) {
            self.panel = if self.panel == Panel::Tools {
                Panel::Hidden
            } else {
                Panel::Tools
            };
        }
        if u.button(size.x - 150., 12., 134., "Exit editor", false) {
            self.close()
        }
        Ok(())
    }
    fn handle_position(&self, tool: usize, i: usize) -> Vec3 {
        let c = &self.doc.d.course;
        let mut point = Vec3::from(c.position(tool, i));
        if tool == 1
            && self
                .models
                .get(&c.props[i].path)
                .is_some_and(|m| m.liquid_only())
        {
            point.y += c.environment.water.level;
        }
        point
    }
    fn draw_ui(&mut self, u: &mut Ui, vp: Mat4, dt: f32) -> Result<(), String> {
        let size = u.g.size;
        if self.pending.is_some() {
            self.input.left = false;
            return self.confirm(u);
        }
        if self.preview.is_some() {
            if u.button(
                size.x / 2. - 108.,
                10.,
                76.,
                &format!("{}x", self.speed),
                false,
            ) {
                self.speed = if self.speed >= 2. {
                    0.25
                } else {
                    self.speed * 2.
                };
            }
            if u.button(size.x / 2. - 24., 10., 132., "Stop preview", true) {
                self.preview = None;
                self.input.left = false
            }
            return Ok(());
        }
        if self.terrain.is_none() {
            if self.panel != Panel::New {
                self.input.left = false;
                return self.picker(u);
            }
        } else {
            if matches!(self.panel, Panel::Tools | Panel::Hidden) && self.preview.is_none() {
                self.viewport(u, vp, dt)
            }
            self.toolbar(u)?;
            if self.terrain.is_none()
                || self.pending.is_some()
                || self.preview.is_some()
                || self.panel == Panel::Hidden
            {
                return Ok(());
            }
        }
        u.g.panel(0., TOP, WIDTH, size.y - TOP - FOOT, INK);
        if self.panel == Panel::New {
            u.text(
                16.,
                72.,
                if self.terrain.is_none() {
                    "NEW LEVEL   /   Flat grid"
                } else {
                    "NEW GRID   /   Current palette"
                },
                ICE,
            );
            for (i, name) in ["X metres", "Y metres"].iter().enumerate() {
                u.adjust(
                    112. + i as f32 * 36.,
                    name,
                    &mut self.metres[i],
                    1.,
                    1.0..=163830.,
                );
            }
            if u.adjust(184., "Pixels / m", &mut self.density, 0.01, 0.1..=10.) {
                self.density = (self.density * 100.).round() / 100.;
            }
            match grid_size(self.metres, self.density) {
                Ok([x, y]) => {
                    u.text(16., 234., &format!("{x} x {y} samples"), ICE);
                    u.text(
                        16.,
                        259.,
                        &format!(
                            "{:.2} x {:.2} m",
                            (x - 1) as f32 / self.density,
                            (y - 1) as f32 / self.density
                        ),
                        DIM,
                    );
                }
                Err(e) => u.text(16., 234., &e, GOLD),
            }
            if u.button(16., 322., 128., "Create", true) {
                grid_size(self.metres, self.density)?;
                self.panel = Panel::Tools;
                self.request(u.g, Request::New)?
            }
            if u.button(150., 322., 134., "Cancel", false) {
                self.panel = Panel::Tools
            }
            return Ok(());
        }
        u.text(16., 72., "EDIT MODE", ICE);
        let group = match self.tool {
            0 => 0,
            1 | 2 => 1,
            LEVEL_TOOL => 3,
            _ => 2,
        };
        if let Some(i) = u.menu(
            "MODE",
            98.,
            group,
            ["Terrain", "Objects", "Route", "Level"]
                .map(String::from)
                .to_vec(),
        ) {
            self.select_tool([0, 1, 4, LEVEL_TOOL][i]);
            self.selecting = false;
            self.images = files::images();
        }
        if self.tool == LEVEL_TOOL {
            return self.level_settings(u);
        }
        if self.tool == 0 {
            if u.button(16., 143., 131., "Sculpt", self.brush != 3) {
                self.brush = self.sculpt_brush
            }
            if u.button(153., 143., 131., "Paint", self.brush == 3) {
                self.brush = 3;
                self.images = files::images()
            }
            if self.brush == 3 {
                u.text(16., 189., "ACTIVE MATERIAL", GOLD);
                self.materials(u)
            } else {
                let brushes = [0, 1, 2, 4, 5, 6, 7, 8];
                if let Some(i) = u.menu(
                    "BRUSH",
                    189.,
                    brushes.iter().position(|b| *b == self.brush).unwrap_or(0),
                    [
                        "Raise", "Lower", "Smooth", "Grab", "Twist", "Pinch", "Flatten", "Slide",
                    ]
                    .map(String::from)
                    .to_vec(),
                ) {
                    self.brush = brushes[i];
                    self.sculpt_brush = self.brush;
                }
                u.text(16., 253., "BRUSH SETTINGS", GOLD);
                self.brush_settings(u)
            }
        } else {
            if self.tool <= 2 {
                if u.button(16., 143., 131., "Place", !self.selecting) {
                    self.selecting = false;
                    self.selected = None;
                }
                if u.button(153., 143., 131., "Select", self.selecting) {
                    self.selecting = true
                }
                if let Some(i) = u.menu(
                    "TYPE",
                    189.,
                    self.tool - 1,
                    vec!["Models".into(), "Pickups".into()],
                ) {
                    self.select_tool(i + 1)
                }
            } else {
                let c = &self.doc.d.course;
                u.text(16., 153., "ROUTE NODES", GOLD);
                if c.route.is_empty() {
                    u.text(16., 196., "Place the first route node.", DIM)
                } else {
                    u.text(
                        16.,
                        196.,
                        &format!("START   {}       FINISH   {}", c.start + 1, c.end() + 1),
                        ICE,
                    )
                }
            }
            u.g.panel(16., 231., 268., 1., TILE);
            self.objects(u)
        }
    }
    pub(super) fn editing_liquid(&self) -> Option<usize> {
        if self.tool == LEVEL_TOOL && self.water_tab {
            self.liquid_slot
        } else {
            None
        }
    }
    fn level_settings(&mut self, u: &mut Ui) -> Result<(), String> {
        if u.button(16., 143., 131., "Environment", !self.water_tab) {
            self.water_tab = false;
        }
        if u.button(153., 143., 131., "Liquid", self.water_tab) {
            self.water_tab = true;
        }
        if self.water_tab {
            for (i, name) in ["Flow", "Surface", "Edge"].into_iter().enumerate() {
                let slot = i.checked_sub(1);
                if u.button(
                    16. + 91. * i as f32,
                    179.,
                    86.,
                    name,
                    self.liquid_slot == slot,
                ) {
                    self.liquid_slot = slot;
                }
            }
            if self.liquid_slot.is_some() {
                return self.materials(u);
            }
            let prev = self.doc.clone();
            use crate::lighting::Liquid;
            let flood = prev.d.course.environment.water.flood;
            if u.button(16., 217., 268., "Flood entire level", flood) {
                if !flood {
                    self.import(u.g, &water_model())?;
                }
                self.doc.d.course.environment.water.flood = !flood;
            }
            let e = &mut self.doc.d.course.environment;
            let w = &mut e.water;
            u.adjust(
                251.,
                if w.flood { "Level Y m" } else { "Y offset m" },
                &mut w.level,
                1.,
                -32000.0..=32000.,
            );
            for (i, (name, k)) in [
                ("Model", Liquid::Model),
                ("Water", Liquid::Water),
                ("Lava", Liquid::Lava),
            ]
            .into_iter()
            .enumerate()
            {
                if u.button(16. + 91. * i as f32, 285., 86., name, w.kind == k) {
                    w.kind = k;
                }
            }
            u.adjust(320., "Edge depth m", &mut w.edge_depth, 0.05, 0.0..=50.);
            let defaults = w.layers.contains(&None);
            let mut y = 354.;
            u.adjust(y, "Flow speed", &mut w.speed, 0.05, -5.0..=5.);
            if w.kind != Liquid::Lava {
                if defaults {
                    u.adjust(y + 34., "Ripples", &mut w.ripples, 0.05, 0.0..=3.);
                    u.adjust(y + 68., "Foam", &mut w.foam, 0.05, 0.0..=3.);
                    u.adjust(y + 102., "Roughness", &mut w.roughness, 0.01, 0.04..=1.);
                    y += 102.;
                }
                y += 34.;
                if u.button(16., y, 268., "Reflections", e.reflections) {
                    e.reflections = !e.reflections;
                }
            }
            if w.kind != Liquid::Water {
                if defaults {
                    y += 34.;
                    u.adjust(y, "Lava tile m", &mut w.metres, 0.5, 0.1..=1024.);
                }
                y += 34.;
                u.adjust(y, "Lava glow", &mut w.glow, 0.05, 0.0..=8.);
            }
            if flood {
                y += 34.;
                if u.button(16., y, 268., "Terrain flow map", w.flow_map) {
                    w.flow_map = !w.flow_map;
                }
            }
            u.text(16., y + 46., "Edge fades with depth.", DIM);
            if *e != prev.d.course.environment {
                self.remember(prev);
            }
            return Ok(());
        }
        u.text(
            16.,
            188.,
            &format!(
                "{} x {}    /    {} m grid",
                self.doc.grid.width, self.doc.grid.height, self.doc.d.spacing
            ),
            DIM,
        );
        let prev = self.doc.clone();
        if u.adjust(
            220.,
            "Ceiling Y m",
            &mut self.doc.d.course.ceiling,
            1.,
            -32000.0..=32000.,
        ) {
            self.remember(prev)
        }
        u.text(16., 268., "BACKGROUND", GOLD);
        let sky = u.button(
            16.,
            298.,
            268.,
            &self
                .doc
                .d
                .background
                .as_deref()
                .map(label)
                .unwrap_or("Sky / Procedural".into()),
            self.doc.d.background.is_some(),
        );
        if let Some(path) = u.image_menu(
            "Sky",
            298.,
            sky,
            &self.images,
            self.doc.d.background.as_deref(),
        )? {
            let mut next = self.doc.clone();
            next.d.background = path;
            let prev = self.doc.clone();
            self.replace(u.g, next)?;
            self.remember(prev)
        }

        u.text(16., 337., "Shift-click to reset sky.", DIM);
        let prev = self.doc.clone();
        let c = &mut self.doc.d.course;
        if let Some(i) = u.menu(
            "Light",
            370.,
            self.environment_group,
            ["Fog", "Sun", "Ambient", "Sky", "Clouds", "Eruption"]
                .map(String::from)
                .to_vec(),
        ) {
            self.environment_group = i;
        }
        let e = &mut c.environment;
        let mut rgb = match self.environment_group {
            0 => Some(&mut e.fog),
            1 => Some(&mut e.sunlight),
            2 => Some(&mut e.ambient),
            3 => Some(&mut e.zenith),
            4 => Some(&mut e.cloud),
            _ => None,
        };
        if let Some(color) = rgb.as_mut() {
            for (j, label) in ["Red", "Green", "Blue"].iter().enumerate() {
                u.adjust(
                    409. + j as f32 * 32.,
                    label,
                    &mut color[j],
                    if self.environment_group == 1 {
                        0.1
                    } else {
                        0.01
                    },
                    0.0..=20.,
                );
            }
        }
        match self.environment_group {
            0 => {
                u.adjust(505., "Density / km", &mut e.density, 0.02, 0.0..=50.);
            }
            1 => {
                u.adjust(505., "Azimuth", &mut e.azimuth, 1., -180.0..=180.);
                u.adjust(537., "Elevation", &mut e.elevation, 1., 0.0..=89.9);
            }
            4 => {
                u.adjust(505., "Coverage", &mut e.cloud_cover, 0.01, 0.0..=1.);
            }
            5 => {
                if u.button(16., 409., 268., "Eruption in sky", e.eruption) {
                    e.eruption = !e.eruption;
                }
            }
            _ => {}
        }
        if *e != prev.d.course.environment {
            self.remember(prev)
        }
        Ok(())
    }
    fn select_tool(&mut self, i: usize) {
        self.tool = i;
        self.selected = None;
        self.height = if i == 1 { 0. } else { 20. };

        self.drag = None;
        if i == 1 {
            self.library = files::models();
        }
    }
    fn brush_settings(&mut self, u: &mut Ui) -> Result<(), String> {
        u.adjust(296., "Radius m", &mut self.radius, 1., 0.5..=500.);
        u.text(
            16.,
            343.,
            match self.brush {
                4 => "Grab direction",
                5 => "Rotate around surface normal",
                6 => "Pull towards brush centre",
                7 => "Level to first contact plane",
                8 => "Drag vertices along surface",
                _ => "Brush intensity",
            },
            GOLD,
        );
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
            5 => u.text(16., 406., "Drag sideways to twist.", DIM),
            _ => {
                u.adjust(396., "Strength", &mut self.strength, 1., 1.0..=200.);
            }
        }
        u.text(16., 477., "BRUSH MASK", GOLD);
        if u.button(16., 505., 131., "Soft round", self.mask.is_none()) {
            self.clear_mask(u.g)
        }
        let clicked = u.button(153., 505., 131., "Texture...", self.mask.is_some());
        self.mask_menu(u, clicked)?;
        if let Some((path, _, texture)) = &self.mask {
            u.g.mask_tile(*texture, vec2(16., 544.), 72.);
            u.text(
                98.,
                555.,
                &label(path).chars().take(18).collect::<String>(),
                WHITE,
            );
            u.text(98., 582., "White applies fully.", DIM);
        } else {
            u.text(16., 558., "Drag over the terrain.", DIM);
        }
        Ok(())
    }
    fn mask_menu(&mut self, u: &mut Ui, clicked: bool) -> Result<(), String> {
        if let Some(path) = u.image_menu(
            "Mask",
            490.,
            clicked,
            &self.images,
            self.mask.as_ref().map(|(p, ..)| p.as_path()),
        )? {
            if let Some(p) = path {
                let im = image::open(&p).map_err(|e| e.to_string())?.to_luma_alpha8();
                let gray = image::GrayImage::from_fn(im.width(), im.height(), |x, y| {
                    let [l, a] = im.get_pixel(x, y).0;
                    image::Luma([(l as u16 * a as u16 / 255) as u8])
                });
                let texture = u.g.upload_mask(&gray)?;
                self.clear_mask(u.g);
                self.mask = Some((p, gray, texture))
            } else {
                self.clear_mask(u.g)
            }
        }
        Ok(())
    }
    fn materials(&mut self, u: &mut Ui) -> Result<(), String> {
        let filter = "*.png *.jpg *.jpeg *.PNG *.JPG";
        let mut next = self.doc.clone();
        let mut reload = false;
        let count = next.d.materials.len();
        let slot = self.editing_liquid();
        let mut layer = slot.map_or(Some(self.layer), |i| {
            next.d.course.environment.water.layers[i]
        });
        let choice = u.choice.filter(|(id, _)| *id == GALLERY).map(|(_, i)| i);
        let mut assign = |idx: Option<usize>, doc: &mut Doc| {
            if let Some(i) = slot {
                doc.d.course.environment.water.layers[i] = idx;
            } else if let Some(l) = idx {
                self.layer = l;
            }
        };
        if let Some(i) = choice.filter(|&i| i < count) {
            layer = Some(i);
            assign(layer, &mut next);
        }
        let hover = contains(u.p.pos, 16., ACTIVE_TOP, 124., 124.);
        let open = u.popup.as_ref().is_some_and(|p| p.id == GALLERY);
        u.g.panel(
            14.,
            ACTIVE_TOP - 2.,
            128.,
            128.,
            if hover || open { ICE } else { TILE },
        );

        u.g.panel(16., ACTIVE_TOP, 124., 124., TILE);
        if slot.is_none() {
            line(u.g, vec2(178., 192.), vec2(184., 198.), 2., ICE);
            line(u.g, vec2(184., 198.), vec2(190., 192.), 2., ICE);
        }
        if hover && u.p.click {
            u.popup = Some(Popup::gallery(
                vec![String::new(); count],
                layer.unwrap_or(0),
            ));
        }

        if choice == Some(count) {
            if let Some(color) = files::dialog("Base colour", filter, false)? {
                layer = Some(count);
                if slot.is_some() {
                    assign(layer, &mut next);
                }
                next.d.materials.push(Material {
                    color,
                    normal: None,
                    orm: None,
                    height: None,
                    metres: 10.,
                    relief: 0.15,
                });
                reload = true;
            }
        }
        let Some(layer) = layer else {
            u.text(32., 268., "+ Choose", ICE);
            u.text(151., 232., "Default", GOLD);
            u.text(151., 256., "appearance", DIM);
            u.text(16., 365., "Click to pick a material", DIM);
            u.text(16., 388., "or create one with +.", DIM);
            return Ok(());
        };
        u.text(151., 221., "TEXTURE MAPS", DIM);
        let m = &mut next.d.materials[layer];
        for (i, (name, set)) in [
            ("Colour", true),
            ("Height", m.height.is_some()),
            ("Normal", m.normal.is_some()),
            ("ORM", m.orm.is_some()),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 248. + (i / 2) as f32 * 33.;
            let clicked = u.button(150. + (i % 2) as f32 * 69., y, 65., name, set);
            let current = match i {
                0 => Some(m.color.as_path()),
                1 => m.height.as_deref(),
                2 => m.normal.as_deref(),
                _ => m.orm.as_deref(),
            };
            if let Some(p) = u.image_menu(name, y, clicked, &self.images, current)? {
                match i {
                    0 => {
                        if let Some(p) = p {
                            m.color = p
                        }
                    }
                    1 => m.height = p,
                    2 => m.normal = p,
                    _ => m.orm = p,
                }
                reload = true;
            }
        }
        u.text(
            16.,
            367.,
            if slot.is_some() {
                "SHARED MATERIAL"
            } else {
                "SURFACE"
            },
            GOLD,
        );
        let mut changed = u.adjust(396., "Tile size m", &mut m.metres, 0.25, 0.1..=1000.);
        if m.height.is_some() {
            changed |= u.adjust(430., "Relief m", &mut m.relief, 0.02, 0.0..=8.);
        } else {
            u.text(16., 438., "Relief", DIM);
            u.text(125., 438., "No height map", DIM);
        }
        if let Some(i) = slot {
            if u.button(16., 487., 268., "Use default appearance", false) {
                next.d.course.environment.water.layers[i] = None;
            }
            u.text(16., 535., "Shared palette. Edits affect", DIM);
            u.text(16., 558., "all uses of this material.", DIM);
        } else {
            u.text(16., 478., "PAINT BRUSH", GOLD);
            u.adjust(506., "Radius m", &mut self.radius, 1., 0.5..=500.);
            let mask = self
                .mask
                .as_ref()
                .map_or("Soft round".into(), |(p, ..)| label(p));
            let clicked = u.button(16., 541., 268., &format!("Mask   /   {mask}"), false);
            self.mask_menu(u, clicked)?;
        }
        if changed
            || reload
            || next.d.course.environment.water.layers != self.doc.d.course.environment.water.layers
        {
            let prev = self.doc.clone();
            if reload {
                self.replace(u.g, next)?;
                if slot.is_none() && self.doc.d.materials.len() > prev.d.materials.len() {
                    self.layer = self.doc.d.materials.len() - 1;
                    self.brush = 3;
                }
            } else {
                unsafe {
                    self.terrain
                        .as_mut()
                        .unwrap()
                        .update_layer(&u.g.gl, layer, m)
                }
                self.doc = next;
            }
            self.remember(prev);
        }
        Ok(())
    }
    fn objects(&mut self, u: &mut Ui) -> Result<(), String> {
        if self.selecting && self.tool <= 2 {
            u.text(16., 249., "SELECTION", GOLD);
            if let Some(i) = self.selected {
                if self.tool == 1 {
                    let a = &self.doc.d.course.props[i];
                    u.text(
                        16.,
                        278.,
                        &label(&a.path).chars().take(28).collect::<String>(),
                        WHITE,
                    );
                    u.text(16., 305., &format!("Scale {:.2}", a.scale), DIM);
                    u.text(
                        16.,
                        329.,
                        &format!(
                            "Rotation {:.0}  {:.0}  {:.0}",
                            a.rotation[0], a.rotation[1], a.rotation[2]
                        ),
                        DIM,
                    );
                } else {
                    u.text(
                        16.,
                        278.,
                        if self.doc.d.course.pickups[i].ammo {
                            "Ammo pickup"
                        } else {
                            "Health pickup"
                        },
                        WHITE,
                    )
                }
            } else {
                u.text(16., 278., "Click a model or pickup marker.", DIM)
            }
        } else if self.tool == 1 {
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
                if let Some(j) = u.menu("MODEL", 376., i, assets.iter().map(|p| label(p)).collect())
                {
                    i = j
                }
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
            u.text(
                16.,
                249.,
                "ONE PATH   /   SET RACE LIMITS",
                COLORS[self.tool],
            );
            u.text(16., 279., "Click terrain to append a point.", DIM);
        }
        if self.tool <= 2 && !self.selecting {
            let dy = if self.tool == 1 { 94. } else { 58. };
            u.adjust(318. + dy, "Offset m", &mut self.height, 1., -1000.0..=2000.);
            u.text(16., 375. + dy, "Click terrain to place.", DIM);
            return Ok(());
        }
        if self.tool <= 2 && self.selected.is_some() {
            u.adjust(543., "Offset m", &mut self.height, 1., -1000.0..=2000.);
        }
        if self.tool == 4 {
            u.adjust(318., "Offset m", &mut self.height, 1., -1000.0..=2000.);
        }
        let t = self.tool;
        let n = self.doc.d.course.len(t);
        u.text(
            16.,
            365.,
            &format!("{}   /   {}", TOOLS[t].to_uppercase(), n),
            GOLD,
        );
        if n > 0 {
            let mut i = self.selected.unwrap_or(n - 1);
            let title = self.selected.map_or("Select item".into(), |i| {
                format!("{:03}    /    {n:03}", i + 1)
            });
            if t == 4 {
                if let Some(node) = u.menu(
                    "NODE",
                    391.,
                    self.selected.unwrap_or(n),
                    (0..n)
                        .map(|j| {
                            format!(
                                "{}  {}",
                                j + 1,
                                if j == self.doc.d.course.start {
                                    "Start"
                                } else if j == self.doc.d.course.end() {
                                    "Finish"
                                } else {
                                    ""
                                }
                            )
                        })
                        .collect(),
                ) {
                    self.selected = Some(node)
                }
            } else if u.cycle(391., &title, &mut i, n) {
                self.selected = Some(i)
            }
            if t != 4
                && self.selected.is_none()
                && contains(u.p.pos, 52., 391., 196., 28.)
                && u.p.click
            {
                self.selected = Some(0)
            }
        }
        if let Some(i) = self.selected.filter(|&i| i < n) {
            let prev = self.doc.clone();
            let pos = self.handle_position(t, i);
            let c = &mut self.doc.d.course;
            let mut changed = false;
            if t == 1 {
                u.text(16., 436., "Axes move  Rings rotate  + size", DIM);
            } else if t == 2 {
                let site = &mut c.pickups[i];
                if u.button(
                    16.,
                    430.,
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
                        430.,
                        131.,
                        ["Earlier", "Later"][k],
                        false,
                    ) {
                        c.route.swap(i, j);
                        self.selected = Some(j);
                        changed = true;
                    }
                }
            }
            if u.button(16., 467., 131., "Focus", false) {
                self.cam = Camera {
                    eye: (pos + vec3(0., 15., 34.)).into(),
                    target: pos.into(),
                }
            }
            if u.button(153., 467., 131., "Delete", false) {
                match t {
                    1 => {
                        c.props.remove(i);
                    }
                    2 => {
                        c.pickups.remove(i);
                    }
                    _ => {
                        c.remove_node(i);
                    }
                }
                self.selected = None;
                changed = true
            }
            if t == 4 && self.selected.is_some() {
                if u.button(16., 532., 131., "Set start", i == c.start) {
                    if i < c.end() {
                        c.start = i;
                        changed = true
                    } else {
                        self.status = "Start must precede finish".into()
                    }
                }
                if u.button(153., 532., 131., "Set finish", i == c.end()) {
                    if i > c.start {
                        c.finish = Some(i);
                        changed = true
                    } else {
                        self.status = "Finish must follow start".into()
                    }
                }
                if u.button(
                    16.,
                    566.,
                    268.,
                    "Finish follows last node",
                    c.finish.is_none(),
                ) {
                    c.finish = None;
                    changed = true;
                }
            }
            if changed {
                self.remember(prev)
            }
            u.text(
                16.,
                504.,
                &format!("X {:.1}   Y {:.1}   Z {:.1}", pos.x, pos.y, pos.z),
                WHITE,
            );
            if t == 4
                && (self.doc.d.course.start..=self.doc.d.course.end()).contains(&i)
                && pos.y > self.doc.d.course.ceiling
            {
                u.text(16., 599., "Above ceiling - preview limited", GOLD)
            }
        }
        u.text(16., 619., "Shift-click terrain to relocate.", DIM);
        Ok(())
    }
    fn viewport(&mut self, u: &mut Ui, vp: Mat4, dt: f32) {
        let size = u.g.size;
        let p = u.p;

        let left = if self.panel == Panel::Hidden {
            0.
        } else {
            WIDTH
        };
        let inside = |v: Vec2| contains(v, left, TOP, size.x - left, size.y - TOP - FOOT);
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
        if self.tool == LEVEL_TOOL {
            return;
        }
        let project = |q: Vec3| {
            let a = vp * q.extend(1.);
            (a.w > 0.21 && a.w < crate::render::VIEW_DISTANCE)
                .then(|| size * 0.5 * (Vec2::ONE + vec2(a.x, -a.y) / a.w))
        };
        let mut hit = None;
        let mut best = 12.;
        let mut shown: Vec<Vec2> = vec![];
        let mut last = None;
        let c = &self.doc.d.course;
        for t in [4, 1, 2] {
            if self.tool != t && !matches!((self.tool, t), (1 | 2, 1 | 2)) {
                continue;
            }
            for i in 0..c.len(t) {
                let point = project(self.handle_position(t, i));
                if let Some(q) = point {
                    let col = COLORS[if t == 4 && i < c.start {
                        3
                    } else if t == 4 && i > c.end() {
                        5
                    } else {
                        t
                    }];
                    if let Some(a) = last.filter(|_| t >= 3) {
                        line(u.g, a, q, 2., col)
                    }
                    if (self.tool == t || self.selecting && matches!(self.tool, 1 | 2) && t <= 2)
                        && q.distance(p.pos) < best
                    {
                        best = q.distance(p.pos);
                        hit = Some((t, i))
                    }
                    if shown.iter().all(|p| p.distance(q) > 24.)
                        || self.tool == t
                            && (self.selected == Some(i)
                                || t == 4 && (i == c.start || i == c.end()))
                    {
                        shown.push(q);
                        ring(u.g, q, if self.tool == t { 6. } else { 3. }, INK);
                        ring(u.g, q, if self.tool == t { 5. } else { 2. }, col);
                        if self.tool == t {
                            let tag = if t == 4 && i == c.start {
                                " START"
                            } else if t == 4 && i == c.end() {
                                " FINISH"
                            } else {
                                ""
                            };
                            u.text(q.x + 9., q.y - 15., &format!("{}{tag}", i + 1), col)
                        }
                    }
                }
                if t >= 3 {
                    last = point
                }
            }
        }
        if !p.left || !hover || p.right {
            self.slide.last = None;
        }
        if !p.left {
            self.painting = false;
            self.drag = None
        }
        if let Some(i) = self.selected {
            let point = self.handle_position(self.tool, i);
            if let Some(q) = project(point) {
                ring(u.g, q, 10., WHITE);
                let radius =
                    2. * (point - eye).dot(dir) * (crate::scene::FOV * 0.5).tan() / size.y * 74.;
                let mut handle = None;
                let mut nearest = 10.;
                let asset = self.tool == 1;
                for mode in [1, 0] {
                    if mode == 1 && !asset {
                        continue;
                    }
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
                                handle = Some((mode, axis, tangent))
                            }
                            line(u.g, a, b, if mode == 0 { 5. } else { 3. }, INK);
                            line(u.g, a, b, if mode == 0 { 3. } else { 1.5 }, color);
                        };
                        if mode == 0 {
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
                                project(point + radius * 0.64 * (a * c + b * s))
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
                if asset {
                    let end = q + vec2(58., -58.);
                    line(u.g, q, end, 2., GOLD);
                    u.g.panel(end.x - 7., end.y - 7., 14., 14., GOLD);
                    u.text(end.x - 5., end.y - 6., "+", INK);
                    if p.pos.distance(end) < 13. {
                        handle = Some((2, 0, vec2(1., -1.) / 116.))
                    }
                }
                if let Some((mode, axis, delta)) = handle {
                    ring(u.g, p.pos, 7., WHITE);
                    if click {
                        self.remember(self.doc.clone());
                        self.drag = Some((mode, axis, delta));
                    }
                }
            }
            if let Some((mode, axis, delta)) = self.drag {
                let change = p.delta.dot(delta);
                let c = &mut self.doc.d.course;
                match mode {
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
        if let Some((t, i)) = hit.filter(|_| click) {
            if t != self.tool {
                self.select_tool(t)
            }
            self.selecting = t <= 2;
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
        if self.selecting && self.tool <= 2 && !(u.shift && self.selected.is_some()) {
            if click {
                self.selected = None
            }
            return;
        }
        let xy = (p.pos / size - 0.5) * 2.;
        let ray = (vp.inverse().project_point3(vec3(xy.x, -xy.y, 0.)) - eye).normalize();
        if let Some((pos, normal, seed)) = self.terrain.as_ref().unwrap().pick(eye, ray) {
            if self.tool == 0 {
                let r = self.radius * size.y
                    / (2. * (crate::scene::FOV * 0.5).tan() * (pos - eye).dot(dir));
                ring(u.g, p.pos, r, WHITE);
                if click || (p.left && inside(p.origin)) {
                    if self.brush == 8 {
                        self.slide_drag(u.g, seed, pos, normal, p.pos);
                        return;
                    }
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
                        && !self.selecting
                        && !self
                            .asset
                            .as_ref()
                            .is_some_and(|p| self.models.contains_key(p))
                    {
                        self.status = "Select a valid model first".into()
                    } else {
                        self.place(pos, u.shift);
                        self.selecting = self.tool <= 2 && self.selected.is_some()
                    }
                }
            }
        } else {
            self.slide.last = None;
        }
    }
}
impl Course {
    fn len(&self, t: usize) -> usize {
        match t {
            1 => self.props.len(),
            2 => self.pickups.len(),
            _ => self.route.len(),
        }
    }
    fn position_mut(&mut self, t: usize, i: usize) -> &mut Point {
        match t {
            1 => &mut self.props[i].pos,
            2 => &mut self.pickups[i].pos,
            _ => &mut self.route[i],
        }
    }
}

#[cfg(test)]
mod gallery_tests {
    use super::*;
    #[test]
    fn previews_and_click_targets_agree_across_pages() {
        for n in [1, 4, 5, 8, 9, 18] {
            for selected in 0..n {
                let mut gallery = Popup::gallery(vec![String::new(); n], selected);
                assert!(gallery.spheres().any(|(i, _, _)| i == selected));
                for (i, p, side) in gallery.spheres() {
                    assert_eq!(gallery.row(p + side * 0.5), Some(i));
                }
                let footer = vec2(gallery.x + 25., gallery.footer() + 14.);
                assert_eq!(gallery.row(footer), Some(n));
                assert_eq!(gallery.row(Vec2::ZERO), None);
                if n > PAGE {
                    let before = gallery.offset;
                    let next = vec2(gallery.x + gallery.gallery_width() - 16., footer.y);
                    assert!(gallery.navigate(Pointer {
                        pos: next,
                        click: true,
                        ..Default::default()
                    }));
                    assert_ne!(gallery.offset, before);
                    gallery.navigate(Pointer {
                        scroll: 1.,
                        ..Default::default()
                    });
                    assert_eq!(gallery.offset, before);
                }
            }
        }
    }
}
