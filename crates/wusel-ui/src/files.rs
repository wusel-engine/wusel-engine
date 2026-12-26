//! Large pictures of a skin, from files. They are decoded in a thread of
//! their own when a page shows them, and given back when none does.
//!
//! A skin names them in `Skin::files`. A file `start.tiny`, a few dozen pixels
//! wide, is shown while `start` is being read; without it the picture before
//! stays for as long.

use crate::{
    draw::Pic,
    page::Page,
    scene::dusk,
    screen::Screen,
    skin::{Backdrop, Skin},
};
use std::{
    borrow::Cow,
    collections::HashMap,
    io::Cursor,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
};

/// The bytes of a WebP file.
pub type Bytes = Cow<'static, [u8]>;

/// A picture ready for the card: multiplied with its alpha, and all smaller
/// versions of itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Large {
    pub w: u32,
    pub h: u32,
    pub levels: Vec<Vec<u8>>,
}

impl Large {
    pub fn bytes(&self) -> usize {
        self.levels.iter().map(Vec::len).sum()
    }
}

/// Width and height, without reading the rest.
pub fn size(file: &[u8]) -> Option<(u32, u32)> {
    Some(image_webp::WebPDecoder::new(Cursor::new(file)).ok()?.dimensions())
}

/// The pixels of a file (width, height, RGBA), cut to the shape of a window of this size as the
/// ground of a page is: on both sides, or above and below.
pub fn cut(file: &[u8], (w, h): (u32, u32)) -> Option<(u32, u32, Vec<u8>)> {
    let shape = w as f32 / h.max(1) as f32;
    let (pw, ph, rgba) = decode(file).ok()?;
    let (cw, ch) = (pw.min((ph as f32 * shape).round() as u32).max(1), ph.min((pw as f32 / shape).round() as u32).max(1));
    let (x, y) = ((pw - cw) / 2, (ph - ch) / 2);
    let row = |y: u32| &rgba[((y * pw + x) * 4) as usize..((y * pw + x + cw) * 4) as usize];
    Some((cw, ch, (y..y + ch).flat_map(row).copied().collect()))
}

/// The pixels of a file, straight sRGB with alpha.
pub fn decode(file: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let bad = |e: image_webp::DecodingError| e.to_string();
    let mut d = image_webp::WebPDecoder::new(Cursor::new(file)).map_err(bad)?;
    let (w, h) = d.dimensions();
    let mut out = vec![0; d.output_buffer_size().ok_or("too large")?];
    d.read_image(&mut out).map_err(bad)?;
    if !d.has_alpha() {
        out = out.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    }
    Ok((w, h, out))
}

/// A picture at most covers the screen: a half that still does is enough.
fn is_too_large((w, h): (u32, u32), screen: (u32, u32)) -> bool {
    w / 2 >= screen.0.max(1) && h / 2 >= screen.1.max(1)
}

/// The same, ready for the card, and no finer than this screen can show it.
pub fn read(file: &[u8], screen: (u32, u32)) -> Result<Large, String> {
    let (w, h, rgba) = decode(file)?;
    Ok(crate::pixels::levels(w, h, &rgba, |w, h| is_too_large((w, h), screen)))
}

/// What is behind `page`, and what [`Skin::first`] names, read here and now: for
/// a thread that gets the first page ready before there is a window. Each goes to
/// `Ui::give`.
pub fn behind(skin: &dyn Skin, page: &Page, screen: &Screen, hour: f32) -> Vec<(String, Large)> {
    let room = screen.room(skin.theme());
    let mut names: Vec<String> = match skin.backdrop(page) {
        Backdrop::Picture(name) => vec![name],
        Backdrop::Scene(s) => {
            let n = s.choose(&room).unwrap_or_else(|| s.nearest(room.screen));
            s.layouts.get(n).map(|l| l.files(dusk(hour)).into_iter().map(String::from).collect()).unwrap_or_default()
        }
        Backdrop::Live | Backdrop::Clear => Vec::new(),
    };
    names.extend(skin.first(page, &room));
    if names.is_empty() {
        return Vec::new();
    }
    let size = (screen.w as u32, screen.h as u32);
    let files: Vec<_> = skin.files().into_iter().filter(|f| names.contains(&f.0)).collect();
    // all at the same time: they are few
    std::thread::scope(|s| {
        let all: Vec<_> = files.into_iter().map(|(name, bytes)| s.spawn(move || Some((name, read(&bytes, size).ok()?)))).collect();
        all.into_iter().filter_map(|t| t.join().ok()?).collect()
    })
}

