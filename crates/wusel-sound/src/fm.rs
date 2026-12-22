// SPDX-License-Identifier: GPL-3.0-or-later

//! The sound of an AdLib or Sound Blaster card: synthesis by frequency modulation with two
//! operators per voice, like Yamaha's chips YM3812 (OPL2) and YMF262 (OPL3), set up by the
//! game's own [`Library`] of timbres.
//!
//! Written from the chips' public documentation: steps of the levels and envelopes, how
//! rates and levels follow the pitch, depth of modulation and feedback, speed of tremolo
//! and vibrato, the four wave forms. It does not copy the chip bit by bit; the most audible
//! property, wave tables of only 1024 steps, is kept. Other than the chip it has as many
//! voices as a piece needs, and channels can stand anywhere between left and right.

use crate::midi::{Channel, DRUMS, Event};
use crate::timbre::{DRUM_BANK, Library, Operator, Timbre};
use std::f32::consts::{PI, TAU};

/// The chip's own frames per second.
pub const RATE: u32 = 49716;
const WAVE: usize = 1024;
/// The envelope counts in steps of 0.1875 dB; here a voice cannot be heard any more.
const SILENT: u32 = 511;
const STEP_DB: f32 = 0.1875;
/// Peak phase shift of the second operator by the first, in turns (8 pi).
const DEPTH: f32 = 4.0;
/// Loudness of one voice, chosen so that the full pieces stay below the limiter.
const GAIN: f32 = 0.2;
const MOST_VOICES: usize = 64;

/// Attenuation at 3 dB per octave in the topmost octave, by the upper four bits of the
/// frequency number.
#[rustfmt::skip]
const KEY_SCALE: [f32; 16] = [
    0.0, 9.0, 12.0, 13.875, 15.0, 16.125, 16.875, 17.625,
    18.0, 18.75, 19.125, 19.5, 19.875, 20.25, 20.625, 21.0,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Attack,
    Decay,
    Sustain,
    Release,
}

/// A running operator.
#[derive(Debug, Clone, Copy)]
struct Generator {
    set: Operator,
    phase: f32,
    /// Turns per frame.
    speed: f32,
    stage: Stage,
    /// Attenuation by the envelope, 0-511.
    level: u32,
    /// Fraction of the next step of the envelope.
    count: f32,
    /// Steps per frame in attack, decay and release.
    rates: [f32; 3],
    at_once: bool,
    /// Everything that does not change while the note sounds.
    gain: f32,
}

/// Steps of the envelope per frame, from its rate in quarters (0-63). The slowest one takes
/// 39 s for the whole way down, and four more are twice as fast.
fn speed(rate: u32) -> f32 {
    if rate < 4 { 0.0 } else { ((4 + rate % 4) << (rate / 4)) as f32 / 32768.0 }
}

impl Generator {
    fn new(set: Operator, pitch: &Pitch) -> Self {
        let shift = if set.faster { pitch.key_code } else { pitch.key_code / 4 };
        let rate = |r: u8| if r == 0 { 0 } else { (4 * r as u32 + shift).min(63) };
        let attack = rate(set.attack);
        Self {
            set,
            phase: 0.0,
            speed: 0.0,
            stage: Stage::Attack,
            level: SILENT,
            count: 0.0,
            rates: [speed(attack), speed(rate(set.decay)), speed(rate(set.release))],
            at_once: attack >= 60,
            gain: 0.0,
        }
    }

    fn tune(&mut self, hz: f32) {
        let multiple = match self.set.multiple {
            0 => 0.5,
            11 => 10.0,
            13 => 12.0,
            14 => 15.0,
            m => m as f32,
        };
        self.speed = hz * multiple / RATE as f32;
    }

    /// `level`: the operator's attenuation, 0-63.
    fn set_level(&mut self, level: f32, pitch: &Pitch) {
        let scale = pitch.key_scale * [0.0, 1.0, 0.5, 2.0][self.set.key_scale as usize & 3];
        self.gain = 10f32.powf(-(level * 0.75 + scale) / 20.0);
    }

    fn envelope(&mut self) {
        let rate = match self.stage {
            Stage::Attack if self.at_once => {
                self.level = 0;
                self.stage = Stage::Decay;
                return;
            }
            Stage::Attack => self.rates[0],
            Stage::Decay => self.rates[1],
            Stage::Sustain if self.set.sustained => return,
            Stage::Sustain | Stage::Release => self.rates[2],
        };
        self.count += rate;
        while self.count >= 1.0 {
            self.count -= 1.0;
            if self.stage == Stage::Attack {
                self.level = self.level.saturating_sub(self.level / 8 + 1);
                if self.level == 0 {
                    self.stage = Stage::Decay;
                }
                continue;
            }
            self.level = (self.level + 1).min(SILENT);
            let sustain = if self.set.sustain == 15 { 31 } else { self.set.sustain as u32 } * 16;
            if self.stage == Stage::Decay && self.level >= sustain {
                self.stage = Stage::Sustain;
            }
        }
    }

