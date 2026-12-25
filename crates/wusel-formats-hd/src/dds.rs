//! DDS files: a 128-byte header, then 4×4 pixel blocks in the compressed
//! layouts that desktop graphics cards read directly (BC1, BC2 and BC3, older
//! names DXT1, DXT3 and DXT5).
//!
//! The blocks can go to the card unchanged ([`Dds::blocks`]). For cards
//! without these formats, and for tests, [`Dds::decode`] makes RGBA.

use crate::{
    Error, Result,
    picture::{MAX_SIDE, Picture, Rect, average},
};
use std::{
    io::{Read, Seek, SeekFrom},
    path::Path,
};

const HEADER: usize = 128;

/// Empty pixels around a picture from [`Dds::cut`]. The smooth filter of a
/// graphics card looks half a pixel beyond a picture's edge, that is two
/// pixels on the level of a quarter of the size.
pub const BORDER: u32 = 2;

/// Alpha up to this value means nothing. The empty parts of the sheets are not
/// quite empty: nearly all their pixels have alpha 2, a few up to 4. Drawn as
/// they are, every picture lays a very thin veil over its rectangle, so a
/// shader should treat such pixels as transparent. [`Dds::half`] and
/// [`Picture::clear_haze`] remove them; [`Dds::decode`] does not.
pub const HAZE: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// 8 bytes a block, alpha on or off.
    Bc1,
    /// 16 bytes a block, 4-bit alpha.
    Bc2,
    /// 16 bytes a block, smooth alpha.
    Bc3,
}

impl Format {
    pub fn block_bytes(self) -> usize {
        match self {
            Format::Bc1 => 8,
            Format::Bc2 | Format::Bc3 => 16,
        }
    }
}

/// A compressed picture (only its first, full-size level).
#[derive(Clone)]
pub struct Dds {
    pub width: u32,
    pub height: u32,
    pub format: Format,
    file: Vec<u8>,
    start: usize,
}

impl Dds {
    pub fn parse(file: Vec<u8>) -> Result<Self> {
        let dds = Self::header(file)?;
        if dds.file.len() - HEADER < dds.length() {
            return Err(Error::Invalid("DDS file cut off".into()));
        }
        Ok(dds)
    }

    /// Blocks made elsewhere, as BC3.
    pub fn from_blocks(width: u32, height: u32, blocks: Vec<u8>) -> Result<Self> {
        let dds = Self { width, height, format: Format::Bc3, file: blocks, start: 0 };
        let fits = width.max(height) <= MAX_SIDE && dds.file.len() == dds.length();
        fits.then_some(dds).ok_or_else(|| Error::Invalid("wrong number of blocks".into()))
    }

    /// Checks the header only: `file` may end after it.
    fn header(file: Vec<u8>) -> Result<Self> {
        let word = |at: usize| {
            let b = file.get(at..at + 4)?;
            Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        if file.len() < HEADER || &file[..4] != b"DDS " || word(4) != Some(124) {
            return Err(Error::Invalid("not a DDS file".into()));
        }
        let (height, width) = (word(12).unwrap_or(0), word(16).unwrap_or(0));
        if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
            return Err(Error::Invalid(format!("DDS of {width}x{height}")));
        }
        let format = match &file[84..88] {
            b"DXT1" => Format::Bc1,
            b"DXT3" => Format::Bc2,
            b"DXT5" => Format::Bc3,
            other => return Err(Error::Invalid(format!("DDS pixel format {other:?}"))),
        };
        Ok(Self { width, height, format, file, start: HEADER })
    }

    /// Cut out the blocks around `r` without unpacking them. The result has
    /// sides that are multiples of `align` pixels (4, 8, 16, ..., for as many
    /// smaller levels) and an empty border of at least [`BORDER`] pixels, so
    /// that it can lie next to others on a page of the renderer. Also returns
    /// where `r` lies in it. Outside of that there may be pixels of the
    /// picture's old neighbours, but not in the border.
    pub fn cut(&self, r: Rect, align: u32) -> Result<(Self, Rect)> {
        let blocks = self.blocks();
        self.cut_with(r, align, |at, out| {
            out.copy_from_slice(&blocks[at..at + out.len()]);
            Ok(())
        })
    }