struct Job {
    pic: Pic,
    file: Arc<Bytes>,
    screen: (u32, u32),
}

/// The thread that reads. It ends with this.
#[derive(Default)]
struct Reader {
    lines: Option<(Sender<Job>, Receiver<(Pic, Result<Large, String>)>)>,
}

impl Reader {
    fn ask(&mut self, job: Job) {
        let (jobs, _) = self.lines.get_or_insert_with(|| {
            let (jobs, todo) = channel::<Job>();
            let (done, ready) = channel();
            let work = move || {
                for j in todo {
                    if done.send((j.pic, read(&j.file, j.screen))).is_err() {
                        break;
                    }
                }
            };
            if let Err(e) = std::thread::Builder::new().name("pictures".into()).spawn(work) {
                eprintln!("no thread for pictures: {e}");
            }
            (jobs, ready)
        });
        _ = jobs.send(job);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// In its file.
    Rest,
    Asked,
    /// With the renderer since then, last shown then, so many bytes.
    There { since: f64, seen: f64, bytes: usize },
    Broken,
}

struct File {
    bytes: Arc<Bytes>,
    size: (f32, f32),
    tiny: Option<Pic>,
    at: At,
}

/// What the renderer has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Set(Pic, Large),
    Remove(Pic),
}

/// Pictures nobody sees stay while all together are not larger than this: the
/// way back to the page before is a short one. Those of the application share it.
const KEPT: usize = 48 << 20;
/// On a phone, where everything shares one memory.
const KEPT_PHONE: usize = 16 << 20;

pub fn kept(screen: &Screen) -> usize {
    if screen.touch { KEPT_PHONE } else { KEPT }
}

/// All large pictures of a skin.
#[derive(Default)]
pub struct Files {
    all: HashMap<Pic, File>,
    reader: Reader,
    changes: Vec<Change>,
    /// So many are being read, some of them for another size.
    awaited: usize,
    screen: (u32, u32),
    /// Those of the last picture of the interface: they stay.
    seen: Vec<Pic>,
}

impl Files {
    /// Those of a new skin. What was there before is removed. The answer: the
    /// tiny ones, which are there at once.
    pub fn put(&mut self, files: Vec<(String, Bytes)>) -> Vec<(Pic, wusel_input::draw::Image)> {
        for (pic, f) in std::mem::take(&mut self.all) {
            if matches!(f.at, At::There { .. }) {
                self.change(Change::Remove(pic));
            }
        }
        (self.reader, self.awaited) = (Reader::default(), 0);
        // only these are read here and now: all others can take seconds
        let (first, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| f.0.ends_with(".tiny"));
        let read = |(name, bytes): (String, Bytes)| {
            let (w, h, rgba) = decode(&bytes).ok()?;
            Some((Pic::from(&*name), wusel_input::draw::Image { w, h, rgba }))
        };
        let tiny: Vec<_> = first.into_iter().filter_map(read).collect();
        for (name, bytes) in files {
            let Some((w, h)) = size(&bytes) else { continue };
            let small = Pic::from(&*format!("{name}.tiny"));
            let tiny = tiny.iter().any(|t| t.0 == small).then_some(small);
            let file = File { bytes: Arc::new(bytes), size: (w as f32, h as f32), tiny, at: At::Rest };
            self.all.insert(Pic::from(&*name), file);
        }
        tiny
    }

