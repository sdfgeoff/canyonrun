use super::*;
use std::fs;

pub fn dialog(title: &str, filter: &str, save: bool) -> Result<Option<PathBuf>, String> {
    let mut cmd = std::process::Command::new("zenity");
    cmd.args([
        "--file-selection",
        "--title",
        title,
        "--file-filter",
        filter,
    ]);
    if !save && filter == "*.json" {
        cmd.arg(format!(
            "--filename={}/art/terrain/",
            env!("CARGO_MANIFEST_DIR")
        ));
    }
    if !save && filter != "*.json" {
        cmd.arg(format!(
            "--filename={}/",
            library(filter.contains("glb")).display()
        ));
    }
    if save {
        cmd.args(["--save", "--confirm-overwrite"]).arg(format!(
            "--filename={}/art/terrain/course.json",
            env!("CARGO_MANIFEST_DIR")
        ));
    }
    let out = cmd
        .output()
        .map_err(|e| format!("File picker needs zenity: {e}"))?;
    match out.status.code() {
        Some(0) => Ok(Some(PathBuf::from(
            String::from_utf8_lossy(&out.stdout).trim_end(),
        ))),
        Some(1) => Ok(None),
        _ => Err(String::from_utf8_lossy(&out.stderr).into_owned()),
    }
}
fn paths(d: &mut Description, mut f: impl FnMut(&mut PathBuf)) {
    if let Some(path) = &mut d.background {
        f(path)
    }
    if let Some(path) = &mut d.water_texture {
        f(path)
    }
    for m in &mut d.materials {
        f(&mut m.color);
        for p in [&mut m.height, &mut m.normal, &mut m.orm]
            .into_iter()
            .flatten()
        {
            f(p)
        }
    }
    for item in &mut d.course.props {
        f(&mut item.path)
    }
}
// The JSON rename is the commit point. A surviving pending JSON means
// terrain replacement may have happened but the document was not committed.
// Keep both files on one filesystem and protect recovery from another editor.
struct SavePair {
    base: fs::File,
    terrain: PathBuf,
    previous: PathBuf,
    pending: PathBuf,
    staged: PathBuf,
}
impl SavePair {
    fn open(path: &Path) -> Result<Self, String> {
        let dir = path.parent().ok_or("Missing level directory")?;
        let stem = path
            .file_stem()
            .ok_or("Missing level name")?
            .to_string_lossy();
        let pair = Self {
            base: fs::File::open(dir).map_err(err)?,
            terrain: dir.join(format!("{stem}.terrain.exr")),
            previous: dir.join(format!(".{stem}.canyonrun-prev")),
            pending: dir.join(format!(".{stem}.canyonrun-pending")),
            staged: dir.join(format!(".{stem}.canyonrun-saving.exr")),
        };
        pair.base.lock().map_err(err)?;
        pair.recover().map_err(err)?;
        Ok(pair)
    }
    fn recover(&self) -> std::io::Result<()> {
        if self.pending.try_exists()? {
            if self.previous.try_exists()? {
                if !self.staged.try_exists()? {
                    fs::rename(&self.terrain, &self.staged)?;
                }
                if !self.terrain.try_exists()? {
                    fs::hard_link(&self.previous, &self.terrain)?;
                }
            } else if !self.staged.try_exists()? && self.terrain.try_exists()? {
                // A first save may have no previous terrain to restore.
                fs::rename(&self.terrain, &self.staged)?;
            }
            self.base.sync_all()?;
            fs::remove_file(&self.pending)?;
            self.base.sync_all()?;
        }
        for file in [&self.previous, &self.staged] {
            if file.try_exists()? {
                fs::remove_file(file)?
            }
        }
        Ok(())
    }
    fn install_terrain(&self, json: &[u8]) -> std::io::Result<()> {
        fs::File::open(&self.staged)?.sync_all()?;
        if self.terrain.try_exists()? {
            fs::hard_link(&self.terrain, &self.previous)?;
        }
        self.base.sync_all()?;
        fs::write(&self.pending, json)?;
        fs::File::open(&self.pending)?.sync_all()?;
        self.base.sync_all()?;
        fs::rename(&self.staged, &self.terrain)?;
        self.base.sync_all()
    }
}

