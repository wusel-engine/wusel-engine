//! Bink 1 video codec, revision `i`: per plane, Huffman coded bundles of
//! block types, colours, patterns, motion vectors and DC values feed 8×8
//! blocks (skip, scaled, motion, run, residue, intra/inter DCT, fill,
//! pattern, raw). Output is YUV 4:2:0.

use super::bits::Bits;
use super::tables::*;
use super::Bink;
use crate::{Error, Result};

fn err<T>(m: &str) -> Result<T> {
    Err(Error::Invalid(format!("Bink video: {m}")))
}

/// One decoded picture.
pub struct Frame {
    width: usize,
    height: usize,
    planes: [Vec<u8>; 3],
}

impl Frame {
    /// Plane 0 = Y (width×height), 1 = U (Cb), 2 = V (Cr), each
    /// (width/2)×(height/2), rows packed without padding.
    pub fn plane(&self, p: usize) -> &[u8] {
        &self.planes[p]
    }

    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }
}

/// Lookup table of a fixed tree: indexed by the next 7 bits, (symbol, length).
struct Lut([(u8, u8); 128]);

fn luts() -> Vec<Lut> {
    (0..16)
        .map(|t| {
            let mut l = [(0u8, 0u8); 128];
            for s in 0..16 {
                let (code, len) = (TREE_CODES[t][s] as usize, TREE_LENGTHS[t][s] as usize);
                for hi in 0..(128 >> len) {
                    l[code | (hi << len)] = (s as u8, len as u8);
                }
            }
            Lut(l)
        })
        .collect()
}

/// A tree descriptor: fixed tree number plus symbol map.
#[derive(Clone, Copy, Default)]
struct Tree {
    t: usize,
    map: [u8; 16],
}

impl Tree {
    fn read(b: &mut Bits) -> Tree {
        let t = b.read(4) as usize;
        let mut map = [0u8; 16];
        for (i, m) in map.iter_mut().enumerate() {
            *m = i as u8;
        }
        if t == 0 {
            return Tree { t, map };
        }
        if b.bit() {
            let n = b.read(3) as usize + 1;
            let mut used = [false; 16];
            for m in map.iter_mut().take(n) {
                let v = b.read(4) as u8;
                *m = v;
                used[v as usize] = true;
            }
            let mut fill = (0..16u8).filter(|v| !used[*v as usize]);
            for m in map.iter_mut().skip(n) {
                *m = fill.next().unwrap_or(0);
            }
        } else {
            let passes = b.read(2) + 1;
            let mut list: [u8; 16] = map;
            let mut size = 1;
            for _ in 0..passes {
                let mut out = [0u8; 16];
                let mut o = 0;
                for start in (0..16).step_by(2 * size) {
                    let (mut i, mut j) = (start, start + size);
                    let (ie, je) = (start + size, start + 2 * size);
                    while i < ie && j < je {
                        if b.bit() {
                            out[o] = list[j];
                            j += 1;
                        } else {
                            out[o] = list[i];
                            i += 1;
                        }
                        o += 1;
                    }
                    while i < ie {
                        out[o] = list[i];
                        i += 1;
                        o += 1;
                    }
                    while j < je {
                        out[o] = list[j];
                        j += 1;
                        o += 1;
                    }
                }
                list = out;
                size *= 2;
            }
            map = list;
        }
        Tree { t, map }
    }

    #[inline]
    fn get(&self, b: &mut Bits, luts: &[Lut]) -> u8 {
        let (s, len) = luts[self.t].0[b.peek(7) as usize];
        b.skip(len as usize);
        self.map[s as usize]
    }
}

#[derive(Default)]
struct Bundle {
    data: Vec<i32>,
    pos: usize,
    ended: bool,
    len_bits: u32,
    tree: Tree,
}

impl Bundle {
    fn reset(&mut self, len_bits: u32) {
        self.data.clear();
        self.pos = 0;
        self.ended = false;
        self.len_bits = len_bits;
    }

    /// The count of a refill, None if nothing is to be read now.
    fn want(&mut self, b: &mut Bits) -> Option<usize> {
        if self.ended || self.pos < self.data.len() {
            return None;
        }
        self.data.clear();
        self.pos = 0;
        let n = b.read(self.len_bits) as usize;
        if n == 0 {
            self.ended = true;
            return None;
        }
        Some(n)
    }

