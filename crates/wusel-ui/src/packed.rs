//! The larger pictures a skin draws itself. All of them together are more than a
//! phone can spare, and a page shows only some: they wait here, packed, and are
//! on the card while somebody sees them.

use crate::{art::on_the_card, draw::Pic, files::Large, node::id, pixels};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
use wusel_input::draw::Image;

/// Not wider and higher than this: the renderer puts it into one large picture
/// together with the letters.
pub const SMALL: u32 = 160;

/// Those that nobody sees stay on the card while all are not more than this.
const KEPT: usize = 48 << 20;
const KEPT_PHONE: usize = 24 << 20;

pub fn kept(phone: bool) -> usize {
    if phone { KEPT_PHONE } else { KEPT }
}

/// A picture made ready for the card, with all its smaller versions, and packed.
/// Any thread can do that, and it can be kept on the disk (`levels`).
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    w: u32,
    h: u32,
    /// A small one has only itself. None: only its size is known (in tests).
    levels: Arc<[Vec<u8>]>,
}

impl Picture {
    pub fn new(i: &Image) -> Picture {
        let (w, h) = (i.w, i.h);
        let long = w as usize * h as usize * 4;
        let ready = match i.rgba.get(..long) {
            Some(rgba) if long > 0 && w.max(h) <= SMALL => vec![pixels::premultiplied(rgba)],
            Some(rgba) if long > 0 => pixels::levels(w, h, rgba, |_, _| false).levels,
            _ => Vec::new(),
        };
        let pack = |(n, pixels): (usize, Vec<u8>)| qoi::encode_to_vec(pixels, (w >> n).max(1), (h >> n).max(1)).expect("as many pixels as it says");
        Picture { w, h, levels: ready.into_iter().enumerate().map(pack).collect() }
    }

    /// What was kept: `None` if that cannot be.
    pub fn kept(w: u32, h: u32, levels: Vec<Vec<u8>>) -> Option<Picture> {
        let fits = |(n, l): (usize, &Vec<u8>)| qoi::decode_header(l).is_ok_and(|d| (d.width, d.height) == ((w >> n).max(1), (h >> n).max(1)));
        let all = match () {
            _ if w == 0 || h == 0 => 0,
            _ if w.max(h) <= SMALL => 1,
            _ => 32 - w.max(h).leading_zeros() as usize,
        };
        ((levels.len() == all || levels.is_empty()) && levels.iter().enumerate().all(fits)).then(|| Picture { w, h, levels: levels.into() })
    }

    pub fn levels(&self) -> &[Vec<u8>] {
        &self.levels
    }

    pub fn size(&self) -> (u32, u32) {
        (self.w, self.h)
    }

    pub fn is_small(&self) -> bool {
        self.w.max(self.h) <= SMALL
    }

    pub fn unpacked(&self) -> Option<Large> {
        let levels: Result<Vec<_>, _> = self.levels.iter().map(|l| qoi::decode_to_vec(l).map(|l| l.1)).collect();
        Some(Large { w: self.w, h: self.h, levels: levels.ok().filter(|l| !l.is_empty())? })
    }

    fn on_the_card(&self) -> usize {
        on_the_card(self.w as f32, self.h as f32)
    }
}

/// All pictures of a skin, on up to `threads` processors: somebody waits, and
/// there can be a hundred megabytes of them.
pub fn all(pictures: &[(String, Image)], threads: usize) -> Vec<(Pic, Picture)> {
    let next = AtomicUsize::new(0);
    let some = || {
        let mut out = Vec::new();
        while let Some((name, i)) = pictures.get(next.fetch_add(1, Ordering::Relaxed)) {
            out.push((id(name), Picture::new(i)));
        }
        out
    };
    std::thread::scope(|s| {
        let others: Vec<_> = (1..threads.min(pictures.len())).map(|_| s.spawn(some)).collect();
        let mut out = some();
        for t in others {
            out.extend(t.join().expect("packing a picture"));
        }
        out
    })
}

/// The large ones of the skin that is worn.
#[derive(Default)]
pub struct Packed(HashMap<Pic, One>);

struct One {
    picture: Picture,
    /// It is on the card, and when it was last seen.
    seen: Option<f64>,
}

impl Packed {
    pub fn add(&mut self, pic: Pic, picture: Picture) {
        self.0.insert(pic, One { picture, seen: None });
    }

    /// Another skin comes. The answer: which are on the card.
    pub fn clear(&mut self) -> Vec<Pic> {
        self.0.drain().filter(|o| o.1.seen.is_some()).map(|o| o.0).collect()
    }

    pub fn has(&self, pic: Pic) -> bool {
        self.0.contains_key(&pic)
    }

    /// The application has another picture of this name. (If it only says how large
    /// this one is, nothing changes.)
    pub fn forget(&mut self, pic: Pic, (w, h): (f32, f32)) {
        self.0.retain(|p, o| *p != pic || (o.picture.w as f32, o.picture.h as f32) == (w, h));
    }