    /// The next value from -1 to 1. `shift` in turns.
    fn next(&mut self, shift: f32, tables: &Tables, wobble: &Wobble) -> f32 {
        self.envelope();
        // 8 whole turns more keep it positive, which makes cutting off simple
        let step = ((self.phase + shift + 8.0) * WAVE as f32) as usize % WAVE;
        self.phase += if self.set.vibrato { self.speed * wobble.pitch } else { self.speed };
        self.phase -= self.phase as u32 as f32;
        let tremble = if self.set.tremolo { wobble.level } else { 0 };
        let loud = tables.loudness[(self.level + tremble).min(SILENT) as usize];
        tables.waves[self.set.wave as usize & 3][step] * loud * self.gain
    }

    fn is_silent(&self) -> bool {
        self.level >= SILENT && self.stage != Stage::Attack
    }
}

struct Tables {
    waves: [[f32; WAVE]; 4],
    loudness: [f32; SILENT as usize + 1],
}

impl Tables {
    fn new() -> Box<Self> {
        let sine = |i: usize| ((i as f32 + 0.5) / WAVE as f32 * TAU).sin();
        let mut loudness = std::array::from_fn(|i| 10f32.powf(-(i as f32) * STEP_DB / 20.0));
        loudness[SILENT as usize] = 0.0;
        Box::new(Self {
            waves: [
                std::array::from_fn(sine),
                std::array::from_fn(|i| sine(i).max(0.0)),
                std::array::from_fn(|i| sine(i).abs()),
                std::array::from_fn(
                    |i| if i % (WAVE / 2) < WAVE / 4 { sine(i).abs() } else { 0.0 },
                ),
            ],
            loudness,
        })
    }
}

/// Tremolo and vibrato, the same for all voices.
#[derive(Default)]
struct Wobble {
    frames: u64,
    /// Steps of the envelope.
    level: u32,
    /// Factor.
    pitch: f32,
}

impl Wobble {
    fn next(&mut self) {
        // 3.7 Hz, 1 dB deep; 6.07 Hz, 7 cents deep
        let slow = (self.frames % 13440) as f32 / 13440.0;
        self.level = ((1.0 - (2.0 * slow - 1.0).abs()) * 1.0 / STEP_DB).round() as u32;
        let fast = (self.frames % 8192) as f32 / 8192.0;
        self.pitch = 1.0 + 0.004 * (4.0 * (fast - 0.5).abs() - 1.0);
        self.frames += 1;
    }
}

/// How the chip would write a note: an octave ("block") and a number for the frequency.
struct Pitch {
    hz: f32,
    key_code: u32,
    /// dB, at 3 dB per octave.
    key_scale: f32,
}

impl Pitch {
    fn new(note: i32, bend: f32) -> Self {
        let hz = hertz(note as f32 + bend);
        let block = (note.div_euclid(12) - 1).clamp(0, 7);
        let number = (hz * (1 << (20 - block)) as f32 / RATE as f32).clamp(0.0, 1023.0) as u32;
        let below = 3.0 * (7 - block) as f32;
        Self {
            hz,
            key_code: 2 * block as u32 + number / 512,
            key_scale: (KEY_SCALE[number as usize / 64] - below).max(0.0),
        }
    }
}

/// Frequency of a MIDI note.
pub fn hertz(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}

struct Voice {
    channel: u8,
    note: u8,
    velocity: u8,
    /// The note after the transposition.
    plays: i32,
    timbre: Timbre,
    first: Generator,
    second: Generator,
    /// Last two values of the first operator, for its feedback.
    last: [f32; 2],
    /// The key is up but the pedal holds the note.
    held: bool,
    released: bool,
    sides: [f32; 2],
}

impl Voice {
    fn adjust(&mut self, channel: &Channel) {
        let pitch = Pitch::new(self.plays, channel.bend);
        // As the drivers of the time are said to have done, this scales the chip's level,
        // which counts in dB, as if it were a plain number. That the velocity counts for
        // about a third is our guess.
        let loud = channel.volume as f32 / 127.0 * channel.expression as f32 / 127.0;
        let loud = loud * (0.65 + 0.35 * self.velocity as f32 / 127.0);
        let scaled = |level: u8| 63.0 - (63 - level) as f32 * loud;
        let modulator = self.first.set.level;
        let modulator = if self.timbre.additive { scaled(modulator) } else { modulator as f32 };
        self.first.set_level(modulator, &pitch);
        self.second.set_level(scaled(self.second.set.level), &pitch);
        self.first.tune(pitch.hz);
        self.second.tune(pitch.hz);
        let silent = channel.volume == 0 || channel.expression == 0;
        let gain = if silent { 0.0 } else { GAIN };
        let angle = channel.side() * PI / 2.0;
        self.sides = [angle.cos() * gain, angle.sin() * gain];
    }

