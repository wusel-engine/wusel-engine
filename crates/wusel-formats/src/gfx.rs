//! Sprite archives: `N.gfx` (images) with `N.gil` (image offsets), optional
//! `N.dil`/`N.jil` (direction/job grouping) and palettes (`N.pa6`+`N.pil` or
//! `N.p26`+`N.pi2`). Layouts as documented by Settlers.ts (MIT, Thomas
//! Zeugner).

use crate::{Error, Result, read_file, reader::Reader};
use std::borrow::Cow;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const HEADER: usize = 20;

/// An index file (`gil`, `dil`, `jil`, `pil`, `pi2`, `pi4`): a header and a
/// table of absolute byte offsets into the companion file (0 = empty slot).
#[derive(Debug, Clone, Default)]
pub struct Index {
    pub offsets: Vec<u32>,
    /// The same without empty slots, by size and each once: asked for every sprite in every
    /// picture, see [`Self::after`].
    sorted: Vec<u32>,
}

impl Index {
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < HEADER {
            return Err(Error::Invalid("index file too small".into()));
        }
        let mut r = Reader::at(data, HEADER);
        let n = (data.len() - HEADER) / 4;
        let offsets: Vec<u32> = (0..n).map(|_| r.u32()).collect::<Result<_>>()?;
        let mut sorted: Vec<u32> = offsets.iter().copied().filter(|&o| o != 0).collect();
        sorted.sort_unstable();
        sorted.dedup();
        Ok(Self { offsets, sorted })
    }

    /// The next larger one of all the offsets.
    fn after(&self, off: u32) -> Option<u32> {
        self.sorted.get(self.sorted.partition_point(|&o| o <= off)).copied()
    }

    pub fn len(&self) -> usize {
        self.offsets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.offsets.is_empty()
    }

    /// Entry index in the companion index file that this slot points at
    /// (for `dil`→`gil` and `jil`→`dil` chains).
    fn slot_of(off: u32) -> usize {
        (off as usize - HEADER) / 4
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    Rgb555,
    Rgb565,
    Rgba4444,
}

pub fn decode_color(v: u16, f: PixelFormat) -> [u8; 4] {
    let x5 = |c: u16| ((c << 3) | (c >> 2)) as u8;
    let x6 = |c: u16| ((c << 2) | (c >> 4)) as u8;
    let x4 = |c: u16| (c * 17) as u8;
    match f {
        PixelFormat::Rgb565 => [x5(v >> 11), x6((v >> 5) & 63), x5(v & 31), 255],
        PixelFormat::Rgb555 => [x5((v >> 10) & 31), x5((v >> 5) & 31), x5(v & 31), 255],
        PixelFormat::Rgba4444 => [
            x4((v >> 8) & 15),
            x4((v >> 4) & 15),
            x4(v & 15),
            x4(v >> 12),
        ],
    }
}

/// Player colours: the first twenty, and one for any number.
pub use wusel_players::color::{FIRST as PLAYER_COLORS, color as player_color};

/// A palette file: 16-bit colours after the header, addressed by byte offset.
pub struct Palettes {
    pub data: Vec<u8>,
    pub format: PixelFormat,
}

impl Palettes {
    fn entry(&self, base: usize, i: usize) -> [u8; 4] {
        let p = base + i * 2;
        match self.data.get(p..p + 2) {
            Some(b) => decode_color(u16::from_le_bytes([b[0], b[1]]), self.format),
            None => [255, 0, 255, 255],
        }
    }

    /// The 256-colour palette starting at byte offset `base` (0 = first).
    pub fn palette(&self, base: u32) -> [[u8; 4]; 256] {
        let base = if base == 0 { HEADER } else { base as usize };
        std::array::from_fn(|i| self.entry(base, i))
    }

    /// Settler/vehicle palette composed for `player`: entries 192–223 are a
    /// gradient of the player colour, 224–255 come from the block's
    /// per-player section.
    pub fn player_palette(&self, base: u32, player: usize, color: [u8; 3]) -> [[u8; 4]; 256] {
        let base = if base == 0 { HEADER } else { base as usize };
        let mut pal: [[u8; 4]; 256] = std::array::from_fn(|i| self.entry(base, i));
        // gradient: entry 31 is the full colour, each lower one 8 darker per channel
        let quant = |c: u8, bits: u32| -> u8 {
            let max = (1u32 << bits) - 1;
            let q = c as u32 * max / 255;
            ((q * 255 + max / 2) / max) as u8
        };
        let (rb, gb, bb) = match self.format {
            PixelFormat::Rgb565 => (5, 6, 5),
            PixelFormat::Rgb555 => (5, 5, 5),
            PixelFormat::Rgba4444 => (4, 4, 4),
        };
        let mut c = color.map(|v| v as i32);
        for i in (0..32).rev() {
            pal[192 + i] = [
                quant(c[0] as u8, rb),
                quant(c[1] as u8, gb),
                quant(c[2] as u8, bb),
                255,
            ];
            c = c.map(|v| (v - 8).max(0));
        }
        for i in 0..32 {
            // the file has this ramp for eight players
            pal[224 + i] = if player < 8 { self.entry(base, 256 + 32 * player + i) } else { pal[192 + i] };
        }
        pal
    }
}

