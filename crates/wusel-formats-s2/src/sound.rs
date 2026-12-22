// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from libsiedler2 (https://github.com/Return-To-The-Roots/libsiedler2), commit 62d848dfcfc9
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Sounds: entries of `SOUND.LST` and single `.WAV`, `.XMI`, `.MID` files.

use crate::{
    Result, invalid,
    midi::{Midi, XMidi},
    reader::Reader,
};
use std::path::Path;

/// Samples per second of sounds without a header; see
/// [`crate::content::sound_rate`] for the exceptions.
pub const DEFAULT_RATE: u32 = 11025;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wave {
    pub channels: u16,
    pub rate: u32,
    /// 8 (unsigned) or 16 (signed, little-endian).
    pub bits: u16,
    /// The file says how it is to be played; otherwise the values above are
    /// those of the game's own sounds.
    pub has_header: bool,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sound {
    Wave(Wave),
    Midi(Midi),
    XMidi(XMidi),
}

impl Sound {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(&crate::read_file(path)?)
    }

    /// Recognizes the format; data without a known header is a raw 8-bit wave.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let form = data.get(8..12);
        match data.get(..4) {
            Some(b"MThd") => Ok(Self::Midi(Midi::parse(data)?)),
            Some(b"RIFF") if form == Some(b"WAVE") => Ok(Self::Wave(Wave::parse(data)?)),
            Some(b"FORM") if matches!(form, Some(b"XMID" | b"XDIR")) => {
                Ok(Self::XMidi(XMidi::parse(data)?))
            }
            Some(b"RIFF" | b"FORM") => invalid("unknown kind of sound"),
            _ => Ok(Self::Wave(Wave {
                channels: 1,
                rate: DEFAULT_RATE,
                bits: 8,
                has_header: false,
                data: data.to_vec(),
            })),
        }
    }
}

impl Wave {
    /// A RIFF file with uncompressed samples.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        if r.bytes(4)? != b"RIFF" {
            return invalid("not a WAVE file");
        }
        r.u32()?;
        if r.bytes(4)? != b"WAVE" {
            return invalid("not a WAVE file");
        }
        let mut format = None;
        loop {
            let id = r.bytes(4)?;
            let len = r.u32()? as usize;
            if id == b"data" {
                let Some((channels, rate, bits)) = format else {
                    return invalid("WAVE file without a format");
                };
                // some files claim more data than they have
                let data = r.bytes(len.min(r.remaining()))?.to_vec();
                return Ok(Self {
                    channels,
                    rate,
                    bits,
                    has_header: true,
                    data,
                });
            }
            let mut c = Reader::new(r.bytes(len)?);
            if len % 2 == 1 {
                r.u8()?;
            }
            if id == b"fmt " {
                let tag = c.u16()?;
                let (channels, rate) = (c.u16()?, c.u32()?);
                c.bytes(6)?;
                let bits = c.u16()?;
                if tag != 1 || !matches!(bits, 8 | 16) || channels == 0 || rate == 0 {
                    return invalid(format!("WAVE format {tag}, {bits} bits"));
                }
                format = Some((channels, rate, bits));
            }
        }
    }

    /// The samples from -1 to 1, channels interleaved.
    pub fn samples(&self) -> Vec<f32> {
        if self.bits == 16 {
            let pairs = self.data.chunks_exact(2);
            pairs
                .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0)
                .collect()
        } else {
            let b = self.data.iter();
            b.map(|&b| (b as f32 - 128.0) / 128.0).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_file() {
        let mut f = b"RIFF\0\0\0\0WAVEjunk\x01\0\0\0x\0fmt \x10\0\0\0\x01\0\x01\0".to_vec();
        f.extend(8000u32.to_le_bytes());
        f.extend([0, 0, 0, 0, 2, 0, 16, 0]);
        f.extend(b"data\x04\0\0\0\0\x40\0\x80");
        let Sound::Wave(w) = Sound::parse(&f).unwrap() else {
            panic!()
        };
        assert_eq!((w.channels, w.rate, w.bits, w.has_header), (1, 8000, 16, true));
        assert_eq!(w.samples(), [0.5, -1.0]);
        for n in 0..f.len() {
            let _ = Sound::parse(&f[..n]);
            let mut g = f.clone();
            g[n] ^= 0xFF;
            let _ = Sound::parse(&g);
        }
    }

    #[test]
    fn raw_wave() {
        let Sound::Wave(w) = Sound::parse(&[128, 0, 192]).unwrap() else {
            panic!()
        };
        assert_eq!((w.rate, w.has_header), (DEFAULT_RATE, false));
        assert_eq!(w.samples(), [0.0, -1.0, 0.5]);
        assert!(Sound::parse(b"RIFF\0\0\0\0ABCD").is_err());
    }
}
