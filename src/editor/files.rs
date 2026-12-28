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
pub fn load(path: &Path) -> Result<Doc, String> {
    let path = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let base = path.parent().unwrap();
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
    let stem = path
        .file_stem()
        .ok_or("Missing map name")?
        .to_string_lossy();
    let target = base.join(format!("{stem}.terrain.exr"));
    if target.exists() {
        let existing = fs::read(path)
            .ok()
            .and_then(|data| serde_json::from_slice::<Description>(&data).ok());
        if existing.is_none_or(|old| base.join(old.map) != target) {
            return Err(
                "Terrain file already exists for another map. Choose a different name.".into(),
            );
        }
    }
    let scratch = base.join(format!(".{stem}.{}.exr", std::process::id()));
    let temp = scratch.with_extension("json");
    d.map = target.file_name().unwrap().into();
    let json = serde_json::to_vec_pretty(&d).map_err(err)?;
    exr::prelude::write_rgba_file(&scratch, g.width, g.height, |x, y| {
        let [a, b, c, d] = offset(x, y).to_array().map(half::f16::from_f32);
        (a, b, c, d)
    })
    .map_err(err)?;
    fs::write(&temp, json).map_err(err)?;
    fs::rename(scratch, target).map_err(err)?;
    fs::rename(temp, path).map_err(err)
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
