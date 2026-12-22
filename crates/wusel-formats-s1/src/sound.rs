// SPDX-License-Identifier: GPL-3.0-or-later

//! Sound effects and music.

use crate::{Error, Result, invalid, reader::Reader};

/// Samples per second. No file says so; it sounds right.
pub const RATE: u32 = 8000;
/// The only sound file with samples of 6 bits.
const SIX_BITS: usize = 62;
/// What the archive's copies are filled up with at the end.
const FILLER: u8 = 32;

/// One channel of unsigned 8-bit samples (silence is 128), [`RATE`] per
/// second.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sound {
    pub samples: Vec<u8>,
}

impl Sound {
    /// The file `snd/NN.SND` with this number. Every content is valid.
    pub fn from_file(number: usize, data: &[u8]) -> Self {
        let factor = if number == SIX_BITS { 4 } else { 1 };
        Self::scaled(data, factor)
    }

    /// The archive's copy, two bits less exact than the file.
    pub fn from_archive(number: usize, data: &[u8]) -> Self {
        let end = data.iter().rposition(|&s| s != FILLER).map_or(0, |last| last + 1);
        let factor = if number == SIX_BITS { 16 } else { 4 };
        Self::scaled(&data[..end], factor)
    }

    fn scaled(data: &[u8], factor: u8) -> Self {
        Self { samples: data.iter().map(|s| s.saturating_mul(factor)).collect() }
    }

    /// A complete WAVE file.
    pub fn to_wav(&self) -> Vec<u8> {
        let size = self.samples.len() as u32;
        let mut v = b"RIFF".to_vec();
        v.extend((36 + size).to_le_bytes());
        v.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        v.extend(RATE.to_le_bytes());
        v.extend(RATE.to_le_bytes());
        v.extend([1, 0, 8, 0]);
        v.extend(b"data");
        v.extend(size.to_le_bytes());
        v.extend(&self.samples);
        v
    }
}

/// The game's pieces of music, standard MIDI files in the folder `snd`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Music {
    Game,
    End,
    /// The old introduction, for an AdLib card and for a better synthesizer.
    IntroAdlib,
    IntroMidi,
}

impl Music {
    pub const ALL: [Self; 4] = [Self::Game, Self::End, Self::IntroAdlib, Self::IntroMidi];

    pub fn file(self) -> &'static str {
        match self {
            Self::Game => "snd/music_1.midi",
            Self::End => "snd/music_2.midi",
            Self::IntroAdlib => "snd/ADLINTRO.midi",
            Self::IntroMidi => "snd/MPUINTRO.midi",
        }
    }
}

/// Checks that this is a complete standard MIDI file, so that a player can
/// rely on its parts; returns the number of tracks.
pub fn check_midi(data: &[u8]) -> Result<u16> {
    let mut r = Reader::new(data);
    if r.bytes(4)? != b"MThd" {
        return invalid("not a MIDI file");
    }
    let mut header = Reader::new(chunk(&mut r)?);
    header.u16_be()?;
    let tracks = header.u16_be()?;
    header.u16_be()?;
    for _ in 0..tracks {
        if r.bytes(4)? != b"MTrk" {
            return invalid("MIDI file without a track");
        }
        chunk(&mut r)?;
    }
    Ok(tracks)
}

fn chunk<'a>(r: &mut Reader<'a>) -> Result<&'a [u8]> {
    let size = usize::try_from(r.u32_be()?).map_err(|_| Error::Eof(r.pos()))?;
    r.bytes(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples() {
        assert_eq!(Sound::from_file(1, &[128, 0, 255]).samples, [128, 0, 255]);
        assert_eq!(Sound::from_file(62, &[32, 0, 63, 255]).samples, [128, 0, 252, 255]);
        assert_eq!(Sound::from_archive(1, &[32, 0, 63, 32, 32]).samples, [128, 0, 252]);
        assert_eq!(Sound::from_archive(62, &[8, 15, 32]).samples, [128, 240]);
        assert!(Sound::from_archive(1, &[32; 256]).samples.is_empty());
    }

    #[test]
    fn wav() {
        let v = Sound { samples: vec![1, 2, 3] }.to_wav();
        assert_eq!(v.len(), 47);
        assert_eq!(v[4..8], 39u32.to_le_bytes());
        assert_eq!(v[40..], [3, 0, 0, 0, 1, 2, 3]);
    }

    #[test]
    fn midi() {
        let f = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x04\0\xFF\x2F\0";
        assert_eq!(check_midi(f).unwrap(), 1);
        for n in 0..f.len() {
            assert!(check_midi(&f[..n]).is_err(), "{n}");
            let mut f = f.to_vec();
            f[n] = 0xFF;
            let _ = check_midi(&f);
        }
    }
}
