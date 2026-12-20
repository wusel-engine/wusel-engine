//! Background music: playlists per style from `Config/SoundTracks.cfg`, MP3
//! streaming on a decoder thread, title order and crossfading style
//! changes.

use super::{Rng, Sink};
use crate::audio::mixer::Cmd;
use wusel_formats::cfg::{Config, Value};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::Instant;

/// Music styles, in the game's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Settle = 0,
    Fight = 1,
    Sea = 2,
    Dark = 3,
    StartMenu = 4,
    Credits = 5,
}

const STYLE_NAMES: [&str; 6] = ["SETTLE", "FIGHT", "SEA", "DARK", "STARTMENU", "CREDITS"];
/// Race names used in SoundTracks.cfg, by tribe 0..4.
const RACE_NAMES: [&str; 5] = ["ROMAN", "VIKING", "MAYA", "DARK", "TROJAN"];
/// Fade-in of user MP3 titles.
const USER_FADE_MS: u32 = 2500;

#[derive(Debug, Clone)]
pub struct Title {
    pub path: PathBuf,
    pub fade_ms: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Playlist {
    pub titles: Vec<Title>,
    pub current: usize,
    /// Stream position (s) when this playlist's stream was last stopped.
    pub saved: f64,
}

struct Playing {
    id: u64,
    list: usize,
    started: Instant,
    offset: f64,
}

impl Playing {
    fn position(&self) -> f64 {
        self.offset + self.started.elapsed().as_secs_f64()
    }
}

pub struct Music {
    root: PathBuf,
    cfg: Config,
    pub lists: Vec<Playlist>,
    /// Which set is loaded ("ROMAN", …, "MENU", "USER").
    loaded: Option<String>,
    pub style: Style,
    cur: Option<Playing>,
    /// Stream gain (clamp(musicVolume·mute/100, 0, 127)/127).
    pub gain: f32,
}

/// Resolve a path relative to `root` case-insensitively (the game ran on a
/// case-insensitive file system).
pub fn find_ci(root: &Path, rel: &str) -> Option<PathBuf> {
    resolve_ci(root, rel).filter(|p| p.is_file())
}

/// Like [`find_ci`] for any existing path (files or directories); falls back
/// to the install's extracted .lib archives (Gold Edition).
pub fn resolve_ci(root: &Path, rel: &str) -> Option<PathBuf> {
    resolve_ci_disk(root, rel)
        .or_else(|| Some(wusel_formats::install::resolve(&root.join(rel))).filter(|p| p.exists()))
}

fn resolve_ci_disk(root: &Path, rel: &str) -> Option<PathBuf> {
    let mut p = root.to_path_buf();
    for part in rel.split(['/', '\\']).filter(|s| !s.is_empty()) {
        let exact = p.join(part);
        if exact.exists() {
            p = exact;
            continue;
        }
        let found = std::fs::read_dir(&p).ok()?.flatten().find(|e| {
            e.file_name()
                .to_str()
                .is_some_and(|n| n.eq_ignore_ascii_case(part))
        })?;
        p = found.path();
    }
    p.exists().then_some(p)
}

/// Files directly in directory `rel` (case-insensitive) whose name passes `f`.
fn files_in(root: &Path, rel: &str, f: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    let Some(dir) = resolve_ci(root, rel) else {
        return Vec::new();
    };
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_str()
                .is_some_and(|n| f(&n.to_ascii_lowercase()))
        })
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    v.sort();
    v
}

impl Music {
    pub fn new(root: &Path, cfg: Config) -> Self {
        Self {
            root: root.to_path_buf(),
            cfg,
            lists: vec![Playlist::default(); 6],
            loaded: None,
            style: Style::Settle,
            cur: None,
            gain: 100.0 / 127.0,
        }
    }

    /// Append the titles of `race` (`ROMAN` … `MENU`) to the playlists.
    pub fn load_race(&mut self, race: &str) {
        for (s, style) in STYLE_NAMES.iter().enumerate() {
            let sec = format!("{race}SOUNDTRACKS_{style}");
            let Some(n) = self.cfg.sections.get(&sec).map(|m| m.len()) else {
                continue;
            };
            for i in 0..n {
                let key = format!("{race}{i}");
                let Some(Value::Str(rel)) = self.cfg.get(&sec, &key) else {
                    continue;
                };
                let Some(path) = find_ci(&self.root, rel) else {
                    log::debug!("music title {rel} not found");
                    continue;
                };
                let fade = self.cfg.int(&format!("{sec}_FADETIME"), &key, 0).max(0) as u32;
                self.lists[s].titles.push(Title {
                    path,
                    fade_ms: fade,
                });
            }
        }
    }

    fn reset_lists(&mut self, sink: &mut Sink) {
        self.stop(sink);
        self.lists = vec![Playlist::default(); 6];
    }

