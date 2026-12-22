// SPDX-License-Identifier: GPL-3.0-or-later
//! The reader.

use crate::tables::*;
use crate::{Error, Limits};

/// The input as a stream of bits, the highest bit of each byte first.
struct Bits<'a> {
    data: &'a [u8],
    /// Next byte to load.
    next: usize,
    /// The loaded bits, the next one at the top.
    buffer: u64,
    /// How many bits of `buffer` count; negative after reading past the end.
    left: i32,
}

impl Bits<'_> {
    /// Load at least 56 bits, or all that remain. Enough for any symbol with its extra bits.
    #[inline(always)]
    fn refill(&mut self) {
        if let Some(bytes) = self.data.get(self.next..self.next + 8) {
            let word = u64::from_be_bytes(bytes.try_into().unwrap());
            // Bits below `left` may already be there from last time; they are the same ones.
            self.buffer |= word >> self.left;
            self.next += (63 - self.left as usize) >> 3;
            self.left |= 56;
        } else {
            self.refill_at_end();
        }
    }

    #[cold]
    fn refill_at_end(&mut self) {
        while self.left <= 56 && self.next < self.data.len() {
            self.buffer |= (self.data[self.next] as u64) << (56 - self.left);
            self.next += 1;
            self.left += 8;
        }
    }

    /// `count` may be 0. Past the end this gives zeros and `left` becomes negative.
    #[inline(always)]
    fn take(&mut self, count: u32) -> usize {
        let value = (self.buffer >> 1) >> (63 - count);
        self.buffer <<= count;
        self.left -= count as i32;
        value as usize
    }
}

/// Unpack `data` into exactly `expected_len` bytes, the size that the chunk's header gives.
///
/// Damaged data gives an error, never a panic, and takes time in proportion to its size.
pub fn decompress(data: &[u8], expected_len: usize, limits: Limits) -> Result<Vec<u8>, Error> {
    match decompress_lossy(data, expected_len, limits) {
        (out, None) => Ok(out),
        (_, Some(error)) => Err(error),
    }
}

/// Like [`decompress`], but damaged data also gives what could be unpacked before the damage:
/// other people's map tools do not always write what the original expects.
pub fn decompress_lossy(
    data: &[u8],
    expected_len: usize,
    limits: Limits,
) -> (Vec<u8>, Option<Error>) {
    let limit = limits.max_output.min(max_output(data.len()));
    if expected_len > limit {
        return (Vec::new(), Some(Error::TooLarge { expected: expected_len, limit }));
    }
    let mut out = vec![0u8; expected_len];
    let mut len = 0;
    let error = unpack(data, &mut out, &mut len, limits).err();
    out.truncate(len);
    (out, error)
}

/// Fill `out`; `written` counts the bytes that are done, also when this fails.
fn unpack(data: &[u8], out: &mut [u8], written: &mut usize, limits: Limits) -> Result<(), Error> {
    let expected_len = out.len();
    let mut len = 0;
    let mut rebuilds = 0;
    let mut tables = Tables::new();
    let mut bits = Bits { data, next: 0, buffer: 0, left: 0 };

    // One round per block. The tables and the output so far stay valid from block to block.
    while bits.next < data.len() || bits.left > 0 {
        loop {
            if bits.left < 40 {
                bits.refill();
            }
            let group = tables.groups[bits.take(4)];
            let place = group.start + bits.take(group.width);
            let Some(&symbol) = tables.order.get(place) else {
                return Err(if bits.left < 0 { Error::Truncated } else { Error::BadCode });
            };
            let symbol = symbol as usize;
            tables.count[symbol] += 1;

            if symbol < MATCH {
                if bits.left < 0 {
                    return Err(Error::Truncated);
                }
                let Some(byte) = out.get_mut(len) else {
                    return Err(Error::TooLong { expected: expected_len });
                };
                *byte = symbol as u8;
                len += 1;
                *written = len;
            } else if symbol < REBUILD {
                let (extra, shortest) = LENGTHS[symbol - MATCH];
                let length = shortest + bits.take(extra);
                let (extra, nearest) = DISTANCES[bits.take(3)];
                let distance = nearest + bits.take(extra);
                if bits.left < 0 {
                    return Err(Error::Truncated);
                }
                if distance == 0 {
                    return Err(Error::BadDistance);
                }
                if length > expected_len - len {
                    return Err(Error::TooLong { expected: expected_len });
                }
                copy_match(out, len, distance, length);
                len += length;
                *written = len;
            } else if symbol == REBUILD {
                rebuilds += 1;
                if rebuilds > limits.max_rebuilds {
                    return Err(Error::TooManyRebuilds { limit: limits.max_rebuilds });
                }
                tables.sort();
                let widths = read_widths(&mut bits)?;
                tables.set_widths(&widths);
            } else {
                // the end symbol
                if bits.left < 0 {
                    return Err(Error::Truncated);
                }
                break;
            }
        }
        // The next block starts with a whole byte.
        bits.take(bits.left as u32 % 8);
    }
    if len < expected_len {
        return Err(Error::TooShort { expected: expected_len, got: len });
    }
    Ok(())
}

/// The most bytes that `packed` bytes can hold: the longest match takes at least a group
/// number, 8 bits of length and 12 bits of distance.
fn max_output(packed: usize) -> usize {
    (packed / 3 + 1).saturating_mul(MAX_MATCH)
}

/// Each group is at least as wide as the one before: zeros count the difference, a one ends it.
fn read_widths(bits: &mut Bits) -> Result<[u8; GROUPS], Error> {
    // 16 ones and at most 8 zeros
    bits.refill();
    let mut width = 0;
    let mut widths = [0; GROUPS];
    for entry in &mut widths {
        while bits.take(1) == 0 {
            if bits.left < 0 {
                return Err(Error::Truncated);
            }
            width += 1;
            if width > MAX_WIDTH as u8 {
                return Err(Error::BadWidths);
            }
        }
        *entry = width;
    }
    if bits.left < 0 {
        return Err(Error::Truncated);
    }
    Ok(widths)
}

/// Append `length` bytes from `distance` back. The caller has checked that they fit.
#[inline(always)]
fn copy_match(out: &mut [u8], at: usize, distance: usize, length: usize) {
    // Most matches are short: copy a fixed 16 bytes and let the next symbol overwrite the rest.
    if length <= 16
        && distance >= 16
        && let Some(from) = at.checked_sub(distance)
        && at + 16 <= out.len()
    {
        let bytes: [u8; 16] = out[from..from + 16].try_into().unwrap();
        out[at..at + 16].copy_from_slice(&bytes);
    } else {
        copy_any(out, at, distance, length);
    }
}

fn copy_any(out: &mut [u8], mut at: usize, distance: usize, length: usize) {
    let end = at + length;
    if distance > at {
        // Some original files refer to a place before the first byte and expect zeros. The
        // short copy above may have left something here.
        let zeros = (distance - at).min(length);
        out[at..at + zeros].fill(0);
        at += zeros;
    }
    if at == end {
        return;
    }
    let from = at - distance;
    if distance == 1 {
        let byte = out[from];
        out[at..end].fill(byte);
        return;
    }
    // A match may reach into its own output, which repeats the last `distance` bytes. Each
    // round doubles what can be copied at once.
    while at < end {
        let step = (at - from).min(end - at);
        out.copy_within(from..from + step, at);
        at += step;
    }
}
