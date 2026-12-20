//! Real-time mixer: effect voices (resampled from their source rate) and
//! music streams (already at the device rate), with linear gain fades,
//! running inside the cpal output callback. The game thread talks to it
//! only through a command channel; the callback reports finished voices and
//! streams back through an event channel.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};

/// Effect voices (the original opens 28).
pub const FX_VOICES: usize = 28;

/// Decoded effect sample, f32 interleaved at its own rate.
pub struct Sample {
    pub rate: u32,
    pub channels: usize,
    pub data: Vec<f32>,
}

impl Sample {
    pub fn from_pcm(p: &wusel_formats::sound::Pcm) -> Self {
        Self {
            rate: p.rate.max(1),
            channels: (p.channels as usize).clamp(1, 2),
            data: p.samples.iter().map(|&s| s as f32 / 32768.0).collect(),
        }
    }

    fn frames(&self) -> usize {
        self.data.len() / self.channels
    }
}

pub enum Cmd {
    /// Start an effect voice; dropped silently when all voices are busy.
    Play {
        id: u64,
        sample: Arc<Sample>,
        gain: f32,
        pan: f32,
        looped: bool,
    },
    /// Ramp a voice's gain to `gain` over `ms` (0 = immediately) and set its
    /// pan; reaching 0 with `stop` ends the voice.
    Voice {
        id: u64,
        gain: f32,
        pan: f32,
        ms: u32,
        stop: bool,
    },
    StopAllFx,
    /// Start a music stream fed with stereo chunks at the device rate.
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
#[derive(Clone, Copy)]
struct Gain {
    cur: f32,
    target: f32,
    step: f32,
    stop: bool,
}

impl Gain {
    fn new(g: f32) -> Self {
        Self {
            cur: g,
            target: g,
            step: 0.0,
            stop: false,
        }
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

    /// Advance one frame; false once a stopping fade has arrived.
    #[inline]
    fn next(&mut self) -> bool {
        if self.step != 0.0 {
            self.cur += self.step;
            if (self.step > 0.0 && self.cur >= self.target)
                || (self.step < 0.0 && self.cur <= self.target)
            {
                self.cur = self.target;
                self.step = 0.0;
            }
        }
        !(self.stop && self.step == 0.0 && self.cur <= 0.0)
    }
}

/// Miles-style balance: 0 = left, 0.5 = centre, 1 = right.
fn pan_gains(pan: f32) -> (f32, f32) {
    let p = pan.clamp(0.0, 1.0);
    ((2.0 * (1.0 - p)).min(1.0), (2.0 * p).min(1.0))
}

struct Voice {
    id: u64,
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
    master: f32,
    cmds: Receiver<Cmd>,
    events: Sender<Event>,
    buf: Vec<f32>,
}

impl Mixer {
    pub fn new(rate: u32, cmds: Receiver<Cmd>, events: Sender<Event>) -> Self {
        Self {
            rate,
            voices: Vec::with_capacity(FX_VOICES),
            streams: Vec::new(),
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
            Cmd::Play {
                id,
                sample,
                gain,
                pan,
                looped,
            } => {
                if self.voices.len() >= FX_VOICES || sample.frames() == 0 {
                    let _ = self.events.send(Event::VoiceEnded(id));
                    return;
                }
                let step = sample.rate as f64 / self.rate as f64;
                self.voices.push(Voice {
                    id,
                    sample,
                    pos: 0.0,
                    step,
                    gain: Gain::new(gain),
                    pan: pan_gains(pan),
                    looped,
                });
            }
            Cmd::Voice {
                id,
                gain,
                pan,
                ms,
                stop,
            } => {
                let frames = self.frames_of(ms);
                if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
                    v.gain.ramp(gain, frames, stop);
                    v.pan = pan_gains(pan);
                }
            }
            Cmd::StopAllFx => {
                for v in self.voices.drain(..) {
                    let _ = self.events.send(Event::VoiceEnded(v.id));
                }
            }
            Cmd::Stream { id, rx, gain } => self.streams.push(Stream {
                id,
                rx,
                chunk: Vec::new(),
                at: 0,
                gain: Gain::new(gain),
            }),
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

    /// Mix `frames` stereo frames into the internal buffer.
    pub fn mix(&mut self, frames: usize) -> &[f32] {
        while let Ok(c) = self.cmds.try_recv() {
            self.handle(c);
        }
        self.buf.clear();
        self.buf.resize(frames * 2, 0.0);
        let buf = &mut self.buf;
        let events = &self.events;
        self.voices.retain_mut(|v| {
            let alive = mix_voice(v, buf);
            if !alive {
                let _ = events.send(Event::VoiceEnded(v.id));
            }
            alive
        });
        self.streams.retain_mut(|s| {
            let alive = mix_stream(s, buf);
            if !alive {
                let _ = events.send(Event::StreamEnded(s.id));
            }
            alive
        });
        let m = self.master;
        for x in self.buf.iter_mut() {
            // gentle limiter instead of hard clipping
            let y = *x * m;
            *x = if y.abs() <= 0.9 {
                y
            } else {
                y.signum() * (0.9 + 0.1 * ((y.abs() - 0.9) / 0.1).tanh())
            };
        }
        &self.buf
    }
}

fn mix_voice(v: &mut Voice, out: &mut [f32]) -> bool {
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
        let g = v.gain.cur;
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

/// The open output device; dropping it stops the callback.
pub struct Output {
    _stream: cpal::Stream,
    pub rate: u32,
}

/// Open the default output device and run a mixer in its callback.
pub fn open(cmds: Receiver<Cmd>, events: Sender<Event>) -> anyhow::Result<Output> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| anyhow::anyhow!("no audio output device"))?;
    let supported = device.default_output_config()?;
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let rate = config.sample_rate;
    let channels = config.channels as usize;
    let mixer = Mixer::new(rate, cmds, events);
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(&device, config, channels, mixer)?,
        cpal::SampleFormat::I16 => build::<i16>(&device, config, channels, mixer)?,
        cpal::SampleFormat::U16 => build::<u16>(&device, config, channels, mixer)?,
        cpal::SampleFormat::I32 => build::<i32>(&device, config, channels, mixer)?,
        cpal::SampleFormat::F64 => build::<f64>(&device, config, channels, mixer)?,
        f => anyhow::bail!("unsupported sample format {f}"),
    };
    stream.play()?;
    log::info!("audio output: {rate} Hz, {channels} channels, {format}");
    Ok(Output {
        _stream: stream,
        rate,
    })
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    channels: usize,
    mut mixer: Mixer,
) -> anyhow::Result<cpal::Stream>
where
    T: SizedSample + FromSample<f32>,
{
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            let ch = channels.max(1);
            let frames = data.len() / ch;
            let mixed = mixer.mix(frames);
            for (f, out) in data.chunks_exact_mut(ch).enumerate() {
                let (l, r) = (mixed[2 * f], mixed[2 * f + 1]);
                if ch == 1 {
                    out[0] = T::from_sample(0.5 * (l + r));
                } else {
                    out[0] = T::from_sample(l);
                    out[1] = T::from_sample(r);
                    for o in &mut out[2..] {
                        *o = T::from_sample(0.0);
                    }
                }
            }
        },
        |e| log::warn!("audio stream error: {e}"),
        None,
    )?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voices_mix_resample_and_end() {
        let (ctx, crx) = std::sync::mpsc::channel();
        let (etx, erx) = std::sync::mpsc::channel();
        let mut m = Mixer::new(44100, crx, etx);
        let s = Arc::new(Sample {
            rate: 22050,
            channels: 1,
            data: vec![0.5; 100],
        });
        ctx.send(Cmd::Play {
            id: 7,
            sample: s,
            gain: 1.0,
            pan: 0.5,
            looped: false,
        })
        .unwrap();
        let out = m.mix(150).to_vec();
        assert!((out[0] - 0.5).abs() < 0.02);
        assert!(erx.try_recv().is_err());
        let out = m.mix(100).to_vec();
        assert!(out[out.len() - 1].abs() < 1e-6);
        assert_eq!(erx.try_recv(), Ok(Event::VoiceEnded(7)));
    }

    #[test]
    fn fades_stop_streams() {
        let (ctx, crx) = std::sync::mpsc::channel();
        let (etx, erx) = std::sync::mpsc::channel();
        let mut m = Mixer::new(1000, crx, etx);
        let (tx, rx) = std::sync::mpsc::sync_channel(4);
        tx.send(vec![0.25; 2000]).unwrap();
        ctx.send(Cmd::Stream {
            id: 1,
            rx,
            gain: 1.0,
        })
        .unwrap();
        ctx.send(Cmd::StreamGain {
            id: 1,
            gain: 0.0,
            ms: 100,
            stop: true,
        })
        .unwrap();
        let out = m.mix(50).to_vec();
        assert!(out[0] > 0.2 && out[98] < 0.2);
        m.mix(100);
        assert_eq!(erx.try_recv(), Ok(Event::StreamEnded(1)));
    }
}