    #[inline]
    fn next(&mut self) -> Result<i32> {
        let v = self.data.get(self.pos).copied();
        self.pos += 1;
        match v {
            Some(v) => Ok(v),
            None => err("bundle underrun"),
        }
    }
}

const BT: usize = 0;
const SBT: usize = 1;
const COL: usize = 2;
const PAT: usize = 3;
const XOFF: usize = 4;
const YOFF: usize = 5;
const IDC: usize = 6;
const NDC: usize = 7;
const RUN: usize = 8;

fn lw(x: usize) -> u32 {
    (usize::BITS - (x + 511).leading_zeros() - 1) + 1
}

struct Plane {
    /// Storage width/height (block grid × 8).
    stride: usize,
    rows: usize,
    bw: usize,
    bh: usize,
    /// Visible size.
    w: usize,
    h: usize,
}

pub struct VideoDecoder {
    revision: u8,
    planes: [Plane; 3],
    cur: [Vec<u8>; 3],
    prev: [Vec<u8>; 3],
    luts: Vec<Lut>,
    bundles: [Bundle; 9],
    hi: [Tree; 16],
    last_hi: usize,
    frame: Frame,
}

impl VideoDecoder {
    pub fn new(b: &Bink) -> Result<VideoDecoder> {
        if b.revision == b'b' || b.revision > b'i' {
            return err(&format!("revision {:?} not supported", b.revision as char));
        }
        if b.video_flags & 0x0010_0000 != 0 {
            return err("alpha plane not supported");
        }
        let (w, h) = (b.width as usize, b.height as usize);
        let plane = |w: usize, h: usize, bw: usize, bh: usize| Plane {
            stride: bw * 8,
            rows: bh * 8,
            bw,
            bh,
            w,
            h,
        };
        let planes = [
            plane(w, h, w.div_ceil(8), h.div_ceil(8)),
            plane(w >> 1, h >> 1, w.div_ceil(16), h.div_ceil(16)),
            plane(w >> 1, h >> 1, w.div_ceil(16), h.div_ceil(16)),
        ];
        let buf = |p: &Plane| vec![0u8; p.stride * p.rows];
        let cur = [buf(&planes[0]), buf(&planes[1]), buf(&planes[2])];
        let prev = cur.clone();
        let frame = Frame {
            width: w,
            height: h,
            planes: [
                vec![0; w * h],
                vec![0; (w >> 1) * (h >> 1)],
                vec![0; (w >> 1) * (h >> 1)],
            ],
        };
        Ok(VideoDecoder {
            revision: b.revision,
            planes,
            cur,
            prev,
            luts: luts(),
            bundles: Default::default(),
            hi: [Tree::default(); 16],
            last_hi: 0,
            frame,
        })
    }

    /// Decode one video packet (the frame after its audio packets).
    pub fn decode(&mut self, pkt: &[u8]) -> Result<&Frame> {
        let mut b = Bits::new(pkt);
        if self.revision >= b'i' {
            b.skip(32);
        }
        // planes in stream order: Y, then V, U (rev ≥ h) or U, V
        let order: [usize; 3] = if self.revision >= b'h' { [0, 2, 1] } else { [0, 1, 2] };
        for p in order {
            if b.left() == 0 {
                break;
            }
            self.plane(&mut b, p)?;
            b.align32();
        }
        std::mem::swap(&mut self.cur, &mut self.prev);
        // `prev` now holds the frame just decoded
        for p in 0..3 {
            let pl = &self.planes[p];
            let src = &self.prev[p];
            let dst = &mut self.frame.planes[p];
            for y in 0..pl.h {
                dst[y * pl.w..(y + 1) * pl.w]
                    .copy_from_slice(&src[y * pl.stride..y * pl.stride + pl.w]);
            }
        }
        Ok(&self.frame)
    }