    /// [`Dds::cut`] straight from a file, reading only the blocks needed:
    /// some ten kilobytes instead of the page's 16 MB.
    pub fn cut_from(path: &Path, r: Rect, align: u32) -> Result<(Self, Rect)> {
        let io = |source| Error::Io { path: path.to_owned(), source };
        let mut f = std::fs::File::open(path).map_err(io)?;
        let mut head = vec![0; HEADER];
        f.read_exact(&mut head).map_err(io)?;
        let page = Self::header(head)?;
        // nothing larger than the file is ever allocated
        if f.metadata().map_err(io)?.len() < (HEADER + page.length()) as u64 {
            return Err(Error::Invalid(format!("{} cut off", path.display())));
        }
        page.cut_with(r, align, |at, out| {
            f.seek(SeekFrom::Start((HEADER + at) as u64)).map_err(io)?;
            f.read_exact(out).map_err(io)
        })
    }

    /// `read` fills a slice with the page's block data from a byte position.
    fn cut_with(
        &self,
        r: Rect,
        align: u32,
        mut read: impl FnMut(usize, &mut [u8]) -> Result<()>,
    ) -> Result<(Self, Rect)> {
        if !r.inside(self.width, self.height) || r.w == 0 || r.h == 0 {
            return Err(Error::Invalid("rectangle outside the page".into()));
        }
        let align = align.clamp(4, 64).next_power_of_two();
        // first and last block in the page, empty blocks before them, size
        let side = |at: u32, length: u32| {
            let (first, end) = (at / 4, (at + length).div_ceil(4));
            let before = (at % 4 < BORDER) as u32;
            let inner = at % 4 + before * 4;
            (first, end - first, before, inner, (inner + length + BORDER).next_multiple_of(align))
        };
        let (bx, columns, left, x, width) = side(r.x, r.w);
        let (by, rows, top, y, height) = side(r.y, r.h);
        let size = self.format.block_bytes();
        let empty: &[u8] = match self.format {
            Format::Bc1 => &[0, 0, 0, 0, 255, 255, 255, 255],
            Format::Bc2 | Format::Bc3 => &[0; 16],
        };
        let row = width as usize / 4 * size;
        let mut file = empty.repeat((width / 4 * (height / 4)) as usize);
        for k in 0..rows {
            let from = ((by + k) * self.size_in_blocks().0 + bx) as usize * size;
            let to = (top + k) as usize * row + left as usize * size;
            read(from, &mut file[to..to + columns as usize * size])?;
        }
        Ok((Self { width, height, format: self.format, file, start: 0 }, Rect { x, y, ..r }))
    }

    /// Blocks in a row of blocks and number of such rows.
    pub fn size_in_blocks(&self) -> (u32, u32) {
        (self.width.div_ceil(4), self.height.div_ceil(4))
    }

    /// Bytes of all blocks.
    fn length(&self) -> usize {
        let (w, h) = self.size_in_blocks();
        w as usize * h as usize * self.format.block_bytes()
    }

    /// Bytes of one row of blocks (what a texture upload asks for).
    pub fn bytes_per_row(&self) -> usize {
        self.size_in_blocks().0 as usize * self.format.block_bytes()
    }

    /// The blocks exactly as the graphics card wants them.
    pub fn blocks(&self) -> &[u8] {
        &self.file[self.start..self.start + self.length()]
    }

    /// The whole picture as RGBA.
    pub fn decode(&self) -> Picture {
        self.decode_blocks(0, 0, self.width, self.height)
    }

    /// Only a part: a page holds hundreds of pictures.
    pub fn decode_rect(&self, r: Rect) -> Result<Picture> {
        if !r.inside(self.width, self.height) {
            return Err(Error::Invalid("rectangle outside the page".into()));
        }
        // whole blocks around the rectangle, then cut
        let (bx, by) = (r.x / 4, r.y / 4);
        let w = (r.x + r.w).div_ceil(4).saturating_sub(bx) * 4;
        let h = (r.y + r.h).div_ceil(4).saturating_sub(by) * 4;
        self.decode_blocks(bx, by, w, h).crop(Rect {
            x: r.x - bx * 4,
            y: r.y - by * 4,
            ..r
        })
    }

    /// `w`×`h` pixels starting at block (bx, by).
    fn decode_blocks(&self, bx: u32, by: u32, w: u32, h: u32) -> Picture {
        let mut out = Picture::new(w, h);
        let row = w as usize * 4;
        let size = self.format.block_bytes();
        let blocks = self.blocks();
        let per_row = self.size_in_blocks().0 as usize;
        for y in 0..h.div_ceil(4) as usize {
            let line = (by as usize + y) * per_row + bx as usize;
            for x in 0..w.div_ceil(4) as usize {
                let block = &blocks[(line + x) * size..][..size];
                let px = decode_block(self.format, block);
                let columns = (w as usize - x * 4).min(4);
                for k in 0..(h as usize - y * 4).min(4) {
                    let at = (y * 4 + k) * row + x * 16;
                    out.rgba[at..at + columns * 4].copy_from_slice(&px[k * 16..k * 16 + columns * 4]);
                }
            }
        }
        out
    }

