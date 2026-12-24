// SPDX-License-Identifier: GPL-3.0-or-later

//! The output device. It is opened again when the system has taken it away (headphones pulled
//! out, a sound card that is gone), and rests while the program is out of sight: a phone does
//! not sleep as long as somebody plays, silence or not.

use crate::{Error, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SizedSample};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

/// Whoever fills it.
pub trait Source: Send + 'static {
    /// The next `frames` stereo frames.
    fn mix(&mut self, frames: usize) -> &[f32];
}

type Shared = Arc<Mutex<Box<dyn Source>>>;

/// The default output of the system. Dropping it stops the sound.
pub struct Device(Arc<Line>);

struct Line {
    source: Shared,
    rate: u32,
    /// The system has taken it away.
    lost: Arc<AtomicBool>,
    state: Mutex<State>,
}

struct State {
    stream: Option<cpal::Stream>,
    /// When it was opened, or somebody tried to, and how long until the next try.
    tried: Instant,
    wait: Duration,
}

/// How long until a lost device is opened again: at first, and at most.
const AGAIN: (Duration, Duration) = (Duration::from_secs(1), Duration::from_secs(30));

/// All that are open, for [`rest`].
static OPEN: Mutex<Vec<Weak<Line>>> = Mutex::new(Vec::new());
static RESTING: AtomicBool = AtomicBool::new(false);

fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The program is out of sight, and nobody hears it (`true`), or it is back.
pub fn rest(on: bool) {
    RESTING.store(on, Ordering::Relaxed);
    let lines: Vec<_> = lock(&OPEN).iter().filter_map(Weak::upgrade).collect();
    lines.iter().for_each(|l| l.rest(on));
}

impl Device {
    /// `source` is told how many frames a second has.
    pub fn open(source: impl FnOnce(u32) -> Box<dyn Source>) -> Result<Self> {
        let (device, config, format) = usual()?;
        let (rate, channels) = (config.sample_rate, config.channels);
        let source = Arc::new(Mutex::new(source(rate)));
        let lost = Arc::new(AtomicBool::new(false));
        let stream = start(&device, config, format, &source, &lost)?;
        log::info!("audio output: {rate} Hz, {channels} channels, {format}");
        let state = Mutex::new(State { stream: Some(stream), tried: Instant::now(), wait: AGAIN.0 });
        let line = Arc::new(Line { source, rate, lost, state });
        let mut open = lock(&OPEN);
        open.retain(|l| l.strong_count() > 0);
        open.push(Arc::downgrade(&line));
        drop(open);
        if RESTING.load(Ordering::Relaxed) {
            line.rest(true);
        }
        Ok(Self(line))
    }

    /// Frames per second.
    pub fn rate(&self) -> u32 {
        self.0.rate
    }

    /// Once per frame: opens it again if it was lost.
    pub fn look_after(&self) {
        if self.0.lost.load(Ordering::Relaxed) && !RESTING.load(Ordering::Relaxed) {
            self.0.reopen();
        }
    }
}

impl Line {
    fn reopen(&self) {
        let mut s = lock(&self.state);
        if s.tried.elapsed() < s.wait {
            return;
        }
        // (the old one is closed first: there may be room for one only)
        s.stream = None;
        self.lost.store(false, Ordering::Relaxed);
        let stream = usual().and_then(|(device, mut config, format)| {
            // what is playing goes on at the rate it was made for
            config.sample_rate = self.rate;
            start(&device, config, format, &self.source, &self.lost)
        });
        s.tried = Instant::now();
        match stream {
            Ok(stream) => {
                log::info!("audio output: open again");
                (s.stream, s.wait) = (Some(stream), AGAIN.0);
            }
            Err(e) => {
                s.wait = (s.wait * 2).min(AGAIN.1);
                log::warn!("audio output: not there again: {e}; next try in {:?}", s.wait);
                self.lost.store(true, Ordering::Relaxed);
            }
        }
    }

    fn rest(&self, on: bool) {
        let s = lock(&self.state);
        let Some(stream) = &s.stream else { return };
        let done = if on { stream.pause() } else { stream.play() };
        if let Err(e) = done {
            log::info!("audio output: {} failed: {e}", if on { "resting" } else { "going on" });
            if !on {
                self.lost.store(true, Ordering::Relaxed);
            }
        }
    }
}

fn failed(e: impl std::fmt::Display) -> Error {
    Error::Device(e.to_string())
}

fn usual() -> Result<(cpal::Device, cpal::StreamConfig, cpal::SampleFormat)> {
    let device = cpal::default_host().default_output_device().ok_or_else(|| failed("no output device"))?;
    let supported = device.default_output_config().map_err(failed)?;
    let format = supported.sample_format();
    Ok((device, supported.into(), format))
}

fn start(device: &cpal::Device, config: cpal::StreamConfig, format: cpal::SampleFormat, source: &Shared, lost: &Arc<AtomicBool>) -> Result<cpal::Stream> {
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(device, config, source, lost)?,
        cpal::SampleFormat::I16 => build::<i16>(device, config, source, lost)?,
        cpal::SampleFormat::U16 => build::<u16>(device, config, source, lost)?,
        cpal::SampleFormat::I32 => build::<i32>(device, config, source, lost)?,
        cpal::SampleFormat::F64 => build::<f64>(device, config, source, lost)?,
        f => return Err(failed(format!("unsupported sample format {f}"))),
    };
    stream.play().map_err(failed)?;
    Ok(stream)
}

/// After these nothing comes out of it any more.
fn is_end(kind: ErrorKind) -> bool {
    matches!(kind, ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated | ErrorKind::HostUnavailable)
}

fn build<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: cpal::StreamConfig, source: &Shared, lost: &Arc<AtomicBool>) -> Result<cpal::Stream> {
    let (source, lost) = (source.clone(), lost.clone());
    let channels = usize::from(config.channels).max(1);
    let fill = move |data: &mut [T], _: &cpal::OutputCallbackInfo| into(lock(&source).mix(data.len() / channels), data, channels);
    let error = move |e: cpal::Error| {
        log::warn!("audio stream error: {e}");
        if is_end(e.kind()) {
            lost.store(true, Ordering::Relaxed);
        }
    };
    device.build_output_stream(config, fill, error, None).map_err(failed)
}

/// Two channels into as many as the device has.
fn into<T: SizedSample + FromSample<f32>>(mixed: &[f32], out: &mut [T], channels: usize) {
    for (out, m) in out.chunks_exact_mut(channels).zip(mixed.chunks_exact(2)) {
        if let [one] = out {
            *one = T::from_sample(0.5 * (m[0] + m[1]));
        } else {
            out[0] = T::from_sample(m[0]);
            out[1] = T::from_sample(m[1]);
            out[2..].fill(T::from_sample(0.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_many_channels_as_the_device_has() {
        let mixed = [0.5, 0.25, -0.5, 0.0];
        let mut one = [9.0f32; 2];
        into(&mixed, &mut one, 1);
        assert_eq!(one, [0.375, -0.25]);
        let mut six = [9.0f32; 12];
        into(&mixed, &mut six, 6);
        assert_eq!(six, [0.5, 0.25, 0.0, 0.0, 0.0, 0.0, -0.5, 0.0, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_late_callback_is_not_the_end() {
        assert!(is_end(ErrorKind::DeviceNotAvailable) && is_end(ErrorKind::StreamInvalidated));
        assert!(!is_end(ErrorKind::Xrun) && !is_end(ErrorKind::DeviceChanged) && !is_end(ErrorKind::RealtimeDenied));
    }
}
