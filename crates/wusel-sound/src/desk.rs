// SPDX-License-Identifier: GPL-3.0-or-later

//! The mixer with an output: the default device, or none at all. Without a device the
//! caller fetches the sound with [`Desk::render`], for tests and for files.

use crate::mixer::{Cmd, Event, Group, Mixer, Sample};
use crate::{Error, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

enum Output {
    /// Dropping the stream stops the callback.
    Device {
        _stream: cpal::Stream,
        since: Instant,
    },
    Pull {
        mixer: Box<Mixer>,
        frames: u64,
    },
    /// Nobody hears anything.
    Nothing {
        since: Instant,
    },
}

pub struct Desk {
    tx: Sender<Cmd>,
    events: Receiver<Event>,
    rate: u32,
    next: u64,
    output: Output,
}

impl Desk {
    /// Opens the default output device and runs the mixer in its callback.
    pub fn open() -> Result<Self> {
        let (tx, crx) = channel();
        let (etx, events) = channel();
        let (stream, rate) = open_device(crx, etx)?;
        let output = Output::Device { _stream: stream, since: Instant::now() };
        Ok(Self { tx, events, rate, next: 0, output })
    }

    /// A desk without a device: nothing moves until [`Desk::render`] is called.
    pub fn without_device(rate: u32) -> Self {
        let (tx, crx) = channel();
        let (etx, events) = channel();
        let mixer = Box::new(Mixer::new(rate, crx, etx));
        Self { tx, events, rate, next: 0, output: Output::Pull { mixer, frames: 0 } }
    }

    /// A desk that swallows everything, for computers without sound.
    pub fn silent() -> Self {
        let (tx, _) = channel();
        let (_, events) = channel();
        let output = Output::Nothing { since: Instant::now() };
        Self { tx, events, rate: 48000, next: 0, output }
    }

    /// Frames per second of the output.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Seconds since the desk was opened; without a device, of sound rendered.
    pub fn now(&self) -> f64 {
        match &self.output {
            Output::Device { since, .. } | Output::Nothing { since } => {
                since.elapsed().as_secs_f64()
            }
            Output::Pull { frames, .. } => *frames as f64 / self.rate as f64,
        }
    }

    /// The next `frames` stereo frames. With a device: nothing, the device gets them.
    pub fn render(&mut self, frames: usize) -> &[f32] {
        match &mut self.output {
            Output::Device { .. } | Output::Nothing { .. } => &[],
            Output::Pull { mixer, frames: all } => {
                *all += frames as u64;
                mixer.mix(frames)
            }
        }
    }

    /// Voices and streams that have ended since the last call.
    pub fn events(&mut self) -> Vec<Event> {
        self.events.try_iter().collect()
    }

    /// For whoever makes his own commands; take the ids from [`Desk::next_id`].
    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }

    pub fn next_id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// Starts an effect and returns its id.
    pub fn play(
        &mut self,
        group: Group,
        sample: Arc<Sample>,
        gain: f32,
        pan: f32,
        looped: bool,
    ) -> u64 {
        let id = self.next_id();
        self.send(Cmd::Play { id, group, sample, gain, pan, looped });
        id
    }

    pub fn voice(&self, id: u64, gain: f32, pan: f32, ms: u32) {
        self.send(Cmd::Voice { id, gain, pan, ms, stop: false });
    }

    pub fn stop_voice(&self, id: u64, pan: f32, ms: u32) {
        self.send(Cmd::Voice { id, gain: 0.0, pan, ms, stop: true });
    }

    /// Plays stereo chunks at [`Desk::rate`]: music, the sound of a video.
    pub fn stream(&mut self, rx: Receiver<Vec<f32>>, gain: f32) -> u64 {
        let id = self.next_id();
        self.send(Cmd::Stream { id, rx, gain });
        id
    }

    pub fn stream_gain(&self, id: u64, gain: f32, ms: u32) {
        self.send(Cmd::StreamGain { id, gain, ms, stop: false });
    }

    pub fn stop_stream(&self, id: u64, ms: u32) {
        self.send(Cmd::StreamGain { id, gain: 0.0, ms, stop: true });
    }
}

fn device_error(e: impl std::fmt::Display) -> Error {
    Error::Device(e.to_string())
}

fn open_device(cmds: Receiver<Cmd>, events: Sender<Event>) -> Result<(cpal::Stream, u32)> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or_else(|| device_error("no output device"))?;
    let supported = device.default_output_config().map_err(device_error)?;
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
        f => return Err(device_error(format!("unsupported sample format {f}"))),
    };
    stream.play().map_err(device_error)?;
    log::info!("audio output: {rate} Hz, {channels} channels, {format}");
    Ok((stream, rate))
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    channels: usize,
    mut mixer: Mixer,
) -> Result<cpal::Stream> {
    let callback = move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
        let ch = channels.max(1);
        let mixed = mixer.mix(data.len() / ch);
        for (out, m) in data.chunks_exact_mut(ch).zip(mixed.chunks_exact(2)) {
            if ch == 1 {
                out[0] = T::from_sample(0.5 * (m[0] + m[1]));
            } else {
                out[0] = T::from_sample(m[0]);
                out[1] = T::from_sample(m[1]);
                out[2..].fill(T::from_sample(0.0));
            }
        }
    };
    let failed = |e| log::warn!("audio stream error: {e}");
    device.build_output_stream(config, callback, failed, None).map_err(device_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_without_a_device() {
        let mut d = Desk::without_device(8000);
        let id = d.play(3, Arc::new(Sample::new(8000, 1, vec![0.5; 4000])), 0.5, 0.5, false);
        assert_eq!(d.render(100)[..2], [0.25, 0.25]);
        assert!((d.now() - 100.0 / 8000.0).abs() < 1e-9);
        d.voice(id, 1.0, 1.0, 0);
        assert_eq!(d.render(1), [0.0, 0.5]);
        d.stop_voice(id, 0.5, 10);
        d.render(200);
        assert_eq!(d.events(), [Event::VoiceEnded(id)]);
        let (tx, rx) = channel();
        tx.send(vec![0.1, 0.2]).unwrap();
        drop(tx);
        let s = d.stream(rx, 1.0);
        assert_eq!(d.render(2), [0.1, 0.2, 0.0, 0.0]);
        assert_eq!(d.events(), [Event::StreamEnded(s)]);
    }
}