    /// The same picture at half size, compressed again as BC3. Loses a little
    /// quality, but needs a quarter of the card's memory. See also
    /// [`Dds::levels`].
    pub fn half(&self) -> Self {
        let (width, height) = (self.width.div_ceil(2), self.height.div_ceil(2));
        let (bw, bh) = self.size_in_blocks();
        let size = self.format.block_bytes();
        let blocks = self.blocks();
        let mut file = Vec::with_capacity(width.div_ceil(4) as usize * height.div_ceil(4) as usize * 16);
        // 2×2 blocks become one, without unpacking the whole page
        let mut four = [[0; 64]; 4];
        for by in (0..height.div_ceil(4)).map(|y| y * 2) {
            for bx in (0..width.div_ceil(4)).map(|x| x * 2) {
                let mut empty = true;
                for (i, px) in four.iter_mut().enumerate() {
                    let (x, y) = ((bx + i as u32 % 2).min(bw - 1), (by + i as u32 / 2).min(bh - 1));
                    let at = (y as usize * bw as usize + x as usize) * size;
                    let block = &blocks[at..at + size];
                    if self.format == Format::Bc3 && block[0] > block[1] && block[0] <= HAZE {
                        *px = [0; 64];
                        continue;
                    }
                    *px = decode_block(self.format, block);
                    for c in px.chunks_exact_mut(4) {
                        if c[3] <= HAZE {
                            c[3] = 0;
                        } else {
                            empty = false;
                        }
                    }
                }
                if empty {
                    file.extend_from_slice(&[0; 16]);
                    continue;
                }
                let mut small = [[0; 4]; 16];
                for (i, out) in small.iter_mut().enumerate() {
                    let (x, y) = (i % 4 * 2, i / 4 * 2);
                    let px = &four[y / 4 * 2 + x / 4];
                    let at = (y % 4 * 4 + x % 4) * 4;
                    *out = average([&px[at..at + 4], &px[at + 4..at + 8], &px[at + 16..at + 20], &px[at + 20..at + 24]]);
                }
                file.extend_from_slice(&compress_block(&small));
            }
        }
        Self { width, height, format: Format::Bc3, file, start: 0 }
    }

    /// Give transparent pixels the colour of the nearest visible ones. In the
    /// files they are mostly black, and a smooth filter mixes that into the
    /// picture's edge as a dark rim. Only their colour changes, so nothing
    /// visible does. Does nothing unless the picture is BC3.
    pub fn spread_colours(&mut self) {
        if self.format != Format::Bc3 {
            return;
        }
        let (w, h) = self.size_in_blocks();
        let (w, h) = (w as usize, h as usize);
        // per block the mean visible colour, `None` where nothing is visible
        let mut means: Vec<Option<u16>> = Vec::with_capacity(w * h);
        for block in self.file[self.start..].chunks_exact_mut(16).take(w * h) {
            let px = decode_block(Format::Bc3, block);
            let seen: Vec<usize> = (0..16).filter(|i| px[i * 4 + 3] > HAZE).collect();
            if seen.is_empty() {
                means.push(None);
                continue;
            }
            let mean = |c: usize| (seen.iter().map(|i| px[i * 4 + c] as usize).sum::<usize>() / seen.len()) as u8;
            means.push(Some(pack565([mean(0), mean(1), mean(2)])));
            if seen.len() == 16 {
                continue;
            }
            // colours are chosen by two bits per pixel, apart from alpha
            let old = u32::from_le_bytes([block[12], block[13], block[14], block[15]]);
            let mut picks = 0;
            for i in 0..16usize {
                let far = |j: usize| (i % 4).abs_diff(j % 4).pow(2) + (i / 4).abs_diff(j / 4).pow(2);
                let from = seen.iter().copied().min_by_key(|&j| far(j)).unwrap_or(i);
                picks |= ((old >> (2 * from)) & 3) << (2 * i);
            }
            block[12..].copy_from_slice(&picks.to_le_bytes());
        }
        for (i, block) in self.file[self.start..].chunks_exact_mut(16).take(w * h).enumerate() {
            if means[i].is_some() {
                continue;
            }
            let (x, y) = (i % w, i / w);
            let near = (y.saturating_sub(1)..(y + 2).min(h))
                .flat_map(|v| (x.saturating_sub(1)..(x + 2).min(w)).map(move |u| (u, v)))
                .filter_map(|(u, v)| Some((u.abs_diff(x) + v.abs_diff(y), means[v * w + u]?)))
                .min();
            if let Some((_, colour)) = near {
                block[8..10].copy_from_slice(&colour.to_le_bytes());
                block[10..].copy_from_slice(&[0; 6]);
            }
        }
    }

