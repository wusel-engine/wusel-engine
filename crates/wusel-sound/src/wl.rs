// Copyright (C) 2005-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c,
// src/sound: which sounds are played when, and how loud.
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Widelands: its sounds have names, and the rules of the game say when one may be heard. What
//! differs from the original: a sound that is not read yet is played a moment later, and the
//! interface's sounds have voices of their own.

use crate::decode;
use crate::desk::Desk;
use crate::mixer::{Cmd, Event, Group, Sample};
use crate::music::{Jukebox, Order, Piece, Playlist};
use crate::speaker::Settings;
use crate::Rng;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// The highest priority: heard in any case.
pub const FULL: u16 = 10_000;
/// Seconds until a sound that was heard is as likely again as its priority says.
const REST: f64 = 20.0;
/// A sound that took longer to read comes too late.
const LATE: f64 = 0.4;

const WORLD: Group = 0;
const INTERFACE: Group = 1;

/// A sound that may be heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wanted<'a> {
    /// Without ending and number, as in the data: `sound/click`.
    pub name: &'a str,
    /// 1 to [`FULL`]; how likely it is heard.
    pub priority: u16,
    /// It may be heard several times at once.
    pub several: bool,
    /// A click, a message: not of the land, heard whenever it is wanted.
    pub interface: bool,
    /// 0 to 1.
    pub gain: f32,
    /// 0 left to 1 right.
    pub pan: f32,
}

/// Reads all variants of a sound.
pub type Read = Box<dyn Fn(&str) -> Vec<Vec<u8>> + Send>;

#[derive(Default)]
struct Set {
    /// `None`: being read.
    samples: Option<Vec<Arc<Sample>>>,
    /// When it was heard last.
    last: f64,
    playing: Vec<u64>,
    /// Wanted before it was read: since when, group, gain and pan.
    waiting: Option<(f64, Group, f32, f32)>,
}

pub struct Speaker {
    desk: Desk,
    rng: Rng,
    settings: Settings,
    muted: bool,
    sets: HashMap<String, Set>,
    ask: Sender<String>,
    read: Receiver<(String, Vec<Sample>)>,
    jukebox: Jukebox,
}

/// The pieces that are played during a match.
pub fn pieces(data: &Path) -> Vec<Piece> {
    let all = (0..100).map(|n| data.join(format!("music/ingame_{n:02}.ogg")));
    all.take_while(|p| p.is_file()).map(Piece::File).collect()
}

/// Those of its menu; those of a match if this copy has none.
pub fn menu_pieces(data: &Path) -> Vec<Piece> {
    let numbered = (0..100).map(|n| data.join(format!("music/menu_{n:02}.ogg"))).take_while(|p| p.is_file());
    let all: Vec<Piece> = std::iter::once(data.join("music/menu.ogg")).filter(|p| p.is_file()).chain(numbered).map(Piece::File).collect();
    if all.is_empty() { pieces(data) } else { all }
}

/// The original weakens the other side the more, the farther a sound is on one; the mixer
/// leaves both sides alone in the middle. Gain and pan for the mixer.
fn sides(pan: f32) -> (f32, f32) {
    let right = pan.clamp(0.0, 1.0);
    let left = 1.0 - right;
    let most = left.max(right);
    (most, if right <= left { right / most / 2.0 } else { 1.0 - left / most / 2.0 })
}

/// People and houses at work, by the name of a sound of the land.
fn is_work(name: &str) -> bool {
    let others = ["sound/military/", "sound/animals/", "sound/create_construction_site"];
    !others.iter().any(|o| name.starts_with(o))
}

/// How likely a sound of the land is heard, 0 to 1. `rest`: seconds since the last time.
fn chance(priority: u16, rest: f64) -> f64 {
    if rest > REST { 1.0 } else { f64::from(priority) / f64::from(FULL) * rest / REST }
}

impl Speaker {
    /// With the default output device; without one everything works, but silently.
    pub fn new(settings: Settings, read: Read) -> Self {
        let desk = Desk::open().unwrap_or_else(|e| {
            log::warn!("no sound: {e}");
            Desk::silent()
        });
        Self::with(desk, Rng::from_time(), settings, read)
    }

