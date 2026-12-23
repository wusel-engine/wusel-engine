// SPDX-License-Identifier: GPL-3.0-or-later

//! Fetches long pieces of sound bit by bit: MP3 and Ogg Vorbis files, and a thread that hands
//! any source to the mixer in chunks.

use crate::mixer::Sample;
use crate::{Error, Result};
use std::io::Cursor;
use std::path::Path;
use std::sync::mpsc::{Receiver, sync_channel};
use symphonia::core::io::MediaSource;

/// Frames per chunk sent to the mixer.
const CHUNK_FRAMES: usize = 4096;

/// Linear-interpolating stereo resampler that keeps its phase across chunks.
pub struct Resampler {
    step: f64,
    pos: f64,
    prev: [f32; 2],
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        Self { step: from.max(1) as f64 / to.max(1) as f64, pos: 0.0, prev: [0.0; 2] }
    }

    /// Resample interleaved stereo `input`, appending to `out`.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let n = input.len() / 2;
        if n == 0 {
            return;
        }
        let frame = |i: isize| -> [f32; 2] {
            if i < 0 { self.prev } else { [input[2 * i as usize], input[2 * i as usize + 1]] }
        };
        while self.pos < (n - 1) as f64 {
            let i = self.pos.floor() as isize;
            let t = (self.pos - i as f64) as f32;
            let (a, b) = (frame(i), frame(i + 1));
            out.push(a[0] + (b[0] - a[0]) * t);
            out.push(a[1] + (b[1] - a[1]) * t);
            self.pos += self.step;
        }
        self.pos -= n as f64;
        self.prev = [input[2 * n - 2], input[2 * n - 1]];
    }
}

/// Runs `source` on a thread of its own and hands on what it gives to its sink, in chunks
/// for [`Cmd::Stream`](crate::mixer::Cmd). The sink returns false when nobody listens any
/// more; the source should end then.
pub fn stream(
    name: String,
    source: impl FnOnce(&mut dyn FnMut(&[f32]) -> bool) -> Result<()> + Send + 'static,
) -> Receiver<Vec<f32>> {
    let (tx, rx) = sync_channel::<Vec<f32>>(8);
    let run = move || {
        let room = CHUNK_FRAMES * 2 + 4096;
        let mut out = Vec::with_capacity(room);
        let result = source(&mut |chunk| {
            out.extend_from_slice(chunk);
            if out.len() >= CHUNK_FRAMES * 2 {
                let full = std::mem::replace(&mut out, Vec::with_capacity(room));
                return tx.send(full).is_ok();
            }
            true
        });
        if let Err(e) = result {
            log::warn!("music {name}: {e}");
        }
        if !out.is_empty() {
            let _ = tx.send(out);
        }
    };
    if let Err(e) = std::thread::Builder::new().name("music".into()).spawn(run) {
        log::warn!("music thread: {e}");
    }
    rx
}

fn bad(e: impl std::fmt::Display) -> Error {
    Error::Invalid(e.to_string())
}

/// Decodes a file (MP3 or Ogg Vorbis, by its ending) from `start` seconds on, calling `sink`
/// with stereo frames at `rate` (0 keeps the file's own). `sink` returns false to stop.
/// Returns the file's rate.
pub fn file(
    path: &Path,
    start: f64,
    rate: u32,
    sink: &mut dyn FnMut(&[f32]) -> bool,
) -> Result<u32> {
    let kind = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    let file = std::fs::File::open(path).map_err(|e| crate::io(path, e))?;
    coded(Box::new(file), &kind, start, rate, sink)
}

/// A whole Ogg Vorbis file, for a short sound.
pub fn ogg(bytes: Vec<u8>) -> Result<Sample> {
    let mut data = Vec::new();
    let rate = coded(Box::new(Cursor::new(bytes)), "ogg", 0.0, 0, &mut |chunk| {
        data.extend_from_slice(chunk);
        true
    })?;
    Ok(Sample::new(rate, 2, data))
}

