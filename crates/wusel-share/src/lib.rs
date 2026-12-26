// SPDX-License-Identifier: GPL-3.0-or-later

//! Presets, recipes of maps, player-made computer players and whole matches as a line of text
//! to paste into a chat: `WuselPreset4-…`, `WuselMap2-…`, `WuselAi2-…`, `WuselMatch2-…`.
//!
//! The text has a prefix that says what it is, and then in base64 (without
//! padding: nothing that chats take for formatting) the length and checksum of
//! what follows, and compressed JSON. Since version 2 the compression knows the usual words
//! and values beforehand (`words/*.json`), so a code says little more than what is unusual in it.
//!
//! This crate knows nothing about the content. These rules keep old codes
//! working while the engine changes. Follow them in whatever is shared:
//!
//! - Everything goes by name, never by position or number of a choice.
//! - Write every value that matters, defaults too: a default may change.
//! - Reading never fails because of a name this version does not know. Keep it,
//!   and tell the player.
//! - What a code does not mention came later: take the value that behaves as if
//!   it did not exist, not today's default.
//! - A name that has to change stays readable (a table of old names).
//! - The files in `words/` never change once a release has written codes with them. When they are far
//!   behind what is shared, a new version of that [`Kind`] gets new ones, beside the old.
//!
//! ```
//! use serde_json::json;
//! use wusel_share::{Kind, encode, find};
//!
//! let text = encode(Kind::Map, "0.3.700", &json!({ "seed": "otter", "size": 256 }));
//! assert!(text.starts_with("WuselMap2-"));
//! let found = find(&format!("try this: `{text}` it is great")).unwrap();
//! assert_eq!((found.kind, found.data["size"].as_u64()), (Kind::Map, Some(256)));
//! ```

use serde::Serialize;
use serde_json::{Value, json};

/// What a text is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// All rules and options, changed numbers of buildings and units too.
    Preset,
    /// The settings of a generated map.
    Map,
    /// A computer player somebody made in the game.
    Ai,
    /// A whole match as somebody has arranged it: map, places, rules.
    Match,
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Preset, Kind::Map, Kind::Ai, Kind::Match];

    /// The word of the prefix, for ever.
    fn word(self) -> &'static str {
        match self {
            Kind::Preset => "Preset",
            Kind::Map => "Map",
            Kind::Ai => "Ai",
            Kind::Match => "Match",
        }
    }

    /// Of the packing, not of the content: raise it only if [`find`] could not
    /// unpack the new one, or for new words.
    fn version(self) -> u32 {
        match self {
            Kind::Preset => 4,
            Kind::Map | Kind::Ai | Kind::Match => 2,
        }
    }

    /// What the compression of a version knows beforehand.
    fn words(self, version: u32) -> &'static [u8] {
        match (version, self) {
            (0 | 1, _) => &[],
            (2, Kind::Preset) => include_bytes!("../words/preset-2.json"),
            // (nearly all of a match are its rules, written as in a preset)
            (3, Kind::Preset) | (_, Kind::Match) => include_bytes!("../words/preset-3.json"),
            (_, Kind::Preset) => include_bytes!("../words/preset-4.json"),
            (_, Kind::Map) => include_bytes!("../words/map-2.json"),
            (_, Kind::Ai) => include_bytes!("../words/ai-2.json"),
        }
    }
}

const NAME: &str = "Wusel";
const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// Far more than anybody has settings.
const MOST: usize = 4 << 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Shared {
    pub kind: Kind,
    /// Version of the engine that wrote it, to show it.
    pub engine: String,
    pub data: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No code in the text.
    None,
    /// The end is missing (a chat's limit, a bad selection).
    Cut,
    Damaged,
    /// For a later version of the engine.
    Newer,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Error::None => "there is no code in this text",
            Error::Cut => "the end of the code is missing",
            Error::Damaged => "the code is damaged",
            Error::Newer => "the code needs a newer version of the engine",
        })
    }
}

impl std::error::Error for Error {}

