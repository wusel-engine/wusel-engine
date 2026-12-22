// SPDX-License-Identifier: GPL-3.0-or-later

//! The audio tracks of a CD image: a cue sheet (`.ins`, `.cue`) that names the raw image
//! (2352 bytes per sector) and says where each track begins. GOG's edition of Settlers II
//! has its music there.

use crate::Result;
use crate::decode::Resampler;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const SECTOR: u64 = 2352;
pub const RATE: u32 = 44100;
/// Frames of sound in a sector.
const FRAMES: u64 = SECTOR / 4;
const SECTORS_PER_SECOND: u64 = 75;
/// A cue sheet is a short text.
const LONGEST_SHEET: u64 = 1 << 20;

/// An audio track: where it is in the image, in sectors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub image: PathBuf,
    /// As counted on the CD, from 1.
    pub number: u32,
    pub first: u64,
    pub sectors: u64,
}

/// `mm:ss:ff` in sectors.
fn sectors(time: &str) -> Option<u64> {
    let mut parts = time.split(':').map(|p| p.parse::<u32>().ok().map(u64::from));
    let (m, s, f) = (parts.next()??, parts.next()??, parts.next()??);
    (parts.next().is_none() && s < 60 && f < SECTORS_PER_SECOND)
        .then_some((m * 60 + s) * SECTORS_PER_SECOND + f)
}

/// Number of a track, whether it is sound, and its first sector.
type Entry = (u32, bool, u64);

/// What a cue sheet says: the image's name and the tracks.
fn sheet(text: &str) -> Option<(String, Vec<Entry>)> {
    let (mut file, mut tracks, mut track) = (None, Vec::new(), None);
    for line in text.lines().map(str::trim) {
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        if word.eq_ignore_ascii_case("FILE") {
            // only images in one piece
            if file.is_some() || !rest.to_ascii_uppercase().ends_with("BINARY") {
                return None;
            }
            let name = match rest.strip_prefix('"') {
                Some(quoted) => quoted.split('"').next()?,
                None => rest.split_whitespace().next()?,
            };
            file = Some(name.to_owned());
        } else if word.eq_ignore_ascii_case("TRACK") {
            let (number, kind) = rest.split_once(char::is_whitespace)?;
            track = Some((number.parse().ok()?, kind.trim().eq_ignore_ascii_case("AUDIO")));
        } else if word.eq_ignore_ascii_case("INDEX") {
            let (number, time) = rest.split_once(char::is_whitespace)?;
            if number.parse::<u32>().ok()? == 1 {
                let (track, audio) = track.take()?;
                tracks.push((track, audio, sectors(time.trim())?));
            }
        }
    }
    Some((file?, tracks))
}

/// Audio tracks of the CD images in a folder; none is no error.
pub fn tracks(folder: &Path) -> Vec<Track> {
    let mut sheets: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let kind = p.extension().unwrap_or_default().to_ascii_lowercase();
            kind == "ins" || kind == "cue"
        })
        .collect();
    sheets.sort();
    sheets.iter().map(|s| tracks_of(folder, s)).find(|t| !t.is_empty()).unwrap_or_default()
}

fn tracks_of(folder: &Path, path: &Path) -> Vec<Track> {
    if std::fs::metadata(path).map_or(true, |m| m.len() > LONGEST_SHEET) {
        return Vec::new();
    }
    let text = std::fs::read(path).unwrap_or_default();
    let Some((name, list)) = sheet(&String::from_utf8_lossy(&text)) else {
        log::warn!("{}: cannot use this cue sheet", path.display());
        return Vec::new();
    };
    // a plain name: nothing outside the folder
    if name.contains(['/', '\\']) || name == ".." {
        return Vec::new();
    }
    let image = wusel_formats_s2::resolve(folder, &name);
    let all = std::fs::metadata(&image).map_or(0, |m| m.len() / SECTOR);
    let ends = list.iter().skip(1).map(|t| t.2.min(all)).chain([all]);
    list.iter()
        .zip(ends)
        .filter(|((_, audio, first), end)| *audio && first < end)
        .map(|(&(number, _, first), end)| Track {
            image: image.clone(),
            number,
            first,
            sectors: end - first,
        })
        .collect()
}

impl Track {
    pub fn seconds(&self) -> f64 {
        self.sectors as f64 / SECTORS_PER_SECOND as f64
    }

