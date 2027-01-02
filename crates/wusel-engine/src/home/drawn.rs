// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures of a look. The program draws them itself, which takes seconds on a phone, so
//! they are kept on the disk: until the program is another one, and for this size of the screen.
//! They come in parts, those of the first page first, and nobody waits for the others.
//! On the disk they are as the interface wants them, packed: only what is seen is unpacked.

use super::{hour, look::Which};
use crate::{online, paths, settings};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, channel};
use wusel_menu::{choice, usual::Usual};
use wusel_skin_storybook::Storybook;
use wusel_ui::{
    draw::Pic,
    files::{self, Large},
    node::Id,
    packed::{self, Picture},
    page::Page,
    screen::Screen,
};

pub type Ready = Vec<(Pic, Picture)>;

/// So many files are kept: the four menus in a few looks and sizes.
const KEPT: usize = 24;
/// The first bytes of a file: another number when its form changes.
const FORM: &[u8; 8] = b"WPICS\0\0\x02";
/// No picture is wider or higher. (A damaged file shall not ask for all the memory.)
const LARGEST: u32 = 8192;

/// What the pages begin with, and what comes part by part when it is ready.
#[derive(Default)]
pub struct Drawn {
    pub now: Ready,
    /// The large ones from files behind the first page.
    pub first: Vec<(String, Large)>,
    pub later: Option<Receiver<Ready>>,
}

/// In any thread.
pub fn begin(which: Which, screen: Screen) -> Drawn {
    let behind = move |asks: bool| std::thread::spawn(move || behind_first(which, &screen, asks));
    let mut first = vec![behind(false)];
    if !settings::first_launch_done() {
        // (the first page of all asks which game it shall be)
        first.push(behind(true));
    }
    let all = over_match(which, screen);
    Drawn { first: first.into_iter().filter_map(|t| t.join().ok()).flatten().collect(), ..all }
}

/// What is behind the first page, or behind the one that asks which game it shall be.
fn behind_first(which: Which, screen: &Screen, asks: bool) -> Vec<(String, Large)> {
    let page = if asks { choice::with_town(Page::new("games", choice::KIND, "")) } else { Page::new("start", "start", "") };
    files::behind(&Usual(which.skin(screen.unit()), None), &page, screen, hour())
}

/// The same for pages over a match: what is behind the first page is not to be seen there, and
/// giving it to the card would take a frame of the match and more.
pub fn over_match(which: Which, screen: Screen) -> Drawn {
    let unit = screen.unit();
    // (whoever is here for the first time is welcomed on the pages of a book)
    let at_once = if settings::first_launch_done() { 1 } else { 2 }.min(parts(which));
    let (mut now, mut new) = (Vec::new(), Vec::new());
    for n in 0..at_once {
        let (some, kept) = part(which, unit, n, processors());
        now.extend(some.iter().cloned());
        if !kept {
            new.push((n, some));
        }
    }
    now.extend(choice::boards());
    let (to, later) = channel();
    std::thread::spawn(move || {
        for (n, some) in new {
            keep(&file(which, unit, n), &some);
        }
        for n in at_once..parts(which) {
            // (the first page is there now, and shall be quick)
            let (some, kept) = part(which, unit, n, processors().div_ceil(2));
            // (nobody may wait for them any more: they are kept all the same)
            let _ = to.send(some.clone());
            if !kept {
                keep(&file(which, unit, n), &some);
            }
        }
    });
    Drawn { now, first: Vec::new(), later: Some(later) }
}

/// All of them at once, for whoever shows this look, too.
pub fn all(which: Which, unit: f32) -> Ready {
    let one = |n| {
        let (some, kept) = part(which, unit, n, processors());
        if !kept {
            keep(&file(which, unit, n), &some);
        }
        some
    };
    (0..parts(which)).flat_map(one).collect()
}

/// They are drawn and kept, if they are not yet, for the menu of a game that is not open. Not on the thread that draws.
pub(super) fn ahead(which: Which) {
    for n in 0..parts(which) {
        let file = file(which, 1.0, n);
        if !file.is_file() {
            let (some, kept) = part(which, 1.0, n, 1);
            if !kept {
                keep(&file, &some);
            }
        }
    }
}

/// How many parts the pictures of a look have.
fn parts(which: Which) -> usize {
    if which == Which::Ours(2) { 3 } else { 1 }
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
fn part(which: Which, unit: f32, n: usize, threads: usize) -> (Ready, bool) {
    if let Some(kept) = read(&file(which, unit, n)) {
        return (kept, true);
    }
    let drawn = match which {
        Which::Ours(2) => Storybook::new(unit).some(|name| part_of(name) == n, threads),
        _ => which.skin(unit).pictures(),
    };
    // (what could not be made is tried again the next time)
    (packed::all(&drawn, threads.min(8)), drawn.is_empty())
}

fn folder() -> PathBuf {
    cache("looks")
}

/// The folder for what is only kept because it takes time to make.
pub(super) fn cache(what: &str) -> PathBuf {
    #[cfg(target_os = "android")]
    if let Some(dir) = crate::android::cache_dir() {
        return dir.join(what);
    }
    paths::user_dir().join("cache").join(what)
}

/// This program: its version, and for whoever works on it when it was built.
fn program() -> &'static str {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| {
        let built = wusel_formats::home::program().and_then(|p| p.metadata()).and_then(|m| m.modified()).ok();
        let built = built.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs());
        format!("{}-{built:x}-", online::VERSION)
    })
}

fn file(which: Which, unit: f32, part: usize) -> PathBuf {
    folder().join(format!("{}{}-{:08x}-{part}.pictures", program(), which.name(), which.unit(unit).to_bits()))
}