    /// Smaller and smaller versions for drawing zoomed out: the first is half
    /// this size. Stops when a side has only 4 pixels left.
    pub fn levels(&self, count: u32) -> Vec<Self> {
        let mut out: Vec<Self> = Vec::new();
        while (out.len() as u32) < count {
            let last = out.last().unwrap_or(self);
            if last.width.min(last.height) < 8 {
                break;
            }
            let next = last.half();
            out.push(next);
        }
        out
    }
}

fn expand565(v: u16) -> [u8; 3] {
    let (r, g, b) = (v >> 11, (v >> 5) & 63, v & 31);
    [
        ((r << 3) | (r >> 2)) as u8,
        ((g << 2) | (g >> 4)) as u8,
        ((b << 3) | (b >> 2)) as u8,
    ]
}

fn pack565(c: [u8; 3]) -> u16 {
    let q = |v: u8, max: u32| ((v as u32 * max + 127) / 255) as u16;
    q(c[0], 31) << 11 | q(c[1], 63) << 5 | q(c[2], 31)
}

/// The four colours of a block. Only BC1 has the variant with a transparent
/// fourth colour.
fn colours(c0: u16, c1: u16, bc1: bool) -> [[u8; 4]; 4] {
    let (a, b) = (expand565(c0), expand565(c1));
    let mix = |wa: u16, wb: u16, div: u16| {
        let m = |i: usize| ((a[i] as u16 * wa + b[i] as u16 * wb) / div) as u8;
        [m(0), m(1), m(2), 255]
    };
    let ends = [[a[0], a[1], a[2], 255], [b[0], b[1], b[2], 255]];
    if bc1 && c0 <= c1 {
        [ends[0], ends[1], mix(1, 1, 2), [0; 4]]
    } else {
        [ends[0], ends[1], mix(2, 1, 3), mix(1, 2, 3)]
    }
}

/// The eight alpha values of a BC3 block.
fn alphas(a0: u8, a1: u8) -> [u8; 8] {
    let (x, y) = (a0 as u16, a1 as u16);
    let mut t = [a0, a1, 0, 0, 0, 0, 0, 255];
    if a0 > a1 {
        for i in 1..7 {
            t[i as usize + 1] = (((7 - i) * x + i * y) / 7) as u8;
        }
    } else {
        for i in 1..5 {
            t[i as usize + 1] = (((5 - i) * x + i * y) / 5) as u8;
        }
    }
    t
}

/// 16 pixels, four rows of four. `block` has the format's length.
fn decode_block(format: Format, block: &[u8]) -> [u8; 64] {
    let colour = &block[block.len() - 8..];
    let c0 = u16::from_le_bytes([colour[0], colour[1]]);
    let c1 = u16::from_le_bytes([colour[2], colour[3]]);
    let table = colours(c0, c1, format == Format::Bc1);
    let picks = u32::from_le_bytes([colour[4], colour[5], colour[6], colour[7]]);
    let mut out = [0; 64];
    for (i, px) in out.chunks_exact_mut(4).enumerate() {
        px.copy_from_slice(&table[(picks >> (2 * i)) as usize & 3]);
    }
    match format {
        Format::Bc1 => {}
        Format::Bc2 => {
            for i in 0..16 {
                out[i * 4 + 3] = ((block[i / 2] >> (4 * (i % 2))) & 15) * 17;
            }
        }
        Format::Bc3 => {
            let table = alphas(block[0], block[1]);
            let mut bytes = [0; 8];
            bytes[..6].copy_from_slice(&block[2..8]);
            let picks = u64::from_le_bytes(bytes);
            for i in 0..16 {
                out[i * 4 + 3] = table[(picks >> (3 * i)) as usize & 7];
            }
        }
    }
    out
}

/// Compress to BC3, blocks of nothing but [`HAZE`] as empty ones. Quick: each block begins with the two opposite corners of its colour range,
/// and moves them once to where its pixels are nearest.
pub fn compress(p: &Picture) -> Dds {
    let mut file = Vec::with_capacity(p.width.div_ceil(4) as usize * p.height.div_ceil(4) as usize * 16);
    each_block(p, |px| file.extend_from_slice(&compress_block(px)));
    Dds { width: p.width, height: p.height, format: Format::Bc3, file, start: 0 }
}