pub fn encode(kind: Kind, engine: &str, data: &impl Serialize) -> String {
    // what cannot be written as JSON is a mistake in the program, not in the data
    let data = serde_json::to_value(data).expect("settings are plain data");
    let packed = pack(json!({ "engine": engine, "data": data }).to_string().as_bytes(), kind.words(kind.version()));
    let mut bytes = (packed.len() as u32).to_le_bytes().to_vec();
    bytes.extend(crc32(&packed).to_le_bytes());
    bytes.extend(packed);
    format!("{NAME}{}{}-{}", kind.word(), kind.version(), base64(&bytes))
}

/// The first code in a text, whatever stands around it. Line breaks and
/// quote marks inside do not matter.
pub fn find(text: &str) -> Result<Shared, Error> {
    let mut problem = Error::None;
    for found in codes(text) {
        match found {
            // perhaps a good one follows
            Err(e) => problem = e,
            found => return found,
        }
    }
    Err(problem)
}

/// All codes in a text, in their order: several of them make a collection, with whatever people
/// wrote in between. With what is wrong with the others. Versions that only know [`find`] take the
/// first.
pub fn find_all(text: &str) -> (Vec<Shared>, Vec<Error>) {
    let (mut good, mut bad) = (Vec::new(), Vec::new());
    for found in codes(text) {
        match found {
            Ok(s) => good.push(s),
            Err(e) => bad.push(e),
        }
    }
    (good, bad)
}

fn codes(text: &str) -> impl Iterator<Item = Result<Shared, Error>> {
    text.match_indices(NAME).map(|(at, _)| read(&text[at + NAME.len()..])).filter(|r| *r != Err(Error::None))
}

/// Whether a text holds a code, right or wrong: cheap enough for every look at
/// the clipboard.
pub fn seems_shared(text: &str) -> bool {
    text.len() <= MOST && find(text) != Err(Error::None)
}

fn read(rest: &str) -> Result<Shared, Error> {
    let (head, body) = rest.split_once('-').ok_or(Error::None)?;
    let digits = head.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let word = &head[..head.len() - digits.len()];
    let version: u32 = digits.parse().map_err(|_| Error::None)?;
    if word.is_empty() || word.len() > 20 {
        return Err(Error::None);
    }
    let kind = Kind::ALL.into_iter().find(|k| k.word() == word).filter(|k| version <= k.version()).ok_or(Error::Newer)?;

    let mut letters = body
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '>' | '\u{200b}' | '\u{feff}'))
        .map_while(|c| LETTERS.iter().position(|&l| char::from(l) == c).map(|v| v as u8));
    let mut take = |bytes: usize| {
        let wanted = (bytes * 4).div_ceil(3);
        let letters: Vec<u8> = letters.by_ref().take(wanted).collect();
        if letters.len() == wanted { Ok(from_base64(&letters, bytes)) } else { Err(Error::Cut) }
    };
    // 9 bytes are 12 letters: length, checksum and the first byte
    let head = take(9)?;
    let number = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    let (len, sum) = (number(0) as usize, number(4));
    if len == 0 || len > MOST {
        return Err(Error::Damaged);
    }
    let mut packed = vec![head[8]];
    packed.extend(take(len - 1)?);
    if crc32(&packed) != sum {
        return Err(Error::Damaged);
    }
    let json = unpack(&packed, kind.words(version)).ok_or(Error::Damaged)?;
    let mut all: Value = serde_json::from_slice(&json).map_err(|_| Error::Damaged)?;
    let engine = all["engine"].as_str().unwrap_or_default().to_owned();
    let data = all.get_mut("data").map(Value::take).ok_or(Error::Damaged)?;
    Ok(Shared { kind, engine, data })
}

