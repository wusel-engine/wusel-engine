// SPDX-License-Identifier: GPL-3.0-or-later

//! Damaged files and codes: cut off, with wrong bytes, or packed properly with nonsense in it.
//! Reading them ends with a map, a match or an error with words, never in a panic, a long wait
//! or a demand for all the memory there is.

use crate::dice::{Hints, Rng, random};
use crate::{TICK, phase, plan, worked};
use std::alloc::{GlobalAlloc, Layout, System};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};
use wusel_match::ai::Crew;
use wusel_match::setup::{MapData, Setup};
use wusel_match::{GameId, Match, Rulebook, files};

/// Remembers the largest piece of memory anybody asked for.
pub struct Watched;

static LARGEST: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Watched {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        LARGEST.fetch_max(l.size(), Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        LARGEST.fetch_max(l.size(), Relaxed);
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        LARGEST.fetch_max(new, Relaxed);
        unsafe { System.realloc(p, l, new) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}

/// More than any real file needs at once.
const TOO_MUCH: usize = 300 << 20;

/// A few bytes changed, or a piece missing, doubled or emptied.
fn damage(b: &mut Vec<u8>, rng: &mut Rng) {
    for _ in 0..1 + rng.below(4) {
        let n = b.len();
        let at = if rng.percent(40) { rng.below(n.min(200)) } else { rng.below(n) };
        let len = rng.below((n - at).min(400) + 1);
        match rng.below(10) {
            0 => b.truncate(at),
            1 => drop(b.drain(at..at + len)),
            2 => {
                let piece = b[at..at + len].to_vec();
                b.splice(at..at, piece);
            }
            3 => b[at..at + len].fill([0, 0xff, 0x80, 0x7f][rng.below(4)]),
            4 => b[at..at + len].fill_with(|| rng.next() as u8),
            5 | 6 if n >= 4 => {
                // a number that is likely one: small, huge, negative
                let at = (at & !1).min(n - 4);
                let v = [0, 1, 2, 255, 0x7fff, 0xffff, 0x10000, 0x7fff_ffff, 0x8000_0000, 0xffff_ffff, 0xffff_fff0][rng.below(11)];
                b[at..at + 4].copy_from_slice(&u32::to_le_bytes(v));
            }
            _ if n > 0 => b[at.min(n - 1)] ^= 1 << rng.below(8),
            _ => {}
        }
    }
}

/// The same for a text: words and numbers instead of bytes.
fn damage_text(text: &str, rng: &mut Rng) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    for _ in 0..1 + rng.below(4) {
        let at = rng.below(lines.len());
        let Some(line) = lines.get(at).cloned() else { break };
        match rng.below(7) {
            0 => drop(lines.remove(at)),
            1 => lines.insert(rng.below(lines.len()), line),
            2 => lines.truncate(at),
            n => {
                let mut c: Vec<char> = line.chars().collect();
                let digits: Vec<usize> = (0..c.len()).filter(|&i| c[i].is_ascii_digit()).collect();
                if n < 6 && let Some(&i) = rng.pick(&digits) {
                    let end = (i..c.len()).find(|&j| !c[j].is_ascii_digit()).unwrap_or(c.len());
                    let v = ["0", "-1", "99999", "4294967295", "-2147483648", "99999999999999999999", "1.5", "x", ""][rng.below(9)];
                    c.splice(i..end, v.chars());
                } else if !c.is_empty() {
                    let i = rng.below(c.len());
                    c[i] = ['=', '"', '[', ']', '{', ',', '\u{202e}', 'ß', '\0', '-', ' '][rng.below(11)];
                }
                lines[at] = c.into_iter().collect();
            }
        }
    }
    lines.join("\n")
}

/// Something in it becomes something else.
fn damage_value(v: &mut serde_json::Value, rng: &mut Rng) {
    use serde_json::{Value, json};
    let inside: Vec<&mut Value> = match v {
        Value::Object(m) => m.values_mut().collect(),
        Value::Array(a) => a.iter_mut().collect(),
        _ => Vec::new(),
    };
    let at = rng.below(inside.len());
    if let Some(one) = inside.into_iter().nth(at)
        && rng.percent(92)
    {
        return damage_value(one, rng);
    }
    let any = [
        json!(null),
        json!(0),
        json!(-1),
        json!(i32::MAX),
        json!(i32::MIN),
        json!(u64::MAX),
        json!(1.5),
        json!(true),
        json!(""),
        json!("x"),
        json!("x".repeat(70_000)),
        json!([]),
        json!({}),
        json!([1, 2, 3]),
    ];
    *v = match v {
        Value::Array(a) if rng.percent(40) && !a.is_empty() => Value::Array(a.iter().cycle().take(5000).cloned().collect()),
        _ => any[rng.below(any.len())].clone(),
    };
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

/// A folder with all in it, one file of it damaged.
fn damaged_folder(from: &Path, to: &Path, rng: &mut Rng) -> Result<String, String> {
    let _ = std::fs::remove_dir_all(to);
    let mut all = Vec::new();
    let mut open = vec![PathBuf::new()];
    while let Some(folder) = open.pop() {
        std::fs::create_dir_all(to.join(&folder)).map_err(|e| e.to_string())?;
        let mut list: Vec<_> = std::fs::read_dir(from.join(&folder)).map_err(|e| e.to_string())?.flatten().collect();
        list.sort_by_key(|e| e.file_name());
        for e in list {
            let name = folder.join(e.file_name());
            if e.path().is_dir() { open.push(name) } else { all.push(name) }
        }
    }
    let bad = rng.pick(&all).ok_or("an empty folder")?.clone();
    for name in &all {
        let mut bytes = std::fs::read(from.join(name)).map_err(|e| e.to_string())?;
        if *name == bad {
            match String::from_utf8(bytes.clone()) {
                Ok(text) if rng.percent(80) => bytes = damage_text(&text, rng).into_bytes(),
                _ if rng.percent(10) => continue,
                _ => damage(&mut bytes, rng),
            }
        }
        write(&to.join(name), &bytes)?;
    }
    Ok(bad.display().to_string())
}

/// A map with something wrong.
fn map(game: GameId, folder: &Path, rng: &mut Rng) -> Result<(String, PathBuf), String> {
    let all = plan::maps(game);
    let from = rng.pick(&all).ok_or("no maps")?;
    let name = from.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if from.is_dir() {
        let to = folder.join("broken.wmf");
        let what = damaged_folder(from, &to, rng)?;
        return Ok((format!("{name}/{what}"), to));
    }
    let to = folder.join("broken").with_extension(from.extension().unwrap_or_default());
    let mut bytes = std::fs::read(from).map_err(|e| e.to_string())?;
    let mut what = "the file".to_owned();
    // most of a file is packed or has checksums: the parts themselves, packed again
    if rng.percent(75) && game == GameId::S4 {
        let m = wusel_formats::map::MapFile::parse(bytes.clone()).map_err(|e| e.to_string())?;
        let mut parts: Vec<_> = m
            .chunks
            .iter()
            .filter(|c| !wusel_formats::map::MapFile::is_filler(c))
            .filter_map(|c| Some((c.kind, c.subtype, c.param, m.unpack(c).ok()?)))
            .collect();
        for _ in 0..1 + rng.below(2) {
            let at = rng.below(parts.len());
            if rng.percent(10) {
                parts[at].2 = rng.next() as i32 >> rng.below(31);
            } else if rng.percent(8) {
                parts.remove(at);
            } else {
                damage(&mut parts[at].3, rng);
            }
            what = format!("part {at}");
        }
        bytes = wusel_formats::map::write_map(m.version, &parts);
    } else if rng.percent(75) && game == GameId::S3 {
        let m = wusel_formats_s3::map::MapFile::parse(bytes.clone()).map_err(|e| e.to_string())?;
        let mut parts: Vec<_> = m.parts.iter().map(|p| (p.kind, p.number, m.part_data(p))).collect();
        for _ in 0..1 + rng.below(2) {
            let at = rng.below(parts.len());
            if rng.percent(8) {
                parts.remove(at);
            } else {
                damage(&mut parts[at].2, rng);
            }
            what = format!("part {at}");
        }
        bytes = wusel_formats_s3::map::write::file(m.version, &parts);
    } else {
        damage(&mut bytes, rng);
    }
    write(&to, &bytes)?;
    Ok((format!("{name}, {what}"), to))
}

/// Reads a map in every way there is, and plays it a little if it can be played.
fn use_map(game: GameId, path: &Path, book: &Rulebook, rng: &mut Rng) -> Result<&'static str, String> {
    use wusel_catalog::{FORMATS, format_of, preview};
    phase("reading a map for the list");
    if let Some(f) = format_of(path, &FORMATS) {
        let _ = (f.head)(path);
        let _ = (f.ground)(path, true);
        let _ = preview(path, 200, 200);
    }
    phase("reading a map for the editor");
    if !path.is_dir() {
        let _ = wusel_map::file::load(path);
    }
    phase("reading a map");
    let Ok(map) = MapData::open(game, path) else { return Ok("refused") };
    phase("arranging a match");
    let Ok(mut s) = Setup::for_map(&map, "Monkeys", "Host", files::installed()) else { return Ok("refused") };
    for player in 1..=s.places.len() as u8 {
        if player > 1 && rng.percent(70) {
            let c = rng.pick(&s.computers(player)).cloned();
            s.set_computer(player, c);
        }
    }
    s.draw_tribes(&[], rng.next());
    phase("beginning a match");
    let Ok(mut m) = s.begin(&map, Some(path), book, rng.next()) else { return Ok("refused") };
    phase("playing a damaged map");
    let mut crew = Crew::default();
    for _ in 0..60 {
        let orders = crew.think(&m);
        m.step(&orders);
    }
    phase("keeping a damaged map");
    let bytes = m.to_bytes();
    let again = Match::from_bytes(&bytes, book).map_err(|e| format!("CHECK the state cannot be read: {e}"))?;
    if again.to_bytes() != bytes {
        return Err("CHECK the state changes by loading".into());
    }
    Ok("played")
}

fn codes(rng: &mut Rng) -> Result<&'static str, String> {
    let seed = wusel_mapgen::words(rng.next());
    let mut code = match rng.below(3) {
        0 => {
            let mut p = wusel_options::Preset::own("Monkey", 1);
            for o in wusel_options::OPTIONS.iter().filter(|o| o.in_presets()) {
                if !rng.percent(10) {
                    continue;
                }
                p.set(o, o.clean(rng.next() as i32));
            }
            p.to_text("0.0.1")
        }
        1 => {
            let mut r = wusel_mapgen::Recipe::new(wusel_map::doc::Game::S4, &seed);
            r.surprise(rng.next());
            r.code("0.0.1")
        }
        _ => rng.pick(&wusel_mind::styles::all()).cloned().unwrap_or_default().to_code("0.0.1"),
    };
    code = match rng.below(3) {
        0 => damage_text(&code, rng),
        1 => {
            let mut b = code.into_bytes();
            damage(&mut b, rng);
            String::from_utf8_lossy(&b).into_owned()
        }
        // what is inside, damaged and packed again
        _ => match wusel_share::find(&code) {
            Ok(mut s) => {
                for _ in 0..1 + rng.below(3) {
                    damage_value(&mut s.data, rng);
                }
                wusel_share::encode(s.kind, "0.0.1", &s.data)
            }
            Err(e) => return Err(format!("CHECK a good code: {e}: {code}")),
        },
    };
    phase("reading a code");
    let _ = wusel_options::text::from_text(&code);
    let _ = wusel_mind::recipe::Recipe::from_code(&code);
    if let Ok((r, _)) = wusel_mapgen::Recipe::from_text(&code) {
        phase("a map from a damaged code");
        if let Ok(map) = wusel_mapgen::generate(&r) {
            let _ = wusel_map::formats::for_playing(&map.doc);
        }
        return Ok("a map");
    }
    Ok("read")
}

