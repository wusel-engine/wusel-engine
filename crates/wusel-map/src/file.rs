// SPDX-License-Identifier: GPL-3.0-or-later

//! The editor's own map files (`.wuselmap`).
//!
//! ```text
//! "WUSELMAP", format number (u32), then sections:
//!   name (4 letters), version (u16), flags (u16: 1 = needed to read the map,
//!   2 = packed with zlib), length unpacked (u32), length in the file (u32),
//!   CRC-32 of the bytes in the file (u32), the bytes
//! ... up to the section "END "
//! ```
//!
//! All numbers are little-endian. The first section, `HEAD`, and the picture
//! after it are enough for a list of maps ([`peek`]). A section nobody knows
//! is kept and written back, unless its flag says that the map cannot be read
//! without it.
//!
//! Every released version of these files stays readable: a section that gets
//! new contents gets a new version number, and the reader of the old one
//! stays.

use crate::doc::*;
use crate::picture::{self, Layout, Picture};
use crate::{Error, Result};
use std::io::{Read, Write};
use std::path::Path;

/// Extension of the files, without the dot.
pub const EXTENSION: &str = "wuselmap";
pub const MAGIC: &[u8; 8] = b"WUSELMAP";
const FORMAT: u32 = 1;
/// Larger files are refused.
pub const MAX_FILE: u64 = 256 << 20;
/// Largest section besides the layers.
const MAX_SECTION: usize = 64 << 20;
const MAX_SECTIONS: usize = 1000;
/// Longest side of the preview.
const PREVIEW: usize = 256;
const NEEDED: u16 = 1;
const PACKED: u16 = 2;

/// A section this version does not know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub name: [u8; 4],
    pub version: u16,
    pub flags: u16,
    /// Unpacked.
    pub data: Vec<u8>,
}

/// Names of the layers' sections, by [`Layer`].
const LAYERS: [&[u8; 4]; Layer::COUNT] = [
    b"HGHT", b"GRND", b"GRN2", b"OBJE", b"RESO", b"OWNR", b"BLCK", b"LGHT", b"DARK", b"ANIM", b"HARB",
    b"SITE", b"AREA", b"ROAD", b"MARK", b"UNK1", b"UNK2", b"UNK3",
];

/// What a list of maps shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    pub ground: Game,
    pub width: u16,
    pub height: u16,
    /// The edges meet.
    pub wraps: bool,
    pub players: u8,
    /// Players with a start position.
    pub starts: u8,
    /// Games whose files are needed to play the map.
    pub games: Vec<Game>,
    pub title: String,
    pub author: String,
    pub preview: Option<Picture>,
}

/// Packs the map as it is written to a file.
pub fn write(doc: &Document) -> Vec<u8> {
    encode(doc, 3, true)
}

/// The same for keeping in memory: faster, without a preview.
pub(crate) fn pack(doc: &Document) -> Vec<u8> {
    encode(doc, 1, false)
}

pub(crate) fn unpack(data: &[u8]) -> Result<Document> {
    read(data)
}

/// Writes the file under another name first, so that the old one survives if
/// anything goes wrong.
pub fn save(doc: &Document, path: &Path) -> Result<()> {
    save_bytes(&write(doc), path)
}

/// See [`save`]; for exports.
pub fn save_bytes(data: &[u8], path: &Path) -> Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".part");
    let part = path.with_file_name(name);
    let written = std::fs::File::create(&part).and_then(|mut f| {
        f.write_all(data)?;
        f.sync_all()
    });
    if let Err(e) = written.and_then(|()| std::fs::rename(&part, path)) {
        let _ = std::fs::remove_file(&part);
        return Err(e.into());
    }
    Ok(())
}

pub fn load(path: &Path) -> Result<Document> {
    read(&read_limited(path)?)
}