    fn plane(&mut self, b: &mut Bits, p: usize) -> Result<()> {
        let (bw, bh, w) = (self.planes[p].bw, self.planes[p].bh, self.planes[p].w);
        let w8 = w.max(8).div_ceil(8) * 8;
        let widths = [
            lw(w8 / 8),
            lw(w8 / 16),
            lw(bw * 64),
            lw(bw * 8),
            lw(w8 / 8),
            lw(w8 / 8),
            lw(w8 / 8),
            lw(w8 / 8),
            lw(bw * 48),
        ];
        for (bu, lb) in self.bundles.iter_mut().zip(widths) {
            bu.reset(lb);
        }
        // trees
        self.bundles[BT].tree = Tree::read(b);
        self.bundles[SBT].tree = Tree::read(b);
        for h in self.hi.iter_mut() {
            *h = Tree::read(b);
        }
        self.bundles[COL].tree = Tree::read(b);
        self.bundles[PAT].tree = Tree::read(b);
        self.bundles[XOFF].tree = Tree::read(b);
        self.bundles[YOFF].tree = Tree::read(b);
        self.bundles[RUN].tree = Tree::read(b);
        self.last_hi = 0;
        let stride = self.planes[p].stride;
        for by in 0..bh {
            self.refill(b)?;
            let mut bx = 0;
            while bx < bw {
                let t = self.bundles[BT].next()?;
                if t == 1 && (bx & 1 != 0 || by & 1 != 0) {
                    bx += 2;
                    continue;
                }
                let off = by * 8 * stride + bx * 8;
                self.block(b, p, t, bx, by, off)?;
                bx += if t == 1 { 2 } else { 1 };
            }
        }
        Ok(())
    }

    fn refill(&mut self, b: &mut Bits) -> Result<()> {
        let luts = &self.luts;
        // block types, sub-block types
        for k in [BT, SBT] {
            let bu = &mut self.bundles[k];
            let Some(n) = bu.want(b) else { continue };
            if b.bit() {
                let v = b.read(4) as i32;
                bu.data.resize(n, v);
            } else {
                let mut last = 0i32;
                while bu.data.len() < n {
                    let s = bu.tree.get(b, luts) as usize;
                    if s < 12 {
                        last = s as i32;
                        bu.data.push(last);
                    } else {
                        let r = BLOCK_TYPE_RUNS[s - 12];
                        if bu.data.len() + r > n {
                            return err("block type run too long");
                        }
                        bu.data.extend(std::iter::repeat_n(last, r));
                    }
                }
            }
        }
        // colours
        {
            let old = self.revision < b'i';
            let hi = &self.hi;
            let last_hi = &mut self.last_hi;
            let bu = &mut self.bundles[COL];
            if let Some(n) = bu.want(b) {
                let ct = bu.tree;
                let mut colour = |b: &mut Bits| {
                    let h = hi[*last_hi].get(b, luts) as usize;
                    *last_hi = h;
                    let l = ct.get(b, luts) as i32;
                    let v = (h as i32) * 16 + l;
                    if old {
                        if v >= 128 { 128 - (v - 128) } else { 128 + v }
                    } else {
                        v
                    }
                };
                if b.bit() {
                    let v = colour(b);
                    bu.data.resize(n, v);
                } else {
                    let mut vals = Vec::with_capacity(n);
                    for _ in 0..n {
                        vals.push(colour(b));
                    }
                    bu.data = vals;
                }
            }
        }
        // patterns
        {
            let bu = &mut self.bundles[PAT];
            if let Some(n) = bu.want(b) {
                for _ in 0..n {
                    let lo = bu.tree.get(b, luts) as i32;
                    let hi = bu.tree.get(b, luts) as i32;
                    bu.data.push(lo | (hi << 4));
                }
            }
        }
        // motion offsets
        for k in [XOFF, YOFF] {
            let bu = &mut self.bundles[k];
            let Some(n) = bu.want(b) else { continue };
            let signed = |b: &mut Bits, m: i32| if m != 0 && b.bit() { -m } else { m };
            if b.bit() {
                let m = b.read(4) as i32;
                let v = signed(b, m);
                bu.data.resize(n, v);
            } else {
                for _ in 0..n {
                    let m = bu.tree.get(b, luts) as i32;
                    let v = signed(b, m);
                    bu.data.push(v);
                }
            }
        }
        // DC values
        for k in [IDC, NDC] {
            let bu = &mut self.bundles[k];
            let Some(n) = bu.want(b) else { continue };
            let mut v = if k == IDC {
                b.read(11) as i32
            } else {
                let m = b.read(10) as i32;
                if m != 0 && b.bit() { -m } else { m }
            };
            bu.data.push(v);
            let mut left = n - 1;
            while left > 0 {
                let g = left.min(8);
                let kb = b.read(4);
                for _ in 0..g {
                    if kb != 0 {
                        let d = b.read(kb) as i32;
                        v += if d != 0 && b.bit() { -d } else { d };
                    }
                    if !(-32768..=32767).contains(&v) {
                        return err("DC out of range");
                    }
                    bu.data.push(v);
                }
                left -= g;
            }
        }
        // run lengths
        {
            let bu = &mut self.bundles[RUN];
            if let Some(n) = bu.want(b) {
                if b.bit() {
                    let v = b.read(4) as i32;
                    bu.data.resize(n, v);
                } else {
                    for _ in 0..n {
                        let v = bu.tree.get(b, luts) as i32;
                        bu.data.push(v);
                    }
                }
            }
        }
        Ok(())
    }

