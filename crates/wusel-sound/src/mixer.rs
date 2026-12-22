// SPDX-License-Identifier: GPL-3.0-or-later

//! Real-time mixer: effect voices (resampled from their own rate) and streams (already at
//! the device rate), with linear gain ramps. It runs inside the callback of the output
//! device, or wherever somebody calls [`Mixer::mix`]. Everyone else talks to it only through
//! commands; it reports finished voices and streams as events.
//!
//! Voices belong to a group: a match, an interface, a menu. A group has a gain of its own
//! and its own limit of voices, so a crowded match cannot silence another one.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};

/// Effect voices of one group (Settlers IV opens 28).
pub const FX_VOICES: usize = 28;

/// A voice belongs to one of these. The numbers are the caller's.
pub type Group = u32;

/// Decoded effect, interleaved at its own rate, from -1 to 1.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sample {
    pub rate: u32,
    /// 1 or 2.
    pub channels: usize,
    pub data: Vec<f32>,
}

impl Sample {
    /// From any number of channels; more than two are cut to the first two.
    pub fn new(rate: u32, channels: usize, data: Vec<f32>) -> Self {
        let (rate, channels) = (rate.max(1), channels.max(1));
        if channels <= 2 {
            return Self { rate, channels, data };
        }
        let two = data.chunks_exact(channels).flat_map(|f| [f[0], f[1]]).collect();
        Self { rate, channels: 2, data: two }
    }

    pub fn from_i16(rate: u32, channels: usize, data: &[i16]) -> Self {
        Self::new(rate, channels, data.iter().map(|&s| s as f32 / 32768.0).collect())
    }

    pub fn frames(&self) -> usize {
        self.data.len() / self.channels.max(1)
    }

    pub fn seconds(&self) -> f64 {
        self.frames() as f64 / self.rate.max(1) as f64
    }
}

pub enum Cmd {
    /// Starts an effect voice; dropped when all voices of the group are busy.
    Play {
        id: u64,
        group: Group,
        sample: Arc<Sample>,
        gain: f32,
        pan: f32,
        looped: bool,
    },
    /// Ramps a voice's gain to `gain` over `ms` (0 = immediately) and sets its
    /// pan; reaching 0 with `stop` ends the voice.
    Voice {
        id: u64,
        gain: f32,
        pan: f32,
        ms: u32,
        stop: bool,
    },
    /// Ends all voices of a group, or of all groups.
    StopVoices(Option<Group>),
    /// Ramps the gain of a group. It is 1 until it is set.
    Group {
        group: Group,
        gain: f32,
        ms: u32,
    },
    /// Starts a stream fed with stereo chunks at the device rate.
    Stream {
        id: u64,
        rx: Receiver<Vec<f32>>,
        gain: f32,
    },
    StreamGain {
        id: u64,
        gain: f32,
        ms: u32,
        stop: bool,
    },
    StopStreams,
    Master(f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    VoiceEnded(u64),
    StreamEnded(u64),
}

/// A linear gain ramp.
#[derive(Debug, Clone, Copy)]
struct Gain {
    cur: f32,
    target: f32,
    step: f32,
    stop: bool,
}

impl Gain {
    fn new(g: f32) -> Self {
        Self { cur: g, target: g, step: 0.0, stop: false }
    }

    fn ramp(&mut self, target: f32, frames: f32, stop: bool) {
        self.target = target;
        self.stop = stop;
        if frames <= 1.0 {
            self.cur = target;
            self.step = 0.0;
        } else {
            self.step = (target - self.cur) / frames;
        }
    }

    /// Advances one frame; false once a stopping fade has arrived.
    #[inline]
    fn next(&mut self) -> bool {
        self.advance(1.0);
        !(self.stop && self.step == 0.0 && self.cur <= 0.0)
    }

    fn advance(&mut self, frames: f32) {
        if self.step != 0.0 {
            self.cur += self.step * frames;
            if (self.step > 0.0 && self.cur >= self.target)
                || (self.step < 0.0 && self.cur <= self.target)
            {
                self.cur = self.target;
                self.step = 0.0;
            }
        }
    }
}

/// Balance: 0 = left, 0.5 = centre (both sides full), 1 = right.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let p = pan.clamp(0.0, 1.0);
    ((2.0 * (1.0 - p)).min(1.0), (2.0 * p).min(1.0))
}

