//! The larger pictures a skin draws itself. All of them together are more than a
//! phone can spare, and a page shows only some: they wait here, packed, and are
//! on the card while somebody sees them.

use crate::{art::on_the_card, draw::Pic, files::Large, pixels};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicUsize, Ordering},
};
use wusel_input::draw::Image;

/// Not wider and higher than this: the renderer puts it into one large picture
/// together with the letters.
pub const SMALL: u32 = 160;

/// Those that nobody sees stay on the card while all are not more than this.
const KEPT: usize = 48 << 20;
const KEPT_PHONE: usize = 24 << 20;

#[derive(Default)]
pub struct Packed(HashMap<Pic, One>);

struct One {
    /// Every size of it, made ready for the card. None if only its size is known
    /// (in tests).
    levels: Vec<Vec<u8>>,
    w: u32,
    h: u32,
    /// It is on the card, and when it was last seen.
    seen: Option<f64>,
}

impl One {
    fn new(i: &Image) -> One {
        let (w, h) = (i.w, i.h);
        let mut levels = Vec::new();
        if i.rgba.len() >= (w * h * 4) as usize && w * h > 0 {
            let l = pixels::levels(w, h, &i.rgba[..(w * h * 4) as usize], |_, _| false);
            for (n, pixels) in l.levels.iter().enumerate() {
                levels.push(qoi::encode_to_vec(pixels, (w >> n).max(1), (h >> n).max(1)).expect("a size that fits its pixels"));
            }
        }
        One { levels, w, h, seen: None }
    }

    fn unpacked(&self) -> Option<Large> {
        let levels: Result<Vec<_>, _> = self.levels.iter().map(|l| qoi::decode_to_vec(l).map(|l| l.1)).collect();
        Some(Large { w: self.w, h: self.h, levels: levels.ok().filter(|l| !l.is_empty())? })
    }

    fn on_the_card(&self) -> usize {
        on_the_card(self.w as f32, self.h as f32)
    }
}

impl Packed {
    /// Those of a new skin, instead of all others. The answer: which are on the
    /// card and not wanted any more.
    pub fn put(&mut self, pictures: Vec<(Pic, Image)>) -> Vec<Pic> {
        let old = std::mem::take(&mut self.0);
        // a look has up to a hundred megabytes of them, and somebody waits
        let next = AtomicUsize::new(0);
        let some = || {
            let mut out = Vec::new();
            while let Some((pic, i)) = pictures.get(next.fetch_add(1, Ordering::Relaxed)) {
                out.push((*pic, One::new(i)));
            }
            out
        };
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4)).min(pictures.len());
        std::thread::scope(|s| {
            let others: Vec<_> = (1..threads).map(|_| s.spawn(some)).collect();
            self.0.extend(some());
            for t in others {
                self.0.extend(t.join().expect("packing a picture"));
            }
        });
        old.into_iter().filter(|o| o.1.seen.is_some() && !o.1.levels.is_empty()).map(|o| o.0).collect()
    }

    pub fn has(&self, pic: Pic) -> bool {
        self.0.contains_key(&pic)
    }

    /// The application has another picture of this name.
    pub fn forget(&mut self, pic: Pic) {
        self.0.remove(&pic);
    }

    /// These are to be seen now. The answer: those that were not on the card.
    pub fn show<'a>(&mut self, pics: impl Iterator<Item = &'a Pic>, now: f64) -> Vec<(Pic, Large)> {
        let mut new = Vec::new();
        for pic in pics {
            let Some(one) = self.0.get_mut(pic) else { continue };
            if one.seen.replace(now).is_none() {
                new.extend(one.unpacked().map(|l| (*pic, l)));
            }
        }
        new
    }

    /// Which leave the card because nobody has looked at them for the longest time
    /// and there are too many. `shown`: what is to be seen now.
    pub fn tidy<'a>(&mut self, shown: impl Iterator<Item = &'a Pic>, now: f64, phone: bool) -> Vec<Pic> {
        for pic in shown {
            if let Some(seen) = self.0.get_mut(pic).and_then(|o| o.seen.as_mut()) {
                *seen = now;
            }
        }
        let most = if phone { KEPT_PHONE } else { KEPT };
        let mut all = self.bytes().0;
        let mut gone = Vec::new();
        while all > most {
            let old = self.0.iter_mut().filter_map(|(p, o)| Some((o.seen.filter(|s| now - s > 1.0)?, *p, o)));
            let Some((_, pic, one)) = old.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))) else { break };
            one.seen = None;
            all -= one.on_the_card();
            if !one.levels.is_empty() {
                gone.push(pic);
            }
        }
        gone
    }

    /// On the card, and packed.
    pub fn bytes(&self) -> (usize, usize) {
        self.0.values().fold((0, 0), |sum, o| {
            let there = if o.seen.is_some() { o.on_the_card() } else { 0 };
            (sum.0 + there, sum.1 + o.levels.iter().map(Vec::len).sum::<usize>())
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
    fn they_come_and_go() {
        let pic = |n: usize| crate::node::id("p").at(n);
        let mut p = Packed::default();
        assert!(p.put((0..9).map(|n| (pic(n), picture(1000, 1000, n as u8))).collect()).is_empty());
        let (there, packed) = p.bytes();
        assert_eq!(there, 0);
        assert!(packed > 0 && packed < 9 * on_the_card(1000.0, 1000.0) / 4, "{packed}");
        // just as it was, with all smaller versions
        let new = p.show([pic(0), pic(20)].iter(), 0.0);
        assert_eq!(new.len(), 1);
        assert_eq!(new[0].1, pixels::levels(1000, 1000, &picture(1000, 1000, 0).rgba, |_, _| false));
        assert!(p.show([pic(0)].iter(), 0.5).is_empty());
        // a walk through all
        let mut gone = Vec::new();
        for n in 1..9 {
            let now = n as f64 * 2.0;
            gone.extend(p.tidy([pic(n - 1)].iter(), now, true));
            assert_eq!(p.show([pic(n)].iter(), now).len(), 1, "{n}");
        }
        assert_eq!(gone[..3], [pic(0), pic(1), pic(2)]);
        assert!(p.bytes().0 <= KEPT_PHONE + on_the_card(1000.0, 1000.0));
        assert_eq!(p.show([pic(0)].iter(), 20.0).len(), 1);
        // another skin, one of whose pictures has only a size
        let mut old = p.put(vec![(pic(3), Image { w: 300, h: 300, rgba: Vec::new() })]);
        old.sort();
        assert!(old.contains(&pic(0)) && !old.contains(&pic(3)), "{old:?}");
        assert!(p.show([pic(3)].iter(), 21.0).is_empty());
        assert_eq!(p.bytes(), (on_the_card(300.0, 300.0), 0));
    }
}