    fn colour(&mut self) -> Result<u8> {
        Ok(self.bundles[COL].next()? as u8)
    }

    /// Fill an 8×8 block (stride 8) for the types usable at both scales:
    /// run (3), intra (5), pattern (8), raw (9).
    fn small(&mut self, b: &mut Bits, t: i32, out: &mut [u8; 64]) -> Result<()> {
        match t {
            3 => {
                let pat = &PATTERNS[b.read(4) as usize];
                let mut k = 0usize;
                loop {
                    let r = self.bundles[RUN].next()? as usize + 1;
                    if k + r > 64 {
                        return err("run too long");
                    }
                    if b.bit() {
                        let c = self.colour()?;
                        for &q in &pat[k..k + r] {
                            out[q as usize] = c;
                        }
                    } else {
                        for &q in &pat[k..k + r] {
                            out[q as usize] = self.colour()?;
                        }
                    }
                    k += r;
                    if k >= 63 {
                        break;
                    }
                }
                if k == 63 {
                    out[pat[63] as usize] = self.colour()?;
                }
            }
            5 => {
                let mut v = [0i32; 64];
                v[0] = self.bundles[IDC].next()?;
                let mut done = [0u8; 64];
                let nd = read_coefs(b, &mut v, &mut done);
                let q = b.read(4) as usize;
                dequant(&mut v, &done[..nd], &INTRA_QUANT[q]);
                let o = idct(&v);
                for (d, s) in out.iter_mut().zip(o) {
                    *d = s as u8;
                }
            }
            8 => {
                let c0 = self.colour()?;
                let c1 = self.colour()?;
                for row in 0..8 {
                    let m = self.bundles[PAT].next()?;
                    for col in 0..8 {
                        out[row * 8 + col] = if m >> col & 1 != 0 { c1 } else { c0 };
                    }
                }
            }
            9 => {
                for o in out.iter_mut() {
                    *o = self.colour()?;
                }
            }
            _ => return err("bad block type"),
        }
        Ok(())
    }

    /// Copy the motion-compensated 8×8 block from the previous frame.
    fn motion(&mut self, p: usize, bx: usize, by: usize, off: usize) -> Result<()> {
        let dx = self.bundles[XOFF].next()?;
        let dy = self.bundles[YOFF].next()?;
        let pl = &self.planes[p];
        let sx = (bx as i32 * 8 + dx).clamp(0, pl.stride as i32 - 8) as usize;
        let sy = (by as i32 * 8 + dy).clamp(0, pl.rows as i32 - 8) as usize;
        let s = pl.stride;
        let (src, dst) = (&self.prev[p], &mut self.cur[p]);
        for r in 0..8 {
            let so = (sy + r) * s + sx;
            dst[off + r * s..off + r * s + 8].copy_from_slice(&src[so..so + 8]);
        }
        Ok(())
    }