    fn release(&mut self) {
        self.released = true;
        self.first.stage = Stage::Release;
        self.second.stage = Stage::Release;
    }

    fn next(&mut self, tables: &Tables, wobble: &Wobble) -> f32 {
        let own = match self.timbre.feedback {
            0 => 0.0,
            f => (self.last[0] + self.last[1]) / 2.0 * (1 << (f - 1)) as f32 / 32.0,
        };
        let first = self.first.next(own, tables, wobble);
        self.last = [first, self.last[0]];
        if self.timbre.additive {
            first + self.second.next(0.0, tables, wobble)
        } else {
            self.second.next(first * DEPTH, tables, wobble)
        }
    }

    fn is_silent(&self) -> bool {
        self.second.is_silent() && (!self.timbre.additive || self.first.is_silent())
    }
}

pub struct Synth {
    library: Library,
    tables: Box<Tables>,
    wobble: Wobble,
    channels: [Channel; 16],
    voices: Vec<Voice>,
    /// Mean value of each side so far. Many timbres are not symmetrical; on the way out of
    /// a real card that offset is lost, too.
    offset: [f32; 2],
}

impl Synth {
    /// Renders at [`RATE`].
    pub fn new(library: Library) -> Self {
        Self {
            library,
            tables: Tables::new(),
            wobble: Wobble::default(),
            channels: [Channel::default(); 16],
            voices: Vec::new(),
            offset: [0.0; 2],
        }
    }

    pub fn event(&mut self, e: Event) {
        match e {
            Event::On { channel, note, velocity } => self.on(channel & 15, note, velocity),
            Event::Off { channel, note } => {
                let pedal = self.channels[channel as usize & 15].pedal;
                let mut playing = self.voices.iter_mut();
                let voice = playing
                    .find(|v| (v.channel, v.note) == (channel, note) && !v.released && !v.held);
                match voice {
                    Some(v) if pedal => v.held = true,
                    Some(v) => v.release(),
                    None => {}
                }
            }
            Event::Program { channel, program } => {
                self.channels[channel as usize & 15].program = program;
            }
            Event::Control { channel, number, value } => {
                let c = &mut self.channels[channel as usize & 15];
                c.control(number, value);
                let c = *c;
                for v in self.voices.iter_mut().filter(|v| v.channel == channel) {
                    if matches!(number, 120 | 123) || (v.held && !c.pedal) {
                        v.release();
                    }
                    v.adjust(&c);
                }
            }
            Event::Bend { channel, value } => {
                let c = &mut self.channels[channel as usize & 15];
                c.bend = value as f32 / 4096.0;
                let c = *c;
                self.voices.iter_mut().filter(|v| v.channel == channel).for_each(|v| v.adjust(&c));
            }
        }
    }

    fn on(&mut self, channel: u8, note: u8, velocity: u8) {
        let set = self.channels[channel as usize];
        let timbre = if channel == DRUMS {
            self.library.timbre(DRUM_BANK, note)
        } else {
            self.library.timbre(0, set.program)
        };
        let Some(&timbre) = timbre else { return };
        let plays = match channel {
            DRUMS => timbre.transpose as i32,
            _ => note as i32 + timbre.transpose as i32,
        };
        if self.voices.len() >= MOST_VOICES {
            self.voices.remove(0);
        }
        let pitch = Pitch::new(plays, set.bend);
        let mut voice = Voice {
            channel,
            note,
            velocity,
            plays,
            timbre,
            first: Generator::new(timbre.operators[0], &pitch),
            second: Generator::new(timbre.operators[1], &pitch),
            last: [0.0; 2],
            held: false,
            released: false,
            sides: [0.0; 2],
        };
        voice.adjust(&set);
        self.voices.push(voice);
    }

    /// Adds the next stereo frames to `out`.
    pub fn render(&mut self, out: &mut [f32]) {
        for frame in out.chunks_exact_mut(2) {
            self.wobble.next();
            let mut sum = [0.0; 2];
            for v in &mut self.voices {
                let x = v.next(&self.tables, &self.wobble);
                sum[0] += x * v.sides[0];
                sum[1] += x * v.sides[1];
            }
            for (i, out) in frame.iter_mut().enumerate() {
                // below about 15 Hz
                self.offset[i] += (sum[i] - self.offset[i]) * 0.002;
                *out += sum[i] - self.offset[i];
            }
        }
        self.voices.retain(|v| !v.is_silent());
        if self.is_silent() {
            self.offset = [0.0; 2];
        }
    }

