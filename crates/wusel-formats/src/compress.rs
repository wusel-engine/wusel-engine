//! LZ77 + adaptive Huffman decompressor used for map and savegame chunks.
//! Ported from Settlers.ts (MIT, Thomas Zeugner) — see NOTICE.md.

use crate::{Error, Result};

const SYMBOLS: usize = 274;
const LENGTH_BITS: [u32; 8] = [1, 2, 3, 4, 5, 6, 7, 8];
const LENGTH_BASE: [u32; 8] = [0x008, 0x00A, 0x00E, 0x016, 0x026, 0x046, 0x086, 0x106];
const DIST_BITS: [u32; 8] = [0, 0, 1, 2, 3, 4, 5, 6];
const DIST_BASE: [u32; 8] = [0x00, 0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40];
const DEFAULT_CODE_BITS: [u32; 16] = [2, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 5, 5, 5];
const DEFAULT_CODE_BASE: [u32; 16] = [
    0x0, 0x4, 0xC, 0x14, 0x24, 0x34, 0x44, 0x54, 0x64, 0x74, 0x84, 0x94, 0xA4, 0xB4, 0xD4, 0xF4,
];

/// End-of-block / end-of-stream code.
const CODE_END: u32 = 0x111;
/// Rebuild the symbol order and read a new code-length table.
const CODE_NEW_TABLE: u32 = 0x110;

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u64,
    len: i32,
}

impl<'a> BitReader<'a> {
    fn read(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        while self.len < n as i32 && self.pos < self.data.len() {
            self.buf |= (self.data[self.pos] as u64) << (56 - self.len);
            self.pos += 1;
            self.len += 8;
        }
        let v = (self.buf >> (64 - n)) as u32;
        self.buf <<= n;
        self.len -= n as i32;
        v
    }

    fn eof(&self) -> bool {
        self.pos >= self.data.len() && self.len <= 0
    }

    /// Drop the bit buffer, giving back whole unread bytes.
    fn realign(&mut self) {
        self.pos -= (self.len.max(0) >> 3) as usize;
        self.len = 0;
        self.buf = 0;
    }

    fn left(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }
}

struct SymbolOrder {
    counts: [i32; SYMBOLS],
    order: [u32; SYMBOLS],
}

impl SymbolOrder {
    fn new() -> Self {
        let mut order = [0u32; SYMBOLS];
        let mut n = 0;
        let mut push = |v: u32, order: &mut [u32; SYMBOLS]| {
            order[n] = v;
            n += 1;
        };
        for i in 0..16 {
            push(0x100 + i, &mut order);
        }
        for v in [0, 32, 48, 255] {
            push(v, &mut order);
        }
        for v in 1..=273u32 {
            if !(v == 32 || v == 48 || v == 255 || (0x100..0x110).contains(&v)) {
                push(v, &mut order);
            }
        }
        debug_assert_eq!(n, SYMBOLS);
        Self {
            counts: [0; SYMBOLS],
            order,
        }
    }

    /// Order symbols by descending frequency (ties: higher symbol first),
    /// then halve all frequencies.
    fn rebuild(&mut self) {
        let key = |x: u32, c: &[i32; SYMBOLS]| -> i64 {
            c[x as usize].wrapping_shl(16).wrapping_add(x as i32) as i64
        };
        let mut idx: Vec<u32> = (0..SYMBOLS as u32).collect();
        idx.sort_by_key(|&x| std::cmp::Reverse(key(x, &self.counts)));
        self.order.copy_from_slice(&idx);
        for c in &mut self.counts {
            *c /= 2;
        }
    }
}

/// Decompress `input` into exactly `out_len` bytes.
pub fn decompress(input: &[u8], out_len: usize) -> Result<Vec<u8>> {
    let mut bits = BitReader {
        data: input,
        pos: 0,
        buf: 0,
        len: 0,
    };
    let mut out: Vec<u8> = Vec::with_capacity(out_len);
    let mut code_bits = DEFAULT_CODE_BITS;
    let mut code_base = DEFAULT_CODE_BASE;
    let mut syms = SymbolOrder::new();
    let err = |m: String| Err(Error::Invalid(format!("decompress: {m}")));

    while !bits.eof() {
        let ty = bits.read(4) as usize;
        let mut index = code_base[ty];
        if code_bits[ty] > 0 {
            index += bits.read(code_bits[ty]);
        }
        if index as usize >= SYMBOLS {
            return err(format!("code index {index} out of range"));
        }
        let sym = syms.order[index as usize];
        syms.counts[sym as usize] += 1;

        if sym < 0x100 {
            if out.len() >= out_len {
                return err("output overflow".into());
            }
            out.push(sym as u8);
        } else if sym == CODE_NEW_TABLE {
            syms.rebuild();
            let mut len: i32 = 0;
            let mut base = 0u32;
            for i in 0..16 {
                len -= 1;
                loop {
                    len += 1;
                    if bits.read(1) != 0 {
                        break;
                    }
                    if bits.eof() {
                        return err("truncated code table".into());
                    }
                }
                code_bits[i] = len as u32;
                code_base[i] = base;
                base += 1 << len;
            }
        } else if sym == CODE_END {
            if bits.left() > 2 {
                // an end code inside the stream: continue with the next block
                if out.len() >= out_len {
                    return err("end code with input left but output full".into());
                }
                bits.realign();
            } else {
                break;
            }
        } else {
            let mut length = 4usize;
            if sym < 0x108 {
                length += (sym - 0x100) as usize;
            } else {
                let i = (sym - 0x108) as usize;
                length += (LENGTH_BASE[i] + bits.read(LENGTH_BITS[i])) as usize;
            }
            let di = bits.read(3) as usize;
            let dbits = DIST_BITS[di] + 1;
            let hi = bits.read(8);
            let lo = bits.read(dbits);
            let dist = ((lo | (hi << dbits)) + (DIST_BASE[di] << 9)) as usize;
            if dist == 0 {
                return err(format!("zero distance at output {}", out.len()));
            }
            if out.len() + length > out_len {
                return err("copy overflows output".into());
            }
            // A few preview chunks reference bytes before the start of the
            // output; those read as zero.
            let start = out.len() as isize - dist as isize;
            for k in 0..length as isize {
                let p = start + k;
                let b = if p < 0 { 0 } else { out[p as usize] };
                out.push(b);
            }
        }
    }
    if out.len() != out_len {
        log::warn!("decompress: produced {} of {} bytes", out.len(), out_len);
        out.resize(out_len, 0);
    }
    Ok(out)
}