/// Reads a file unless it is too large to be a map.
pub(crate) fn read_limited(path: &Path) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    std::fs::File::open(path)?.take(MAX_FILE + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MAX_FILE {
        return Err(Error::Invalid("the file is too large for a map".into()));
    }
    Ok(data)
}

/// Title, size, preview and so on without reading the rest.
pub fn peek(data: &[u8]) -> Result<Head> {
    let mut r = Bytes(data);
    start(&mut r)?;
    let (section, stored) = next_section(&mut r)?;
    if &section.name != b"HEAD" {
        return bad("a map file without a head");
    }
    let mut head = read_head(&open(&section, stored, MAX_SECTION)?)?.0;
    if let Ok((section, stored)) = next_section(&mut r) {
        if &section.name == b"PICT" {
            head.preview = read_picture(&open(&section, stored, 1 << 20)?).ok();
        }
    }
    Ok(head)
}

/// [`peek`] for a file; reads only its beginning.
pub fn peek_file(path: &Path) -> Result<Head> {
    let mut data = Vec::new();
    std::fs::File::open(path)?.take(1 << 20).read_to_end(&mut data)?;
    peek(&data)
}

fn bad<T>(what: &str) -> Result<T> {
    Err(Error::Invalid(what.to_owned()))
}

/// Reads numbers and texts one after the other.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if n > self.0.len() {
            return bad("the map file ends too early");
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }

    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.array()?))
    }

    fn data(&mut self) -> Result<Vec<u8>> {
        let n = self.u32()? as usize;
        Ok(self.take(n)?.to_vec())
    }

    fn text(&mut self) -> Result<String> {
        String::from_utf8(self.data()?).or_else(|_| bad("a text is not UTF-8"))
    }

    /// A list whose entries take at least `least` bytes each.
    fn list<T>(&mut self, least: usize, mut f: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        let n = self.u32()? as usize;
        if n > self.0.len() / least.max(1) {
            return bad("the map file ends too early");
        }
        (0..n).map(|_| f(self)).collect()
    }

    fn game(&mut self) -> Result<Game> {
        match Game::ALL.get(self.u8()? as usize) {
            Some(&g) => Ok(g),
            None => bad("the map needs a game this version does not know"),
        }
    }

    fn point(&mut self) -> Result<Option<(u16, u16)>> {
        Ok(match self.u8()? {
            0 => None,
            _ => Some((self.u16()?, self.u16()?)),
        })
    }

    fn end(&self) -> Result<()> {
        if self.0.is_empty() { Ok(()) } else { bad("a section of the map file is too long") }
    }
}

/// Collects numbers and texts.
#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }

    fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes());
    }

    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }

    fn data(&mut self, d: &[u8]) {
        self.u32(d.len() as u32);
        self.0.extend(d);
    }

    fn text(&mut self, t: &str) {
        self.data(t.as_bytes());
    }

    fn list<T>(&mut self, items: &[T], mut f: impl FnMut(&mut Self, &T)) {
        self.u32(items.len() as u32);
        for i in items {
            f(self, i);
        }
    }

    fn point(&mut self, p: Option<(u16, u16)>) {
        self.u8(p.is_some() as u8);
        if let Some((x, y)) = p {
            self.u16(x);
            self.u16(y);
        }
    }
}

struct Writer {
    out: Vec<u8>,
    level: flate2::Compression,
}

impl Writer {
    fn section(&mut self, name: &[u8; 4], version: u16, flags: u16, data: &[u8]) {
        let mut stored = Vec::new();
        let mut flags = flags & !PACKED;
        if data.len() > 64 {
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), self.level);
            // writing to memory cannot fail
            if z.write_all(data).is_ok() {
                stored = z.finish().unwrap_or_default();
            }
        }
        if stored.is_empty() || stored.len() >= data.len() {
            stored = data.to_vec();
        } else {
            flags |= PACKED;
        }
        self.out.extend(name);
        self.out.extend(version.to_le_bytes());
        self.out.extend(flags.to_le_bytes());
        self.out.extend((data.len() as u32).to_le_bytes());
        self.out.extend((stored.len() as u32).to_le_bytes());
        self.out.extend(crc32fast::hash(&stored).to_le_bytes());
        self.out.extend(stored);
    }
}