    /// `PlayBackgroundMusic`: load the set of `race` (tribe 0..4, None =
    /// menu) and start `style`; does nothing if that set is already loaded.
    pub fn play_background(&mut self, sink: &mut Sink, race: Option<u8>, style: Style) {
        let key = race
            .and_then(|r| RACE_NAMES.get(r as usize))
            .copied()
            .unwrap_or("MENU");
        if self.loaded.as_deref() == Some(key) {
            return;
        }
        if race.is_none() {
            // the menu music was only started when Snd/Romans*.mp3 exists
            let romans = files_in(&self.root, "Snd", |n| {
                n.starts_with("romans") && n.ends_with(".mp3")
            });
            if romans.is_empty() {
                return;
            }
        }
        self.reset_lists(sink);
        if race.is_some() {
            self.load_race(key);
        }
        self.load_race("MENU");
        self.loaded = Some(key.to_string());
        self.style = style;
        self.start_playlist(sink, style as usize);
    }

    /// Play every MP3 in `Snd/User` as one playlist. Returns false
    /// (and changes nothing) if there are none.
    pub fn play_user_folder(&mut self, sink: &mut Sink) -> bool {
        if self.loaded.as_deref() == Some("USER") {
            return true;
        }
        let titles: Vec<Title> = files_in(&self.root, "Snd/User", |n| n.ends_with(".mp3"))
            .into_iter()
            .map(|path| Title {
                path,
                fade_ms: USER_FADE_MS,
            })
            .collect();
        if titles.is_empty() {
            return false;
        }
        self.reset_lists(sink);
        self.lists[0].titles = titles;
        self.loaded = Some("USER".into());
        self.style = Style::Settle;
        self.start_playlist(sink, 0);
        true
    }

    pub fn user_mode(&self) -> bool {
        self.loaded.as_deref() == Some("USER")
    }

    /// Stop the music (videos, briefings).
    pub fn stop(&mut self, sink: &mut Sink) {
        if let Some(p) = self.cur.take() {
            self.lists[p.list].saved = p.position();
            sink.send(Cmd::StreamGain {
                id: p.id,
                gain: 0.0,
                ms: 0,
                stop: true,
            });
        }
    }

    /// Forget the loaded set (next `play_background` reloads).
    pub fn unload(&mut self, sink: &mut Sink) {
        self.stop(sink);
        self.loaded = None;
    }

    fn start_title(&mut self, sink: &mut Sink, list: usize, at: f64, gain: f32) -> Option<u64> {
        let pl = &self.lists[list];
        let title = pl.titles.get(pl.current)?;
        let rx = spawn_decoder(title.path.clone(), at, sink.rate()?);
        let id = sink.next_id();
        sink.send(Cmd::Stream { id, rx, gain });
        self.cur = Some(Playing {
            id,
            list,
            started: Instant::now(),
            offset: at,
        });
        Some(id)
    }

    /// `StartPlaylist`: title 0 from the beginning at the music volume.
    fn start_playlist(&mut self, sink: &mut Sink, list: usize) {
        self.stop(sink);
        self.lists[list].current = 0;
        self.lists[list].saved = 0.0;
        self.start_title(sink, list, 0.0, self.gain);
    }

    /// `ChangePlaylist`: crossfade into `style`, keeping the title index and
    /// resuming where that playlist was last stopped.
    pub fn change_style(&mut self, sink: &mut Sink, style: Style) {
        if style == self.style || self.loaded.is_none() {
            return;
        }
        self.style = style;
        let list = style as usize;
        let index = self.cur.as_ref().map_or(0, |p| self.lists[p.list].current);
        let n = self.lists[list].titles.len();
        if n == 0 {
            self.fade_out_current(sink, 2500);
            return;
        }
        self.lists[list].current = if index < n { index } else { 0 };
        let fade = self.lists[list].titles[self.lists[list].current].fade_ms;
        self.fade_out_current(sink, fade);
        let at = self.lists[list].saved;
        if let Some(id) = self.start_title(sink, list, at, 0.0) {
            sink.send(Cmd::StreamGain {
                id,
                gain: self.gain,
                ms: fade,
                stop: false,
            });
        }
    }

    fn fade_out_current(&mut self, sink: &mut Sink, ms: u32) {
        if let Some(p) = self.cur.take() {
            self.lists[p.list].saved = p.position();
            sink.send(Cmd::StreamGain {
                id: p.id,
                gain: 0.0,
                ms,
                stop: true,
            });
        }
    }

    /// A stream finished: continue with a random different title.
    pub fn stream_ended(&mut self, sink: &mut Sink, id: u64, rng: &mut Rng) {
        let Some(p) = self.cur.as_ref().filter(|p| p.id == id) else {
            return;
        };
        let list = p.list;
        self.cur = None;
        let pl = &mut self.lists[list];
        let n = pl.titles.len();
        if n > 1 {
            pl.current = (pl.current + 1 + rng.below(n as u32 - 1) as usize) % n;
        }
        pl.saved = 0.0;
        self.start_title(sink, list, 0.0, self.gain);
    }

