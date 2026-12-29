use super::*;
use crate::field::TILE;

pub(super) enum Change {
    Settings(Box<Description>),
    Stroke(Tiles),
}

// Store disjoint 32x32 blocks on first write. Full-grid snapshots would cost
// 128 MiB per stroke on a default level, including a single paint dab.
#[derive(Default)]
pub(super) struct Tiles {
    pub fixed: Option<Vec<[usize; 2]>>,
    saved: HashMap<[usize; 2], Vec<Vec4>>,
}
impl Tiles {
    pub fn indices(grid: &Grid, [x, y]: [usize; 2]) -> impl Iterator<Item = usize> {
        let w = grid.width;
        let end = (x + TILE).min(w);
        (y..(y + TILE).min(grid.height)).flat_map(move |j| j * w + x..j * w + end)
    }
    pub fn save(&mut self, grid: &Grid, i: usize) {
        let key = [i % grid.width / TILE * TILE, i / grid.width / TILE * TILE];
        self.saved
            .entry(key)
            .or_insert_with(|| Self::indices(grid, key).map(|j| grid.points[j]).collect());
    }
    pub fn original(&self, grid: &Grid, i: usize) -> Vec4 {
        let (x, y) = (i % grid.width, i / grid.width);
        let key = [x / TILE * TILE, y / TILE * TILE];
        self.saved.get(&key).map_or(grid.points[i], |points| {
            points[(y % TILE) * TILE.min(grid.width - key[0]) + x % TILE]
        })
    }
    fn swap(&mut self, grid: &mut Grid) {
        for (&key, points) in &mut self.saved {
            for (i, v) in Self::indices(grid, key).zip(points) {
                std::mem::swap(&mut grid.points[i], v)
            }
        }
    }
}
impl Editor {
    fn push_change(&mut self, change: Change) {
        self.undo.push(change);
        self.redo.clear();
        self.trim_history();
        self.dirty = true;
        self.status = "Edited".into();
    }
    pub(super) fn trim_history(&mut self) {
        let mut bytes = 0;
        let mut keep = 0;
        for change in self.undo.iter().rev().take(64) {
            if let Change::Stroke(t) = change {
                bytes += t.saved.len() * TILE * TILE * size_of::<Vec4>();
            }
            if keep > 0 && bytes > 128 * 1024 * 1024 {
                break;
            }
            keep += 1;
        }
        self.undo.drain(..self.undo.len() - keep);
    }
    pub(super) fn remember(&mut self, prev: Doc) {
        self.push_change(Change::Settings(Box::new(prev.d)));
    }
    pub(super) fn begin_stroke(&mut self) {
        self.push_change(Change::Stroke(Tiles::default()));
        self.painting = true;
    }
    pub(super) fn history(&mut self, g: &Gfx, undo: bool) -> Result<(), String> {
        let Some(mut change) = (if undo {
            self.undo.pop()
        } else {
            self.redo.pop()
        }) else {
            return Ok(());
        };
        match &mut change {
            Change::Settings(d) => {
                let doc = Doc {
                    grid: self.doc.grid.clone(),
                    d: (**d).clone(),
                };
                let prev = self.doc.d.clone();
                if let Err(e) = self.replace(g, doc) {
                    if undo {
                        self.undo.push(change)
                    } else {
                        self.redo.push(change)
                    }
                    return Err(e);
                }
                **d = prev;
            }
            Change::Stroke(t) => {
                let terrain = self.terrain.as_mut().unwrap();
                terrain.grid = Arc::default();
                let grid = Arc::make_mut(&mut self.doc.grid);
                t.swap(grid);
                let last = [grid.width - 1, grid.height - 1];
                terrain.grid = self.doc.grid.clone();
                for &key in t.saved.keys() {
                    let hi = std::array::from_fn(|i| (key[i] + TILE - 1).min(last[i]));
                    unsafe { terrain.refresh(&g.gl, key, hi, true) }
                }
                self.painting = false;
                self.slide = Default::default();
                self.stroke = None;
            }
        }
        if undo {
            self.redo.push(change)
        } else {
            self.undo.push(change)
        }
        self.dirty = true;
        Ok(())
    }
}

#[test]
fn folded_edge_and_partial_tiles_round_trip() {
    let mut grid = Grid {
        width: 67,
        height: 35,
        points: (0..67 * 35)
            .map(|i| vec4((i % 67) as f32, 0., (i / 67) as f32, i as f32))
            .collect(),
    };
    let before = grid.points.clone();
    let mut changes = Tiles::default();
    for i in [0, 31, 32, 33, 67 * 34 + 66, 32] {
        changes.save(&grid, i);
        grid.points[i].x = 0.;
        grid.points[i].y += 12.;
        assert_eq!(changes.original(&grid, i), before[i]);
    }
    assert_eq!(changes.saved.len(), 3);
    let after = grid.points.clone();
    changes.swap(&mut grid);
    assert_eq!(grid.points, before);
    changes.swap(&mut grid);
    assert_eq!(grid.points, after);
}