/// Walk over a picture in blocks of 4×4 pixels, row by row.
pub(crate) fn each_block(p: &Picture, mut block: impl FnMut(&[[u8; 4]; 16])) {
    for by in 0..p.height.div_ceil(4) {
        for bx in 0..p.width.div_ceil(4) {
            let mut px = [[0; 4]; 16];
            if (bx + 1) * 4 <= p.width && (by + 1) * 4 <= p.height {
                for (k, row) in px.chunks_exact_mut(4).enumerate() {
                    let at = ((by as usize * 4 + k) * p.width as usize + bx as usize * 4) * 4;
                    for (to, from) in row.iter_mut().zip(p.rgba[at..at + 16].chunks_exact(4)) {
                        to.copy_from_slice(from);
                    }
                }
                block(&px);
                continue;
            }
            for (k, row) in px.chunks_exact_mut(4).enumerate() {
                // beyond the edge the last pixel repeats
                let y = (by * 4 + k as u32).min(p.height - 1);
                for (i, c) in row.iter_mut().enumerate() {
                    *c = p.pixel((bx * 4 + i as u32).min(p.width - 1), y);
                }
            }
            block(&px);
        }
    }
}

/// One channel of a block: BC4, and the alpha half of BC3.
pub(crate) fn compress_channel(v: [u8; 16]) -> [u8; 8] {
    let (high, low) = v.iter().fold((0, 255), |(h, l), &v| (v.max(h), v.min(l)));
    let mut out = [high, low, 0, 0, 0, 0, 0, 0];
    if high > low {
        // table order: high, low, then six steps from high down to low
        let range = (high - low) as u32;
        let mut picks = 0u64;
        for (i, v) in v.iter().enumerate() {
            let step = ((high - v) as u32 * 14 + range) / (2 * range);
            let pick = match step {
                0 => 0,
                7 => 1,
                s => s + 1,
            };
            picks |= (pick as u64) << (3 * i);
        }
        out[2..].copy_from_slice(&picks.to_le_bytes()[..6]);
    }
    out
}

fn compress_block(px: &[[u8; 4]; 16]) -> [u8; 16] {
    let mut out = [0; 16];
    if px.iter().all(|p| p[3] <= HAZE) {
        return out;
    }
    out[..8].copy_from_slice(&compress_channel(px.map(|p| p[3])));
    let b = Block::new(px);
    // the colour range of the visible pixels
    let (mut ends, mut mean) = ([[0.0; 3]; 2], [0.0; 3]);
    for c in 0..3 {
        let (mut low, mut high) = ([255.0f32; 4], [0.0f32; 4]);
        for row in 0..4 {
            for i in 0..4 {
                let (v, seen) = (b.colour[c][row * 4 + i], b.seen[row * 4 + i] > 0.0);
                low[i] = if seen && v < low[i] { v } else { low[i] };
                high[i] = if seen && v > high[i] { v } else { high[i] };
            }
        }
        ends[0][c] = high.into_iter().fold(0.0, f32::max);
        ends[1][c] = low.into_iter().fold(255.0, f32::min);
        mean[c] = sum(|i| b.colour[c][i] * b.seen[i]) / b.count;
    }
    // a channel that falls while the widest one rises swaps its ends
    let range = |c: usize| ends[0][c] - ends[1][c];
    let widest = if range(0) > range(1) && range(0) > range(2) { 0 } else { 1 + usize::from(range(2) > range(1)) };
    for c in 0..3 {
        let turn = sum(|i| (b.colour[c][i] - mean[c]) * (b.colour[widest][i] - mean[widest]) * b.seen[i]);
        if turn < 0.0 {
            (ends[0][c], ends[1][c]) = (ends[1][c], ends[0][c]);
        }
    }
    // the two colours in between are nearer to most pixels when the ends
    // move in a little
    for c in 0..3 {
        let inset = (ends[0][c] - ends[1][c]) / 16.0;
        (ends[0][c], ends[1][c]) = (ends[0][c] - inset, ends[1][c] + inset);
    }
    let mut best = b.pick(ends);
    for _ in 0..REFITS {
        let Some(ends) = b.refit(&best.steps) else { break };
        let next = b.pick(ends);
        if next.off >= best.off {
            break;
        }
        best = next;
    }
    let picks = best.steps.iter().enumerate().fold(0u32, |all, (i, &s)| all | [1, 3, 2, 0][s as usize & 3] << (2 * i));
    out[8..10].copy_from_slice(&best.ends.0.to_le_bytes());
    out[10..12].copy_from_slice(&best.ends.1.to_le_bytes());
    out[12..].copy_from_slice(&picks.to_le_bytes());
    out
}

