// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures of maps, and the large names of the games, as they were drawn before. To draw one the whole map has to be read, which takes
//! up to a second on a phone: whoever comes back to a map sees it at once.

use super::drawn::cache;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use wusel_input::draw::Image;
use wusel_match::GameId;

/// Another number when maps are drawn in another way.
const FORM: u32 = 2;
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

/// The large name of a game above our menu for it, by the word that [`wusel_skin_original::Keep`] has for it.
pub fn name_or_make(word: &str, make: &dyn Fn() -> Image) -> Image {
    static ONE: Mutex<()> = Mutex::new(());
    let kept = cache("names").join(format!("{word}.png"));
    // (it is being made in the background just now: that is quicker than making it twice)
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(i) = read(&kept) {
        return i;
    }
    let begin = Instant::now();
    let image = make();
    log::info!("the name {word} took {} ms", begin.elapsed().as_millis());
    if let Err(e) = keep(&kept, &image) {
        log::warn!("the name {word} is not kept: {e:#}");
    }
    image
}

/// It is made ahead, so that nobody waits for it when the menu of the game opens. Not on the thread that draws.
pub fn name_ahead(game: GameId, folder: &Path) {
    let language = wusel_skin_original::language_of(&crate::tr::language());
    _ = wusel_skin_original::name(game, folder, language, name_or_make);
}

/// Those of all games that are here, once, in the background.
pub fn names_ahead() {
    static BEGUN: AtomicBool = AtomicBool::new(false);
    let language = wusel_skin_original::language_of(&crate::tr::language());
    let named = move |g| Some((g, super::look::with_name(g, language)?));
    let work = move || {
        let named: Vec<_> = GameId::ALL.into_iter().filter(|g| *g != GameId::Wl).filter_map(named).collect();
        named.iter().for_each(|(g, f)| name_ahead(*g, f));
        // (and what else the menu of each of them shows: whoever goes to another game waits for nothing)
        named.iter().for_each(|(g, _)| super::drawn::ahead(super::look::Which::of_game(*g, true)));
    };
    if !BEGUN.swap(true, Ordering::Relaxed)
        && let Err(e) = std::thread::Builder::new().name("names of the games".into()).spawn(work)
    {
        log::error!("no thread for the names of the games: {e}");
    }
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