    pub fn set_gain(&mut self, sink: &mut Sink, gain: f32) {
        self.gain = gain;
        if let Some(p) = &self.cur {
            sink.send(Cmd::StreamGain {
                id: p.id,
                gain,
                ms: 0,
                stop: false,
            });
        }
    }
}

/// Linear-interpolating stereo resampler that keeps its phase across chunks.
pub struct Resampler {
    step: f64,
    pos: f64,
    prev: [f32; 2],
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        Self {
            step: from as f64 / to.max(1) as f64,
            pos: 0.0,
            prev: [0.0; 2],
        }
    }

    /// Resample interleaved stereo `input`, appending to `out`.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let n = input.len() / 2;
        if n == 0 {
            return;
        }
        let frame = |i: isize| -> [f32; 2] {
            if i < 0 {
                self.prev
            } else {
                [input[2 * i as usize], input[2 * i as usize + 1]]
            }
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

/// Frames per chunk sent to the mixer.
const CHUNK_FRAMES: usize = 4096;

/// Decode an MP3 file on a background thread into stereo chunks at `rate`.
/// The thread ends at the end of the file or when the receiver is dropped.
pub fn spawn_decoder(path: PathBuf, start: f64, rate: u32) -> Receiver<Vec<f32>> {
    let (tx, rx) = sync_channel::<Vec<f32>>(8);
    let spawned = std::thread::Builder::new()
        .name("music".into())
        .spawn(move || {
            let mut out = Vec::with_capacity(CHUNK_FRAMES * 2 + 4096);
            let res = decode_file(&path, start, rate, |chunk| {
                out.extend_from_slice(chunk);
                if out.len() >= CHUNK_FRAMES * 2 {
                    let full =
                        std::mem::replace(&mut out, Vec::with_capacity(CHUNK_FRAMES * 2 + 4096));
                    return tx.send(full).is_ok();
                }
                true
            });
            if let Err(e) = res {
                log::warn!("music {}: {e}", path.display());
            }
            if !out.is_empty() {
                let _ = tx.send(out);
            }
        });
    if let Err(e) = spawned {
        log::warn!("music thread: {e}");
    }
    rx
}

/// Decode `path` from `start` seconds, calling `sink` with stereo f32 at
/// `rate` (a `rate` of 0 keeps the source rate). `sink` returns false to stop.
/// Returns the source sample rate.
pub fn decode_file(
    path: &Path,
    start: f64,
    rate: u32,
    mut sink: impl FnMut(&[f32]) -> bool,
) -> anyhow::Result<u32> {
    use symphonia::core::codecs::audio::AudioDecoderOptions;
    use symphonia::core::errors::Error;
    use symphonia::core::formats::probe::Hint;
    use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo, TrackType};
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::units::Time;

    let file = std::fs::File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("mp3");
    let mut format = symphonia::default::get_probe().probe(
        &hint,
        mss,
        FormatOptions::default(),
        MetadataOptions::default(),
    )?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| anyhow::anyhow!("no audio track"))?;
    let track_id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|c| c.audio())
        .ok_or_else(|| anyhow::anyhow!("no audio codec parameters"))?
        .clone();
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())?;
    if start > 0.5 {
        if let Some(t) = Time::try_from_secs_f64(start) {
            if format
                .seek(
                    SeekMode::Coarse,
                    SeekTo::Time {
                        time: t,
                        track_id: Some(track_id),
                    },
                )
                .is_ok()
            {
                decoder.reset();
            }
        }
    }
    let mut src_rate = params.sample_rate.unwrap_or(44100);
    let mut resampler: Option<Resampler> = None;
    let mut samples: Vec<f32> = Vec::new();
    let mut stereo: Vec<f32> = Vec::new();
    let mut resampled: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(Error::IoError(_)) => break,
            Err(e) => return Err(e.into()),
        };
        if packet.track_id != track_id {
            continue;
        }
        let buf = match decoder.decode(&packet) {
            Ok(b) => b,
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(e.into()),
        };
        src_rate = buf.spec().rate();
        let ch = buf.spec().channels().count().max(1);
        samples.resize(buf.samples_interleaved(), 0.0);
        buf.copy_to_slice_interleaved(&mut samples);
        stereo.clear();
        for f in samples.chunks_exact(ch) {
            let (l, r) = if ch == 1 { (f[0], f[0]) } else { (f[0], f[1]) };
            stereo.push(l);
            stereo.push(r);
        }
        let more = if rate == 0 || rate == src_rate {
            sink(&stereo)
        } else {
            let rs = resampler.get_or_insert_with(|| Resampler::new(src_rate, rate));
            resampled.clear();
            rs.process(&stereo, &mut resampled);
            sink(&resampled)
        };
        if !more {
            break;
        }
    }
    Ok(src_rate)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        // monotone ramp survives chunk boundaries
        for w in out.chunks_exact(2).collect::<Vec<_>>().windows(2) {
            assert!(w[1][0] > w[0][0]);
        }
    }
}