/// A second time gains next to nothing.
const REFITS: usize = 1;

/// Sixteen numbers, four at a time as the processor likes it.
fn sum(f: impl Fn(usize) -> f32) -> f32 {
    let mut s = [0.0; 4];
    for row in 0..4 {
        for (i, s) in s.iter_mut().enumerate() {
            *s += f(row * 4 + i);
        }
    }
    s.iter().sum()
}

/// The pixels of a block by channel, and which of them are visible (1, else 0).
struct Block {
    colour: [[f32; 16]; 3],
    seen: [f32; 16],
    count: f32,
}

/// Two ends of a line of four colours, and which of these each pixel gets.
struct Fit {
    ends: (u16, u16),
    /// From the second end (0) to the first (3).
    steps: [f32; 16],
    /// How far off the visible pixels are in sum.
    off: f32,
}

impl Block {
    fn new(px: &[[u8; 4]; 16]) -> Self {
        let colour = [0, 1, 2].map(|c| px.map(|p| p[c] as f32));
        let seen = px.map(|p| if p[3] > HAZE { 1.0 } else { 0.0 });
        Self { colour, seen, count: sum(|i| seen[i]) }
    }

    fn pick(&self, ends: [[f32; 3]; 2]) -> Fit {
        let ends = ends.map(|e| pack565(e.map(|v| (v + 0.5) as u8)));
        let [a, b] = ends.map(|e| expand565(e).map(f32::from));
        let line = [0, 1, 2].map(|c| (a[c] - b[c]) / 3.0);
        let length: f32 = line.iter().map(|d| d * d).sum();
        let k = if length > 0.0 { line.map(|d| d / length) } else { [0.0; 3] };
        let mut steps = [0.0; 16];
        for (i, s) in steps.iter_mut().enumerate() {
            let along = (self.colour[0][i] - b[0]) * k[0] + (self.colour[1][i] - b[1]) * k[1] + (self.colour[2][i] - b[2]) * k[2];
            let past = |x: f32| if along > x { 1.0 } else { 0.0 };
            *s = past(0.5) + past(1.5) + past(2.5);
        }
        let off = sum(|i| {
            let d = [0, 1, 2].map(|c| self.colour[c][i] - b[c] - line[c] * steps[i]);
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) * self.seen[i]
        });
        Fit { ends: (ends[0], ends[1]), steps, off }
    }

    /// The two ends that fit best to a choice of colours (least squares); `None` if all pixels
    /// have the same one.
    fn refit(&self, steps: &[f32; 16]) -> Option<[[f32; 3]; 2]> {
        let share = steps.map(|s| s / 3.0);
        let aa = sum(|i| share[i] * share[i] * self.seen[i]);
        let ab = sum(|i| share[i] * (1.0 - share[i]) * self.seen[i]);
        let bb = self.count - aa - 2.0 * ab;
        let det = aa * bb - ab * ab;
        if det < 1e-3 {
            return None;
        }
        let mut ends = [[0.0; 3]; 2];
        for c in 0..3 {
            let pa = sum(|i| share[i] * self.colour[c][i] * self.seen[i]);
            let pb = sum(|i| self.colour[c][i] * self.seen[i]) - pa;
            ends[0][c] = ((pa * bb - pb * ab) / det).clamp(0.0, 255.0);
            ends[1][c] = ((pb * aa - pa * ab) / det).clamp(0.0, 255.0);
        }
        Some(ends)
    }
}

