// SPDX-License-Identifier: GPL-3.0-or-later

//! Plays MIDI files: the notes in order of time, handed to one of the two synthesizers.

use crate::{Error, Result, fm, own};
use wusel_formats_s2::midi::Midi;

/// The channel of the drums.
pub const DRUMS: u8 = 9;
/// Nobody writes more notes than that into one piece.
const MOST_EVENTS: usize = 1_000_000;
/// The last notes may ring for so long, in seconds.
const TAIL: f64 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    On {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    Off {
        channel: u8,
        note: u8,
    },
    Program {
        channel: u8,
        program: u8,
    },
    Control {
        channel: u8,
        number: u8,
        value: u8,
    },
    /// -8192 to 8191; two semitones each way.
    Bend {
        channel: u8,
        value: i16,
    },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Song {
    /// In order, with the time in seconds.
    pub events: Vec<(f64, Event)>,
    pub seconds: f64,
    /// The part that is played again and again (controllers 116 and 117).
    pub repeat: Option<(f64, f64)>,
}

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn u8(&mut self) -> Result<u8> {
        let (&first, rest) = self.0.split_first().ok_or_else(end)?;
        self.0 = rest;
        Ok(first)
    }

    fn skip(&mut self, n: usize) -> Result<&[u8]> {
        let (skipped, rest) = self.0.split_at_checked(n).ok_or_else(end)?;
        self.0 = rest;
        Ok(skipped)
    }

    fn quantity(&mut self) -> Result<u32> {
        let mut v = 0;
        for _ in 0..4 {
            let b = self.u8()?;
            v = v << 7 | (b & 0x7F) as u32;
            if b < 0x80 {
                return Ok(v);
            }
        }
        Err(Error::Invalid("bad number in a MIDI file".into()))
    }
}

fn end() -> Error {
    Error::Invalid("unexpected end of a MIDI track".into())
}

enum Raw {
    Event(Event),
    /// Microseconds per quarter.
    Tempo(u32),
}

/// Appends the events of a track with their time in ticks; returns its end.
fn track(data: &[u8], out: &mut Vec<(u64, Raw)>) -> Result<u64> {
    let mut r = Bytes(data);
    let mut time = 0u64;
    let mut running = 0u8;
    while !r.0.is_empty() {
        time += r.quantity()? as u64;
        let first = r.u8()?;
        let (status, data) = if first < 0x80 { (running, Some(first)) } else { (first, None) };
        match status {
            0xFF => {
                let kind = r.u8()?;
                let len = r.quantity()? as usize;
                let body = r.skip(len)?;
                match (kind, body) {
                    (0x2F, _) => return Ok(time),
                    (0x51, &[a, b, c]) => {
                        out.push((time, Raw::Tempo(u32::from_be_bytes([0, a, b, c]))));
                    }
                    _ => {}
                }
                continue;
            }
            0xF0..0xFF => {
                let len = r.quantity()? as usize;
                r.skip(len)?;
                continue;
            }
            0x80.. => {}
            _ => return Err(Error::Invalid("MIDI data without a command".into())),
        }
        running = status;
        let a = match data {
            Some(a) => a,
            None => r.u8()?,
        } & 0x7F;
        let channel = status & 15;
        let event = match status >> 4 {
            0xC => Event::Program { channel, program: a },
            0xD => continue,
            kind => {
                let b = r.u8()? & 0x7F;
                match kind {
                    8 => Event::Off { channel, note: a },
                    9 if b == 0 => Event::Off { channel, note: a },
                    9 => Event::On { channel, note: a, velocity: b },
                    0xB => Event::Control { channel, number: a, value: b },
                    0xE => Event::Bend { channel, value: ((b as i16) << 7 | a as i16) - 8192 },
                    _ => continue,
                }
            }
        };
        if out.len() >= MOST_EVENTS {
            return Err(Error::Invalid("too many notes".into()));
        }
        out.push((time, Raw::Event(event)));
    }
    Ok(time)
}