fn read(file: &Path) -> Option<Ready> {
    let all = unpack(&std::fs::read(file).ok()?);
    if all.is_none() {
        log::warn!("the kept pictures of the menu are damaged and are drawn again");
    }
    all
}

/// Written beside it first: what is half written when the program ends is never read.
fn keep(file: &Path, all: &[(Pic, Picture)]) {
    let write = || -> std::io::Result<()> {
        let dir = file.parent().unwrap_or(Path::new("."));
        wusel_files::replace(file, &pack(all))?;
        // those of older versions go, and the oldest sizes (not what another program is writing)
        let mut others: Vec<_> = std::fs::read_dir(dir)?.flatten().map(|e| (e.path(), e)).filter(|(p, _)| p != file && (!wusel_files::unfinished(p) || wusel_files::left_behind(p))).map(|(_, e)| e).collect();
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

/// How many there are; then of each its name, its width and height, how many sizes of it, and
/// each of them with its length. At last a sum that shows damage.
fn pack(all: &[(Pic, Picture)]) -> Vec<u8> {
    let mut to = FORM.to_vec();
    let number = |to: &mut Vec<u8>, n: usize| to.extend((n as u32).to_le_bytes());
    number(&mut to, all.len());
    for (pic, p) in all {
        to.extend(pic.0.to_le_bytes());
        let (w, h) = p.size();
        for n in [w as usize, h as usize, p.levels().len()] {
            number(&mut to, n);
        }
        for l in p.levels() {
            number(&mut to, l.len());
            to.extend(l);
        }
    }
    let sum = sum(&to);
    to.extend(sum.to_le_bytes());
    to
}

fn sum(of: &[u8]) -> u32 {
    let mut crc = flate2::Crc::new();
    crc.update(of);
    crc.sum()
}

/// Nothing if anything about it is wrong.
fn unpack(from: &[u8]) -> Option<Ready> {
    fn bytes<'a>(from: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (a, b) = from.split_at_checked(n)?;
        *from = b;
        Some(a)
    }
    fn number(from: &mut &[u8]) -> Option<u32> {
        Some(u32::from_le_bytes(bytes(from, 4)?.try_into().ok()?))
    }
    let (all, kept) = from.split_last_chunk::<4>()?;
    let from = &mut all.strip_prefix(FORM)?;
    if sum(all) != u32::from_le_bytes(*kept) {
        return None;
    }
    let mut out = Vec::new();
    for _ in 0..number(from)? {
        let name = Id(u64::from_le_bytes(bytes(from, 8)?.try_into().ok()?));
        let (w, h, levels) = (number(from)?, number(from)?, number(from)?);
        if w > LARGEST || h > LARGEST || levels > 32 {
            return None;
        }
        let mut one = Vec::new();
        for _ in 0..levels {
            let long = number(from)?;
            one.push(bytes(from, long as usize)?.to_vec());
        }
        out.push((name, Picture::kept(w, h, one)?));
    }
    from.is_empty().then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_input::draw::Image;
    use wusel_ui::node::id;

    fn some() -> Ready {
        let image = |w: u32, h: u32| Picture::new(&Image { w, h, rgba: (0..w * h * 4).map(|n| (n * 7 % 251) as u8).collect() });
        vec![(id("a"), image(40, 30)), (id("nothing"), image(0, 0)), (id("ground"), image(3, 200))]
    }

    /// Nobody sees something blurred first: neither behind the first page nor behind the first question.
    #[test]
    fn what_is_behind_the_first_pages_is_read_ahead() {
        for number in 0..=5 {
            let behind = |asks| behind_first(Which::Ours(number), &Screen::new(1280.0, 720.0), asks).into_iter().map(|p| p.0).collect::<Vec<_>>();
            assert!(behind(true).contains(&"once.choice.town".to_string()), "look {number}");
        }
        assert!(!behind_first(Which::Ours(super::super::look::VILLAGE), &Screen::new(1280.0, 720.0), false).is_empty());
    }

    #[test]
    fn kept_pictures_come_back() {
        assert_eq!(unpack(&pack(&some())), Some(some()));
        assert_eq!(unpack(&pack(&[])), Some(Vec::new()));
    }

    #[test]
    fn half_a_file_and_a_damaged_one_are_nothing() {
        let good = pack(&some());
        for n in 0..good.len() {
            assert_eq!(unpack(&good[..n]), None, "the first {n} bytes");
        }
        assert_eq!(unpack(&[&good[..], &[0]].concat()), None);
        for n in 0..good.len() {
            let mut bad = good.clone();
            bad[n] ^= 0x55;
            assert_eq!(unpack(&bad), None, "byte {n}");
        }
    }

    #[test]
    fn older_versions_and_what_was_left_behind_go() {
        let dir = std::env::temp_dir().join(format!("wusel-{}-looks", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for old in ["0.0.1-0-2-0.pictures", "0.0.1-0-2-0.77.new"] {
            std::fs::write(dir.join(old), "old").unwrap();
        }
        let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
        std::fs::File::options().write(true).open(dir.join("0.0.1-0-2-0.77.new")).unwrap().set_modified(long_ago).unwrap();
        let of_another = dir.join("0.0.1-0-2-1.pictures.new");
        std::fs::write(&of_another, "half").unwrap();
        let names: Vec<_> = (0..KEPT + 3).map(|n| dir.join(format!("{}{n}.pictures", program()))).collect();
        for f in &names {
            keep(f, &some());
            assert_eq!(read(f), Some(some()));
        }
        assert!(of_another.exists(), "another program is writing it");
        std::fs::remove_file(of_another).unwrap();
        let left = std::fs::read_dir(&dir).unwrap().count();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(left, KEPT);
    }
}
