// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests without game files.

use std::time::{Duration, Instant};
use wusel_lzhl::{Error, Limits, compress, decompress};

/// A small random generator, so that every run tests the same data.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) as usize) % n
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| (self.next() >> 40) as u8).collect()
    }
}

fn text(len: usize, random: &mut Random) -> Vec<u8> {
    let words =
        ["settler ", "wood ", "stone ", "the ", "a ", "castle, ", "is built. ", "Trojans\r\n"];
    let mut text = Vec::new();
    while text.len() < len {
        text.extend_from_slice(words[random.below(words.len())].as_bytes());
    }
    text.truncate(len);
    text
}

/// Four bytes per tile that change slowly, like a landscape.
fn tiles(len: usize, random: &mut Random) -> Vec<u8> {
    let mut tile = [100u8, 16, 0, 0];
    let mut out = Vec::new();
    while out.len() < len {
        if random.below(3) == 0 {
            tile[0] = tile[0].wrapping_add(random.below(5) as u8).wrapping_sub(2);
        }
        if random.below(20) == 0 {
            tile[1] = random.below(8) as u8 * 16;
        }
        out.extend_from_slice(&tile);
    }
    out.truncate(len);
    out
}

/// Pack and unpack; the packed size.
fn check(data: &[u8]) -> usize {
    let packed = compress(data);
    let back = decompress(&packed, data.len(), Limits::default());
    assert!(back.as_deref() == Ok(data), "{} bytes: {:?}", data.len(), back.err());
    packed.len()
}

#[test]
fn every_length_up_to_2000() {
    let mut random = Random(1);
    let noise = random.bytes(2000);
    let words = text(2000, &mut random);
    let periodic: Vec<u8> = (0..2000).map(|i| [7, 0, 0, 200, 31][i % 5]).collect();
    for len in 0..=2000 {
        check(&noise[..len]);
        check(&words[..len]);
        check(&periodic[..len]);
        check(&vec![len as u8; len]);
    }
}

#[test]
fn every_period() {
    let mut random = Random(2);
    // around the lengths where copying changes its method
    for period in (1..40).chain([255, 256, 257, 511, 512, 520, 521, 522, 1023, 1024, 40000]) {
        let part = random.bytes(period);
        let data: Vec<u8> = part.iter().copied().cycle().take(period * 2 + 3000).collect();
        let packed = check(&data);
        assert!(packed < period * 9 / 8 + 200, "period {period}: {packed}");
    }
}

#[test]
fn large_data() {
    let mut random = Random(3);
    // noise gets longer, but only by the codes that are not bytes
    let noise = random.bytes(300_000);
    assert!(check(&noise) < 309_000);
    // 521 bytes in 3 bytes are the best possible
    assert!(check(&vec![0; 300_000]) < 2_100);
    let words = text(300_000, &mut random);
    assert!(check(&words) < 60_000);
    let land = tiles(1_000_000, &mut random);
    assert!(check(&land) < 250_000);
    // few different bytes, no matches worth mentioning
    let few: Vec<u8> = random.bytes(300_000).iter().map(|b| b.leading_zeros() as u8).collect();
    check(&few);
}

/// A repeat is found up to the largest distance and not beyond.
#[test]
fn window() {
    let mut random = Random(4);
    for distance in [65533, 65534, 65535, 65536, 65537, 131072] {
        let part = random.bytes(distance);
        let data = [&part[..], &part[..2000]].concat();
        let extra = check(&data) - check(&part);
        assert_eq!(extra < 100, distance <= 65534, "distance {distance}: {extra} bytes more");
    }
}

/// Blocks hold 4,000,000 bytes, and what was learnt carries over to the next one.
#[test]
fn several_blocks() {
    let mut random = Random(5);
    let land = tiles(8_100_000, &mut random);
    for len in [3_999_999, 4_000_000, 4_000_001, 4_000_003, 4_194_304, 8_000_000, 8_100_000] {
        check(&land[..len]);
    }
    // One long run: the match at the border must end there and a new one start.
    check(&vec![9; 4_000_100]);
}

/// Known bits, written by hand from the format's rules.
#[test]
fn fixed_streams() {
    let read = |bits: &str, len| {
        let bits: Vec<u8> = bits.bytes().filter(|b| *b != b' ').map(|b| b - b'0').collect();
        let bytes: Vec<u8> = bits
            .chunks(8)
            .map(|c| c.iter().enumerate().fold(0, |byte, (i, bit)| byte | bit << (7 - i)))
            .collect();
        decompress(&bytes, len, Limits::default())
    };
    const END: &str = "1111 11101"; // place 273 = 244 + 29
    // place 16 = group 2 (12..20) + 4: byte 0; place 17: byte 32
    assert_eq!(read(&format!("0010 100 0010 101 {END}"), 2), Ok(vec![0, 32]));
    // byte 48, then length 4 (place 0) from 1 back
    let run = "0010 110 0000 00 000 00000000 1";
    assert_eq!(read(&format!("{run} {END}"), 5), Ok(vec![48; 5]));
    // length 5 (place 1) from 3 back after one byte: two zeros, then that byte
    let early = "0010 110 0000 01 000 00000001 1";
    assert_eq!(read(&format!("{early} {END}"), 6), Ok(vec![48, 0, 0, 48, 0, 0]));
    // distance 0
    let itself = "0010 110 0000 00 000 00000000 0";
    assert_eq!(read(&format!("{itself} {END}"), 5), Err(Error::BadDistance));
    assert_eq!(read(&format!("{run} {END}"), 6), Err(Error::TooShort { expected: 6, got: 5 }));
    assert_eq!(read(&format!("{run} {END}"), 4), Err(Error::TooLong { expected: 4 }));
    assert_eq!(read(run, 5), Err(Error::Truncated));
    // place 274 does not exist
    assert_eq!(read("1111 11110 0000000", 1), Err(Error::BadCode));
    // rebuild (place 272), group 0 with 9 bits
    assert_eq!(read("1111 11100 000000000 1 000000", 1), Err(Error::BadWidths));
    // After a rebuild the order is: 272 (seen once), 273, 271, 270 …, so with all groups but
    // the first ones 5 bits wide, END is place 1: group 0 of 1 bit, second place.
    let rebuild = "1111 11100 01 00001 11111111111111";
    assert_eq!(read(&format!("{rebuild} 0000 1"), 0), Ok(vec![]));
    assert_eq!(read("", 0), Ok(vec![]));
    assert_eq!(read("", 1), Err(Error::TooShort { expected: 1, got: 0 }));
}

