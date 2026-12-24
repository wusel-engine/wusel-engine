// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures of a look. The program draws them itself, which takes seconds on a phone, so
//! they are kept on the disk: until the program is another one, and for this size of the screen.
//! They come in parts, those of the first page first, and nobody waits for the others.

use super::Look;
use crate::{online, paths, settings};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, OnceLock};
use wusel_input::draw::Image;
use wusel_skin_storybook::Storybook;
use wusel_ui::{draw::Pic, node::id};

type Pictures = Vec<(String, Image)>;
/// As the card gets them.
pub type Ready = Vec<(Pic, wusel_ui::render::Ready)>;

/// So many files are kept: three looks or sizes.
const KEPT: usize = 9;
/// The first bytes of a file: another number when its form changes.
const FORM: &[u8; 8] = b"WPICS\0\0\x01";
/// No picture is wider or higher. (A damaged file shall not ask for all the memory.)
const LARGEST: u32 = 8192;

/// What the pages begin with, and what comes part by part when it is ready.
#[derive(Default)]
pub struct Drawn {
    pub now: Ready,
    pub later: Option<Receiver<Ready>>,
}

/// In any thread.
pub fn begin(chosen: i32, unit: f32) -> Drawn {
    // (whoever is here for the first time is welcomed on the pages of a book)
    let at_once = if settings::first_launch_done() { 1 } else { 2 }.min(parts(chosen));
    let (mut now, mut new) = (Vec::new(), Vec::new());
    for n in 0..at_once {
        let (some, kept) = part(chosen, unit, n, processors());
        now.extend(ready(&some));
        if !kept {
            new.push((n, some));
        }
    }
    let (to, later) = channel();
    std::thread::spawn(move || {
        for (n, some) in new {
            keep(&file(chosen, unit, n), &some);
        }
        for n in at_once..parts(chosen) {
            // (the first page is there now, and shall be quick)
            let (some, kept) = part(chosen, unit, n, processors().div_ceil(2));
            // (nobody may wait for them any more: they are kept all the same)
            let _ = to.send(ready(&some));
            if !kept {
                keep(&file(chosen, unit, n), &some);
            }
        }
    });
    Drawn { now, later: Some(later) }
}

/// All of them at once, for whoever shows this look, too.
pub fn all(chosen: i32, unit: f32) -> Pictures {
    let one = |n| {
        let (some, kept) = part(chosen, unit, n, processors());
        if !kept {
            keep(&file(chosen, unit, n), &some);
        }
        some
    };
    (0..parts(chosen)).flat_map(one).collect()
}

fn ready(all: &[(String, Image)]) -> Ready {
    each(all, |(name, i)| (id(name), wusel_ui::render::Ready::new(i.w, i.h, &i.rgba)))
}

/// How many parts the pictures of a look have.
fn parts(chosen: i32) -> usize {
    if chosen == 2 { 3 } else { 1 }
}

/// Which part this picture of the storybook belongs to: that of the first page, of the pages of a
/// book, or of the map with the campaigns. The last ones take longest.
fn part_of(name: &str) -> usize {
    match name {
        _ if name.starts_with("book.world.") || name.starts_with("book.mark.") => 2,
        "book.ground" | "book.paper" | "book.blank" | "book.shore" | "book.loose" => 1,
        _ if name.starts_with("book.leaf") => 1,
        _ => 0,
    }
}

/// From the disk (then `true`), or drawn.
fn part(chosen: i32, unit: f32, n: usize, threads: usize) -> (Pictures, bool) {
    if let Some(kept) = read(&file(chosen, unit, n)) {
        return (kept, true);
    }
    let drawn = match chosen {
        2 => Storybook::new(unit).some(|name| part_of(name) == n, threads),
        _ => Look::skin(chosen, unit).pictures(),
    };
    (drawn, false)
}

fn folder() -> PathBuf {
    #[cfg(target_os = "android")]
    if let Some(dir) = crate::android::cache_dir() {
        return dir.join("looks");
    }
    paths::user_dir().join("cache").join("looks")
}

/// This program: its version, and for whoever works on it when it was built.
fn program() -> &'static str {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| {
        let built = std::env::current_exe().and_then(|p| p.metadata()).and_then(|m| m.modified()).ok();
        let built = built.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs());
        format!("{}-{built:x}-", online::VERSION)
    })
}

fn file(chosen: i32, unit: f32, part: usize) -> PathBuf {
    folder().join(format!("{}{chosen}-{:08x}-{part}.pictures", program(), unit.to_bits()))
}

fn read(file: &Path) -> Option<Pictures> {
    let all = unpack(&std::fs::read(file).ok()?);
    if all.is_none() {
        log::warn!("the kept pictures of the menu are damaged and are drawn again");
    }
    all
}

/// Written beside it first: what is half written when the program ends is never read.
fn keep(file: &Path, all: &[(String, Image)]) {
    let write = || -> std::io::Result<()> {
        let dir = file.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir)?;
        let new = file.with_extension(format!("{}.new", std::process::id()));
        std::fs::write(&new, pack(all)?)?;
        std::fs::rename(&new, file)?;
        // those of older versions go, and the oldest sizes
        let mut others: Vec<_> = std::fs::read_dir(dir)?.flatten().filter(|e| e.path() != file).collect();
        others.sort_by_key(|e| std::cmp::Reverse(e.metadata().and_then(|m| m.modified()).ok()));
        let of_this = |e: &std::fs::DirEntry| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.starts_with(program()) && name.ends_with(".pictures")
        };
        let mut kept = 1;
        for e in others {
            kept += usize::from(of_this(&e));
            if !of_this(&e) || kept > KEPT {
                let _ = std::fs::remove_file(e.path());
            }
        }
        Ok(())
    };
    if let Err(e) = write() {
        log::warn!("the pictures of the menu are not kept: {e}");
    }
}