    /// These are to be seen now. The answer: those that were not on the card.
    pub fn show<'a>(&mut self, pics: impl Iterator<Item = &'a Pic>, now: f64) -> Vec<(Pic, Large)> {
        let mut new = Vec::new();
        for pic in pics {
            let Some(one) = self.0.get_mut(pic) else { continue };
            if one.seen.replace(now).is_none() {
                new.extend(one.picture.unpacked().map(|l| (*pic, l)));
            }
        }
        new
    }

    /// Which leave the card because nobody has looked at them for the longest time
    /// and all are more than `most` bytes. `shown`: what is to be seen now.
    pub fn tidy<'a>(&mut self, shown: impl Iterator<Item = &'a Pic>, now: f64, most: usize) -> Vec<Pic> {
        for pic in shown {
            if let Some(seen) = self.0.get_mut(pic).and_then(|o| o.seen.as_mut()) {
                *seen = now;
            }
        }
        let mut all = self.bytes().0;
        let mut gone = Vec::new();
        while all > most {
            let old = self.0.iter_mut().filter_map(|(p, o)| Some((o.seen.filter(|s| now - s > 1.0)?, *p, o)));
            let Some((_, pic, one)) = old.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))) else { break };
            one.seen = None;
            all -= one.picture.on_the_card();
            if !one.picture.levels.is_empty() {
                gone.push(pic);
            }
        }
        gone
    }

    /// On the card, and packed.
    pub fn bytes(&self) -> (usize, usize) {
        self.0.values().fold((0, 0), |sum, o| {
            let there = if o.seen.is_some() { o.picture.on_the_card() } else { 0 };
            (sum.0 + there, sum.1 + o.picture.levels.iter().map(Vec::len).sum::<usize>())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: u32, h: u32, seed: u8) -> Image {
        let rgba = (0..w * h).flat_map(|i| [seed, (i % w / 7) as u8, (i / w) as u8, if i % 5 == 0 { 90 } else { 255 }]).collect();
        Image { w, h, rgba }
    }

    #[test]
    fn as_it_was() {
        let of = |w, h| Picture::new(&picture(w, h, 7));
        for (w, h, n) in [(400, 3, 9), (SMALL, SMALL, 1), (1000, 700, 10)] {
            let (p, i) = (of(w, h), picture(w, h, 7));
            let l = p.unpacked().unwrap();
            assert_eq!((l.w, l.h, l.levels.len(), p.is_small()), (w, h, n, n == 1));
            assert_eq!(l.levels, pixels::levels(w, h, &i.rgba, |_, _| false).levels[..n]);
            assert_eq!(Picture::kept(w, h, p.levels().to_vec()), Some(p.clone()));
            assert_eq!(Picture::kept(w + 1, h, p.levels().to_vec()), None);
            assert_eq!(Picture::kept(w, h, [p.levels(), p.levels()].concat()), None);
        }
        // nothing to show, and fewer pixels than it says
        for i in [Image { w: 0, h: 5, rgba: Vec::new() }, Image { w: 9, h: 9, rgba: vec![0; 9] }] {
            assert!(Picture::new(&i).levels().is_empty() && Picture::new(&i).unpacked().is_none());
        }
        let many: Vec<_> = (0..20).map(|n| (n.to_string(), picture(30, 30, n))).collect();
        for threads in [1, 3] {
            let mut all = all(&many, threads);
            all.sort_by_key(|a| a.0);
            let mut one: Vec<(Pic, Picture)> = many.iter().map(|(n, i)| (id(n), Picture::new(i))).collect();
            one.sort_by_key(|a| a.0);
            assert_eq!(all, one);
        }
    }

    #[test]
    fn they_come_and_go() {
        let pic = |n: usize| id("p").at(n);
        let mut p = Packed::default();
        for n in 0..9 {
            p.add(pic(n), Picture::new(&picture(1000, 1000, n as u8)));
        }
        let (there, packed) = p.bytes();
        assert_eq!(there, 0);
        assert!(packed > 0 && packed < 9 * on_the_card(1000.0, 1000.0) / 2, "{packed}");
        assert_eq!(p.show([pic(0), pic(20)].iter(), 0.0).len(), 1);
        assert!(p.show([pic(0)].iter(), 0.5).is_empty());
        // a walk through all
        let mut gone = Vec::new();
        for n in 1..9 {
            let now = n as f64 * 2.0;
            gone.extend(p.tidy([pic(n - 1)].iter(), now, kept(true)));
            assert_eq!(p.show([pic(n)].iter(), now).len(), 1, "{n}");
        }
        assert_eq!(gone[..3], [pic(0), pic(1), pic(2)]);
        assert!(p.bytes().0 <= KEPT_PHONE + on_the_card(1000.0, 1000.0));
        assert_eq!(p.show([pic(0)].iter(), 20.0).len(), 1);
        // another skin, one of whose pictures has only a size
        let old = p.clear();
        assert!(old.contains(&pic(0)) && !old.contains(&pic(3)), "{old:?}");
        p.add(pic(3), Picture::new(&Image { w: 300, h: 300, rgba: Vec::new() }));
        assert!(p.show([pic(3)].iter(), 21.0).is_empty());
        assert_eq!(p.bytes(), (on_the_card(300.0, 300.0), 0));
    }
}
