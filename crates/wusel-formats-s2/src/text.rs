// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from libsiedler2 (https://github.com/Return-To-The-Roots/libsiedler2), commit 62d848dfcfc9
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Texts: single files (`.TXT`, small `.ENG`/`.GER`/`.DAT` files) and text
//! archives with numbered entries. Letters are stored in code page 437.

use crate::{Error, Result, invalid, reader::Reader};
use std::path::Path;

/// First two bytes of a text archive.
pub(crate) const TEXT_ARCHIVE: u16 = 0xFDE7;
const HEADER: usize = 10;

/// Characters 128 to 255 of code page 437.
const CP437: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

/// Decodes code page 437, everything else unchanged.
pub fn cp437(bytes: &[u8]) -> String {
    let high: Vec<char> = CP437.chars().collect();
    bytes
        .iter()
        .map(|&b| match b {
            0..=127 => b as char,
            _ => high[b as usize - 128],
        })
        .collect()
}

/// The code page 437 number of a character.
pub fn encode_char(c: char) -> Option<u8> {
    if c.is_ascii() {
        return Some(c as u8);
    }
    let n = CP437.chars().position(|h| h == c)?;
    Some(n as u8 + 128)
}

/// Text in a field of fixed size, ended by a zero byte.
pub fn fixed(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    cp437(&bytes[..end])
}

/// One text: it ends at a 0x1A byte; `@@` and all kinds of line ends become
/// a line feed.
pub fn decode(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0x1A);
    let bytes = &bytes[..end.unwrap_or(bytes.len())];
    cp437(bytes.strip_suffix(&[0]).unwrap_or(bytes))
        .replace("@@", "\n")
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

/// Reads a text file. A text archive gives its entries, of which some may be
/// missing; every other file gives one text.
pub fn parse(data: &[u8]) -> Result<Vec<Option<String>>> {
    let mut r = Reader::new(data);
    if !matches!(r.u16(), Ok(TEXT_ARCHIVE)) {
        return Ok(vec![Some(decode(data))]);
    }
    let count = r.u16()? as usize;
    r.u16()?;
    let mut size = r.u32()? as usize;
    if size == 0 {
        size = data.len() - HEADER;
    }
    // offsets count from the end of the header
    let body = r.bytes(size)?;
    let mut table = Reader::new(body);
    (0..count)
        .map(|i| {
            let start = table.u32()? as usize;
            if start == 0 {
                return Ok(None);
            }
            let bad = || Error::Invalid(format!("text {i} at offset {start}"));
            if start < count * 4 {
                return Err(bad());
            }
            let s = body.get(start..).ok_or_else(bad)?;
            let end = s.iter().position(|&b| b == 0).unwrap_or(s.len());
            Ok(Some(decode(&s[..end])))
        })
        .collect()
}

pub fn open(path: &Path) -> Result<Vec<Option<String>>> {
    let data = crate::read_file(path)?;
    if data.len() > 1 << 24 {
        return invalid("text file too large");
    }
    parse(&data)
}

/// The language of an edition that has its texts in none of the three that the
/// engine asks for (`ENG`, `GER`, `FRE`), as its files name it: `POL`.
pub fn own_language(root: &Path) -> Option<String> {
    let list = |folder: &Path| {
        let all = std::fs::read_dir(folder).into_iter().flatten().flatten();
        all.map(|e| e.path()).collect::<Vec<_>>()
    };
    let part = |of: Option<&std::ffi::OsStr>| of.map(|s| s.to_string_lossy().to_ascii_uppercase()).unwrap_or_default();
    let is_texts = |p: &std::path::PathBuf| part(p.file_stem()) == "ONGAME";
    let folders = list(&crate::resolve(root, "LOCA")).into_iter().filter(|d| list(d).iter().any(is_texts));
    let endings = list(&crate::resolve(root, "DATA/TXT")).into_iter().filter(is_texts);
    let mut codes: Vec<String> = folders.map(|d| part(d.file_name())).chain(endings.map(|f| part(f.extension()))).filter(|c| !c.is_empty()).collect();
    codes.sort();
    let known = codes.iter().any(|c| ["ENG", "GER", "FRE"].contains(&c.as_str()));
    codes.into_iter().next().filter(|_| !known)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editions_in_another_language() {
        let dir = std::env::temp_dir().join(format!("wusel-own-language-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        for f in ["old/Data/Txt/ongame.pol", "old/Data/Txt/keys.pol", "new/LOCA/ITA/ONGAME.ENG", "both/DATA/TXT/ONGAME.POL", "both/DATA/TXT/ONGAME.GER", "none/DATA/TXT/KEYS.POL"] {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"x").unwrap();
        }
        let of = |f: &str| own_language(&dir.join(f));
        assert_eq!((of("old").as_deref(), of("new").as_deref()), (Some("POL"), Some("ITA")));
        assert_eq!((of("both"), of("none"), of("nowhere")), (None, None, None));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn code_page() {
        assert_eq!(CP437.chars().count(), 128);
        assert_eq!(cp437(b"\x84\x94\x81\xE1 A"), "äöüß A");
        for b in 0..=255 {
            let c = cp437(&[b]).chars().next().unwrap();
            assert_eq!(encode_char(c), Some(b));
        }
        assert_eq!(fixed(b"ab\0cd"), "ab");
    }

    #[test]
    fn single_text() {
        let t = parse(b"one@@two\r\nthree\rfour\x1Ajunk").unwrap();
        assert_eq!(t, [Some("one\ntwo\nthree\nfour".into())]);
        assert_eq!(parse(b"").unwrap(), [Some(String::new())]);
    }

    #[test]
    fn text_archive() {
        let mut f = vec![0xE7, 0xFD, 3, 0, 1, 0, 0, 0, 0, 0];
        f.extend([12, 0, 0, 0, 0, 0, 0, 0, 15, 0, 0, 0]);
        f.extend(b"ab\0c\0");
        let want = [Some("ab".to_string()), None, Some("c".to_string())];
        assert_eq!(parse(&f).unwrap(), want);
        f[6] = 17;
        assert_eq!(parse(&f).unwrap(), want);
        for n in 2..f.len() {
            assert!(parse(&f[..n]).is_err(), "{n}");
        }
        f[10] = 2;
        assert!(parse(&f).is_err());
        f[10] = 200;
        assert!(parse(&f).is_err());
    }
}