/// Deflate, as if `words` stood before the text: they are compressed first and left out.
fn pack(text: &[u8], words: &[u8]) -> Vec<u8> {
    use miniz_oxide::deflate::core::{CompressorOxide, TDEFLFlush, compress_to_output, create_comp_flags_from_zip_params};
    let mut c = CompressorOxide::new(create_comp_flags_from_zip_params(10, 0, 0));
    if !words.is_empty() {
        // (after this the output stands at a full byte, and what follows still refers to the words)
        compress_to_output(&mut c, words, TDEFLFlush::Sync, |_| true);
    }
    let mut out = Vec::new();
    compress_to_output(&mut c, text, TDEFLFlush::Finish, |b| {
        out.extend_from_slice(b);
        true
    });
    out
}

/// `None`: damaged, or longer than anything anybody has.
fn unpack(mut packed: &[u8], words: &[u8]) -> Option<Vec<u8>> {
    use miniz_oxide::inflate::TINFLStatus;
    use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};
    let mut state = Box::<DecompressorOxide>::default();
    let mut out = words.to_vec();
    let mut at = out.len();
    let most = words.len() + MOST;
    out.resize((at + 4 * packed.len()).min(most), 0);
    loop {
        let flags = inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
        let (status, read, written) = decompress(&mut state, packed, &mut out, at, flags);
        at += written;
        match status {
            TINFLStatus::Done => {
                out.truncate(at);
                return Some(out.split_off(words.len()));
            }
            TINFLStatus::HasMoreOutput if out.len() < most => {
                packed = packed.get(read..)?;
                out.resize((2 * out.len()).min(most), 0);
            }
            _ => return None,
        }
    }
}

fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for b in bytes.chunks(3) {
        let n = b.iter().fold(0u32, |n, &b| n << 8 | u32::from(b)) << (8 * (3 - b.len()));
        for i in 0..=b.len() {
            out.push(char::from(LETTERS[(n >> (18 - 6 * i) & 63) as usize]));
        }
    }
    out
}

