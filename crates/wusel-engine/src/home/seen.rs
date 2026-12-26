// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures of maps as they were drawn before. To draw one the whole map has to be read, which takes
//! up to a second on a phone: whoever comes back to a map sees it at once.

use super::drawn::cache;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use wusel_input::draw::Image;

/// Another number when maps are drawn in another way.
const FORM: u32 = 1;
/// So many are kept, some 100 KB each.
const KEPT: usize = 300;
/// What is drawn faster is not kept.
const QUICK: Duration = Duration::from_millis(15);

/// The picture of this file with at most so many pixels, from the disk if it was drawn before, else made now.
pub fn or_make(map: &Path, size: (u32, u32), make: impl FnOnce() -> Option<Image>) -> Option<Image> {
    let kept = file(&cache("maps"), map, size);
    if let Some(i) = kept.as_deref().and_then(read) {
        return Some(i);
    }
    let begin = Instant::now();
    let image = make()?;
    if let Some(kept) = kept.filter(|_| begin.elapsed() >= QUICK)
        && let Err(e) = keep(&kept, &image)
    {
        log::warn!("the picture of {} is not kept: {e:#}", map.display());
    }
    Some(image)
}

/// Another one as soon as somebody changes the map.
fn file(folder: &Path, map: &Path, (w, h): (u32, u32)) -> Option<PathBuf> {
    let about = std::fs::metadata(map).ok().filter(|m| m.is_file())?;
    let since = about.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    let mut sum = Sha256::new();
    sum.update(map.to_string_lossy().as_bytes());
    sum.update(format!("|{FORM}|{w}x{h}|{}|{}", about.len(), since.as_nanos()));
    Some(folder.join(format!("{}.png", hex::encode(&sum.finalize()[..12]))))
}

/// Nothing if anything about it is wrong.
fn read(file: &Path) -> Option<Image> {
    let mut reader = png::Decoder::new(std::fs::File::open(file).ok()?).read_info().ok()?;
    let (w, h) = (reader.info().width, reader.info().height);
    if w.max(h) > 2048 {
        return None;
    }
    let mut rgba = vec![0; reader.output_buffer_size()];
    let is = reader.next_frame(&mut rgba).ok()?;
    let fits = is.color_type == png::ColorType::Rgba && is.bit_depth == png::BitDepth::Eight && rgba.len() == w as usize * h as usize * 4;
    fits.then_some(Image { w, h, rgba })
}

fn keep(file: &Path, i: &Image) -> anyhow::Result<()> {
    let mut data = Vec::new();
    let mut to = png::Encoder::new(&mut data, i.w, i.h);
    to.set_color(png::ColorType::Rgba);
    to.set_compression(png::Compression::Fast);
    to.write_header()?.write_image_data(&i.rgba)?;
    wusel_files::replace(file, &data)?;
    // the oldest go, many at once: not every new picture has to look for them
    let mut all: Vec<PathBuf> = std::fs::read_dir(file.parent().unwrap_or(Path::new(".")))?.flatten().map(|e| e.path()).collect();
    if all.len() > KEPT {
        all.sort_by_cached_key(|p| p.metadata().and_then(|m| m.modified()).ok());
        all.iter().take(all.len() - KEPT * 3 / 4).for_each(|p| _ = std::fs::remove_file(p));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: (u32, u32) = (640, 480);

    #[test]
    fn a_map_seen_before_is_there_at_once() {
        let folder = std::env::temp_dir().join(format!("wusel-seen-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let map = folder.join("a.map");
        std::fs::write(&map, b"land").unwrap();
        let kept = file(&folder.join("kept"), &map, SMALL).unwrap();
        assert!(read(&kept).is_none());
        let image = Image { w: 3, h: 2, rgba: (0..24).collect() };
        keep(&kept, &image).unwrap();
        let back = read(&kept).unwrap();
        assert_eq!((back.w, back.h, back.rgba), (3, 2, image.rgba));
        // a changed map is drawn anew, and so is one whose picture is damaged
        std::fs::write(&map, b"other land").unwrap();
        assert_ne!(file(&folder.join("kept"), &map, SMALL).unwrap(), kept);
        std::fs::write(&kept, b"no picture").unwrap();
        assert!(read(&kept).is_none());
        assert!(file(&folder, &folder.join("RD_none"), SMALL).is_none(), "maps that are only a name");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