fn encode(doc: &Document, level: u32, preview: bool) -> Vec<u8> {
    let mut w = Writer { out: MAGIC.to_vec(), level: flate2::Compression::new(level) };
    w.out.extend(FORMAT.to_le_bytes());
    w.section(b"HEAD", 1, NEEDED, &head_bytes(doc));
    if preview {
        let p = picture::render(doc, PREVIEW, Layout::Square);
        let mut o = Out::default();
        o.u16(p.width as u16);
        o.u16(p.height as u16);
        o.0.extend(&p.rgb);
        w.section(b"PICT", 1, 0, &o.0);
    }
    let mut o = Out::default();
    o.list(&doc.names.0[1..], |o, n| o.text(n));
    w.section(b"NAME", 1, NEEDED, &o.0);
    if !doc.terrains.is_empty() {
        let mut o = Out::default();
        o.list(&doc.terrains, |o, n| o.text(n));
        w.section(b"TERR", 1, NEEDED, &o.0);
    }
    for (name, layer) in LAYERS.iter().zip(&doc.layers) {
        if layer.iter().any(|&v| v != 0) {
            w.section(name, 1, NEEDED, &layer_bytes(layer));
        }
    }
    if !doc.things.is_empty() {
        w.section(b"THNG", 1, NEEDED, &thing_bytes(&doc.things));
    }
    w.section(b"PLAY", 1, NEEDED, &player_bytes(&doc.info));
    if !doc.info.texts.is_empty() {
        let mut o = Out::default();
        o.list(&doc.info.texts, |o, t| {
            o.u8(t.kind as u8);
            o.text(&t.language);
            o.text(&t.text);
        });
        w.section(b"TEXT", 1, NEEDED, &o.0);
    }
    if let Some(s) = &doc.info.script {
        let mut o = Out::default();
        o.u8(s.game as u8);
        o.text(&s.language);
        o.text(&s.source);
        w.section(b"SCRP", 1, NEEDED, &o.0);
    }
    if !doc.info.places.is_empty() {
        let mut o = Out::default();
        o.list(&doc.info.places, |o, p| {
            o.text(&p.name);
            for v in [p.x, p.y, p.radius] {
                o.u16(v);
            }
        });
        w.section(b"PLCE", 1, NEEDED, &o.0);
    }
    if doc.original != Original::default() {
        w.section(b"ORIG", 1, NEEDED, &original_bytes(&doc.original));
    }
    for s in &doc.unknown {
        w.section(&s.name, s.version, s.flags, &s.data);
    }
    w.section(b"END ", 1, NEEDED, &[]);
    w.out
}

fn head_bytes(doc: &Document) -> Vec<u8> {
    let mut o = Out::default();
    o.u8(doc.ground as u8);
    o.u8(doc.landscape);
    o.u16(doc.w);
    o.u16(doc.h);
    o.u8(doc.grid().wraps as u8);
    o.u8(doc.info.players.len() as u8);
    o.u8(doc.info.players.iter().filter(|p| p.start.is_some()).count() as u8);
    o.list(&doc.games_needed(), |o, g| o.u8(*g as u8));
    o.text(&doc.info.title);
    o.text(&doc.info.author);
    o.0
}

fn read_head(data: &[u8]) -> Result<(Head, u8)> {
    let r = &mut Bytes(data);
    let ground = r.game()?;
    let landscape = r.u8()?;
    let head = Head {
        ground,
        width: r.u16()?,
        height: r.u16()?,
        wraps: r.u8()? != 0,
        players: r.u8()?,
        starts: r.u8()?,
        games: r.list(1, Bytes::game)?,
        title: r.text()?,
        author: r.text()?,
        preview: None,
    };
    r.end()?;
    Ok((head, landscape))
}