/// A match's state as it comes from a savegame or a host.
fn state(bytes: &[u8], crew: &[u8], book: &Rulebook, rng: &mut Rng) -> &'static str {
    phase("reading a damaged state");
    let mut b = bytes.to_vec();
    damage(&mut b, rng);
    let _ = Match::from_bytes(&b, book);
    let mut c = crew.to_vec();
    damage(&mut c, rng);
    let _ = Crew::from_bytes(&c);
    phase("reading a damaged message");
    let msg = random::<wusel_net::msg::Msg>(rng, &Hints::default());
    let mut b = msg.map(|m| wusel_net::msg::encode(&m)).unwrap_or_default();
    damage(&mut b, rng);
    let _ = wusel_net::msg::decode(&b);
    let _ = wusel_net::msg::decompress(&b);
    "read"
}

/// Damaged files for so many seconds; `only`: this case alone.
pub fn run(seed: u64, wanted: Option<&str>, seconds: u64, only: Option<u32>, folder: &Path) -> Result<String, String> {
    let mut book = Rulebook::default();
    if let Some(f) = files::folder(GameId::S4) {
        book = std::sync::Arc::new(wusel_game::rules::Rules::load(&f, false).map_err(|e| e.to_string())?).into();
    }
    // one match whose state is damaged again and again
    let whole = (0..20).find_map(|i| plan::plan(&mut Rng(seed ^ (i << 32)), wanted, false, folder).ok());
    let whole = whole.map(|p| {
        let (mut m, mut crew) = (p.game, Crew::default());
        for _ in 0..200 {
            let orders = crew.think(&m);
            m.step(&orders);
        }
        (m.to_bytes(), crew.to_bytes(), p.book)
    });
    LARGEST.store(0, Relaxed);
    let begin = Instant::now();
    let mut counts = std::collections::BTreeMap::<String, u32>::new();
    let mut case = only.unwrap_or(0);
    while begin.elapsed().as_secs() < seconds {
        TICK.store(case, Relaxed);
        let mut rng = Rng(seed.wrapping_mul(1_000_003).wrapping_add(case.into()));
        let rng = &mut rng;
        let of = match wanted {
            Some("s2") => 1,
            Some("s3") => 2,
            Some("s4") => 3,
            Some("wl") => 4,
            _ => rng.below(8),
        };
        let at = worked(begin);
        let (what, end) = match of {
            1..=4 => {
                let game = [GameId::S2, GameId::S3, GameId::S4, GameId::Wl][of - 1];
                let (what, path) = map(game, folder, rng)?;
                if only.is_some() {
                    println!("{game:?} {what}: {}", path.display());
                    if let Some(keep) = std::env::var_os("MONKEY_KEEP") {
                        let _ = std::fs::copy(&path, keep);
                    }
                }
                let end = use_map(game, &path, &book, rng).map_err(|e| format!("{e} ~ case {case}: {game:?} {what}"))?;
                (format!("{game:?}"), end)
            }
            5 | 6 => ("code".into(), codes(rng)?),
            _ => match &whole {
                Some((m, crew, book)) => ("state".into(), state(m, crew, book, rng)),
                None => ("state".into(), "none"),
            },
        };
        let took = worked(begin) - at;
        if took > Duration::from_secs(8) {
            return Err(format!("CHECK a damaged file takes long [{what} {end}] ~ case {case}: {took:?}"));
        }
        let most = LARGEST.swap(0, Relaxed);
        if most > TOO_MUCH {
            return Err(format!("CHECK a damaged file wants too much memory [{what} {end}] ~ case {case}: {} MB", most >> 20));
        }
        *counts.entry(format!("{what} {end}")).or_default() += 1;
        case += 1;
        if only.is_some() {
            break;
        }
    }
    Ok(format!("{case} cases {counts:?}"))
}
