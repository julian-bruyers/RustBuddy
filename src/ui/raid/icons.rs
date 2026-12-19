use super::*;
use resvg::tiny_skia::{FilterQuality, IntRect, Pixmap, PixmapPaint, Transform};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
use windows_sys::core::w;

#[derive(Default, Debug)]
pub struct Icons {
    pub handles: Vec<Option<image::Handle>>,
    pub missing: usize,
}

fn library() -> Option<PathBuf> {
    let steam = crate::installation::registry_string(w!("Software\\Valve\\Steam"), w!("SteamPath"))
        .map_or_else(
            || PathBuf::from(r"C:\Program Files (x86)\Steam"),
            PathBuf::from,
        );
    let mut roots = vec![steam.clone()];
    let mut vdf = String::new();
    if let Ok(file) = File::open(steam.join("steamapps/libraryfolders.vdf")) {
        let _ = file.take(1024 * 1024).read_to_string(&mut vdf);
        for line in vdf.lines() {
            if let Some(path) = line.trim().strip_prefix("\"path\"") {
                roots.push(PathBuf::from(
                    path.trim().trim_matches('"').replace("\\\\", "\\"),
                ));
            }
        }
    }
    roots
        .into_iter()
        .map(|root| root.join("steamapps/common/Rust/Bundles/items"))
        .find(|p| p.is_dir())
}

fn read_icon(dir: &Path, stem: &str) -> Option<image::Handle> {
    let mut bytes = Vec::new();
    File::open(dir.join(format!("{stem}.png")))
        .ok()?
        .take(2_097_153)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 2_097_152 || bytes.get(12..16)? != b"IHDR" {
        return None;
    }
    for i in [16, 20] {
        let side = u32::from_be_bytes(bytes.get(i..i + 4)?.try_into().ok()?);
        if !(1..=1024).contains(&side) {
            return None;
        }
    }
    let raw = Pixmap::decode_png(&bytes).ok()?;
    let mut icon = Pixmap::new(80, 80)?;
    icon.draw_pixmap(
        0,
        0,
        raw.as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bicubic,
            ..Default::default()
        },
        Transform::from_scale(80. / raw.width() as f32, 80. / raw.height() as f32),
        None,
    );
    Some(art::handle(&icon))
}

pub fn load(folder: Option<PathBuf>, first: impl FnOnce(Icons)) -> Icons {
    let dir = folder
        .map(|p| {
            if p.join("Bundles/items").is_dir() {
                p.join("Bundles/items")
            } else {
                p
            }
        })
        .or_else(library);
    let atlas = Pixmap::decode_png(include_bytes!("../../../resources/raid/buildings.png")).ok();
    let local = |name: &str| dir.as_ref().and_then(|p| read_icon(p, name));
    let mut handles = vec![None; N + targets().len()];
    // Populate the two inventory fields and the three suggested targets
    // before decoding the rest. Cloning a handle shares its pixel data.
    let priority = [SULFUR, COAL, N, N + 1, N + 23];
    let load_one = |i: usize| {
        if i < N {
            return local(ICONS[i]);
        }
        let target = targets()[i - N];
        if let Some(g) = target.grade {
            let rect =
                IntRect::from_xywh(g as i32 * 112, (target.label as i32 - 22) * 112, 112, 112)
                    .unwrap();
            atlas
                .as_ref()
                .and_then(|p| p.clone_rect(rect))
                .map(|p| art::handle(&p))
        } else {
            local(target.icon)
        }
    };
    for i in priority {
        handles[i] = load_one(i);
    }
    first(Icons {
        handles: handles.clone(),
        missing: 0,
    });
    for (i, handle) in handles.iter_mut().enumerate() {
        if !priority.contains(&i) {
            *handle = load_one(i);
        }
    }
    Icons {
        missing: handles.iter().filter(|h| h.is_none()).count(),
        handles,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_game_keeps_all_buildings() {
        let icons = load(Some(PathBuf::from("nonexistent-rust-folder")), |first| {
            assert!(first.handles[N + 23].is_some());
        });
        assert_eq!(icons.missing, N + 22);
        assert_eq!(icons.handles.len(), N + targets().len());
    }
    #[test]
    #[ignore = "requires local Steam installation"]
    fn check_game_icons() {
        let start = std::time::Instant::now();
        let icons = load(None, |first| {
            assert_eq!(first.handles.iter().flatten().count(), 5);
            println!("First icons {:?}", start.elapsed());
        });
        println!("Complete catalog {:?}", start.elapsed());
        for (i, p) in icons.handles.iter().enumerate() {
            assert!(
                p.is_some(),
                "{}",
                if i < N {
                    ICONS[i]
                } else {
                    targets()[i - N].name
                }
            );
        }
    }
}