#[test]
fn limits() {
    let packed = compress(&[1; 1000]);
    let small = Limits { max_output: 999, ..Limits::default() };
    let error = decompress(&packed, 1000, small);
    assert_eq!(error, Err(Error::TooLarge { expected: 1000, limit: 999 }));
    // A size that the data cannot hold is refused before allocating it.
    let all = Limits { max_output: usize::MAX, max_rebuilds: usize::MAX };
    assert!(matches!(decompress(&packed, usize::MAX, all), Err(Error::TooLarge { .. })));

    let packed = compress(&Random(6).bytes(20_000));
    let none = Limits { max_rebuilds: 3, ..Limits::default() };
    assert_eq!(decompress(&packed, 20_000, none), Err(Error::TooManyRebuilds { limit: 3 }));
}

/// Damage of every kind: an error or wrong bytes, but no panic and no long wait.
#[test]
fn damaged_data() {
    let mut random = Random(7);
    let originals = [
        text(30_000, &mut random),
        tiles(60_000, &mut random),
        random.bytes(6_000),
        vec![0; 50_000],
    ];
    let mut slowest = Duration::ZERO;
    let (mut errors, mut runs) = (0, 0);
    for original in &originals {
        let packed = compress(original);
        for round in 0..5000 {
            let mut bad = packed.clone();
            let mut len = original.len();
            match round % 5 {
                0 => {
                    let at = random.below(bad.len());
                    bad[at] ^= 1 << random.below(8);
                }
                1 => bad.truncate(random.below(packed.len())),
                2 => {
                    for _ in 0..10 {
                        let at = random.below(bad.len());
                        bad[at] = random.next() as u8;
                    }
                }
                3 => {
                    let from = random.below(bad.len());
                    bad.drain(from..(from + 1 + random.below(20)).min(packed.len()));
                }
                _ => len = random.below(2 * len),
            }
            let start = Instant::now();
            let result = decompress(&bad, len, Limits::default());
            slowest = slowest.max(start.elapsed());
            runs += 1;
            match result {
                Ok(out) => assert_eq!(out.len(), len),
                Err(_) => errors += 1,
            }
        }
    }
    for _ in 0..20_000 {
        let len = random.below(300);
        let noise = random.bytes(len);
        let _ = decompress(&noise, random.below(4000), Limits::default());
    }
    println!("{runs} damaged inputs, {errors} errors, slowest {slowest:?}");
    // every truncated one and every wrong size
    assert!(errors > runs * 2 / 5 - 10);
    assert!(slowest < Duration::from_secs(1));
}

/// Data made to be slow: the time must grow with the size only.
#[test]
fn slow_data() {
    // Nothing but rebuilds: place 272, then, as the first in the order, group 0.
    let widths = "1 00001 11111111111111"; // 0, 4, 4 …
    let mut bits = format!("111111100{widths}");
    let one = format!("0000{widths}");
    while bits.len() < 8 * 1_000_000 {
        bits.push_str(&one);
    }
    let bits: Vec<u8> = bits.bytes().filter(|b| *b != b' ').map(|b| b - b'0').collect();
    let bytes: Vec<u8> =
        bits.chunks_exact(8).map(|c| c.iter().fold(0, |byte, bit| byte << 1 | bit)).collect();
    let start = Instant::now();
    let error = decompress(&bytes, 1000, Limits::default());
    println!("only rebuilds: {:?}", start.elapsed());
    assert_eq!(error, Err(Error::TooManyRebuilds { limit: 1 << 16 }));
    assert!(start.elapsed() < Duration::from_secs(5));

    // For the writer: many candidates with long common starts.
    let mut random = Random(8);
    let part: Vec<u8> = random.bytes(100);
    let mut nasty = Vec::new();
    while nasty.len() < 1_000_000 {
        nasty.extend_from_slice(&part[..90 + random.below(10)]);
        nasty.push(random.next() as u8);
    }
    let two: Vec<u8> = random.bytes(1_000_000).iter().map(|b| b & 1).collect();
    for (name, data) in [("near repeats", nasty), ("two values", two)] {
        let start = Instant::now();
        let packed = compress(&data);
        println!("{name}: {} → {} in {:?}", data.len(), packed.len(), start.elapsed());
        assert!(start.elapsed() < Duration::from_secs(20));
        check(&data);
    }
}