    fn block(&mut self, b: &mut Bits, p: usize, t: i32, bx: usize, by: usize, off: usize) -> Result<()> {
        let s = self.planes[p].stride;
        match t {
            0 => {
                let (src, dst) = (&self.prev[p], &mut self.cur[p]);
                for r in 0..8 {
                    let o = off + r * s;
                    dst[o..o + 8].copy_from_slice(&src[o..o + 8]);
                }
            }
            1 => {
                let st = self.bundles[SBT].next()?;
                let mut tmp = [0u8; 64];
                match st {
                    6 => tmp = [self.colour()?; 64],
                    3 | 5 | 8 | 9 => self.small(b, st, &mut tmp)?,
                    _ => return err("bad scaled sub-type"),
                }
                let dst = &mut self.cur[p];
                for y in 0..16 {
                    for x in 0..16 {
                        dst[off + y * s + x] = tmp[(y / 2) * 8 + x / 2];
                    }
                }
            }
            2 => self.motion(p, bx, by, off)?,
            4 => {
                self.motion(p, bx, by, off)?;
                let c = b.read(7) as i32;
                let mut res = [0i32; 64];
                read_residue(b, &mut res, c);
                let dst = &mut self.cur[p];
                for r in 0..8 {
                    for x in 0..8 {
                        let d = &mut dst[off + r * s + x];
                        *d = (*d as i32).wrapping_add(res[r * 8 + x]) as u8;
                    }
                }
            }
            6 => {
                let c = self.colour()?;
                let dst = &mut self.cur[p];
                for r in 0..8 {
                    dst[off + r * s..off + r * s + 8].fill(c);
                }
            }
            7 => {
                self.motion(p, bx, by, off)?;
                let mut v = [0i32; 64];
                v[0] = self.bundles[NDC].next()?;
                let mut done = [0u8; 64];
                let nd = read_coefs(b, &mut v, &mut done);
                let q = b.read(4) as usize;
                dequant(&mut v, &done[..nd], &INTER_QUANT[q]);
                let o = idct(&v);
                let dst = &mut self.cur[p];
                for r in 0..8 {
                    for x in 0..8 {
                        let d = &mut dst[off + r * s + x];
                        *d = (*d as i32).wrapping_add(o[r * 8 + x]) as u8;
                    }
                }
            }
            3 | 5 | 8 | 9 => {
                let mut tmp = [0u8; 64];
                self.small(b, t, &mut tmp)?;
                let dst = &mut self.cur[p];
                for r in 0..8 {
                    dst[off + r * s..off + r * s + 8].copy_from_slice(&tmp[r * 8..r * 8 + 8]);
                }
            }
            _ => return err("bad block type"),
        }
        Ok(())
    }
}

/// Work-list entry kinds.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    G20,
    G16,
    Q4,
    S1,
    Dead,
}

/// The work list: appended at the end, inserted at the front.
struct List {
    e: [(Kind, u8); 256],
    start: usize,
    end: usize,
}

impl List {
    fn new(init: &[(Kind, u8)]) -> List {
        let mut l = List {
            e: [(Kind::Dead, 0); 256],
            start: 128,
            end: 128,
        };
        for &x in init {
            l.push_back(x);
        }
        l
    }
    fn push_back(&mut self, x: (Kind, u8)) {
        self.e[self.end] = x;
        self.end += 1;
    }
    fn push_front(&mut self, x: (Kind, u8)) {
        self.start -= 1;
        self.e[self.start] = x;
    }
}

/// Walk the list for one bit plane; `value(b, j)` decodes coefficient `j`
/// and returns false to stop everything.
fn walk(b: &mut Bits, l: &mut List, mut value: impl FnMut(&mut Bits, usize) -> bool) -> bool {
    let mut i = l.start;
    while i < l.end {
        let (kind, c) = l.e[i];
        if kind == Kind::Dead || !b.bit() {
            i += 1;
            continue;
        }
        let c = c as usize;
        match kind {
            Kind::G20 | Kind::Q4 => {
                if kind == Kind::G20 {
                    l.e[i] = (Kind::G16, (c + 4) as u8);
                } else {
                    l.e[i] = (Kind::Dead, 0);
                    i += 1;
                }
                for j in c..c + 4 {
                    if b.bit() {
                        l.push_front((Kind::S1, j as u8));
                    } else if !value(b, j) {
                        return false;
                    }
                }
            }
            Kind::G16 => {
                l.e[i] = (Kind::Q4, c as u8);
                for k in 1..4 {
                    l.push_back((Kind::Q4, (c + 4 * k) as u8));
                }
            }
            Kind::S1 => {
                l.e[i] = (Kind::Dead, 0);
                i += 1;
                if !value(b, c) {
                    return false;
                }
            }
            Kind::Dead => unreachable!(),
        }
    }
    true
}

/// Coefficients 1..63 by bit planes; returns the number of decoded scan
/// indices written to `done`.
fn read_coefs(b: &mut Bits, v: &mut [i32; 64], done: &mut [u8; 64]) -> usize {
    let mut l = List::new(&[
        (Kind::G20, 4),
        (Kind::G20, 24),
        (Kind::G20, 44),
        (Kind::S1, 1),
        (Kind::S1, 2),
        (Kind::S1, 3),
    ]);
    let nb = b.read(4) as i32;
    let mut nd = 0;
    for plane in (0..nb).rev() {
        walk(b, &mut l, |b, j| {
            let val = if plane == 0 {
                if b.bit() { -1 } else { 1 }
            } else {
                let m = b.read(plane as u32) as i32 + (1 << plane);
                if b.bit() { -m } else { m }
            };
            v[SCAN[j] as usize] = val;
            if nd < 64 {
                done[nd] = j as u8;
                nd += 1;
            }
            true
        });
    }
    nd
}