#[derive(Debug, Clone)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// Hotspot: distance from the image's top-left to its anchor point.
    pub left: i32,
    pub top: i32,
    /// Word-header type flags (0x20 raw, 0x10 drawn at half size).
    pub flags: u8,
    pub id: u32,
    /// RGBA8, row-major. Shadow pixels are black with alpha 128.
    pub rgba: Vec<u8>,
}

impl Image {
    /// Drawn at 50% (images stored at double resolution).
    pub fn half_scale(&self) -> bool {
        self.flags & 0x10 != 0
    }

    /// Pictures with see-through pixels were painted for screens that mix the colours' values as
    /// they are shown. For one that mixes light their alpha has to be another: dark smoke would
    /// hardly be seen, white smoke would be too dense. Exact over a ground of middling brightness.
    pub fn mixed_as_light(&mut self) {
        let light = |v: f32| v.powf(2.2);
        const GROUND: f32 = 0.4;
        for p in self.rgba.chunks_exact_mut(4).filter(|p| (1..255).contains(&p[3])) {
            let (seen, a) = ((p[0] as f32 * 0.3 + p[1] as f32 * 0.6 + p[2] as f32 * 0.1) / 255.0, p[3] as f32 / 255.0);
            if (seen - GROUND).abs() > 0.02 {
                let mixed = light(GROUND + (seen - GROUND) * a);
                p[3] = (255.0 * (mixed - light(GROUND)) / (light(seen) - light(GROUND))).round().clamp(1.0, 255.0) as u8;
            }
        }
    }
}

/// What a set's palette index refers to.
enum PalIndex {
    /// GUI sets: one `.pil` entry per image into `.pa5/.pa6`.
    PerImage(Index),
    /// Game sets: one `.pi2` entry per job into `.p2x`; per image in those without
    /// jobs (1 and 35, the players' arms).
    PerJob(Index),
}

/// The pictures of a set that stay in their file until one of them is needed.
struct OnDemand {
    file: Mutex<File>,
    /// Where the next picture or the file ends, in order.
    ends: Vec<u32>,
}

impl OnDemand {
    fn read(&self, at: u32) -> Option<Vec<u8>> {
        let end = *self.ends.get(self.ends.partition_point(|&e| e <= at))?;
        let mut picture = vec![0; (end - at) as usize];
        let mut file = self.file.lock().ok()?;
        file.seek(SeekFrom::Start(at.into())).ok()?;
        file.read_exact(&mut picture).ok()?;
        Some(picture)
    }
}

pub struct GfxFile {
    pub number: u32,
    /// Empty where the pictures are read one by one.
    data: Vec<u8>,
    on_demand: Option<OnDemand>,
    pub gil: Index,
    pub dil: Option<Index>,
    pub jil: Option<Index>,
    pub sil: Option<Index>,
    pub pal: Palettes,
    pal_index: PalIndex,
}

fn opt(path: PathBuf) -> Result<Option<Vec<u8>>> {
    if path.exists() {
        read_file(&path).map(Some)
    } else {
        Ok(None)
    }
}

/// Settler and vehicle sets carry per-player colour ramps.
pub fn is_player_colored(number: u32) -> bool {
    matches!(number, 20..=25 | 30..=34)
}

/// Sets 20–25 use the 8-byte image header, all others the 12-byte one.
fn byte_header(number: u32) -> bool {
    (20..=25).contains(&number)
}

impl GfxFile {
    pub fn open(gfx_dir: &Path, number: u32) -> Result<Self> {
        let f = |ext: &str| crate::install::resolve(&gfx_dir.join(format!("{number}.{ext}")));
        let data = read_file(&f("gfx"))?;
        let gil = Index::parse(&read_file(&f("gil"))?)?;
        let idx = |ext: &str| -> Result<Option<Index>> {
            opt(f(ext))?.map(|d| Index::parse(&d)).transpose()
        };
        let (dil, jil, sil) = (idx("dil")?, idx("jil")?, idx("sil")?);
        let (pal, pal_index) = if f("pil").exists() {
            let (d, fmt) = match opt(f("pa6"))? {
                Some(d) => (d, PixelFormat::Rgb565),
                None => (read_file(&f("pa5"))?, PixelFormat::Rgb555),
            };
            (
                Palettes {
                    data: d,
                    format: fmt,
                },
                PalIndex::PerImage(Index::parse(&read_file(&f("pil"))?)?),
            )
        } else {
            let (d, fmt) = match opt(f("p26"))? {
                Some(d) => (d, PixelFormat::Rgb565),
                None => (read_file(&f("p25"))?, PixelFormat::Rgb555),
            };
            (
                Palettes {
                    data: d,
                    format: fmt,
                },
                PalIndex::PerJob(Index::parse(&read_file(&f("pi2"))?)?),
            )
        };
        Ok(Self {
            number,
            data,
            on_demand: None,
            gil,
            dil,
            jil,
            sil,
            pal,
            pal_index,
        })
    }

