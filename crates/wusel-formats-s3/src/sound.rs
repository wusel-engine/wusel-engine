// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see LICENSE-JSETTLERS.

//! Sound files `SND/Siedler3_NN.dat`: a table of sounds, each with one or more
//! variants to choose from at random. A variant is a block of 16-bit PCM
//! preceded by its length and a Windows wave format header.

use crate::{Error, Result, invalid, read_file, reader::Reader};
use std::path::Path;

const START: [u8; 16] = [
    0x44, 0x15, 0x01, 0, 0x02, 0, 0, 0, 0, 0, 0, 0, 0x1c, 0, 0, 0,
];
const TABLE: usize = 0x1c;
/// Length field and wave format.
const SOUND_HEADER: usize = 20;

pub struct SoundFile {
    data: Vec<u8>,
    /// Positions of the variants of every sound.
    sounds: Vec<Vec<u32>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sound {
    /// Samples per second and channel.
    pub rate: u32,
    pub channels: u16,
    /// Interleaved if there is more than one channel.
    pub samples: Vec<i16>,
}

impl SoundFile {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(read_file(path)?)
    }

    pub fn parse(data: Vec<u8>) -> Result<Self> {
        Reader::new(&data).expect(&START)?;
        let (_, starts) = Reader::at(&data, TABLE).pointer_table()?;
        let sounds = starts
            .iter()
            .map(|&start| {
                let mut r = Reader::at(&data, start as usize);
                let count = r.u32()? as usize;
                if count > r.remaining() / 4 {
                    return invalid(format!("sound with {count} variants"));
                }
                (0..count).map(|_| r.u32()).collect()
            })
            .collect::<Result<_>>()?;
        Ok(Self { data, sounds })
    }

    /// Number of sounds. What they are: [`crate::contents::sounds`].
    pub fn len(&self) -> usize {
        self.sounds.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sounds.is_empty()
    }

    /// Number of variants of a sound, 0 if there is no such sound.
    pub fn variants(&self, sound: usize) -> usize {
        self.sounds.get(sound).map_or(0, Vec::len)
    }

    pub fn sound(&self, sound: usize, variant: usize) -> Result<Sound> {
        let start = self
            .sounds
            .get(sound)
            .and_then(|s| s.get(variant))
            .ok_or_else(|| Error::NotFound(format!("variant {variant} of sound {sound}")))?;
        let mut r = Reader::at(&self.data, *start as usize);
        let length = r.u32()? as usize;
        let format = r.u16()?;
        let channels = r.u16()?;
        let rate = r.u32()?;
        r.u32()?; // bytes per second
        r.u16()?; // bytes per sample of all channels
        let bits = r.u16()?;
        if (format, bits) != (1, 16) || channels == 0 {
            return invalid(format!(
                "sound {sound}: format {format} with {bits} bits, {channels} channels"
            ));
        }
        let length = length
            .checked_sub(SOUND_HEADER)
            .ok_or_else(|| Error::Invalid(format!("sound {sound}: length {length}")))?;
        let samples = r
            .bytes(length)?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect();
        Ok(Sound {
            rate,
            channels,
            samples,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = START.to_vec();
        d.resize(TABLE, 0);
        let mut put = |v: &[u32]| d.extend(v.iter().flat_map(|v| v.to_le_bytes()));
        put(&[0x11f74, 2 << 16 | 16, 44, 52]); // two sounds
        put(&[1, 56]); // one variant
        put(&[0]); // none
        put(&[24, 1 << 16 | 1, 22050, 44100, 16 << 16 | 2, 0xffff_0005]);
        d
    }

    #[test]
    fn reads() {
        let f = SoundFile::parse(sample()).unwrap();
        assert_eq!(
            (f.len(), f.variants(0), f.variants(1), f.variants(9)),
            (2, 1, 0, 0)
        );
        let s = f.sound(0, 0).unwrap();
        assert_eq!((s.rate, s.channels), (22050, 1));
        assert_eq!(s.samples, [5, -1]);
        assert!(matches!(f.sound(1, 0), Err(Error::NotFound(_))));
    }

    #[test]
    fn damage_never_panics() {
        let good = sample();
        for n in 0..good.len() {
            if let Ok(f) = SoundFile::parse(good[..n].to_vec()) {
                assert!(f.sound(0, 0).is_err());
            }
        }
        for i in 0..good.len() {
            for v in [0, 1, 0x7f, 0xff] {
                let mut bad = good.clone();
                bad[i] = v;
                if let Ok(f) = SoundFile::parse(bad) {
                    (0..f.len()).for_each(|s| drop(f.sound(s, 0)));
                }
            }
        }
    }
}