fn read_picture(data: &[u8]) -> Result<Picture> {
    let r = &mut Bytes(data);
    let (width, height) = (r.u16()? as usize, r.u16()? as usize);
    let rgb = r.take(width * height * 3)?.to_vec();
    r.end()?;
    Ok(Picture { width, height, rgb })
}

/// The low bytes of all points and, if there are any, the high bytes.
fn layer_bytes(layer: &[u16]) -> Vec<u8> {
    let wide = layer.iter().any(|&v| v > 0xFF);
    let mut out = Vec::with_capacity(1 + layer.len() * (1 + wide as usize));
    out.push(1 + wide as u8);
    out.extend(layer.iter().map(|&v| v as u8));
    if wide {
        out.extend(layer.iter().map(|&v| (v >> 8) as u8));
    }
    out
}

fn read_layer(data: &[u8], cells: usize) -> Result<Vec<u16>> {
    let r = &mut Bytes(data);
    let wide = match r.u8()? {
        1 => false,
        2 => true,
        _ => return bad("a layer of an unknown kind"),
    };
    let mut out: Vec<u16> = r.take(cells)?.iter().map(|&v| v as u16).collect();
    if wide {
        for (v, &high) in out.iter_mut().zip(r.take(cells)?) {
            *v |= (high as u16) << 8;
        }
    }
    r.end()?;
    Ok(out)
}

fn thing_bytes(things: &[Thing]) -> Vec<u8> {
    let mut o = Out::default();
    o.list(things, |o, t| {
        o.u8(t.kind as u8);
        for v in [t.name, t.x, t.y] {
            o.u16(v);
        }
        o.u8(t.owner);
        o.u8(t.amount);
        o.u16(t.marks);
        o.list(&t.garrison, |o, &(name, n)| {
            o.u16(name);
            o.u8(n);
        });
    });
    o.0
}

fn read_things(data: &[u8]) -> Result<Vec<Thing>> {
    let r = &mut Bytes(data);
    let things = r.list(15, |r| {
        let kind = r.u8()?;
        let Some(&kind) = ThingKind::ALL.get(kind as usize) else {
            return bad("a thing of an unknown kind");
        };
        Ok(Thing {
            kind,
            name: r.u16()?,
            x: r.u16()?,
            y: r.u16()?,
            owner: r.u8()?,
            amount: r.u8()?,
            marks: r.u16()?,
            garrison: r.list(3, |r| Ok((r.u16()?, r.u8()?)))?,
        })
    })?;
    if things.len() > MAX_THINGS {
        return Err(Error::TooMany("things on the map"));
    }
    r.end()?;
    Ok(things)
}

fn player_bytes(info: &Info) -> Vec<u8> {
    let mut o = Out::default();
    o.list(&info.players, |o, p| {
        o.point(p.start);
        o.text(&p.tribe);
        o.text(&p.name);
        o.u8(p.face);
    });
    o.list(&info.setups, |o, s| {
        o.text(&s.name);
        o.list(&s.places, |o, &(team, slot)| {
            o.u8(team);
            o.u8(slot);
        });
    });
    o.u8(info.mode as u8);
    o.u8(info.start_goods as u8);
    o.u32(info.flags);
    o.0
}

fn read_players(data: &[u8], info: &mut Info) -> Result<()> {
    let r = &mut Bytes(data);
    info.players = r.list(10, |r| {
        Ok(Player { start: r.point()?, tribe: r.text()?, name: r.text()?, face: r.u8()? })
    })?;
    info.setups = r.list(8, |r| {
        Ok(Setup { name: r.text()?, places: r.list(2, |r| Ok((r.u8()?, r.u8()?)))? })
    })?;
    info.mode = match r.u8()? {
        0 => Mode::Conflict,
        1 => Mode::Mission,
        2 => Mode::Cooperation,
        _ => return bad("an unknown kind of match"),
    };
    info.start_goods = match r.u8()? {
        0 => StartGoods::Default,
        1 => StartGoods::Few,
        2 => StartGoods::Medium,
        3 => StartGoods::Many,
        _ => return bad("unknown start goods"),
    };
    info.flags = r.u32()?;
    r.end()
}