/// A DDS file with the given blocks (tests of this and other modules).
#[cfg(test)]
pub(crate) fn file(format: &[u8; 4], width: u32, height: u32, blocks: &[u8]) -> Vec<u8> {
    let mut f = vec![0; HEADER];
    f[..4].copy_from_slice(b"DDS ");
    f[4] = 124;
    f[12..16].copy_from_slice(&height.to_le_bytes());
    f[16..20].copy_from_slice(&width.to_le_bytes());
    f[84..88].copy_from_slice(format);
    f.extend_from_slice(blocks);
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_blocks() {
        // red and blue ends, pixels 0..3 use the four colours in order
        let colour = [0x00, 0xF8, 0x1F, 0x00, 0b11_10_01_00, 0, 0, 0];
        let d = Dds::parse(file(b"DXT1", 4, 4, &colour)).unwrap().decode();
        let first: Vec<_> = (0..4).map(|x| d.pixel(x, 0)).collect();
        assert_eq!(first, [[255, 0, 0, 255], [0, 0, 255, 255], [170, 0, 85, 255], [85, 0, 170, 255]]);

        // ends the other way round: BC1 has a transparent fourth colour, BC2 not
        let swapped = [0x1F, 0x00, 0x00, 0xF8, 0b11_10_01_00, 0, 0, 0];
        let d = Dds::parse(file(b"DXT1", 4, 4, &swapped)).unwrap().decode();
        assert_eq!((d.pixel(2, 0), d.pixel(3, 0)), ([127, 0, 127, 255], [0; 4]));
        let mut bc2 = vec![0xF8, 0, 0, 0, 0, 0, 0, 0];
        bc2.extend(swapped);
        let d = Dds::parse(file(b"DXT3", 4, 4, &bc2)).unwrap().decode();
        assert_eq!((d.pixel(0, 0), d.pixel(1, 0)), ([0, 0, 255, 136], [255, 0, 0, 255]));
        assert_eq!(d.pixel(3, 0), [170, 0, 85, 0]);

        // BC3 alpha: ends 255 and 3, pixel 1 takes the second, pixel 2 the third
        let mut bc3 = vec![255, 3, 0b010_001_000u16 as u8, 0, 0, 0, 0, 0];
        bc3.extend(colour);
        let d = Dds::parse(file(b"DXT5", 4, 4, &bc3)).unwrap().decode();
        assert_eq!([d.pixel(0, 0)[3], d.pixel(1, 0)[3], d.pixel(2, 0)[3]], [255, 3, 219]);
    }

    fn sample(w: u32, h: u32) -> Picture {
        let mut p = Picture::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let a = if x + y < 6 { 0 } else { (100 + x * 4).min(255) as u8 };
                p.set_pixel(x, y, [(x * 6) as u8, (y * 6) as u8, 90, a]);
            }
        }
        p
    }

    #[test]
    fn compressing_keeps_the_picture() {
        let p = sample(33, 30);
        let q = compress(&p).decode();
        assert_eq!((q.width, q.height), (33, 30));
        for y in 0..30 {
            for x in 0..33 {
                let (a, b) = (p.pixel(x, y), q.pixel(x, y));
                assert!(a[3].abs_diff(b[3]) <= 20, "{x},{y}: {a:?} {b:?}");
                if a[3] > 0 {
                    assert!((0..3).all(|c| a[c].abs_diff(b[c]) <= 16), "{x},{y}: {a:?} {b:?}");
                }
            }
        }
        let levels = compress(&sample(64, 32)).levels(9);
        let sizes: Vec<_> = levels.iter().map(|l| (l.width, l.height)).collect();
        assert_eq!(sizes, [(32, 16), (16, 8), (8, 4)]);
        // half size of the blocks is about the half size of the pixels
        let mut soft = sample(64, 40);
        soft.rgba.chunks_exact_mut(4).for_each(|c| (c[0], c[1]) = (c[0] / 4, c[1] / 4 + 90));
        let d = compress(&soft);
        let (a, b) = (d.decode().half(), d.half().decode());
        assert_eq!((a.width, a.height), (b.width, b.height));
        for (p, q) in a.rgba.chunks_exact(4).zip(b.rgba.chunks_exact(4)).filter(|(p, _)| p[3] > 0) {
            assert!((0..4).all(|c| p[c].abs_diff(q[c]) <= 24), "{p:?} {q:?}");
        }
        // sizes that do not divide evenly
        let odd = compress(&sample(13, 9)).half();
        assert_eq!((odd.width, odd.height, odd.decode().rgba.len()), (7, 5, 7 * 5 * 4));
    }

    #[test]
    fn cuts_equal_the_page() {
        let mut page = sample(64, 48);
        // two empty pixels around the picture, neighbours beyond them
        for (x, y, w, h) in [(9, 10, 21, 17), (4, 4, 8, 8), (0, 0, 5, 5), (43, 31, 21, 17), (18, 7, 1, 1)] {
            let r = Rect { x, y, w, h };
            for px in 0..64u32 {
                for py in 0..48u32 {
                    let near = |v: u32, at: u32, len: u32| v + 2 >= at && v < at + len + 2;
                    let inside = (x..x + w).contains(&px) && (y..y + h).contains(&py);
                    if near(px, x, w) && near(py, y, h) && !inside {
                        page.set_pixel(px, py, [0; 4]);
                    }
                }
            }
            let d = compress(&page);
            let folder = std::env::temp_dir().join(format!("wusel-hd-cut-{}", std::process::id()));
            let data = super::file(b"DXT5", 64, 48, d.blocks());
            std::fs::write(&folder, &data).unwrap();
            for align in [4, 8, 16] {
                let (cut, inner) = d.cut(r, align).unwrap();
                assert_eq!((cut.width % align, cut.height % align), (0, 0));
                assert!(inner.x >= BORDER && inner.x + w + BORDER <= cut.width);
                assert!(inner.y >= BORDER && inner.y + h + BORDER <= cut.height);
                assert_eq!(cut.decode_rect(inner).unwrap(), d.decode_rect(r).unwrap());
                let (b, at) = Dds::cut_from(&folder, r, align).unwrap();
                assert!(at == inner && b.blocks() == cut.blocks());
            }
            // a file that ends too early
            std::fs::write(&folder, &data[..data.len() / 4]).unwrap();
            assert!(Dds::cut_from(&folder, r, 4).is_err());
            std::fs::remove_file(&folder).unwrap();
            page = sample(64, 48);
        }
        let d = compress(&page);
        assert!(d.cut(Rect { x: 60, y: 0, w: 5, h: 1 }, 4).is_err());
        assert!(d.cut(Rect { x: 60, y: 0, w: 0, h: 1 }, 4).is_err());
    }

    #[test]
    fn transparent_pixels_take_their_neighbours_colour() {
        // red and green left, black haze right, over three blocks
        let mut p = Picture::new(12, 4);
        p.rgba.chunks_exact_mut(4).for_each(|c| c[3] = 2);
        for y in 0..4 {
            p.set_pixel(0, y, [0, 200, 0, 255]);
            p.set_pixel(1, y, [200, 0, 0, 255]);
        }
        let before = compress(&p);
        let mut d = before.clone();
        d.spread_colours();
        let (a, b) = (before.decode(), d.decode());
        for y in 0..4 {
            for x in 0..12 {
                let (c, q) = (a.pixel(x, y), b.pixel(x, y));
                assert_eq!(c[3], q[3]);
                match x {
                    0 | 1 => assert_eq!(c, q),
                    2 | 3 => assert_eq!(q[..3], a.pixel(1, y)[..3]),
                    // the mean of the visible pixels
                    4..8 => assert!(q[0].abs_diff(100) < 12 && q[1].abs_diff(100) < 12, "{q:?}"),
                    _ => assert_eq!(q[..3], c[..3]),
                }
            }
        }
    }

    #[test]
    fn haze_is_gone_at_half_size() {
        let mut p = Picture::new(8, 8);
        p.rgba.chunks_exact_mut(4).for_each(|c| c.copy_from_slice(&[90, 90, 90, 2]));
        // as in the files
        let d = Dds::from_blocks(8, 8, [2, 2, 0, 0, 0, 0, 0, 0, 203, 90, 203, 90, 0, 0, 0, 0].repeat(4)).unwrap();
        assert_eq!(d.decode().pixel(3, 3)[3], 2);
        assert_eq!(d.half().decode(), Picture::new(4, 4));
        assert_eq!(compress(&p).decode(), Picture::new(8, 8));
        p.clear_haze();
        assert_eq!(p, Picture::new(8, 8));
    }

    #[test]
    fn a_part_equals_the_same_part_of_the_whole() {
        let d = compress(&sample(40, 40));
        let r = Rect { x: 5, y: 7, w: 22, h: 18 };
        assert_eq!(d.decode_rect(r).unwrap(), d.decode().crop(r).unwrap());
        assert!(d.decode_rect(Rect { x: 30, y: 0, w: 11, h: 1 }).is_err());
        assert_eq!(d.decode_rect(Rect::default()).unwrap().rgba.len(), 0);
    }

    #[test]
    fn damaged_files_are_refused() {
        let good = file(b"DXT5", 8, 8, &[7; 64]);
        assert!(Dds::parse(good.clone()).is_ok());
        for n in 0..good.len() {
            assert!(Dds::parse(good[..n].to_vec()).is_err());
        }
        assert!(Dds::parse(file(b"DXT5", 0, 8, &[0; 64])).is_err());
        assert!(Dds::parse(file(b"DXT5", u32::MAX, u32::MAX, &[0; 64])).is_err());
        assert!(Dds::parse(file(b"DX10", 8, 8, &[0; 64])).is_err());
        // any bytes are a valid picture
        for seed in 0..64u32 {
            let noise: Vec<u8> = (0..64u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8 ^ (seed * 37) as u8).collect();
            for f in [b"DXT1", b"DXT3", b"DXT5"] {
                Dds::parse(file(f, 7, 5, &noise)).unwrap().decode();
            }
        }
    }
}