fn processors() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get())
}

/// `f` of each, on as many processors as there are, in the order of `all`.
fn each<T: Sync, R: Send>(all: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let (next, done) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let work = || {
        loop {
            let n = next.fetch_add(1, Ordering::Relaxed);
            let Some(x) = all.get(n) else { return };
            let r = f(x);
            done.lock().unwrap_or_else(|e| e.into_inner()).push((n, r));
        }
    };
    std::thread::scope(|s| {
        for _ in 1..processors().min(all.len()).min(8) {
            s.spawn(work);
        }
        work();
    });
    let mut done = done.into_inner().unwrap_or_else(|e| e.into_inner());
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// How many there are; then of each: its name, width, height and its points, packed by
/// themselves, so that every processor can unpack some. (zlib: with a sum that shows damage.)
fn pack(all: &[(String, Image)]) -> std::io::Result<Vec<u8>> {
    let packed = each(all, |(_, i)| {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        z.write_all(&i.rgba).and_then(|()| z.finish())
    });
    let mut to = FORM.to_vec();
    let number = |to: &mut Vec<u8>, n: usize| to.extend((n as u32).to_le_bytes());
    number(&mut to, all.len());
    for ((name, i), bytes) in all.iter().zip(packed) {
        let bytes = bytes?;
        for n in [name.len(), i.w as usize, i.h as usize, bytes.len()] {
            number(&mut to, n);
        }
        to.extend(name.as_bytes());
        to.extend(bytes);
    }
    Ok(to)
}

/// Nothing if anything about it is wrong.
fn unpack(from: &[u8]) -> Option<Pictures> {
    fn bytes<'a>(from: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (a, b) = from.split_at_checked(n)?;
        *from = b;
        Some(a)
    }
    fn number(from: &mut &[u8]) -> Option<u32> {
        Some(u32::from_le_bytes(bytes(from, 4)?.try_into().ok()?))
    }
    let from = &mut from.strip_prefix(FORM)?;
    let count = number(from)?;
    let mut all = Vec::new();
    for _ in 0..count {
        let (name, w, h, long) = (number(from)?, number(from)?, number(from)?, number(from)?);
        if w > LARGEST || h > LARGEST {
            return None;
        }
        let name = String::from_utf8(bytes(from, name as usize)?.to_vec()).ok()?;
        all.push((name, w, h, bytes(from, long as usize)?));
    }
    if !from.is_empty() {
        return None;
    }
    let points = each(&all, |(_, w, h, packed)| {
        let size = *w as usize * *h as usize * 4;
        let mut rgba = Vec::with_capacity(size);
        // (one more than there may be)
        let read = flate2::read::ZlibDecoder::new(*packed).take(size as u64 + 1).read_to_end(&mut rgba);
        (read.is_ok() && rgba.len() == size).then_some(rgba)
    });
    all.into_iter().zip(points).map(|((name, w, h, _), rgba)| Some((name, Image { w, h, rgba: rgba? }))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some() -> Pictures {
        let image = |w: u32, h: u32| Image { w, h, rgba: (0..w * h * 4).map(|n| (n * 7 % 251) as u8).collect() };
        vec![("a".into(), image(40, 30)), ("nothing".into(), image(0, 0)), ("ground".into(), image(3, 200))]
    }

    #[test]
    fn kept_pictures_come_back() {
        assert_eq!(unpack(&pack(&some()).unwrap()), Some(some()));
        assert_eq!(unpack(&pack(&Vec::new()).unwrap()), Some(Vec::new()));
    }

    #[test]
    fn half_a_file_and_a_damaged_one_are_nothing() {
        let good = pack(&some()).unwrap();
        for n in 0..good.len() {
            assert_eq!(unpack(&good[..n]), None, "the first {n} bytes");
        }
        assert_eq!(unpack(&[&good[..], &[0]].concat()), None);
        for n in 0..good.len() {
            let mut bad = good.clone();
            bad[n] ^= 0x55;
            // (a name may be another one now: then its picture is missing, and that is all)
            if let Some(all) = unpack(&bad) {
                assert_eq!(all.len(), 3, "byte {n}");
            }
        }
    }

    #[test]
    fn older_versions_and_what_was_left_behind_go() {
        let dir = std::env::temp_dir().join(format!("wusel-{}-looks", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for old in ["0.0.1-0-2-0.pictures", "0.0.1-0-2-0.77.new"] {
            std::fs::write(dir.join(old), "old").unwrap();
        }
        let names: Vec<_> = (0..KEPT + 3).map(|n| dir.join(format!("{}{n}.pictures", program()))).collect();
        for f in &names {
            keep(f, &some());
            assert_eq!(read(f), Some(some()));
        }
        let left = std::fs::read_dir(&dir).unwrap().count();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(left, KEPT);
    }
}