    /// Only the last change of each picture counts. Where nobody draws (in tests,
    /// for example) they would pile up, twenty megabytes for every page.
    pub(crate) fn change(&mut self, c: Change) {
        let of = |c: &Change| match c {
            Change::Set(pic, _) | Change::Remove(pic) => *pic,
        };
        self.changes.retain(|o| of(o) != of(&c));
        self.changes.push(c);
    }

    pub fn has(&self, pic: Pic) -> bool {
        self.all.contains_key(&pic)
    }

    /// Of the file, not of what is shown of it.
    pub fn size(&self, pic: Pic) -> Option<(f32, f32)> {
        self.all.get(&pic).map(|f| f.size)
    }

    /// For a screen of another size some have to be read again.
    pub fn set_screen(&mut self, screen: (u32, u32)) {
        let halves = |f: &File, screen: (u32, u32)| {
            let (mut n, (mut w, mut h)) = (0, (f.size.0 as u32, f.size.1 as u32));
            while is_too_large((w, h), screen) {
                (n, w, h) = (n + 1, w / 2, h / 2);
            }
            n
        };
        for (pic, f) in &self.all {
            if matches!(f.at, At::There { .. }) && halves(f, screen) != halves(f, self.screen) {
                self.reader.ask(Job { pic: *pic, file: f.bytes.clone(), screen });
                self.awaited += 1;
            }
        }
        self.screen = screen;
    }

    /// Somebody looks at it. Since when it is there, if it is.
    pub fn see(&mut self, pic: Pic, now: f64) -> Option<f64> {
        let screen = self.screen;
        let f = self.all.get_mut(&pic)?;
        match &mut f.at {
            At::There { since, seen, .. } => {
                *seen = now;
                Some(*since)
            }
            At::Rest => {
                f.at = At::Asked;
                self.awaited += 1;
                self.reader.ask(Job { pic, file: f.bytes.clone(), screen });
                None
            }
            At::Asked | At::Broken => None,
        }
    }

    /// These are on the screen now.
    pub fn seen(&mut self, pics: impl Iterator<Item = Pic>) {
        self.seen.clear();
        self.seen.extend(pics.filter(|p| self.all.contains_key(p)));
        self.seen.sort();
        self.seen.dedup();
    }

    pub fn tiny(&self, pic: Pic) -> Option<Pic> {
        self.all.get(&pic)?.tiny
    }

    /// It was read elsewhere, before there was an interface.
    pub fn give(&mut self, pic: Pic, large: Large) {
        if let Some(f) = self.all.get_mut(&pic) {
            f.at = At::There { since: f64::NEG_INFINITY, seen: 0.0, bytes: large.bytes() };
            self.change(Change::Set(pic, large));
        }
    }

    /// Being read now.
    pub fn busy(&self) -> bool {
        self.awaited > 0
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// Take what has been read, and give back what nobody has looked at for the
    /// longest time while all is more than `most` bytes. Whether anything is
    /// new or gone.
    pub fn pass(&mut self, now: f64, most: usize) -> bool {
        let mut new = false;
        while let Some((pic, large)) = self.reader.lines.as_ref().and_then(|l| l.1.try_recv().ok()) {
            self.awaited = self.awaited.saturating_sub(1);
            let Some(f) = self.all.get_mut(&pic) else { continue };
            match large {
                Ok(large) => {
                    // (it may only be another size of what is there)
                    let since = if let At::There { since, .. } = f.at { since } else { now };
                    f.at = At::There { since, seen: now, bytes: large.bytes() };
                    self.change(Change::Set(pic, large));
                }
                Err(e) => {
                    eprintln!("a picture of the menu cannot be read: {e}");
                    f.at = At::Broken;
                }
            }
            new = true;
        }
        for pic in &self.seen {
            if let Some(File { at: At::There { seen, .. }, .. }) = self.all.get_mut(pic) {
                *seen = now;
            }
        }
        let there = |f: &File| if let At::There { seen, bytes, .. } = f.at { Some((seen, bytes)) } else { None };
        let mut all: usize = self.all.values().filter_map(there).map(|t| t.1).sum();
        while all > most {
            let old = self.all.iter().filter_map(|(p, f)| Some((there(f)?, *p))).filter(|((seen, _), _)| now - seen > 1.0);
            let Some(((_, bytes), pic)) = old.min_by(|a, b| a.0.0.total_cmp(&b.0.0)) else { break };
            if let Some(f) = self.all.get_mut(&pic) {
                f.at = At::Rest;
            }
            self.change(Change::Remove(pic));
            all -= bytes;
            new = true;
        }
        new
    }

    /// For the renderer.
    pub fn take(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.changes)
    }