pub fn load(path: &Path) -> Result<Doc, String> {
    let path = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let base = path.parent().unwrap();
    let _guard = SavePair::open(&path)?;
    let mut d: Description = serde_json::from_slice(&fs::read(&path).map_err(err)?).map_err(err)?;
    d.upgrade_liquid();
    paths(&mut d, |p| {
        *p = base.join(&*p).canonicalize().unwrap_or_else(|_| {
            let original = base.join(&*p);
            // References saved before the library split.
            if let (Some(parent), Some(name)) = (original.parent(), original.file_name()) {
                if parent.canonicalize().ok().is_some_and(|dir| {
                    dir == library(true).parent().unwrap()
                        || dir == preset("highland").parent().unwrap()
                }) {
                    return library(original.extension().is_some_and(|s| s == "glb")).join(name);
                }
            }
            original
        })
    });
    let grid = Grid::read(&base.join(&d.map), d.origin.into(), d.spacing)?;
    Ok(Doc {
        d,
        grid: Arc::new(grid),
    })
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub fn save(doc: &Doc, path: &Path) -> Result<(), String> {
    let mut d = doc.d.clone();
    let base = path
        .parent()
        .ok_or("Bad file path")?
        .canonicalize()
        .map_err(err)?;
    d.upgrade_liquid();
    paths(&mut d, |p| {
        // Preserve relative links when moving a map and its asset tree together.
        if p.is_absolute() {
            for (parents, dir) in base.ancestors().enumerate() {
                if let Ok(rest) = p.strip_prefix(dir) {
                    let mut link = PathBuf::new();
                    for _ in 0..parents {
                        link.push("..")
                    }
                    *p = link.join(rest);
                    break;
                }
            }
        }
    });
    let g = &doc.grid;
    let offset = |x, y| g.offset(x, y, d.origin.into(), d.spacing);
    if (0..g.points.len()).any(|i| offset(i % g.width, i / g.width).abs().max_element() > 65504.) {
        return Err("Offset outside half-float range".into());
    }
    let pair = SavePair::open(&base.join(path.file_name().ok_or("Missing map name")?))?;
    let target = &pair.terrain;
    if target.exists() {
        let existing = fs::read(path)
            .ok()
            .and_then(|data| serde_json::from_slice::<Description>(&data).ok());
        if existing.is_none_or(|old| base.join(old.map) != *target) {
            return Err(
                "Terrain file already exists for another map. Choose a different name.".into(),
            );
        }
    }
    d.map = target.file_name().unwrap().into();
    let json = serde_json::to_vec_pretty(&d).map_err(err)?;
    exr::prelude::write_rgba_file(&pair.staged, g.width, g.height, |x, y| {
        let [a, b, c, d] = offset(x, y).to_array().map(half::f16::from_f32);
        (a, b, c, d)
    })
    .map_err(err)?;
    if let Err(e) = pair
        .install_terrain(&json)
        .and_then(|_| fs::rename(&pair.pending, path))
    {
        pair.recover().map_err(err)?;
        return Err(err(e));
    }
    pair.base.sync_all().map_err(err)?;
    pair.recover().map_err(err)
}

#[test]
fn interrupted_save_recovers_matching_pair() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("target/save-recovery-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let path = root.join("race.json");
    let terrain = root.join("race.terrain.exr");
    for stage in 0..4 {
        fs::write(&path, "old settings").unwrap();
        fs::write(&terrain, "old grid").unwrap();
        {
            let pair = SavePair::open(&path).unwrap();
            fs::write(&pair.staged, "new grid").unwrap();
            if stage > 0 {
                pair.install_terrain(b"new settings").unwrap();
            }
            if stage == 2 {
                fs::rename(&pair.terrain, &pair.staged).unwrap();
            }
            if stage == 3 {
                fs::rename(&pair.pending, &path).unwrap();
            }
        }
        let _open = SavePair::open(&path).unwrap();
        let version = if stage == 3 { "new" } else { "old" };
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("{version} settings")
        );
        assert_eq!(
            fs::read_to_string(&terrain).unwrap(),
            format!("{version} grid")
        );
    }
    fs::remove_dir_all(root).unwrap()
}

pub(super) fn library(model: bool) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(if model {
        "assets/models"
    } else {
        "assets/textures"
    })
}
pub fn models() -> Vec<PathBuf> {
    entries(true, &["glb"])
}
pub fn images() -> Vec<PathBuf> {
    entries(false, &["png", "jpg", "jpeg"])
}
fn entries(models: bool, extensions: &[&str]) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mut dirs = vec![library(models)];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if !models && entry.file_type().is_ok_and(|t| t.is_dir()) {
                dirs.push(path);
            } else if path
                .extension()
                .is_some_and(|s| extensions.iter().any(|ext| s.eq_ignore_ascii_case(ext)))
            {
                paths.push(path);
            }
        }
    }
    paths.sort();
    paths
}