    /// A set of effects whose pictures are partly see-through: 4 and 36, which look like 6 and
    /// 37 otherwise. Their files are large and few of the pictures are ever seen, so each is read
    /// when it is needed.
    pub fn open_smooth(gfx_dir: &Path, number: u32) -> Result<Self> {
        let f = |ext: &str| crate::install::resolve(&gfx_dir.join(format!("{number}.{ext}")));
        let index = |ext: &str| Index::parse(&read_file(&f(ext))?);
        let pal = Palettes { data: read_file(&f("p24"))?, format: PixelFormat::Rgba4444 };
        let (path, gil) = (f("gfx"), index("gil")?);
        let io = |source| Error::Io { path: path.clone(), source };
        let file = File::open(&path).map_err(io)?;
        let mut ends = gil.offsets.clone();
        ends.push(file.metadata().map_err(io)?.len().min(u32::MAX.into()) as u32);
        ends.sort_unstable();
        Ok(Self {
            number,
            data: Vec::new(),
            on_demand: Some(OnDemand { file: Mutex::new(file), ends }),
            gil,
            dil: Some(index("dil")?),
            jil: Some(index("jil")?),
            sil: None,
            pal,
            pal_index: PalIndex::PerJob(index("pi2")?),
        })
    }

    /// Whether its pictures are partly see-through ([`Self::open_smooth`]).
    pub fn is_smooth(&self) -> bool {
        matches!(self.pal.format, PixelFormat::Rgba4444)
    }

