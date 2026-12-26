// SPDX-License-Identifier: GPL-3.0-or-later

//! FNV-1a, the hash of states, files and orders, in larger steps than byte by byte: most of a
//! state are small numbers with zeros behind them, and those need one multiplication together.

use serde::Serialize;
use std::io::{BufWriter, Write};

/// Where it begins.
pub const START: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0100_0000_01b3;
const PRIME_4: u64 = PRIME.wrapping_pow(4);
const PRIME_8: u64 = PRIME.wrapping_pow(8);

/// The hash of what came before, and of these behind it.
#[inline]
pub fn fnv(mut hash: u64, bytes: &[u8]) -> u64 {
    let (words, rest) = bytes.as_chunks::<8>();
    for word in words {
        let word = u64::from_le_bytes(*word);
        if word == 0 {
            hash = hash.wrapping_mul(PRIME_8);
            continue;
        }
        for half in [word as u32, (word >> 32) as u32] {
            if half < 256 {
                hash = (hash ^ u64::from(half)).wrapping_mul(PRIME_4);
            } else {
                hash = half.to_le_bytes().iter().fold(hash, step);
            }
        }
    }
    rest.iter().fold(hash, step)
}

#[inline]
fn step(hash: u64, byte: &u8) -> u64 {
    (hash ^ u64::from(*byte)).wrapping_mul(PRIME)
}

/// The hash of everything that is written into it.
struct Sum(u64);

impl Write for Sum {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 = fnv(self.0, bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The hash of `value` as it would be saved, without having all of that in memory at once.
pub fn of(value: &impl Serialize) -> u64 {
    let mut out = BufWriter::with_capacity(1 << 15, Sum(START));
    bincode::serialize_into(&mut out, value).expect("a state can be written");
    let Ok(sum) = out.into_inner() else { unreachable!("nothing goes wrong with a sum") };
    sum.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(hash: u64, bytes: &[u8]) -> u64 {
        bytes.iter().fold(hash, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3))
    }

    #[test]
    fn known_values() {
        for (text, hash) in [("", START), ("a", 0xaf63_dc4c_8601_ec8c), ("foobar", 0x8594_4171_f739_67e8)] {
            assert_eq!(fnv(START, text.as_bytes()), hash, "{text}");
        }
    }

    /// Replays, savegames and other machines have the old values.
    #[test]
    fn large_steps_are_the_same_as_small_ones() {
        let mut dice = 1u32;
        let mut next = || {
            dice = dice.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            dice >> 16
        };
        // from hardly any zeros to hardly anything else, and each place in a word
        for zeros in [0, 30, 60, 90, 99] {
            let bytes: Vec<u8> = (0..4000).map(|_| if next() % 100 < zeros { 0 } else { next() as u8 }).collect();
            for (from, len) in (0..17).flat_map(|from| (0..40).chain([700, 3000]).map(move |len| (from, len))) {
                let part = &bytes[from..from + len];
                assert_eq!(fnv(START ^ 7, part), plain(START ^ 7, part), "{zeros} {from} {len}");
            }
        }
        let numbers: Vec<u32> = (0..20_000).map(|_| next() % 300).collect();
        let value = (numbers, "text", 5u8, vec![0u16; 40_001], Some(1i64 << 40));
        assert_eq!(of(&value), plain(START, &bincode::serialize(&value).unwrap()));
    }
}
