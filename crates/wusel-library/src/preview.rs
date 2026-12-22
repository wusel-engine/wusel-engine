// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures for the list, drawn one after the other in the background.

use crate::entry::{self, Entry, Index, Pin};
use crate::error::{Error, Result};
use crate::facts::hex;
use crate::http::{Client, Request};
use crate::index::MAX_PICTURE;
use crate::sketch::Sketch;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wusel_catalog::Picture;

#[derive(Debug, Clone)]
pub enum Preview {
    Ready(Arc<Picture>),
    /// Ask again after [`crate::Library::poll`] said that something changed.
    Drawing,
    /// There is none.
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    pub id: String,
    /// 0: the preview; from 1: `Entry::pictures`.
    pub number: usize,
    pub width: u32,
    pub height: u32,
}

/// Where a picture can come from.
pub(crate) enum From {
    File(PathBuf),
    Sketch(String),
    /// Address, names it may come from, size and hash.
    Web(String, Vec<String>, Pin),
}

/// So many are kept, and so many wishes are remembered: whoever scrolls
/// through the list wants to see the last ones.
const KEPT: usize = 400;
const WISHES: usize = 48;

#[derive(Default)]
pub(crate) struct Pictures {
    ready: HashMap<Key, (u64, Option<Arc<Picture>>)>,
    wishes: Vec<Key>,
    clock: u64,
    pub drawing: bool,
}

impl Pictures {
    pub fn get(&mut self, key: &Key) -> Option<Preview> {
        self.clock += 1;
        let (used, picture) = self.ready.get_mut(key)?;
        *used = self.clock;
        Some(picture.as_ref().map_or(Preview::Missing, |p| Preview::Ready(p.clone())))
    }

    pub fn wish(&mut self, key: Key) {
        self.wishes.retain(|k| *k != key);
        if self.wishes.len() >= WISHES {
            self.wishes.remove(0);
        }
        self.wishes.push(key);
    }

    pub fn next(&mut self) -> Option<Key> {
        self.wishes.pop()
    }

    pub fn put(&mut self, key: Key, picture: Option<Arc<Picture>>) {
        if self.ready.len() >= KEPT {
            let mut used: Vec<u64> = self.ready.values().map(|v| v.0).collect();
            used.sort_unstable();
            let limit = used[used.len() / 4];
            self.ready.retain(|_, v| v.0 > limit);
        }
        self.clock += 1;
        self.ready.insert(key, (self.clock, picture));
    }

    /// After installing or removing, and with a new list.
    pub fn forget(&mut self, id: Option<&str>) {
        self.ready.retain(|k, _| id.is_some_and(|id| k.id != id));
    }
}

/// The best source for an entry without opening anything.
pub(crate) fn source(index: &Index, entry: &Entry, file: Option<PathBuf>, sketch: Option<&String>) -> Option<From> {
    if let Some(f) = file {
        return Some(From::File(f));
    }
    if let Some(s) = sketch {
        return Some(From::Sketch(s.clone()));
    }
    web(index, entry, entry.preview.as_ref()?)
}

/// A picture of the page or the project.
pub(crate) fn web(index: &Index, entry: &Entry, p: &entry::Preview) -> Option<From> {
    if p.from != "url" {
        return None;
    }
    let hosts = index.source(entry)?.hosts.clone();
    Some(From::Web(p.url.clone(), hosts, Pin { bytes: p.bytes, sha256: p.sha256.clone() }))
}

pub(crate) fn draw(from: From, key: &Key, client: &Client, cache: &Path) -> Result<Picture> {
    match from {
        From::File(path) => {
            // a reader with a bug costs the picture, not the game
            let drawn = std::panic::catch_unwind(|| wusel_catalog::preview(&path, key.width, key.height));
            drawn.unwrap_or_else(|_| Err("the reader failed".into())).map_err(Error::NotAMap)
        }
        From::Sketch(text) => {
            let sketch = Sketch::from_text(&text).ok_or(Error::BrokenList("sketch".into()))?;
            Ok(sketch.picture(key.width, key.height))
        }
        From::Web(url, hosts, pin) => {
            let right = |data: &[u8]| hex(&Sha256::digest(data)).eq_ignore_ascii_case(&pin.sha256);
            let path = cache.join(format!("{}.png", pin.sha256.to_lowercase()));
            let mut data = std::fs::read(&path).unwrap_or_default();
            if !right(&data) {
                let request = Request { url: &url, hosts: &hosts, ..Request::default() };
                data = client.small(request, pin.bytes.min(MAX_PICTURE))?.ok_or(Error::Gone)?.0;
                if !right(&data) {
                    return Err(Error::Changed);
                }
                crate::update::replace(&path, &data)?;
            }
            decode(&data, key.width, key.height).ok_or(Error::NotAMap("not a picture".into()))
        }
    }
}