    /// The file from the header of image `i` on.
    pub fn stored(&self, i: usize) -> Option<Cow<'_, [u8]>> {
        let at = *self.gil.offsets.get(i)?;
        match &self.on_demand {
            Some(pictures) => pictures.read(at).map(Cow::Owned),
            None => self.data.get(at as usize..).map(Cow::Borrowed),
        }
    }

    pub fn len(&self) -> usize {
        self.gil.len()
    }

    pub fn is_empty(&self) -> bool {
        self.gil.is_empty()
    }

    pub fn job_count(&self) -> usize {
        self.jil.as_ref().map_or(0, |j| j.len())
    }

    /// Directions per job (`.dil` entries between consecutive jobs).
    pub fn directions(&self) -> usize {
        match self.number {
            3 => 8,
            5 => 16,
            4 | 6 | 36 | 37 => 16,
            7 => 1,
            8 | 20..=25 | 30..=34 => 6,
            _ => 1,
        }
    }

    /// First `.gil` index of (job, direction), if present.
    pub fn first_frame(&self, job: usize, dir: usize) -> Option<usize> {
        let jil = self.jil.as_ref()?;
        let dil = self.dil.as_ref()?;
        let j = *jil.offsets.get(job)?;
        if j == 0 {
            return None;
        }
        let d = *dil.offsets.get(Index::slot_of(j) + dir)?;
        if d == 0 {
            return None;
        }
        Some(Index::slot_of(d))
    }

    /// Number of frames of (job, direction): distance to the next larger
    /// non-zero `.dil` value (or the end of `.gil`).
    pub fn frame_count(&self, job: usize, dir: usize) -> usize {
        let Some(first) = self.first_frame(job, dir) else {
            return 0;
        };
        let dil = self.dil.as_ref().unwrap();
        let this = dil.offsets[Index::slot_of(self.jil.as_ref().unwrap().offsets[job]) + dir];
        let end = dil.after(this).map_or(self.gil.len(), Index::slot_of);
        (end - first).max(1)
    }

    /// Image index of (job, direction, frame), if present.
    pub fn frame(&self, job: usize, dir: usize, frame: usize) -> Option<usize> {
        self.first_frame(job, dir).map(|f| f + frame)
    }

    /// Range of `.dil` slots belonging to building `b` (sets 10–14): +0
    /// construction site, +1 finished, then animation overlays.
    pub fn building_layers(&self, b: usize) -> Option<std::ops::Range<usize>> {
        let jil = self.jil.as_ref()?;
        let v = *jil.offsets.get(b)?;
        if v == 0 {
            return None;
        }
        let start = Index::slot_of(v);
        let end = jil.after(v).map_or(self.dil.as_ref()?.len(), Index::slot_of);
        Some(start..end)
    }

    /// Image index and frame count of `.dil` slot `slot`.
    pub fn layer_frames(&self, slot: usize) -> Option<(usize, usize)> {
        let dil = self.dil.as_ref()?;
        let v = *dil.offsets.get(slot)?;
        if v == 0 {
            return None;
        }
        let end = dil.after(v).map_or(self.gil.len(), Index::slot_of);
        Some((Index::slot_of(v), (end - Index::slot_of(v)).max(1)))
    }

    /// Job (animation) that image `i` belongs to, via the dil/jil chain.
    pub fn job_of(&self, i: usize) -> Option<usize> {
        let (dil, jil) = (self.dil.as_ref()?, self.jil.as_ref()?);
        let target = (HEADER + 4 * i) as u32;
        // the dil slot with the largest value <= target
        let mut slot = None;
        for (d, &off) in dil.offsets.iter().enumerate() {
            if off != 0 && off <= target && slot.is_none_or(|s: usize| dil.offsets[s] <= off) {
                slot = Some(d);
            }
        }
        let slot_off = (HEADER + 4 * slot?) as u32;
        let mut job = None;
        for (j, &off) in jil.offsets.iter().enumerate() {
            if off != 0 && off <= slot_off && job.is_none_or(|k: usize| jil.offsets[k] <= off) {
                job = Some(j);
            }
        }
        job
    }

    /// Byte offset of the palette used by image `i`.
    fn palette_base(&self, i: usize) -> u32 {
        match &self.pal_index {
            PalIndex::PerImage(idx) => idx.offsets.get(i).copied().unwrap_or(0),
            PalIndex::PerJob(idx) => {
                let job = if self.jil.is_some() {
                    self.job_of(i).unwrap_or(0)
                } else {
                    i
                };
                idx.offsets.get(job).copied().unwrap_or(0)
            }
        }
    }

    /// Decode image `i`; settler/vehicle sets use player `player`'s colours.
    pub fn image(&self, i: usize) -> Result<Image> {
        self.image_for(i, 0)
    }

    pub fn image_for(&self, i: usize, player: usize) -> Result<Image> {
        let base = self.palette_base(i);
        let pal = if is_player_colored(self.number) {
            self.pal
                .player_palette(base, player, player_color(player))
        } else {
            self.pal.palette(base)
        };
        self.decode(i, &pal)
    }

    pub fn decode(&self, i: usize, pal: &[[u8; 4]; 256]) -> Result<Image> {
        let stored = self.stored(i).ok_or_else(|| Error::Invalid(format!("image {i} out of range")))?;
        let mut r = Reader::new(&stored);
        let (width, height, left, top, flags, id) = if byte_header(self.number) {
            let (w, h, l, t) = (r.u8()?, r.u8()?, r.u8()?, r.u8()?);
            (w as u32, h as u32, l as i32, t as i32, 0u8, r.u32()?)
        } else {
            let (w, h, l, t) = (r.u16()?, r.u16()?, r.u16()? as i16, r.u16()? as i16);
            let flags = r.u8()?;
            r.u8()?;
            (
                w as u32,
                h as u32,
                l as i32,
                t as i32,
                flags,
                r.u16()? as u32,
            )
        };
        let n = (width * height) as usize;
        let mut rgba = vec![0u8; n * 4];
        if flags & 0x20 != 0 {
            let raw = r.bytes(n)?;
            for (px, &v) in raw.iter().enumerate() {
                // index 0 is the magenta colour key: see-through GUI areas
                let c = if v == 0 {
                    [0, 0, 0, 0]
                } else {
                    pal[v as usize]
                };
                rgba[px * 4..px * 4 + 4].copy_from_slice(&c);
            }
        } else {
            let mut px = 0usize;
            while px < n {
                let v = r.u8()?;
                if v <= 1 {
                    let count = r.u8()? as usize;
                    if count == 0 {
                        break; // end of image
                    }
                    let c = if v == 0 { [0, 0, 0, 0] } else { [0, 0, 0, 128] };
                    for _ in 0..count.min(n - px) {
                        rgba[px * 4..px * 4 + 4].copy_from_slice(&c);
                        px += 1;
                    }
                } else {
                    rgba[px * 4..px * 4 + 4].copy_from_slice(&pal[v as usize]);
                    px += 1;
                }
            }
        }
        Ok(Image {
            width,
            height,
            left,
            top,
            flags,
            id,
            rgba,
        })
    }
}