fn from_base64(letters: &[u8], bytes: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes + 2);
    for l in letters.chunks(4) {
        let n = l.iter().fold(0u32, |n, &l| n << 6 | u32::from(l)) << (6 * (4 - l.len()));
        out.extend_from_slice(&n.to_be_bytes()[1..]);
    }
    out.truncate(bytes);
    out
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = crc >> 1 ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From the first version. It has to stay readable for ever.
    const FIRST: &str = "WuselMap1-NQAAAPnkN+mrVkpJLElUsqpWKk5NTVGyUsovKUktUtJRKs6sSlWyMjI1q9VRSs1Lz8wD8pQM9Iz1DJRqAQ";

    fn sample(n: usize) -> Value {
        json!({ "name": "Größe – 尺寸", "values": (0..n).map(|i| i * i % 97).collect::<Vec<_>>() })
    }

    #[test]
    fn there_and_back() {
        for n in 0..40 {
            for kind in Kind::ALL {
                let text = encode(kind, "0.3.1", &sample(n));
                assert_eq!(find(&text), Ok(Shared { kind, engine: "0.3.1".into(), data: sample(n) }));
            }
        }
    }

    #[test]
    fn in_a_chat() {
        let text = encode(Kind::Preset, "1", &sample(300));
        assert!(text.starts_with("WuselPreset4-") && text.chars().all(|c| c.is_ascii_alphanumeric() || "+/-".contains(c)));
        // broken into quoted lines, followed at once by more words
        let lines: Vec<String> = text.as_bytes().chunks(60).map(|l| format!("> {}\r\n", String::from_utf8_lossy(l))).collect();
        let message = format!("Wusel Engine is fun, WuselBla-bla: ```\n{}``` have fun", lines.concat());
        assert_eq!(find(&message).unwrap().data, sample(300));
        assert_eq!(find(&format!("{text} and more words")).unwrap().data, sample(300));
        assert!(seems_shared(&message));
        // the second is good
        assert_eq!(find(&format!("{} {text}", &text[..40])).map(|s| s.kind), Ok(Kind::Preset));
    }

    #[test]
    fn several_in_one_text() {
        let all: Vec<String> = (0..50).map(|n| encode(Kind::Preset, "1", &sample(n))).collect();
        let text = all.iter().enumerate().map(|(n, c)| format!("Number {n}:\n{c}\n")).collect::<String>();
        let (good, bad) = find_all(&text);
        assert!(bad.is_empty() && good.iter().map(|s| &s.data).eq((0..50).map(sample).collect::<Vec<_>>().iter()));
        // nothing in between, one cut, and one from the future
        let text = format!("{}\n{}{}\n{}", all[1], &all[40][..all[40].len() - 9], all[2], all[3].replace("Preset4", "Preset9"));
        let (good, bad) = find_all(&text);
        assert_eq!(good.iter().map(|s| s.data.clone()).collect::<Vec<_>>(), [sample(1), sample(2)]);
        assert!(bad.len() == 2 && bad[1] == Error::Newer, "{bad:?}");
        assert_eq!(find(&text).unwrap().data, sample(1), "as older versions read it");
        assert_eq!(find_all("Wusel"), (vec![], vec![]));
    }

    #[test]
    fn what_is_wrong_is_said() {
        let text = encode(Kind::Map, "1", &sample(300));
        assert_eq!(find("hello Wusel, Wusel1-abc and WuselMap-1"), Err(Error::None));
        for cut in 11..text.len() {
            assert_eq!(find(&text[..cut]), Err(Error::Cut), "{cut}");
        }
        for at in (10..text.len() - 1).step_by(7) {
            let mut t = text.clone().into_bytes();
            t[at] = if t[at] == b'A' { b'B' } else { b'A' };
            assert!(find(&String::from_utf8(t).unwrap()).is_err(), "{at}");
        }
        assert_eq!(find(&text.replace("Map2", "Map3")), Err(Error::Newer));
        assert_eq!(find(&text.replace("Map2", "Castle1")), Err(Error::Newer));
    }

    #[test]
    fn a_bomb_stays_small() {
        let huge = " ".repeat(MOST + 1) + "{}";
        let packed = miniz_oxide::deflate::compress_to_vec(huge.as_bytes(), 6);
        let mut bytes = (packed.len() as u32).to_le_bytes().to_vec();
        bytes.extend(crc32(&packed).to_le_bytes());
        bytes.extend(packed);
        assert_eq!(find(&format!("WuselMap1-{}", base64(&bytes))), Err(Error::Damaged));
    }

    #[test]
    fn the_first_code_still_works() {
        let s = find(FIRST).unwrap();
        assert_eq!((s.kind, s.engine.as_str(), &s.data), (Kind::Map, "0.3.0", &json!({ "seed": "otter", "size": 256 })));
    }

    /// Codes of released versions were written with these words: they never change. (Before the first
    /// release with new ones: `WUSEL_WRITE_WORDS=1` with the tests `usual_words` of `wusel-options`,
    /// `wusel-mapgen` and `wusel-mind`, then the checksums here.)
    #[test]
    fn the_words_stay() {
        let sums = Kind::ALL.map(|k| crc32(k.words(2)));
        assert_eq!(sums, [0x60e3_8a14, 0x0980_5bf2, 0xe94a_67c6, 0x3a39_1375], "{sums:x?}");
        assert_eq!(crc32(Kind::Preset.words(3)), 0x3a39_1375);
        assert_eq!(crc32(Kind::Preset.words(4)), 0x24ff_2b71);
    }

    #[test]
    fn known_words_cost_nothing() {
        for kind in Kind::ALL {
            let words = kind.words(kind.version());
            assert!(words.len() < 32_000, "{kind:?}: nobody can look back farther");
            for text in [&words[words.len() / 3..], b"something else entirely", b""] {
                assert_eq!(unpack(&pack(text, words), words).as_deref(), Some(text));
            }
            assert!(pack(words, words).len() < 40 + words.len() / 60, "{kind:?}");
        }
    }

    #[test]
    fn known_checksum() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(base64(b"Wusel"), "V3VzZWw");
    }
}