    pub fn is_silent(&self) -> bool {
        self.voices.is_empty() && self.offset.iter().all(|o| o.abs() < 1e-5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spectrum::{level_at, loudest_near, rms};

    fn synth() -> Synth {
        Synth::new(Library::parse(&crate::timbre::tests::sample()).unwrap())
    }

    fn left(s: &mut Synth, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; 2 * frames];
        s.render(&mut out);
        out.iter().step_by(2).copied().collect()
    }

    #[test]
    fn notes_have_the_right_pitch() {
        for note in [33, 60, 69, 93] {
            let mut s = synth();
            s.event(Event::Program { channel: 2, program: 5 });
            s.event(Event::On { channel: 2, note, velocity: 100 });
            let x = left(&mut s, 32768);
            let want = hertz(note as f32);
            let found = loudest_near(&x, RATE as f32, want);
            assert!((found / want - 1.0).abs() < 0.002, "note {note}: {found} instead of {want}");
            // a sine has nothing at three times its frequency
            let (one, three) =
                (level_at(&x, RATE as f32, want), level_at(&x, RATE as f32, 3.0 * want));
            assert!(three < one / 100.0);
        }
    }

    #[test]
    fn bend_and_volume() {
        let mut s = synth();
        s.event(Event::Program { channel: 0, program: 5 });
        s.event(Event::Bend { channel: 0, value: 4096 });
        s.event(Event::On { channel: 0, note: 69, velocity: 127 });
        let x = left(&mut s, 32768);
        assert!((loudest_near(&x, RATE as f32, 466.16) - 466.16).abs() < 1.5);
        let loud = rms(&x);
        s.event(Event::Control { channel: 0, number: 7, value: 64 });
        let quiet = rms(&left(&mut s, 8192));
        assert!(quiet < loud / 4.0 && quiet > loud / 40.0, "{loud} {quiet}");
        s.event(Event::Control { channel: 0, number: 7, value: 0 });
        left(&mut s, 8192);
        assert!(rms(&left(&mut s, 8192)) < 1e-5);
    }

    /// The manual gives 39.28 s from 0 to 96 dB for the slowest decay and 2.83 s for the
    /// slowest attack, half of it four rates later.
    #[test]
    fn envelopes_take_the_documented_time() {
        let mut set =
            Operator { attack: 1, decay: 1, sustain: 15, sustained: true, ..Default::default() };
        let pitch = Pitch { hz: 100.0, key_code: 0, key_scale: 0.0 };
        let mut g = Generator::new(set, &pitch);
        let mut frames = 0;
        while g.stage == Stage::Attack {
            g.envelope();
            frames += 1;
        }
        let seconds = frames as f32 / RATE as f32;
        assert!((seconds - 2.826).abs() < 0.1, "{seconds}");
        set.attack = 15;
        set.decay = 9;
        let mut g = Generator::new(set, &pitch);
        g.envelope();
        assert_eq!(g.level, 0);
        let mut frames = 0;
        while g.stage == Stage::Decay {
            g.envelope();
            frames += 1;
        }
        // down to 93 dB
        let want = 39.28 / 256.0 * 93.0 / 96.0;
        let seconds = frames as f32 / RATE as f32;
        assert!((seconds / want - 1.0).abs() < 0.08, "{seconds} {want}");
    }

    #[test]
    fn drums_and_pedal() {
        let mut s = synth();
        s.event(Event::On { channel: DRUMS, note: 40, velocity: 100 });
        s.event(Event::On { channel: DRUMS, note: 41, velocity: 100 });
        assert_eq!(s.voices.len(), 1, "41 is not in the library");
        let x = left(&mut s, 4096);
        assert!((loudest_near(&x, RATE as f32, hertz(60.0)) / hertz(60.0) - 1.0).abs() < 0.02);
        for _ in 0..200 {
            left(&mut s, 4096);
        }
        assert!(s.is_silent(), "drums end by themselves");
        s.event(Event::Program { channel: 0, program: 5 });
        s.event(Event::Control { channel: 0, number: 64, value: 127 });
        s.event(Event::On { channel: 0, note: 60, velocity: 100 });
        s.event(Event::Off { channel: 0, note: 60 });
        left(&mut s, RATE as usize);
        assert!(!s.is_silent());
        s.event(Event::Control { channel: 0, number: 64, value: 0 });
        left(&mut s, RATE as usize);
        assert!(s.is_silent());
    }
}