fn original_bytes(original: &Original) -> Vec<u8> {
    let mut o = Out::default();
    o.u32(original.version);
    o.u32(original.ground_sum);
    o.u32(original.looks_sum);
    o.list(&original.areas, |o, &(kind, x, y, n)| {
        o.u8(kind);
        o.u16(x);
        o.u16(y);
        o.u32(n);
    });
    o.list(&original.parts, |o, p| {
        o.u32(p.kind);
        o.u16(p.number);
        o.u32(p.param as u32);
        o.u8(p.data.is_some() as u8);
        if let Some(d) = &p.data {
            o.data(d);
        }
    });
    o.0
}

fn read_original(data: &[u8]) -> Result<Original> {
    let r = &mut Bytes(data);
    let original = Original {
        version: r.u32()?,
        ground_sum: r.u32()?,
        looks_sum: r.u32()?,
        areas: r.list(9, |r| Ok((r.u8()?, r.u16()?, r.u16()?, r.u32()?)))?,
        parts: r.list(11, |r| {
            let (kind, number, param) = (r.u32()?, r.u16()?, r.i32()?);
            let data = if r.u8()? != 0 { Some(r.data()?) } else { None };
            Ok(Part { kind, number, param, data })
        })?,
    };
    r.end()?;
    Ok(original)
}

fn start(r: &mut Bytes) -> Result<()> {
    if r.take(8).ok() != Some(MAGIC) {
        return bad("this is not a map of this program");
    }
    match r.u32()? {
        FORMAT => Ok(()),
        _ => bad("the map was made with a newer version"),
    }
}