    /// For tests: sound comes only from [`Speaker::render`].
    pub fn without_device(rate: u32, seed: u64, settings: Settings, read: Read) -> Self {
        Self::with(Desk::without_device(rate), Rng::new(seed), settings, read)
    }

    fn with(desk: Desk, rng: Rng, settings: Settings, read: Read) -> Self {
        let (ask, asked) = channel::<String>();
        let (tell, told) = channel();
        let work = move || {
            for name in asked {
                let decoded = read(&name).into_iter().map(decode::ogg);
                let good = decoded.filter_map(|s| s.inspect_err(|e| log::warn!("sound {name}: {e}")).ok());
                let good: Vec<Sample> = good.collect();
                if tell.send((name, good)).is_err() {
                    return;
                }
            }
        };
        if let Err(e) = std::thread::Builder::new().name("sounds".into()).spawn(work) {
            log::warn!("sounds: {e}");
        }
        let mut speaker =
            Self { desk, rng, settings, muted: false, sets: HashMap::new(), ask, read: told, jukebox: Jukebox::default() };
        speaker.levels();
        speaker
    }

    pub fn render(&mut self, frames: usize) -> &[f32] {
        self.desk.render(frames)
    }

    pub fn settings(&self) -> Settings {
        self.settings
    }

    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
        self.levels();
    }

    /// Silences everything, for example while the window is in the background.
    pub fn mute(&mut self, muted: bool) {
        self.muted = muted;
        self.levels();
    }

    fn levels(&mut self) {
        let part = |v: u8| f32::from(v.min(100)) / 100.0;
        self.desk.send(Cmd::Master(if self.muted { 0.0 } else { part(self.settings.master) }));
        for group in [WORLD, INTERFACE] {
            self.desk.send(Cmd::Group { group, gain: part(self.settings.effects), ms: 0 });
        }
        // (the original begins with half of what is possible)
        self.jukebox.set_gain(&mut self.desk, part(self.settings.music) * 0.8);
    }

    /// Reads a sound before it is wanted.
    pub fn load(&mut self, name: &str) {
        if !self.sets.contains_key(name) {
            // not everything at the beginning
            let last = self.desk.now() - f64::from(self.rng.below(2000)) / 1000.0;
            self.sets.insert(name.into(), Set { last, ..Set::default() });
            let _ = self.ask.send(name.into());
        }
    }

    /// Allies show something: a sound of our own.
    pub fn signal(&mut self, kind: crate::signal::Kind) {
        self.desk.play(INTERFACE, crate::signal::sample(kind), crate::speaker::SIGNAL, 0.5, false);
    }

    /// Plays a sound if its turn has come.
    pub fn play(&mut self, w: Wanted) {
        self.load(w.name);
        let now = self.desk.now();
        let luck = f64::from(self.rng.unit());
        let Some(set) = self.sets.get_mut(w.name) else { return };
        if !w.interface {
            if !w.several && (!set.playing.is_empty() || set.waiting.is_some()) {
                return;
            }
            if w.priority < FULL && luck > chance(w.priority, now - set.last) {
                return;
            }
        }
        let group = if w.interface { INTERFACE } else { WORLD };
        let (gain, pan) = sides(w.pan);
        let work = if !w.interface && is_work(w.name) { f32::from(self.settings.work.min(100)) / 100.0 } else { 1.0 };
        let gain = gain * w.gain.clamp(0.0, 1.0) * work;
        if gain <= 0.0 {
            return;
        }
        if set.samples.is_none() {
            set.waiting = Some((now, group, gain, pan));
        } else {
            self.begin(w.name, group, gain, pan);
        }
    }

    fn begin(&mut self, name: &str, group: Group, gain: f32, pan: f32) {
        let now = self.desk.now();
        let Some(set) = self.sets.get_mut(name) else { return };
        let Some(samples) = set.samples.as_ref().filter(|s| !s.is_empty()) else { return };
        let sample = samples[self.rng.below(samples.len() as u32) as usize].clone();
        set.last = now;
        set.playing.push(self.desk.play(group, sample, gain, pan, false));
    }

    /// Once per frame.
    pub fn update(&mut self) {
        while let Ok((name, samples)) = self.read.try_recv() {
            let now = self.desk.now();
            let Some(set) = self.sets.get_mut(&name) else { continue };
            set.samples = Some(samples.into_iter().filter(|s| !s.data.is_empty()).map(Arc::new).collect());
            if let Some((since, group, gain, pan)) = set.waiting.take()
                && now - since < LATE
            {
                self.begin(&name, group, gain, pan);
            }
        }
        for e in self.desk.events() {
            match e {
                Event::VoiceEnded(id) => self.sets.values_mut().for_each(|s| s.playing.retain(|p| *p != id)),
                Event::StreamEnded(id) => _ = self.jukebox.ended(&mut self.desk, id, &mut self.rng),
            }
        }
    }

    /// Plays these pieces in any order, for ever.
    pub fn music(&mut self, pieces: Vec<Piece>) {
        let mut list = Playlist::new(pieces, 250).shuffled(&mut self.rng);
        list.order = Order::Random;
        self.jukebox.switch(&mut self.desk, vec![list], 250);
    }

    pub fn stop_music(&mut self, fade_ms: u32) {
        self.jukebox.stop(&mut self.desk, fade_ms);
    }

    /// Name of the piece that is playing.
    pub fn title(&self) -> Option<String> {
        self.jukebox.playing().map(|(_, t)| t.piece.name())
    }

    /// Number of sounds that are playing.
    pub fn voices(&self) -> usize {
        self.sets.values().map(|s| s.playing.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sides_as_in_the_original() {
        for right in [0.0, 0.2, 0.5, 0.7, 1.0f32] {
            let (gain, pan) = sides(right);
            let (l, r) = crate::mixer::pan_gains(pan);
            assert!((gain * l - (1.0 - right)).abs() < 1e-6 && (gain * r - right).abs() < 1e-6, "{right}");
        }
    }

    #[test]
    fn sounds_need_a_rest() {
        assert_eq!(chance(5000, 10.0), 0.25);
        assert_eq!(chance(5000, 0.0), 0.0);
        assert_eq!(chance(100, 30.0), 1.0);
    }

    #[test]
    fn work_and_others() {
        assert!(["sound/smiths/smith", "sound/woodcutting/tree_falling", "sound/farm/sheep"].iter().all(|n| is_work(n)));
        assert!(!["sound/military/site_occupied", "sound/animals/bird"].iter().any(|n| is_work(n)));
    }

    /// Only with the game's data: every sound and one piece of music can be read.
    #[test]
    fn reads_the_original_sounds() {
        let Some(data) = std::env::var_os("WUSEL_DATA_WL").map(std::path::PathBuf::from) else { return };
        let click = std::fs::read(data.join("sound/click.ogg")).unwrap();
        let read = move |name: &str| if name == "sound/click" { vec![click.clone()] } else { Vec::new() };
        let mut speaker = Speaker::without_device(48_000, 5, Settings::default(), Box::new(read));
        let click = Wanted { name: "sound/click", priority: FULL, several: true, interface: true, gain: 1.0, pan: 0.5 };
        speaker.play(click);
        speaker.play(Wanted { name: "sound/none", ..click });
        let mut loudest = 0.0f32;
        for _ in 0..200 {
            std::thread::sleep(std::time::Duration::from_millis(1));
            speaker.update();
            loudest = speaker.render(480).iter().fold(loudest, |a, b| a.max(b.abs()));
        }
        assert!(loudest > 0.05, "{loudest}");
        assert_eq!(speaker.voices(), 0);
        let mut folders = vec![data.join("sound")];
        let mut found = 0;
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|e| e == "ogg") {
                    let s = decode::ogg(std::fs::read(&path).unwrap()).unwrap_or_else(|e| panic!("{path:?}: {e}"));
                    assert!(s.seconds() > 0.02 && s.data.iter().any(|v| v.abs() > 0.01), "{path:?}");
                    found += 1;
                }
            }
        }
        assert!(found > 50);
        if let Some(Piece::File(path)) = pieces(&data).first() {
            let mut frames = 0;
            let rate = decode::file(path, 20.0, 0, &mut |s| {
                frames += s.len() / 2;
                frames < 100_000
            });
            assert!(rate.unwrap() > 20_000 && frames >= 100_000);
        }
    }
}