struct Voice {
    id: u64,
    group: Group,
    sample: Arc<Sample>,
    /// Position in source frames.
    pos: f64,
    step: f64,
    gain: Gain,
    pan: (f32, f32),
    looped: bool,
}

struct Stream {
    id: u64,
    rx: Receiver<Vec<f32>>,
    chunk: Vec<f32>,
    at: usize,
    gain: Gain,
}

pub struct Mixer {
    rate: u32,
    voices: Vec<Voice>,
    streams: Vec<Stream>,
    /// Only groups whose gain was set.
    groups: Vec<(Group, Gain)>,
    master: f32,
    cmds: Receiver<Cmd>,
    events: Sender<Event>,
    buf: Vec<f32>,
}

impl Mixer {
    pub fn new(rate: u32, cmds: Receiver<Cmd>, events: Sender<Event>) -> Self {
        Self {
            rate,
            voices: Vec::with_capacity(2 * FX_VOICES),
            streams: Vec::new(),
            groups: Vec::new(),
            master: 1.0,
            cmds,
            events,
            buf: Vec::new(),
        }
    }

    fn frames_of(&self, ms: u32) -> f32 {
        ms as f32 * self.rate as f32 / 1000.0
    }

    fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Play { id, group, sample, gain, pan, looped } => {
                let busy = self.voices.iter().filter(|v| v.group == group).count();
                if busy >= FX_VOICES || sample.frames() == 0 {
                    let _ = self.events.send(Event::VoiceEnded(id));
                    return;
                }
                let step = sample.rate as f64 / self.rate as f64;
                self.voices.push(Voice {
                    id,
                    group,
                    sample,
                    pos: 0.0,
                    step,
                    gain: Gain::new(gain),
                    pan: pan_gains(pan),
                    looped,
                });
            }
            Cmd::Voice { id, gain, pan, ms, stop } => {
                let frames = self.frames_of(ms);
                if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
                    v.gain.ramp(gain, frames, stop);
                    v.pan = pan_gains(pan);
                }
            }
            Cmd::StopVoices(group) => {
                let events = &self.events;
                self.voices.retain(|v| {
                    let stays = group.is_some_and(|g| g != v.group);
                    if !stays {
                        let _ = events.send(Event::VoiceEnded(v.id));
                    }
                    stays
                });
            }
            Cmd::Group { group, gain, ms } => {
                let frames = self.frames_of(ms);
                let at = self.groups.iter().position(|g| g.0 == group).unwrap_or_else(|| {
                    self.groups.push((group, Gain::new(1.0)));
                    self.groups.len() - 1
                });
                self.groups[at].1.ramp(gain, frames, false);
            }
            Cmd::Stream { id, rx, gain } => {
                let gain = Gain::new(gain);
                self.streams.push(Stream { id, rx, chunk: Vec::new(), at: 0, gain });
            }
            Cmd::StreamGain { id, gain, ms, stop } => {
                let frames = self.frames_of(ms);
                if let Some(s) = self.streams.iter_mut().find(|s| s.id == id) {
                    s.gain.ramp(gain, frames, stop);
                }
            }
            Cmd::StopStreams => {
                for s in self.streams.drain(..) {
                    let _ = self.events.send(Event::StreamEnded(s.id));
                }
            }
            Cmd::Master(g) => self.master = g,
        }
    }

    /// Mixes `frames` stereo frames into the internal buffer.
    pub fn mix(&mut self, frames: usize) -> &[f32] {
        while let Ok(c) = self.cmds.try_recv() {
            self.handle(c);
        }
        self.buf.clear();
        self.buf.resize(frames * 2, 0.0);
        let buf = &mut self.buf;
        let events = &self.events;
        let groups = &self.groups;
        self.voices.retain_mut(|v| {
            let group = groups.iter().find(|g| g.0 == v.group).map(|g| g.1);
            let alive = mix_voice(v, group, buf);
            if !alive {
                let _ = events.send(Event::VoiceEnded(v.id));
            }
            alive
        });
        for (_, gain) in &mut self.groups {
            gain.advance(frames as f32);
        }
        self.streams.retain_mut(|s| {
            let alive = mix_stream(s, buf);
            if !alive {
                let _ = events.send(Event::StreamEnded(s.id));
            }
            alive
        });
        let m = self.master;
        for x in self.buf.iter_mut() {
            *x = limit(*x * m);
        }
        &self.buf
    }
}