const MAX_SIDE: u32 = 4096;

/// A PNG scaled to fit into the given size, in the middle of it.
fn decode(data: &[u8], width: u32, height: u32) -> Option<Picture> {
    let mut decoder = png::Decoder::new(data);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let (w, h) = (reader.info().width, reader.info().height);
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return None;
    }
    let mut raw = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut raw).ok()?;
    let step = info.color_type.samples();
    let rgba_of = |p: &[u8]| match step {
        1 => [p[0], p[0], p[0], 255],
        2 => [p[0], p[0], p[0], p[1]],
        3 => [p[0], p[1], p[2], 255],
        _ => [p[0], p[1], p[2], p[3]],
    };
    let (width, height) = (width.clamp(1, MAX_SIDE), height.clamp(1, MAX_SIDE));
    let scale = (width as f32 / w as f32).min(height as f32 / h as f32);
    let (new_w, new_h) = (((w as f32 * scale) as u32).clamp(1, width), ((h as f32 * scale) as u32).clamp(1, height));
    let (left, top) = ((width - new_w) / 2, (height - new_h) / 2);
    let mut rgba = vec![0; (width * height * 4) as usize];
    for y in 0..new_h {
        for x in 0..new_w {
            // the mean of what a new pixel covers
            let (x0, y0) = (x * w / new_w, y * h / new_h);
            let (x1, y1) = (((x + 1) * w / new_w).max(x0 + 1), ((y + 1) * h / new_h).max(y0 + 1));
            let (mut sum, mut alpha) = ([0u64; 3], 0u64);
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let c = rgba_of(raw.get(sy as usize * info.line_size + sx as usize * step..)?.get(..step)?);
                    (0..3).for_each(|i| sum[i] += c[i] as u64 * c[3] as u64);
                    alpha += c[3] as u64;
                }
            }
            let at = (((y + top) * width + x + left) * 4) as usize;
            let part = |i: usize| (sum[i] / alpha.max(1)) as u8;
            let count = (x1 - x0) as u64 * (y1 - y0) as u64;
            rgba[at..at + 4].copy_from_slice(&[part(0), part(1), part(2), (alpha / count) as u8]);
        }
    }
    Some(Picture { width, height, rgba, starts: Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32, colour: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(colour);
        e.write_header().unwrap().write_image_data(data).unwrap();
        out
    }

    #[test]
    fn pictures_of_all_kinds() {
        let grey = decode(&png(2, 1, png::ColorType::Grayscale, &[0, 200]), 4, 4).unwrap();
        assert_eq!((grey.width, grey.height, grey.rgba.len()), (4, 4, 64));
        assert_eq!(&grey.rgba[..4], &[0, 0, 0, 0], "above the picture");
        assert_eq!(&grey.rgba[(4 + 3) * 4..(4 + 4) * 4], &[200, 200, 200, 255]);
        let small = decode(&png(2, 2, png::ColorType::Rgba, &[255, 0, 0, 255, 0, 0, 0, 0, 255, 0, 0, 255, 0, 0, 0, 0]), 1, 1);
        assert_eq!(small.unwrap().rgba, [255, 0, 0, 127]);
        assert!(decode(b"no picture", 4, 4).is_none());
        let whole = png(2, 1, png::ColorType::Rgb, &[1; 6]);
        assert!(decode(&whole[..whole.len() - 20], 4, 4).is_none());
    }

    #[test]
    fn the_last_wishes_count() {
        let key = |n: usize| Key { id: n.to_string(), number: 0, width: 1, height: 1 };
        let mut p = Pictures::default();
        (0..100).for_each(|n| p.wish(key(n)));
        assert_eq!(p.next(), Some(key(99)));
        assert_eq!(p.wishes.len(), WISHES - 1);
        (0..KEPT + 50).for_each(|n| p.put(key(n), None));
        assert!(p.ready.len() <= KEPT);
        assert!(matches!(p.get(&key(KEPT + 49)), Some(Preview::Missing)));
        p.forget(None);
        assert!(p.get(&key(KEPT + 49)).is_none());
    }
}