impl Song {
    pub fn new(midi: &Midi) -> Result<Self> {
        if midi.ticks_per_quarter == 0 || midi.ticks_per_quarter & 0x8000 != 0 {
            return Err(Error::Invalid("MIDI file that counts in frames".into()));
        }
        let mut raw = Vec::new();
        let mut last = 0;
        for data in &midi.tracks {
            last = last.max(track(data, &mut raw)?);
        }
        raw.sort_by_key(|e| e.0);
        let (mut tick, mut time, mut tempo) = (0u64, 0f64, 500_000u32);
        let mut events = Vec::new();
        let (mut from, mut repeat) = (None, None);
        let mut advance = |to: u64, tempo: u32| {
            let quarters = (to - tick) as f64 / midi.ticks_per_quarter as f64;
            tick = to;
            time += quarters * tempo as f64 / 1e6;
            time
        };
        for (at, e) in raw {
            let now = advance(at, tempo);
            match e {
                Raw::Tempo(t) => tempo = t,
                Raw::Event(Event::Control { number: 116, .. }) => from = Some(now),
                Raw::Event(Event::Control { number: 117, .. }) => {
                    repeat = from.filter(|&f| now - f > 1.0).map(|f| (f, now));
                }
                Raw::Event(e) => events.push((now, e)),
            }
        }
        let seconds = advance(last, tempo);
        Ok(Self { events, seconds, repeat })
    }
}

/// What the controllers of a channel say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Channel {
    pub program: u8,
    pub volume: u8,
    pub expression: u8,
    /// 0 left, 64 middle, 127 right.
    pub pan: u8,
    /// Part of the sound that goes into the reverb.
    pub reverb: u8,
    pub pedal: bool,
    /// Semitones.
    pub bend: f32,
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            program: 0,
            volume: 100,
            expression: 127,
            pan: 64,
            reverb: 40,
            pedal: false,
            bend: 0.0,
        }
    }
}

impl Channel {
    pub fn control(&mut self, number: u8, value: u8) {
        match number {
            7 => self.volume = value,
            10 => self.pan = value,
            11 => self.expression = value,
            64 => self.pedal = value >= 64,
            91 => self.reverb = value,
            121 => {
                self.expression = 127;
                self.pedal = false;
                self.bend = 0.0;
            }
            _ => {}
        }
    }

    /// 0 left to 1 right.
    pub fn side(&self) -> f32 {
        (self.pan.max(1) - 1) as f32 / 126.0
    }
}

pub enum Synth {
    Fm(Box<fm::Synth>),
    Own(Box<own::Synth>),
}

impl Synth {
    fn event(&mut self, e: Event) {
        match self {
            Self::Fm(s) => s.event(e),
            Self::Own(s) => s.event(e),
        }
    }

    fn render(&mut self, out: &mut [f32]) {
        match self {
            Self::Fm(s) => s.render(out),
            Self::Own(s) => s.render(out),
        }
    }

    fn is_silent(&self) -> bool {
        match self {
            Self::Fm(s) => s.is_silent(),
            Self::Own(s) => s.is_silent(),
        }
    }
}

/// A song on its way through a synthesizer.
pub struct Player {
    song: Song,
    synth: Synth,
    rate: f64,
    /// Play the part to be repeated for ever.
    endless: bool,
    next: usize,
    /// Frames since the start; `shift` seconds of them were repetitions.
    frames: u64,
    shift: f64,
}

impl Player {
    /// `rate`: the one the synthesizer was made for.
    pub fn new(song: Song, synth: Synth, rate: u32, start: f64, endless: bool) -> Self {
        let endless = endless && song.repeat.is_some();
        let mut p =
            Self { song, synth, rate: rate as f64, endless, next: 0, frames: 0, shift: 0.0 };
        if start > 0.0 {
            // everything up to there except for the notes
            while let Some(&(at, e)) = p.song.events.get(p.next).filter(|e| e.0 < start) {
                if !matches!(e, Event::On { .. } | Event::Off { .. }) {
                    p.synth.event(e);
                }
                p.next += 1;
                p.frames = (at * p.rate) as u64;
            }
            p.frames = p.frames.max((start.min(p.song.seconds) * p.rate) as u64);
        }
        p
    }

    /// Frames until a moment of the song, rounded.
    fn until(&self, time: f64) -> u64 {
        ((time + self.shift) * self.rate).round().max(0.0) as u64
    }