    /// Bytes on the card.
    pub fn bytes(&self) -> usize {
        self.all.values().map(|f| if let At::There { bytes, .. } = f.at { bytes } else { 0 }).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file with one colour.
    fn webp(w: u32, h: u32, p: [u8; 4]) -> Bytes {
        let mut out = Vec::new();
        image_webp::WebPEncoder::new(&mut out).encode(&p.repeat((w * h) as usize), w, h, image_webp::ColorType::Rgba8).unwrap();
        out.into()
    }

    fn wait(f: &mut Files, now: f64) {
        while f.busy() {
            f.pass(now, KEPT);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    #[test]
    fn a_picture_comes_when_it_is_seen_and_goes_when_not() {
        let mut f = Files { screen: (2000, 1000), ..Files::default() };
        let big = || webp(2048, 1024, [200, 100, 50, 255]);
        let all = [("a", big()), ("b", big()), ("c", big()), ("d", big()), ("e", big()), ("f", big()), ("a.tiny", webp(8, 4, [1, 2, 3, 128]))];
        let tiny = f.put(all.into_iter().map(|(n, b)| (n.to_string(), b)).collect());
        assert_eq!((tiny.len(), tiny[0].1.w, &tiny[0].1.rgba[..4]), (1, 8, &[1, 2, 3, 128][..]));
        let pic = |n: &str| Pic::from(n);
        assert_eq!((f.size(pic("a")), f.tiny(pic("a")), f.tiny(pic("b"))), (Some((2048.0, 1024.0)), Some(pic("a.tiny")), None));
        assert!(!f.has(pic("a.tiny")) && !f.busy());
        for (n, name) in ["a", "b", "c", "d", "e", "f"].into_iter().enumerate() {
            let now = n as f64 * 10.0;
            assert_eq!(f.see(pic(name), now), None);
            assert_eq!(f.see(pic(name), now), None);
            wait(&mut f, now);
            assert_eq!(f.see(pic(name), now), Some(now));
        }
        f.pass(60.0, KEPT);
        let changes = f.take();
        // more than there is room for: the oldest went, and nobody has taken anything until now:
        // what waits is no more than that either
        let set: usize = changes.iter().map(|c| if let Change::Set(_, l) = c { l.bytes() } else { 0 }).sum();
        assert!(set > KEPT / 2 && set <= KEPT, "{set}");
        assert!(changes.contains(&Change::Remove(pic("a"))) && !changes.contains(&Change::Remove(pic("f"))));
        assert!(f.bytes() <= KEPT);
        assert_eq!(f.see(pic("a"), 61.0), None);
        // another skin
        f.put(Vec::new());
        assert!(f.take().contains(&Change::Remove(pic("f"))));
        assert_eq!((f.see(pic("f"), 62.0), f.bytes(), f.busy()), (None, 0, false));
    }

    #[test]
    fn not_larger_than_the_screen() {
        assert_eq!(read(&webp(300, 200, [255, 0, 0, 255]), (151, 90)).unwrap().w, 300);
        let l = read(&webp(300, 200, [255, 0, 0, 255]), (150, 90)).unwrap();
        assert_eq!((l.w, l.h, l.levels.len()), (150, 100, 8));
        assert_eq!(l.levels[0][..4], [255, 0, 0, 255]);
        assert_eq!(l.levels.last().map(Vec::len), Some(4));
        assert!(read(b"RIFF nothing", (9, 9)).is_err());
        assert_eq!(size(b""), None);
    }
}