/// The next section with its bytes as they are in the file; the first `usize`
/// is the length unpacked.
fn next_section<'a>(r: &mut Bytes<'a>) -> Result<(Section, (usize, &'a [u8]))> {
    let name = r.array()?;
    let (version, flags) = (r.u16()?, r.u16()?);
    let (raw, stored, sum) = (r.u32()? as usize, r.u32()? as usize, r.u32()?);
    let data = r.take(stored)?;
    if crc32fast::hash(data) != sum {
        return bad("the map file is damaged");
    }
    Ok((Section { name, version, flags, data: Vec::new() }, (raw, data)))
}

fn open(section: &Section, (raw, stored): (usize, &[u8]), limit: usize) -> Result<Vec<u8>> {
    if raw > limit {
        return bad("a section of the map file is too large");
    }
    let data = if section.flags & PACKED != 0 {
        let mut out = Vec::new();
        let unpacked = flate2::read::ZlibDecoder::new(stored).take(raw as u64 + 1).read_to_end(&mut out);
        if unpacked.is_err() {
            return bad("the map file is damaged");
        }
        out
    } else {
        stored.to_vec()
    };
    if data.len() != raw {
        return bad("the map file is damaged");
    }
    Ok(data)
}

pub fn read(data: &[u8]) -> Result<Document> {
    let mut r = Bytes(data);
    start(&mut r)?;
    let (section, stored) = next_section(&mut r)?;
    if &section.name != b"HEAD" || section.version != 1 {
        return bad("the map was made with a newer version");
    }
    let (head, landscape) = read_head(&open(&section, stored, MAX_SECTION)?)?;
    if head.width == 0 || head.height == 0 || head.width > MAX_SIDE || head.height > MAX_SIDE {
        return bad("impossible map size");
    }
    // (a small file of a stranger cannot fill the memory with an endless sea)
    let large = usize::from(head.width) * usize::from(head.height);
    if large > 1 << 24 && data.len() < large / 256 {
        return bad("impossible map size");
    }
    let mut doc = Document::blank(head.ground, landscape, head.width, head.height);
    doc.info.title = head.title;
    doc.info.author = head.author;
    let cells = doc.cells();
    // all sections together, so that a small file cannot fill the memory
    let mut left = 4 * MAX_SECTION + cells * 2 * Layer::COUNT;
    for _ in 0..MAX_SECTIONS {
        let (mut section, stored) = next_section(&mut r)?;
        if &section.name == b"END " {
            doc.validate()?;
            return Ok(doc);
        }
        let layer = LAYERS.iter().position(|n| **n == section.name);
        let limit = if layer.is_some() { 1 + 2 * cells } else { MAX_SECTION };
        let data = open(&section, stored, limit.min(left))?;
        left -= data.len();
        if let (Some(n), 1) = (layer, section.version) {
            doc.set_layer(Layer::ALL[n], read_layer(&data, cells)?);
            continue;
        }
        match (&section.name, section.version) {
            // made anew with every save
            (b"PICT", _) => {}
            (b"NAME", 1) => {
                let mut r = Bytes(&data);
                doc.names.0.truncate(1);
                doc.names.0.extend(r.list(4, Bytes::text)?);
                r.end()?;
                if doc.names.len() > u16::MAX as usize + 1 {
                    return Err(Error::TooMany("names"));
                }
            }
            (b"TERR", 1) => {
                let mut r = Bytes(&data);
                doc.terrains = r.list(4, Bytes::text)?;
                r.end()?;
            }
            (b"THNG", 1) => doc.things = read_things(&data)?,
            (b"PLAY", 1) => read_players(&data, &mut doc.info)?,
            (b"TEXT", 1) => {
                let mut r = Bytes(&data);
                doc.info.texts = r.list(9, |r| {
                    let kind = match r.u8()? {
                        0 => TextKind::Description,
                        1 => TextKind::Tips,
                        _ => return bad("a text of an unknown kind"),
                    };
                    Ok(Text { kind, language: r.text()?, text: r.text()? })
                })?;
                r.end()?;
            }
            (b"SCRP", 1) => {
                let mut r = Bytes(&data);
                doc.info.script =
                    Some(Script { game: r.game()?, language: r.text()?, source: r.text()? });
                r.end()?;
            }
            (b"PLCE", 1) => {
                let mut r = Bytes(&data);
                doc.info.places = r.list(10, |r| {
                    Ok(Place { name: r.text()?, x: r.u16()?, y: r.u16()?, radius: r.u16()? })
                })?;
                r.end()?;
            }
            (b"ORIG", 1) => doc.original = read_original(&data)?,
            _ if section.flags & NEEDED != 0 => {
                return bad("the map was made with a newer version");
            }
            _ => {
                section.data = data;
                section.flags &= !PACKED;
                doc.unknown.push(section);
            }
        }
    }
    bad("too many sections in the map file")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::Random;

    pub(crate) fn sample() -> Document {
        let mut d = Document::new(Game::S4, 0, 40, 40).unwrap();
        let tree = d.names.add("s4:tree01a").unwrap();
        let house = d.names.add("s2:bakery").unwrap();
        let mut random = Random::new(5);
        for i in 0..d.cells() {
            d.put(Layer::Height, i, random.below(200) as u16);
            if random.below(9) == 0 {
                d.put(Layer::Object, i, tree);
            }
            d.put(Layer::Resource, i, Resource::Gems.value(random.below(16) as u8));
        }
        d.things.push(Thing {
            kind: ThingKind::Building,
            name: house,
            x: 5,
            y: 6,
            owner: 1,
            amount: 0,
            garrison: vec![(tree, 3)],
            marks: 7,
        });
        d.info.title = "Größe".into();
        d.info.players[0] = Player { start: Some((3, 4)), tribe: "s3:amazon".into(), ..Player::default() };
        d.info.setups.push(Setup { name: "2 gegen 2".into(), places: vec![(0, 1), (255, 0)] });
        d.info.texts.push(Text { kind: TextKind::Tips, language: "de".into(), text: "Süd".into() });
        d.info.script =
            Some(Script { game: Game::S4, language: "lua3.2".into(), source: "function a() end".into() });
        d.info.places.push(Place { name: "Bucht".into(), x: 1, y: 2, radius: 3 });
        d.original.parts.push(Part { kind: 10, number: 0, param: -1, data: Some(vec![1, 2, 3]) });
        d.original.parts.push(Part { kind: 11, number: 1, param: 0, data: None });
        d.unknown.push(Section { name: *b"NEWS", version: 3, flags: 0, data: vec![9; 200] });
        d
    }

    #[test]
    fn everything_comes_back() {
        let d = sample();
        let file = write(&d);
        let back = read(&file).unwrap();
        assert!(back == d);
        assert_eq!(write(&back), file);
        assert!(read(&pack(&d)).unwrap() == d);
        let head = peek(&file).unwrap();
        assert_eq!((head.title.as_str(), head.players, head.starts), ("Größe", 2, 1));
        assert_eq!(head.games, [Game::S4, Game::S2, Game::S3]);
        assert_eq!(head.preview.unwrap().width, 40);
    }

    #[test]
    fn newer_files() {
        let mut d = sample();
        d.unknown[0].flags = NEEDED;
        assert!(read(&write(&d)).is_err());
        let mut file = write(&sample());
        file[8] = 2;
        assert!(read(&file).is_err());
    }

    /// Damaged files give errors; sections with a right checksum but wrong
    /// contents do too.
    #[test]
    fn damaged_files() {
        let file = write(&sample());
        for n in (0..300).chain((300..file.len()).step_by(97)) {
            assert!(read(&file[..n]).is_err());
        }
        let mut random = Random::new(1);
        for _ in 0..500 {
            let mut f = file.clone();
            for _ in 0..1 + random.below(3) {
                let i = random.below(f.len() as u32) as usize;
                f[i] ^= 1 << random.below(8);
            }
            let _ = read(&f);
            let _ = peek(&f);
        }
        // the same with the checksums put right again
        for _ in 0..500 {
            let mut out = file[..12].to_vec();
            let mut r = Bytes(&file[12..]);
            let which = random.below(20);
            let mut n = 0;
            while let Ok((s, (raw, stored))) = next_section(&mut r) {
                let mut data = open(&s, (raw, stored), usize::MAX).unwrap();
                if n == which && !data.is_empty() {
                    for _ in 0..1 + random.below(3) {
                        let i = random.below(data.len().min(80) as u32) as usize;
                        data[i] = random.next() as u8;
                    }
                    if random.below(4) == 0 {
                        data.truncate(random.below(data.len() as u32) as usize);
                    }
                }
                n += 1;
                let mut w = Writer { out: Vec::new(), level: flate2::Compression::fast() };
                w.section(&s.name, s.version, s.flags, &data);
                out.extend(w.out);
            }
            if let Ok(d) = read(&out) {
                // whatever could be read can be shown and written
                assert!(read(&write(&d)).unwrap() == d);
            }
        }
    }

    #[test]
    fn saves_a_file() {
        let path = std::env::temp_dir().join(format!("wusel-map-test-{}.{EXTENSION}", std::process::id()));
        let d = sample();
        save(&d, &path).unwrap();
        save(&d, &path).unwrap();
        assert!(load(&path).unwrap() == d);
        assert_eq!(peek_file(&path).unwrap().title, "Größe");
        std::fs::remove_file(&path).unwrap();
        assert!(save(&d, Path::new("/nowhere/at/all.wuselmap")).is_err());
    }
}
