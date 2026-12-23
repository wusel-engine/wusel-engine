// SPDX-License-Identifier: GPL-3.0-or-later

//! All sound effects of a game, decoded.

use crate::mixer::Sample;
use crate::{Error, Game, Result, Rng, s2};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use wusel_formats_s2 as f2;
use wusel_formats_s3 as f3;

/// Sounds by number; some have several variants.
#[derive(Debug, Clone, Default)]
pub struct Bank {
    sounds: BTreeMap<u16, Vec<Arc<Sample>>>,
}

impl Bank {
    /// Reads everything. A single damaged sound is left out with a warning; the error is
    /// for games without any.
    pub fn open(game: Game, folder: &Path) -> Result<Self> {
        let bank = match game {
            Game::S1 => s1_sounds(folder)?,
            Game::S2 => s2_sounds(folder)?,
            Game::S3 => s3_sounds(folder)?,
            Game::S4 => s4_sounds(folder)?,
        };
        if bank.sounds.is_empty() {
            return Err(Error::Invalid(format!("no sounds in {}", folder.display())));
        }
        Ok(bank)
    }

    fn add(&mut self, number: u16, sample: Result<Sample>) {
        match sample {
            Ok(s) if s.data.is_empty() => {}
            Ok(s) => self.sounds.entry(number).or_default().push(Arc::new(s)),
            Err(e) => log::warn!("sound {number}: {e}"),
        }
    }

    /// One of a sound's variants, by chance.
    pub fn sample(&self, number: u16, rng: &mut Rng) -> Option<&Arc<Sample>> {
        let variants = self.sounds.get(&number)?;
        variants.get(rng.below(variants.len() as u32) as usize)
    }

    /// Everything: number and variants.
    pub fn sounds(&self) -> impl Iterator<Item = (u16, &[Arc<Sample>])> {
        self.sounds.iter().map(|(&n, v)| (n, v.as_slice()))
    }
}

fn s1_sounds(folder: &Path) -> Result<Bank> {
    let game = wusel_formats_s1::Game::open(folder)?;
    let mut bank = Bank::default();
    for n in wusel_formats_s1::game::SOUNDS {
        let sample = game.sound(n).map(|s| {
            let data = s.samples.iter().map(|&v| (v as f32 - 128.0) / 128.0).collect();
            Sample::new(wusel_formats_s1::sound::RATE, 1, data)
        });
        bank.add(n as u16, sample.map_err(Error::from));
    }
    Ok(bank)
}

fn s2_sample(sound: &f2::sound::Sound, number: u16) -> Option<Sample> {
    let f2::sound::Sound::Wave(w) = sound else { return None };
    let rate = if w.has_header { w.rate } else { s2::rate(number) };
    Some(Sample::new(rate, w.channels as usize, w.samples()))
}

/// The archive of the first editions, or the single files of the History Edition.
fn s2_sounds(folder: &Path) -> Result<Bank> {
    let mut bank = Bank::default();
    let files = f2::resolve(folder, "DATA/sound");
    if files.is_dir() {
        for number in 51..=115 {
            let Some(name) = s2::file(number) else { continue };
            let path = f2::resolve(&files, &name);
            if path.is_file() {
                match f2::sound::Sound::open(&path) {
                    Ok(s) => {
                        s2_sample(&s, number).into_iter().for_each(|s| bank.add(number, Ok(s)))
                    }
                    Err(e) => bank.add(number, Err(e.into())),
                }
            }
        }
    }
    if bank.sounds.is_empty() {
        let archive = f2::archive::Archive::open(&f2::resolve(folder, f2::content::SOUND_ARCHIVE))?;
        for number in 0..archive.len().min(u16::MAX as usize) as u16 {
            let sample = archive.sound(number as usize).and_then(|s| s2_sample(s, number));
            // entries of two bytes hold nothing
            if let Some(s) = sample.filter(|s| s.frames() > 2) {
                bank.add(number, Ok(s));
            }
        }
    }
    Ok(bank)
}

fn s4_sounds(folder: &Path) -> Result<Bank> {
    use wusel_formats::sound::{SOUND_IDS, SoundBank};
    let file = SoundBank::open(&f2::resolve(folder, "Snd"))?;
    let mut bank = Bank::default();
    for id in SOUND_IDS.iter().map(|e| e.0) {
        let Some((first, count)) = SoundBank::variants(id) else { continue };
        for entry in first..first + count {
            match file.decode(entry) {
                Ok(Some(pcm)) => {
                    let data = pcm.samples.iter().map(|&v| v as f32 / 32768.0).collect();
                    bank.add(id, Ok(Sample::new(pcm.rate, pcm.channels as usize, data)));
                }
                Ok(None) => {}
                Err(error) => bank.add(id, Err(error.into())),
            }
        }
    }
    Ok(bank)
}

fn s3_sounds(folder: &Path) -> Result<Bank> {
    let mut bank = Bank::default();
    let path = f2::resolve(folder, &format!("SND/{}", f3::contents::sounds::FILE_NAME));
    let file = f3::sound::SoundFile::open(&path)?;
    for sound in 0..file.len().min(u16::MAX as usize) {
        for variant in 0..file.variants(sound) {
            let sample = file.sound(sound, variant);
            let sample = sample.map(|s| Sample::from_i16(s.rate, s.channels as usize, &s.samples));
            bank.add(sound as u16, sample.map_err(Error::from));
        }
    }
    Ok(bank)
}