/// Gentle limiter instead of hard clipping.
fn limit(y: f32) -> f32 {
    if y.abs() <= 0.9 { y } else { y.signum() * (0.9 + 0.1 * ((y.abs() - 0.9) / 0.1).tanh()) }
}

/// `group` is a copy of the group's ramp: each voice walks along it by itself.
fn mix_voice(v: &mut Voice, mut group: Option<Gain>, out: &mut [f32]) -> bool {
    let s = &*v.sample;
    let n = s.frames();
    let ch = s.channels;
    for o in out.chunks_exact_mut(2) {
        if !v.gain.next() {
            return false;
        }
        let mut i = v.pos as usize;
        if i >= n {
            if !v.looped {
                return false;
            }
            v.pos %= n as f64;
            i = v.pos as usize;
        }
        let frac = (v.pos - i as f64) as f32;
        let j = if i + 1 < n {
            i + 1
        } else if v.looped {
            0
        } else {
            i
        };
        let at = |k: usize, c: usize| s.data[k * ch + c.min(ch - 1)];
        let l = at(i, 0) + (at(j, 0) - at(i, 0)) * frac;
        let r = at(i, 1) + (at(j, 1) - at(i, 1)) * frac;
        let mut g = v.gain.cur;
        if let Some(group) = &mut group {
            group.next();
            g *= group.cur;
        }
        o[0] += l * g * v.pan.0;
        o[1] += r * g * v.pan.1;
        v.pos += v.step;
    }
    true
}