fn dequant(v: &mut [i32; 64], done: &[u8], q: &[i32; 64]) {
    v[0] = v[0].wrapping_mul(q[0]) >> 11;
    for &j in done {
        let p = SCAN[j as usize] as usize;
        v[p] = v[p].wrapping_mul(q[j as usize]) >> 11;
    }
}

/// Residue block with budget `c`.
fn read_residue(b: &mut Bits, res: &mut [i32; 64], mut c: i32) {
    let mut l = List::new(&[(Kind::G20, 4), (Kind::G20, 24), (Kind::G20, 44), (Kind::Q4, 0)]);
    let mut sig: Vec<u8> = Vec::with_capacity(64);
    let mut mask = 1i32 << b.read(3);
    while mask >= 1 {
        for &p in &sig {
            if b.bit() {
                let v = &mut res[p as usize];
                if *v < 0 {
                    *v -= mask;
                } else {
                    *v += mask;
                }
                c -= 1;
                if c < 0 {
                    return;
                }
            }
        }
        let go = walk(b, &mut l, |b, j| {
            let p = SCAN[j] as usize;
            res[p] = if b.bit() { -mask } else { mask };
            sig.push(p as u8);
            c -= 1;
            c >= 0
        });
        if !go {
            return;
        }
        mask /= 2;
    }
}

#[inline]
fn m(k: i32, x: i32) -> i32 {
    k.wrapping_mul(x) >> 11
}

#[inline]
fn t8(s: [i32; 8]) -> [i32; 8] {
    let a0 = s[0].wrapping_add(s[4]);
    let a1 = s[0].wrapping_sub(s[4]);
    let a2 = s[2].wrapping_add(s[6]);
    let a3 = m(2896, s[2].wrapping_sub(s[6]));
    let a4 = s[5].wrapping_add(s[3]);
    let a5 = s[5].wrapping_sub(s[3]);
    let a6 = s[1].wrapping_add(s[7]);
    let a7 = s[1].wrapping_sub(s[7]);
    let b0 = a4.wrapping_add(a6);
    let b1 = m(3784, a5.wrapping_add(a7));
    let b2 = m(-5352, a5).wrapping_sub(b0).wrapping_add(b1);
    let b3 = m(2896, a6.wrapping_sub(a4)).wrapping_sub(b2);
    let b4 = m(2217, a7).wrapping_add(b3).wrapping_sub(b1);
    let e02 = a0.wrapping_add(a2);
    let f02 = a0.wrapping_sub(a2);
    let g = a1.wrapping_add(a3).wrapping_sub(a2);
    let h = a1.wrapping_sub(a3).wrapping_add(a2);
    [
        e02.wrapping_add(b0),
        g.wrapping_add(b2),
        h.wrapping_add(b3),
        f02.wrapping_sub(b4),
        f02.wrapping_add(b4),
        h.wrapping_sub(b3),
        g.wrapping_sub(b2),
        e02.wrapping_sub(b0),
    ]
}

/// Inverse transform: columns, then rows with (d + 127) >> 8.
fn idct(v: &[i32; 64]) -> [i32; 64] {
    let mut u = [0i32; 64];
    for x in 0..8 {
        let d = t8(std::array::from_fn(|r| v[r * 8 + x]));
        for r in 0..8 {
            u[r * 8 + x] = d[r];
        }
    }
    let mut o = [0i32; 64];
    for y in 0..8 {
        let d = t8(std::array::from_fn(|c| u[y * 8 + c]));
        for c in 0..8 {
            o[y * 8 + c] = d[c].wrapping_add(127) >> 8;
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_widths() {
        assert_eq!(lw(80), 10);
        assert_eq!(lw(80 * 64), 13);
        assert_eq!(lw(40 * 64), 12);
        assert_eq!(lw(40 * 8), 10);
        assert_eq!(lw(80 * 48), 13);
    }

    #[test]
    fn trees_are_complete() {
        for t in 0..16 {
            let k: f64 = (0..16).map(|s| 0.5f64.powi(TREE_LENGTHS[t][s] as i32)).sum();
            assert_eq!(k, 1.0, "tree {t}");
        }
    }

    #[test]
    fn dc_only_idct_is_flat() {
        let mut v = [0i32; 64];
        v[0] = 1024;
        let o = idct(&v);
        assert!(o.iter().all(|&x| x == o[0]));
    }
}