    /// From `start` seconds on, stereo frames at `rate`, until `sink` returns false.
    pub fn decode(
        &self,
        start: f64,
        rate: u32,
        sink: &mut dyn FnMut(&[f32]) -> bool,
    ) -> Result<()> {
        let bad = |e| crate::io(&self.image, e);
        let mut file = File::open(&self.image).map_err(bad)?;
        let skip = ((start.max(0.0) * RATE as f64) as u64).min(self.sectors * FRAMES);
        file.seek(SeekFrom::Start(self.first * SECTOR + 4 * skip)).map_err(bad)?;
        let mut left = self.sectors * SECTOR - 4 * skip;
        let mut resampler = Resampler::new(RATE, rate);
        let mut bytes = vec![0; 8 * SECTOR as usize];
        let (mut samples, mut resampled) = (Vec::new(), Vec::new());
        while left > 0 {
            let n = left.min(bytes.len() as u64) as usize;
            file.read_exact(&mut bytes[..n]).map_err(bad)?;
            left -= n as u64;
            samples.clear();
            let pairs = bytes[..n].chunks_exact(2);
            samples.extend(pairs.map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0));
            let more = if rate == RATE {
                sink(&samples)
            } else {
                resampled.clear();
                resampler.process(&samples, &mut resampled);
                sink(&resampled)
            };
            if !more {
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: &str = "FILE \"Game.gog\" BINARY\r\n  TRACK 01 MODE1/2352\r\n    INDEX 01 00:00:00\r\n  \
        TRACK 02 AUDIO\r\n    INDEX 00 00:00:02\r\n    INDEX 01 00:00:03\r\n  TRACK 03 AUDIO\r\n    \
        INDEX 01 00:01:00\r\n";

    #[test]
    fn reads_sheets() {
        let (file, tracks) = sheet(SHEET).unwrap();
        assert_eq!(file, "Game.gog");
        assert_eq!(tracks, [(1, false, 0), (2, true, 3), (3, true, 75)]);
        assert_eq!(sectors("02:38:13"), Some(158 * 75 + 13));
        for bad in ["", "1:2", "00:61:00", "00:00:75", "a:b:c", "1:2:3:4", "-1:00:00"] {
            assert_eq!(sectors(bad), None);
        }
        for bad in ["", "FILE", "FILE x WAVE", "FILE x BINARY\nINDEX 01 00:00:00", "TRACK"] {
            assert!(sheet(bad).is_none(), "{bad}");
        }
        for n in 0..SHEET.len() {
            let _ = sheet(&SHEET[..n]);
        }
    }

    #[test]
    fn plays_from_an_image() {
        let folder = std::env::temp_dir().join(format!("wusel-sound-cd-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        // 80 sectors; every frame of a sector holds the sector's number
        let image: Vec<u8> = (0..80u16)
            .flat_map(|s| (0..FRAMES * 2).flat_map(move |_| (s * 100).to_le_bytes()))
            .collect();
        std::fs::write(folder.join("GAME.GOG"), &image).unwrap();
        std::fs::write(folder.join("game.ins"), SHEET).unwrap();
        let tracks = tracks(&folder);
        let places: Vec<_> = tracks.iter().map(|t| (t.number, t.first, t.sectors)).collect();
        assert_eq!(places, [(2, 3, 72), (3, 75, 5)]);
        let mut heard = Vec::new();
        let mut sink = |x: &[f32]| {
            heard.extend_from_slice(x);
            true
        };
        tracks[1].decode(1.0 / 75.0, RATE, &mut sink).unwrap();
        assert_eq!(heard.len() as u64, 4 * FRAMES * 2);
        assert_eq!(heard[0], 7600.0 / 32768.0);
        heard.clear();
        tracks[1]
            .decode(0.0, 22050, &mut |x| {
                heard.extend_from_slice(x);
                true
            })
            .unwrap();
        assert!((heard.len() as i64 - 5 * FRAMES as i64).abs() <= 4);
        // cut off: an error, no panic
        std::fs::write(folder.join("GAME.GOG"), &image[..77 * SECTOR as usize]).unwrap();
        assert!(tracks[1].decode(0.0, RATE, &mut |_| true).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(super::tracks(&folder).is_empty());
        assert!(tracks[1].decode(0.0, RATE, &mut |_| true).is_err());
    }
}