fn mix_stream(s: &mut Stream, out: &mut [f32]) -> bool {
    for o in out.chunks_exact_mut(2) {
        if s.at + 1 >= s.chunk.len() {
            match s.rx.try_recv() {
                Ok(c) => {
                    s.chunk = c;
                    s.at = 0;
                    if s.chunk.len() < 2 {
                        continue;
                    }
                }
                // decoder late: silence for now
                Err(TryRecvError::Empty) => return s.gain.next(),
                Err(TryRecvError::Disconnected) => return false,
            }
        }
        if !s.gain.next() {
            return false;
        }
        let g = s.gain.cur;
        o[0] += s.chunk[s.at] * g;
        o[1] += s.chunk[s.at + 1] * g;
        s.at += 2;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn mixer(rate: u32) -> (Sender<Cmd>, Receiver<Event>, Mixer) {
        let (ctx, crx) = channel();
        let (etx, erx) = channel();
        (ctx, erx, Mixer::new(rate, crx, etx))
    }

    fn play(id: u64, group: Group, sample: &Arc<Sample>, gain: f32) -> Cmd {
        Cmd::Play { id, group, sample: sample.clone(), gain, pan: 0.5, looped: false }
    }

    #[test]
    fn voices_mix_resample_and_end() {
        let (tx, events, mut m) = mixer(44100);
        let s = Arc::new(Sample::new(22050, 1, vec![0.5; 100]));
        tx.send(play(7, 0, &s, 1.0)).unwrap();
        let out = m.mix(150).to_vec();
        assert!((out[0] - 0.5).abs() < 0.02);
        assert!(events.try_recv().is_err());
        let out = m.mix(100).to_vec();
        assert!(out[out.len() - 1].abs() < 1e-6);
        assert_eq!(events.try_recv(), Ok(Event::VoiceEnded(7)));
    }

    #[test]
    fn fades_stop_streams() {
        let (tx, events, mut m) = mixer(1000);
        let (chunks, rx) = std::sync::mpsc::sync_channel(4);
        chunks.send(vec![0.25; 2000]).unwrap();
        tx.send(Cmd::Stream { id: 1, rx, gain: 1.0 }).unwrap();
        tx.send(Cmd::StreamGain { id: 1, gain: 0.0, ms: 100, stop: true }).unwrap();
        let out = m.mix(50).to_vec();
        assert!(out[0] > 0.2 && out[98] < 0.2);
        m.mix(100);
        assert_eq!(events.try_recv(), Ok(Event::StreamEnded(1)));
    }

    #[test]
    fn loops_pan_and_stereo() {
        let (tx, _events, mut m) = mixer(1000);
        let s = Arc::new(Sample::new(1000, 1, vec![0.1, 0.2, 0.3]));
        let cmd = Cmd::Play { id: 1, group: 0, sample: s, gain: 1.0, pan: 0.0, looped: true };
        tx.send(cmd).unwrap();
        let out = m.mix(7).to_vec();
        let left: Vec<f32> = out.iter().step_by(2).copied().collect();
        assert_eq!(left, [0.1, 0.2, 0.3, 0.1, 0.2, 0.3, 0.1]);
        assert!(out.iter().skip(1).step_by(2).all(|&r| r == 0.0));
        assert_eq!(pan_gains(0.5), (1.0, 1.0));
        assert_eq!(pan_gains(1.0), (0.0, 1.0));
        assert_eq!(pan_gains(0.75), (0.5, 1.0));
        // three channels become two
        assert_eq!(Sample::new(1, 3, vec![1.0, 2.0, 3.0]).data, [1.0, 2.0]);
    }

    #[test]
    fn groups_have_their_own_gain_and_limit() {
        let (tx, events, mut m) = mixer(1000);
        let s = Arc::new(Sample::new(1000, 1, vec![0.01; 1000]));
        for id in 0..FX_VOICES as u64 + 2 {
            tx.send(play(id, 1, &s, 1.0)).unwrap();
        }
        tx.send(play(100, 2, &s, 1.0)).unwrap();
        tx.send(Cmd::Group { group: 1, gain: 0.0, ms: 0 }).unwrap();
        let out = m.mix(10).to_vec();
        // group 1 is silent and full, group 2 sounds
        assert!((out[0] - 0.01).abs() < 1e-6, "{}", out[0]);
        let dropped: Vec<_> = events.try_iter().collect();
        assert_eq!(dropped, [Event::VoiceEnded(28), Event::VoiceEnded(29)]);
        // fade group 1 in over 100 frames
        tx.send(Cmd::Group { group: 1, gain: 1.0, ms: 100 }).unwrap();
        let out = m.mix(50).to_vec();
        assert!((out[98] - 0.01 - 0.28 * 0.5).abs() < 0.005, "{}", out[98]);
        let out = m.mix(100).to_vec();
        assert!((out[198] - 0.29).abs() < 1e-3);
        tx.send(Cmd::StopVoices(Some(1))).unwrap();
        let out = m.mix(10).to_vec();
        assert!((out[0] - 0.01).abs() < 1e-6);
        assert_eq!(events.try_iter().count(), 28);
        tx.send(Cmd::StopVoices(None)).unwrap();
        assert_eq!(m.mix(1), [0.0, 0.0]);
    }

    /// What Settlers IV's own mixer computes for a voice, written out: a group without a
    /// gain of its own must not change a bit of it.
    #[test]
    fn untouched_groups_change_nothing() {
        let (tx, _events, mut m) = mixer(48000);
        let data: Vec<f32> = (0..500).map(|i| (i as f32 * 0.3).sin() * 0.7).collect();
        let s = Arc::new(Sample::new(22050, 1, data.clone()));
        let (gain, pan) = (90.0 / 127.0, 80.0 / 127.0);
        tx.send(Cmd::Play { id: 1, group: 0, sample: s, gain, pan, looped: false }).unwrap();
        tx.send(Cmd::Master(0.8)).unwrap();
        let out = m.mix(1000).to_vec();
        let (l, r) = pan_gains(pan);
        let mut pos = 0f64;
        for o in out.chunks_exact(2) {
            let i = pos as usize;
            let f = (pos - i as f64) as f32;
            let x = data[i] + (data[i + 1] - data[i]) * f;
            assert_eq!(o, [limit(x * gain * l * 0.8), limit(x * gain * r * 0.8)]);
            pos += 22050.0 / 48000.0;
        }
    }

    #[test]
    fn never_clips() {
        assert_eq!(limit(0.5), 0.5);
        assert!(limit(3.0) <= 1.0 && limit(-3.0) >= -1.0);
        assert!(limit(0.95) < 0.95 && limit(0.95) > 0.9);
    }
}
