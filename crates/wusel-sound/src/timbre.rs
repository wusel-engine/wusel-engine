// SPDX-License-Identifier: GPL-3.0-or-later

//! Timbre libraries (`DRIVERS/SETT_SND.AD`, `.OPL`): how an AdLib or Sound Blaster card is
//! to be set for each instrument and drum. The format belongs to the Miles sound drivers
//! that many DOS games used: a list of instrument number, bank and position, ended by bank
//! 255; then per instrument its length, a transposition and the values of the chip's
//! registers for two operators (longer entries, for four, are cut to the first two).

use crate::{Error, Result};
use std::path::Path;

/// The bank of the drums; the instrument number is the drum's key.
pub const DRUM_BANK: u8 = 127;
const MOST_ENTRIES: usize = 4096;

/// One of the two sine generators of a voice, as its registers say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Operator {
    /// Trembling of the loudness and of the pitch.
    pub tremolo: bool,
    pub vibrato: bool,
    /// The tone stays at the sustain level while the key is down.
    pub sustained: bool,
    /// High notes run faster through the envelope.
    pub faster: bool,
    /// 0 stands for one half.
    pub multiple: u8,
    /// High notes are quieter: 0 no, 1 by 3 dB per octave, 2 by 1.5 dB, 3 by 6 dB.
    pub key_scale: u8,
    /// Attenuation in steps of 0.75 dB, 0-63.
    pub level: u8,
    pub attack: u8,
    pub decay: u8,
    /// Attenuation in steps of 3 dB, 0-15.
    pub sustain: u8,
    pub release: u8,
    /// Sine, its upper half, both halves up, quarters.
    pub wave: u8,
}

impl Operator {
    fn parse(b: &[u8; 5]) -> Self {
        Self {
            tremolo: b[0] & 0x80 != 0,
            vibrato: b[0] & 0x40 != 0,
            sustained: b[0] & 0x20 != 0,
            faster: b[0] & 0x10 != 0,
            multiple: b[0] & 15,
            key_scale: b[1] >> 6,
            level: b[1] & 63,
            attack: b[2] >> 4,
            decay: b[2] & 15,
            sustain: b[3] >> 4,
            release: b[3] & 15,
            wave: b[4] & 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Timbre {
    /// Semitones to add; for a drum the note to be played.
    pub transpose: i8,
    /// How much the first operator modulates itself, 0-7.
    pub feedback: u8,
    /// Both operators are heard, instead of the first one modulating the second.
    pub additive: bool,
    pub operators: [Operator; 2],
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Library {
    /// Bank, number, timbre.
    entries: Vec<(u8, u8, Timbre)>,
}

impl Library {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(&crate::read_file(path)?)
    }

    pub fn parse(data: &[u8]) -> Result<Self> {
        let bad = || Error::Invalid("damaged timbre library".into());
        let mut entries = Vec::new();
        for head in data.chunks_exact(6) {
            let &[number, bank, a, b, c, d] = head else { break };
            if bank == 255 || number == 255 {
                break;
            }
            let at = u32::from_le_bytes([a, b, c, d]) as usize;
            let body = data.get(at..at.checked_add(14).ok_or_else(bad)?).ok_or_else(bad)?;
            let length = u16::from_le_bytes([body[0], body[1]]);
            if length < 14 || entries.len() >= MOST_ENTRIES {
                return Err(bad());
            }
            let operator = |from: usize| Operator::parse(&std::array::from_fn(|i| body[from + i]));
            let timbre = Timbre {
                transpose: body[2] as i8,
                feedback: body[8] >> 1 & 7,
                additive: body[8] & 1 != 0,
                operators: [operator(3), operator(9)],
            };
            entries.push((bank, number, timbre));
        }
        if entries.is_empty() {
            return Err(bad());
        }
        Ok(Self { entries })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn timbre(&self, bank: u8, number: u8) -> Option<&Timbre> {
        self.entries.iter().find(|e| (e.0, e.1) == (bank, number)).map(|e| &e.2)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A plain sine for instrument 5 and a decaying one for drum 40 (played as note 60).
    pub fn sample() -> Vec<u8> {
        let mut d = vec![5, 0, 18, 0, 0, 0, 40, 127, 32, 0, 0, 0, 255, 255, 0, 0, 0, 0];
        d.extend([14, 0, 0, 0x21, 0x3F, 0xF0, 0x0F, 0, 0, 0x21, 0, 0xF0, 0x0F, 0]);
        d.extend([14, 0, 60, 0x01, 0x3F, 0xF0, 0x0F, 0, 0, 0x01, 0, 0xF6, 0xF6, 0]);
        d
    }

    #[test]
    fn reads() {
        let l = Library::parse(&sample()).unwrap();
        assert_eq!(l.len(), 2);
        let t = l.timbre(0, 5).unwrap();
        assert_eq!((t.transpose, t.feedback, t.additive), (0, 0, false));
        assert_eq!((t.operators[0].level, t.operators[1].level), (63, 0));
        assert!(t.operators[1].sustained && t.operators[1].multiple == 1);
        let d = l.timbre(DRUM_BANK, 40).unwrap();
        assert_eq!((d.transpose, d.operators[1].decay, d.operators[1].sustain), (60, 6, 15));
        assert!(l.timbre(0, 6).is_none());
    }

    #[test]
    fn damage_gives_errors() {
        let good = sample();
        for n in 0..good.len() {
            assert!(Library::parse(&good[..n]).is_err(), "{n}");
            for v in [0, 1, 0x7F, 0xFF] {
                let mut bad = good.clone();
                bad[n] = v;
                let _ = Library::parse(&bad);
            }
        }
    }
}
