// SPDX-License-Identifier: GPL-3.0-or-later
//! Every chunk of the maps and savegames below the folder in `WUSEL_DATA`: of forty of them from
//! all folders, with `WUSEL_DEEP=1` of all.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use wusel_formats::{crypt::AraCrypt, map::MapFile};
use wusel_lzhl::{Limits, compress, decompress};

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files);
        } else if let Some(end) = path.extension()
            && ["map", "edm", "sav"].iter().any(|e| end.eq_ignore_ascii_case(e))
        {
            files.push(path);
        }
    }
}

fn files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    match std::env::var_os("WUSEL_DATA") {
        Some(dir) => collect(Path::new(&dir), &mut files),
        None => println!("skipped: WUSEL_DATA is not set"),
    }
    files.sort();
    files
}

/// Kind, unpacked size (none if stored) and payload of all chunks. The end chunk, which has a
/// payload too, is not in the list of `MapFile`.
fn payloads(map: &MapFile) -> Vec<(u32, Option<usize>, &[u8])> {
    let mut all: Vec<_> =
        map.chunks.iter().map(|c| (c.kind, c.unpacked_len, map.packed(c))).collect();
    let end = map.chunks.last().map_or(8, |c| c.offset + c.packed_len);
    let header = AraCrypt::decrypt_map(&map.data[end..end + 24]);
    let field = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().unwrap());
    assert_eq!(field(0), 0, "an end chunk");
    let unpacked = field(8);
    let payload = &map.data[end + 24..][..field(4) as usize];
    all.push((0, (unpacked != u32::MAX).then_some(unpacked as usize), payload));
    all
}

#[derive(Default, Clone, Copy)]
struct Sum {
    chunks: usize,
    unpacked: usize,
    original: usize,
    ours: usize,
}

#[test]
fn all_chunks() {
    let files = files();
    let step = if std::env::var_os("WUSEL_DEEP").is_some() { 1 } else { (files.len() / 40).max(1) };
    let files: Vec<PathBuf> = files.into_iter().step_by(step).collect();
    let next = AtomicUsize::new(0);
    let sums = Mutex::new(BTreeMap::<u32, Sum>::new());
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(6);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(path) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let map = MapFile::open(path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
                    for (kind, len, packed) in payloads(&map) {
                        // Stored chunks have nothing to unpack, but serve as data to pack.
                        let data = match len {
                            Some(len) => {
                                let ours = decompress(packed, len, Limits::default());
                                ours.unwrap_or_else(|e| panic!("{path:?}: {e}"))
                            }
                            None => packed.to_vec(),
                        };
                        let again = compress(&data);
                        let ours = decompress(&again, data.len(), Limits::default());
                        assert!(ours.is_ok_and(|d| d == data), "{path:?}");
                        // all filler chunks in one line
                        let kind = kind.min(512);
                        let mut sums = sums.lock().unwrap();
                        let sum = sums.entry(kind).or_default();
                        sum.chunks += 1;
                        sum.unpacked += data.len();
                        sum.original += packed.len();
                        sum.ours += again.len();
                    }
                }
            });
        }
    });
    let sums = sums.into_inner().unwrap();
    let mut all = Sum::default();
    println!("{} files\nkind chunks   unpacked   original       ours", files.len());
    for (kind, sum) in &sums {
        let Sum { chunks, unpacked, original, ours } = *sum;
        println!("{kind:4} {chunks:6} {unpacked:10} {original:10} {ours:10}");
        all.chunks += chunks;
        all.unpacked += unpacked;
        all.original += original;
        all.ours += ours;
    }
    let ratio = all.ours as f64 / all.original.max(1) as f64;
    println!("all  {:6} {:10} {:10} {:10}", all.chunks, all.unpacked, all.original, all.ours);
    println!("ours / original: {ratio:.4}");
    assert!(ratio < 0.9, "packed worse than expected");
}

/// Damage to real chunks: no panic, no long wait.
#[test]
fn damaged_chunks() {
    let mut state = 0x1234_5678_9ABC_DEFu64;
    let mut random = |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 32) as usize % n
    };
    let (mut runs, mut errors, mut slowest) = (0, 0, Duration::ZERO);
    for path in files().iter().step_by(25) {
        let map = MapFile::open(path).unwrap();
        for chunk in map.chunks.iter().filter(|c| c.packed_len < 300_000) {
            let Some(len) = chunk.unpacked_len else { continue };
            for round in 0..20 {
                let mut bad = map.packed(chunk).to_vec();
                let at = random(bad.len());
                if round % 4 == 0 {
                    bad.truncate(at);
                } else {
                    bad[at] ^= 1 << random(8);
                }
                let start = Instant::now();
                errors += decompress(&bad, len, Limits::default()).is_err() as usize;
                slowest = slowest.max(start.elapsed());
                runs += 1;
            }
        }
    }
    println!("{runs} damaged chunks, {errors} errors, slowest {slowest:?}");
    assert!(slowest < Duration::from_secs(1));
}

/// Run alone: `cargo test --release --test all game_data:: -- --ignored --nocapture speed`
#[test]
#[ignore = "measures time"]
fn speed() {
    // unpacked bytes; seconds for the reader and the writer
    let mut sums = BTreeMap::<&str, (usize, [f64; 2])>::new();
    for path in files().iter().step_by(12) {
        let map = MapFile::open(path).unwrap();
        for chunk in &map.chunks {
            let Some(len) = chunk.unpacked_len else { continue };
            let packed = map.packed(chunk);
            let data = map.unpack(chunk).unwrap();
            let mut best = [f64::MAX; 2];
            for _ in 0..3 {
                let start = Instant::now();
                std::hint::black_box(decompress(packed, len, Limits::default()).unwrap());
                best[0] = best[0].min(start.elapsed().as_secs_f64());
                let start = Instant::now();
                std::hint::black_box(compress(&data));
                best[1] = best[1].min(start.elapsed().as_secs_f64());
            }
            let group = match (chunk.kind, len) {
                (6, _) => "objects",
                (13, _) => "landscape",
                (4, _) => "preview",
                (_, ..1000) => "others < 1000 bytes",
                _ => "others",
            };
            let sum = sums.entry(group).or_default();
            sum.0 += len;
            for (total, time) in sum.1.iter_mut().zip(best) {
                *total += time;
            }
        }
    }
    println!("MB/s                      bytes      reader      writer");
    for (name, (bytes, times)) in sums {
        let [reader, writer] = times.map(|t| bytes as f64 / 1e6 / t);
        println!("{name:20} {bytes:10} {reader:11.0} {writer:11.0}");
    }
}