fn coded(
    source: Box<dyn MediaSource>,
    kind: &str,
    start: f64,
    rate: u32,
    sink: &mut dyn FnMut(&[f32]) -> bool,
) -> Result<u32> {
    use symphonia::core::codecs::audio::AudioDecoderOptions;
    use symphonia::core::errors::Error as Bad;
    use symphonia::core::formats::probe::Hint;
    use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo, TrackType};
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::units::Time;

    let source = MediaSourceStream::new(source, Default::default());
    let mut hint = Hint::new();
    hint.with_extension(kind);
    let probe = symphonia::default::get_probe();
    let mut format = probe
        .probe(&hint, source, FormatOptions::default(), MetadataOptions::default())
        .map_err(bad)?;
    let track = format.default_track(TrackType::Audio).ok_or_else(|| bad("no audio track"))?;
    let track_id = track.id;
    let params = track.codec_params.as_ref().and_then(|c| c.audio());
    let params = params.ok_or_else(|| bad("no audio codec parameters"))?.clone();
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .map_err(bad)?;
    if start > 0.5
        && let Some(time) = Time::try_from_secs_f64(start)
    {
        let to = SeekTo::Time { time, track_id: Some(track_id) };
        if format.seek(SeekMode::Coarse, to).is_ok() {
            decoder.reset();
        }
    }
    let mut own_rate = params.sample_rate.unwrap_or(44100);
    let mut resampler: Option<Resampler> = None;
    let (mut samples, mut stereo, mut resampled) = (Vec::new(), Vec::new(), Vec::new());
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) | Err(Bad::IoError(_)) => break,
            Err(e) => return Err(bad(e)),
        };
        if packet.track_id != track_id {
            continue;
        }
        let buf = match decoder.decode(&packet) {
            Ok(b) => b,
            Err(Bad::DecodeError(_)) => continue,
            Err(e) => return Err(bad(e)),
        };
        own_rate = buf.spec().rate();
        let channels = buf.spec().channels().count().max(1);
        samples.resize(buf.samples_interleaved(), 0.0);
        buf.copy_to_slice_interleaved(&mut samples);
        stereo.clear();
        for f in samples.chunks_exact(channels) {
            stereo.extend([f[0], f[(channels > 1) as usize]]);
        }
        let more = if rate == 0 || rate == own_rate {
            sink(&stereo)
        } else {
            let resampler = resampler.get_or_insert_with(|| Resampler::new(own_rate, rate));
            resampled.clear();
            resampler.process(&stereo, &mut resampled);
            sink(&resampled)
        };
        if !more {
            break;
        }
    }
    Ok(own_rate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spectrum::{level_at, loudest_near};
    use std::f32::consts::TAU;

    #[test]
    fn resampler_keeps_length_and_phase() {
        let mut r = Resampler::new(44100, 48000);
        let input: Vec<f32> = (0..44100).flat_map(|i| [i as f32, -(i as f32)]).collect();
        let mut out = Vec::new();
        for c in input.chunks(2 * 1000) {
            r.process(c, &mut out);
        }
        let frames = out.len() / 2;
        assert!((frames as i64 - 48000).abs() <= 2, "{frames}");
        // the ramp rises across the borders of the chunks, too
        assert!(out.chunks_exact(2).zip(out[2..].chunks_exact(2)).all(|(a, b)| b[0] > a[0]));
    }

    #[test]
    fn resampler_keeps_the_pitch() {
        for (from, to) in [(44100, 48000), (22050, 48000), (48000, 44100)] {
            let tone = |i: u32| 0.5 * (TAU * 440.0 * i as f32 / from as f32).sin();
            let input: Vec<f32> = (0..from).flat_map(|i| [tone(i), 0.0]).collect();
            let mut out = Vec::new();
            let mut r = Resampler::new(from, to);
            input.chunks(1234).for_each(|c| r.process(c, &mut out));
            let left: Vec<f32> = out.iter().step_by(2).copied().collect();
            assert!((loudest_near(&left, to as f32, 440.0) - 440.0).abs() < 0.5);
            assert!((level_at(&left, to as f32, 440.0) - 0.5).abs() < 0.01);
        }
    }

    #[test]
    fn streams_come_in_order_and_stop() {
        let rx = stream("test".into(), |sink| {
            (0..30).for_each(|i| assert!(sink(&[i as f32; 1000])));
            Ok(())
        });
        let all: Vec<f32> = rx.iter().flatten().collect();
        assert_eq!(all.len(), 30_000);
        assert!(all.iter().enumerate().all(|(i, &x)| x == (i / 1000) as f32));
        // nobody listens: the source is told
        let (tx, done) = std::sync::mpsc::channel();
        drop(stream("test".into(), move |sink| {
            while sink(&[0.0; 1000]) {}
            tx.send(()).unwrap();
            Ok(())
        }));
        assert!(done.recv_timeout(std::time::Duration::from_secs(10)).is_ok());
    }

    #[test]
    fn no_music() {
        let nothing = &mut |_: &[f32]| true;
        assert!(matches!(file(Path::new("no/such.mp3"), 0.0, 0, nothing), Err(Error::Io { .. })));
        let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let mut heard = 0;
        let result = file(&here, 0.0, 0, &mut |x| {
            heard += x.len();
            true
        });
        assert!(result.is_err() || heard == 0);
    }
}