    /// Fills `out` with stereo frames. False when the song is over and silent; then there
    /// was nothing left to render.
    pub fn render(&mut self, out: &mut [f32]) -> bool {
        out.fill(0.0);
        let mut at = 0;
        let all = out.len() / 2;
        while at < all {
            if let Some((from, to)) = self.song.repeat.filter(|_| self.endless)
                && self.frames >= self.until(to)
            {
                self.shift += to - from;
                self.next = self.song.events.partition_point(|e| e.0 < from);
            }
            while let Some(&(time, e)) = self.song.events.get(self.next) {
                if self.until(time) > self.frames {
                    break;
                }
                self.synth.event(e);
                self.next += 1;
            }
            let mut stop = match self.song.events.get(self.next) {
                Some(e) => self.until(e.0),
                None => {
                    let end = self.until(self.song.seconds);
                    let tail = self.until(self.song.seconds + TAIL);
                    let over = self.frames >= tail || self.synth.is_silent();
                    if !self.endless && self.frames >= end && over {
                        // what was rendered before still counts
                        return at > 0;
                    }
                    if self.frames < end { end } else { self.frames + 512 }
                }
            };
            if let Some((_, to)) = self.song.repeat.filter(|_| self.endless) {
                stop = stop.min(self.until(to));
            }
            let n = (stop.saturating_sub(self.frames).max(1) as usize).min(all - at);
            self.synth.render(&mut out[2 * at..2 * (at + n)]);
            self.frames += n as u64;
            at += n;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn midi(tracks: &[&[u8]]) -> Midi {
        Midi { ticks_per_quarter: 100, tracks: tracks.iter().map(|t| t.to_vec()).collect() }
    }

    #[test]
    fn times_follow_the_tempo() {
        let m = midi(&[
            &[
                0, 0xFF, 0x51, 3, 0x07, 0xA1, 0x20, 100, 0xFF, 0x51, 3, 0x0F, 0x42, 0x40, 0, 0xFF,
                0x2F, 0,
            ],
            &[
                0, 0xC1, 48, 50, 0x91, 60, 90, 50, 60, 0, 100, 62, 80, 0, 0x81, 62, 0, 0, 0xE1, 0,
                0x60, 0, 0xF0, 2, 1, 0xF7, 100, 0xFF, 0x2F, 0,
            ],
        ]);
        let s = Song::new(&m).unwrap();
        let want = [
            (0.0, Event::Program { channel: 1, program: 48 }),
            (0.25, Event::On { channel: 1, note: 60, velocity: 90 }),
            (0.5, Event::Off { channel: 1, note: 60 }),
            (1.5, Event::On { channel: 1, note: 62, velocity: 80 }),
            (1.5, Event::Off { channel: 1, note: 62 }),
            (1.5, Event::Bend { channel: 1, value: 4096 }),
        ];
        assert_eq!(s.events, want);
        assert_eq!((s.seconds, s.repeat), (2.5, None));
    }

    #[test]
    fn damage() {
        let good: &[u8] = &[
            0, 0xFF, 0x51, 3, 7, 0xA1, 0x20, 0, 0xC0, 5, 10, 0x90, 60, 90, 20, 60, 0, 0, 0xB0, 7,
            9, 0x81, 0, 0xFF, 0x2F, 0,
        ];
        assert!(Song::new(&midi(&[good])).is_ok());
        assert!(Song::new(&midi(&[&good[..12]])).is_err());
        assert!(Song::new(&midi(&[&[0, 60, 1]])).is_err());
        for n in 0..good.len() {
            let _ = Song::new(&midi(&[&good[..n]]));
            for v in [0, 0x7F, 0x80, 0xFF] {
                let mut bad = good.to_vec();
                bad[n] = v;
                let _ = Song::new(&midi(&[&bad]));
            }
        }
        for ticks in [0, 0xE728] {
            assert!(Song::new(&Midi { ticks_per_quarter: ticks, tracks: vec![] }).is_err());
        }
    }

    fn synth(rate: u32) -> Synth {
        Synth::Own(Box::new(own::Synth::new(rate)))
    }

    #[test]
    fn plays_ends_and_repeats() {
        // one note of a second in a song of two seconds; the part from 0.5 to 1.75 repeats
        let m = midi(&[&[
            100, 0x90, 60, 100, 0, 0xB0, 116, 0, 0x81, 0x48, 0x80, 60, 0, 0x32, 0xB0, 117, 0, 50,
            0xFF, 0x2F, 0,
        ]]);
        let song = Song::new(&m).unwrap();
        assert_eq!((song.seconds, song.repeat), (2.0, Some((0.5, 1.75))));
        let mut buf = vec![0.0; 2 * 800];
        let mut p = Player::new(song.clone(), synth(8000), 8000, 0.0, false);
        let mut blocks = 0;
        let mut loud = vec![];
        while p.render(&mut buf) {
            loud.push(buf.iter().any(|x| x.abs() > 0.01));
            blocks += 1;
            assert!(blocks < 200);
        }
        assert!((20..80).contains(&blocks), "{blocks}");
        assert!(!loud[2] && loud[8]);
        // for ever
        let mut p = Player::new(song.clone(), synth(8000), 8000, 0.0, true);
        assert!((0..1000).all(|_| p.render(&mut buf)));
        // from the middle: the note is not started late
        let mut p = Player::new(song, synth(8000), 8000, 1.0, false);
        p.render(&mut buf);
        assert!(buf.iter().all(|&x| x == 0.0));
    }
}
