//! Sound effects and music. Client only: nothing here feeds back into the
//! simulation, and its randomness is independent of the game RNG.
//!
//! [`Audio::new`] only loads tables; [`Audio::start`] opens the output
//! device (failure → silence). [`Audio::update`] is called once per rendered
//! frame and derives job sounds, building patch sounds, tree falls, ambient
//! loops and the music style from the game state and the camera.

// Settings, menu music and the fight hook are API for the menus/military
// code that does not exist yet.
#![allow(dead_code)]

pub mod mixer;
pub mod music;

use crate::landscape::{TILE_H, TILE_W, point_pos};
use crate::moving::Moving;
use mixer::{Cmd, Event, Mixer, Sample};
use music::{Music, Style};
use wusel_formats::cfg::Config;
use wusel_formats::gamedata::Names;
use wusel_formats::gfx::Index;
use wusel_formats::sound::{JobSound, SOUND_IDS, SoundBank};
use wusel_formats_s3::contents::People;
use wusel_game::entity::{Activity, Kind};
use wusel_game::fog::Fog;
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::world::World;
use wusel_sound::device::Device;
use wusel_threads::pieces::Pieces;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// User options (GameSettings.cfg `SoundFXVolume`, `MusicVolume`,
/// `MP3UserFolder`; 0..100) plus a master volume of our own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub master: u8,
    /// 0 = effects off.
    pub fx: u8,
    /// 0 = music off.
    pub music: u8,
    /// How loud work is among the effects, 0..100.
    pub work: u8,
    /// Play `Snd/User/*.mp3` instead of the soundtrack.
    pub user_mp3: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            master: 100,
            fx: 100,
            music: 100,
            work: 100,
            user_mp3: false,
        }
    }
}

/// The visible part of the world: camera centre (world pixels), zoom and
/// output size in pixels.
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub center: [f32; 2],
    pub zoom: f32,
    pub width: u32,
    pub height: u32,
    /// In 3D the camera may have turned, clockwise from the north: what is left and right goes by it.
    pub turned: f32,
}

/// So much longer on the land is a pixel down than one to the right.
const DEEP: f32 = 1.732;

impl View {
    pub fn new(cam: &crate::camera::Camera, width: u32, height: u32) -> Self {
        Self {
            center: cam.center,
            zoom: cam.zoom,
            width,
            height,
            turned: 0.0,
        }
    }

    /// So far from the middle one sees to the sides, and up and down, in world pixels.
    fn reach(&self) -> [f32; 2] {
        let [x, y] = [self.width, self.height].map(|n| n as f32 / 2.0 / self.zoom.max(0.01));
        let (sin, cos) = self.turned.sin_cos();
        [x * cos.abs() + y * DEEP * sin.abs(), x * sin.abs() / DEEP + y * cos.abs()]
    }

    /// Screen pixel of a world pixel position.
    fn screen(&self, w: [f32; 2]) -> (i32, i32) {
        let [mut x, mut y] = [w[0] - self.center[0], w[1] - self.center[1]];
        if self.turned != 0.0 {
            let (sin, cos) = self.turned.sin_cos();
            [x, y] = [x * cos + y * DEEP * sin, y * cos - x * sin / DEEP];
        }
        (
            (x * self.zoom + self.width as f32 / 2.0).floor() as i32,
            (y * self.zoom + self.height as f32 / 2.0).floor() as i32,
        )
    }

    fn on_screen(&self, w: [f32; 2], margin: i32) -> bool {
        let (x, y) = self.screen(w);
        x >= -margin
            && y >= -margin
            && x < self.width as i32 + margin
            && y < self.height as i32 + margin
    }

    /// How wide the original draws a point of the map at this zoom: 14 pixels when it is farthest
    /// away, 24 as usual, 72 when it is nearest.
    fn point_width(&self) -> f32 {
        (self.zoom * TILE_W).clamp(14.0, 72.0)
    }
}

/// Small non-deterministic RNG (xorshift64*) — deliberately separate from
/// the simulation's RNG.
pub struct Rng(u64);

impl Rng {
    pub fn new() -> Self {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0x9E37_79B9, |d| d.as_nanos() as u64);
        Self(t | 1)
    }

    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }

    /// Uniform in 0..n (0 for n = 0).
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 { 0 } else { self.next() % n }
    }
}

/// Command side of the mixer; a no-op while no device is open.
pub struct Sink {
    tx: Option<Sender<Cmd>>,
    rate: Option<u32>,
    next: u64,
}

impl Sink {
    fn send(&self, c: Cmd) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(c);
        }
    }

    fn rate(&self) -> Option<u32> {
        self.rate
    }

    fn next_id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn active(&self) -> bool {
        self.tx.is_some()
    }
}

/// `final(a, b, c)` with mute = 100.
fn final_volume(a: i32, b: i32, c: i32) -> i32 {
    ((a as f64 * b as f64 * c as f64 * 100.0 * 1e-6) as i64).clamp(0, 127) as i32
}

/// GUI sound table: index → sound id.
const GUI_SOUNDS: [u16; 6] = [6, 7, 11, 10, 76, 78];
/// Ambient slots: (block flag, sound id).
const AMBIENT: [(u8, u16); 6] = [
    (0x01, 0),
    (0x02, 35),
    (0x10, 0),
    (0x08, 80),
    (0x20, 61),
    (0x04, 36),
];
const SOUND_WORK_TREEFALL: u16 = 96;
/// The horn of a lookout tower: the wall of peace falls.
pub const SOUND_HORN: u16 = 105;
/// So many equal sounds of work at a time with [`Audio::few_equal`].
const EQUAL: usize = 3;
/// Ticks of fight music after the last fighting animation.
const WAR_TICKS: u32 = 32;

#[derive(Default, Clone, Copy)]
struct AmbientSlot {
    voice: Option<u64>,
    fading_in_until: Option<Instant>,
    fading_out: bool,
}

/// A sound of this game, or one of The Settlers III, by its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Noise {
    Ours(u16),
    Theirs(u16),
}

/// What somebody or a house makes be heard now.
struct Due {
    noise: Noise,
    at: [f32; 2],
    /// No fight.
    work: bool,
}

/// Whether a work whose animation has `frames` pictures comes past `frame` by its end after `ticks`, seen so
/// far up to picture `last`. A work takes one tick less than its pictures: the last one belongs to the tick in
/// which the next thing begins. (The steel hisses in the water on the last of six.)
fn heard_at_the_end(last: i64, ticks: i64, frames: i64, frame: i64) -> bool {
    (last + 1..=ticks).any(|k| k % frames == frame && (k < ticks || k % frames != 0))
}

/// Per-settler job sound progress.
struct Track {
    anim: u16,
    start: u32,
    /// Last absolute animation step examined.
    last: i64,
    seen: u32,
}

/// The effects of The Settlers III by number, with their variants; empty until they are read.
type Theirs = Arc<OnceLock<HashMap<u16, Vec<Arc<Sample>>>>>;

/// Reads the effects of The Settlers III, on a thread of its own.
fn read_theirs() -> Theirs {
    use wusel_sound::{Game, bank::Bank};
    let all = Theirs::default();
    let to = all.clone();
    std::thread::spawn(move || {
        let Some(folder) = wusel_match::files::folder(wusel_match::GameId::S3) else { return };
        match Bank::open(Game::S3, &folder) {
            Ok(bank) => {
                let ours = |s: &Arc<wusel_sound::mixer::Sample>| Arc::new(Sample { rate: s.rate, channels: s.channels, data: s.data.clone() });
                _ = to.set(bank.sounds().map(|(n, v)| (n, v.iter().map(ours).collect())).collect());
            }
            Err(e) => log::warn!("no sounds of The Settlers III: {e}"),
        }
    });
    all
}

/// The sound of a settler who looks like one of The Settlers III, and after which part of the
/// animation it begins; `None`: it has none for this work.
fn sound_of(people: People, stype: u16, anim: u16) -> Option<(f32, u16)> {
    use wusel_looks::s3_for_s4::{Moment, pose};
    let works = Moment { moving: false, steps: 0.0, done: 0.0, works: true, down: false };
    let pose = pose(stype, anim, 0, people, works)?;
    let (after, sound) = wusel_sound::s3::Doing::Settler(pose.kind, pose.action).sound()?;
    Some((after, sound.number))
}

pub struct Audio {
    pub settings: Settings,
    sink: Sink,
    events: Option<Receiver<Event>>,
    output: Option<Device>,
    bank: Option<SoundBank>,
    cache: HashMap<usize, Option<Arc<Sample>>>,
    /// Per-sound volume 0..100 by sound id (SoundFX.cfg).
    per_sound: Vec<i32>,
    music: Music,
    rng: Rng,
    /// Local player's tribe 0..4 (music set).
    tribe: u8,
    job_sounds: HashMap<u16, JobSound>,
    /// Job parts that count as fighting (soldier fight/shoot animations).
    fight_parts: Vec<bool>,
    tracks: HashMap<u32, Track>,
    /// [tribe] building gfx (.dil, .gil length) for patch frame counts.
    building_gfx: Vec<Option<(Index, usize)>>,
    /// By player: which people of The Settlers III he looks like ([`crate::guise`]).
    guises: Vec<Option<People>>,
    theirs: Option<Theirs>,
    patch_frames: HashMap<(u8, i32), u32>,
    trees: Pieces<u8>,
    deco_version: u64,
    ambient: [AmbientSlot; 6],
    war: u32,
    last_tick: Option<u32>,
    frame_gen: u32,
    music_started: bool,
    /// The stream of somebody who reads aloud.
    speech: Option<u64>,
    /// Somebody else at this screen has the music.
    pub no_music: bool,
    /// Many houses of a kind are not louder than a few. (The original plays every sound.)
    pub few_equal: bool,
    /// The sounds of work that are playing.
    at_work: Vec<(u64, Noise)>,
    muted: bool,
}

impl Audio {
    /// Load sound tables from the installation at `root`; never fails
    /// (missing parts just stay silent). No device is opened yet.
    pub fn new(root: &Path, tribe: u8) -> Self {
        let names = Names::default();
        let mut cfg = Config::default();
        for f in ["SoundFX", "SoundTracks", "GameSettings"] {
            if let Some(p) = music::find_ci(root, &format!("Config/{f}.cfg")) {
                if let Ok(b) = std::fs::read(p) {
                    cfg.load_str(&String::from_utf8_lossy(&b), &names, None);
                }
            }
        }
        let per_sound = (0..SOUND_IDS.len())
            .map(|id| {
                let name = SOUND_IDS
                    .iter()
                    .find(|e| e.0 as usize == id)
                    .map_or("", |e| e.1);
                cfg.int("SOUND_VOLUMES", &format!("SOUND_{name}"), 100)
            })
            .collect();
        let gs = |k: &str, d: i32| cfg.int("GAMESETTINGS", k, d);
        let settings = Settings {
            master: 100,
            fx: if gs("SoundFXEnabled", 1) == 0 {
                0
            } else {
                gs("SoundFXVolume", 100).clamp(0, 100) as u8
            },
            music: if gs("MusicEnabled", 1) == 0 {
                0
            } else {
                gs("MusicVolume", 100).clamp(0, 100) as u8
            },
            work: 100,
            user_mp3: gs("MP3UserFolder", 0) != 0,
        };
        let bank = music::resolve_ci(root, "Snd").and_then(|d| {
            SoundBank::open(&d)
                .map_err(|e| log::warn!("sound bank: {e}"))
                .ok()
        });
        let job_sounds = music::find_ci(root, "GameData/jobSoundList.xml")
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| {
                wusel_formats::sound::parse_job_sounds(&String::from_utf8_lossy(&b), &names)
                    .map_err(|e| log::warn!("{e}"))
                    .ok()
            })
            .unwrap_or_default()
            .into_iter()
            .map(|j| (j.job_part as u16, j))
            .collect();
        let mut fight_parts = vec![false; 400];
        for &(v, n) in wusel_formats::defines::SETTLER_JOB_PARTS_ANIMATIONS {
            let fight = n.ends_with("_FIGHT") || (n.ends_with("_SHOOT") && n != "H_SHOOT");
            if let Some(f) = fight_parts.get_mut(v.max(0) as usize) {
                *f = fight;
            }
        }
        let gfx = music::resolve_ci(root, "Gfx");
        let building_gfx = (0..5)
            .map(|t| {
                let dir = gfx.as_ref()?;
                let read = |ext: &str| std::fs::read(wusel_formats::install::resolve(&dir.join(format!("{}.{ext}", 10 + t)))).ok();
                let dil = Index::parse(&read("dil")?).ok()?;
                let gil = Index::parse(&read("gil")?).ok()?;
                Some((dil, gil.len()))
            })
            .collect();
        let mut music = Music::new(root, cfg);
        music.gain = music_gain(settings.music);
        Self {
            settings,
            sink: Sink {
                tx: None,
                rate: None,
                next: 0,
            },
            events: None,
            output: None,
            bank,
            cache: HashMap::new(),
            per_sound,
            music,
            rng: Rng::new(),
            tribe,
            job_sounds,
            fight_parts,
            tracks: HashMap::new(),
            building_gfx,
            guises: Vec::new(),
            theirs: None,
            patch_frames: HashMap::new(),
            trees: Pieces::default(),
            deco_version: u64::MAX,
            ambient: [AmbientSlot::default(); 6],
            war: 0,
            last_tick: None,
            frame_gen: 0,
            music_started: false,
            speech: None,
            no_music: false,
            few_equal: false,
            at_work: Vec::new(),
            muted: false,
        }
    }

    /// Open the default output device. On failure audio stays silent.
    pub fn start(&mut self) {
        if self.output.is_some() {
            return;
        }
        let (ctx, crx) = channel();
        let (etx, erx) = channel();
        match Device::open(|rate| Box::new(Mixer::new(rate, crx, etx))) {
            Ok(out) => {
                self.sink.tx = Some(ctx);
                self.sink.rate = Some(out.rate());
                self.events = Some(erx);
                self.output = Some(out);
                self.sink
                    .send(Cmd::Master(self.settings.master as f32 / 100.0));
            }
            Err(e) => log::warn!("audio disabled: {e}"),
        }
    }

    /// Silence everything while the app is in the background (Android).
    pub fn mute(&mut self, on: bool) {
        self.muted = on;
        let v = if on { 0.0 } else { self.settings.master as f32 / 100.0 };
        self.sink.send(Cmd::Master(v));
    }

    /// Somebody can hear it.
    pub fn is_heard(&self) -> bool {
        self.is_active() && !self.muted
    }

    pub fn is_active(&self) -> bool {
        self.sink.active()
    }

    pub fn set_settings(&mut self, s: Settings) {
        let old = self.settings;
        self.settings = s;
        if s.master != old.master {
            self.sink.send(Cmd::Master(s.master as f32 / 100.0));
        }
        if s.fx == 0 && old.fx != 0 {
            self.sink.send(Cmd::StopAllFx);
        }
        if s.music != old.music {
            self.music.set_gain(&mut self.sink, music_gain(s.music));
        }
        if s.user_mp3 != old.user_mp3 && self.music_started {
            self.music.unload(&mut self.sink);
            self.music_started = false;
        }
    }

    // ---- effects ----

    fn sample(&mut self, entry: usize) -> Option<Arc<Sample>> {
        let bank = self.bank.as_ref()?;
        self.cache
            .entry(entry)
            .or_insert_with(|| match bank.decode(entry) {
                Ok(p) => p.map(|p| Arc::new(Sample::from_pcm(&p))),
                Err(e) => {
                    log::warn!("sound entry {entry}: {e}");
                    None
                }
            })
            .clone()
    }

    /// Start sound `id` at volume 0..127 and pan 0..127 (a random variant).
    fn play_raw(&mut self, id: u16, volume: i32, pan: i32, looped: bool) -> Option<u64> {
        if id == 0 || volume <= 0 || !self.sink.active() {
            return None;
        }
        let (first, count) = SoundBank::variants(id)?;
        let entry = first + self.rng.below(count as u32) as usize;
        let sample = self.sample(entry)?;
        log::debug!("sound {id}: volume {volume} of 127, side {pan}{}", if looped { ", over and over" } else { "" });
        let vid = self.sink.next_id();
        self.sink.send(Cmd::Play {
            id: vid,
            sample,
            gain: volume as f32 / 127.0,
            pan: pan as f32 / 127.0,
            looped,
        });
        Some(vid)
    }

    fn per_sound(&self, id: u16) -> i32 {
        self.per_sound.get(id as usize).copied().unwrap_or(100)
    }

    /// Non-positional effect (menus, buttons): `final(fx, perSound, 100)`.
    pub fn play(&mut self, id: u16) {
        let v = final_volume(self.settings.fx as i32, self.per_sound(id), 100);
        self.play_raw(id, v, 64, false);
    }

    /// Allies show something: a sound of our own.
    pub fn signal(&mut self, kind: wusel_sound::signal::Kind) {
        let gain = final_volume(self.settings.fx as i32, 100, 100) as f32 / 127.0 * 0.6;
        if gain <= 0.0 || !self.sink.active() {
            return;
        }
        let sample = Sample { rate: wusel_sound::signal::RATE, channels: 1, data: wusel_sound::signal::wave(kind) };
        let id = self.sink.next_id();
        self.sink.send(Cmd::Play { id, sample: Arc::new(sample), gain, pan: 0.5, looped: false });
    }

    /// GUI sound table entry 0..5.
    pub fn gui_sound(&mut self, index: usize) {
        if let Some(&id) = GUI_SOUNDS.get(index) {
            self.play(id);
        }
    }

    /// The generic button click (GUI table index 2).
    pub fn gui_click(&mut self) {
        self.gui_sound(2);
    }

    /// Positional volume (before the per-sound factor) and pan of a world
    /// pixel position.
    fn positional(&self, view: &View, world: [f32; 2]) -> (i32, i32) {
        let (sx, sy) = view.screen(world);
        if sx < 0 || sy < 0 {
            return (0, 127);
        }
        let (w, h) = (view.width.max(1) as i64, view.height.max(1) as i64);
        let dx = (w >> 1) - sx as i64;
        let dy = (h >> 1) - sy as i64;
        let max_d2 = ((w * w + h * h) >> 2).max(1);
        let v = 100 - (100 * (dx * dx + dy * dy)) / max_d2;
        let zoom_pct = (view.point_width() - 14.0) * 100.0 / 58.0;
        let v = ((zoom_pct + 20.0).trunc() as f64 * v as f64 * 0.01) as i32;
        let pan = (127 * sx as i64 / w) as i32;
        let fx = self.settings.fx as i32;
        (final_volume(fx, v, fx), pan)
    }

    /// Who looks like which people of The Settlers III, by the number of the player: they sound
    /// like them too.
    pub fn set_guises(&mut self, guises: Vec<Option<People>>) {
        if self.theirs.is_none() && self.sink.active() && guises.iter().any(Option::is_some) {
            self.theirs = Some(read_theirs());
        }
        self.guises = guises;
    }

    /// The sound of The Settlers III that a player's settler makes now, instead of the one of this
    /// game: number and part of the animation.
    fn their_sound(&self, owner: u8, stype: u16, anim: u16) -> Option<(f32, u16)> {
        let people = self.guises.get(owner as usize).copied().flatten()?;
        let found = sound_of(people, stype, anim)?;
        self.theirs.as_ref()?.get()?.contains_key(&found.1).then_some(found)
    }

    /// Play a sound of The Settlers III (a random variant).
    fn play_theirs(&mut self, number: u16, volume: i32, pan: i32) -> Option<u64> {
        let variants = self.theirs.as_ref().and_then(|t| t.get()?.get(&number)).cloned().unwrap_or_default();
        if volume <= 0 || variants.is_empty() || !self.sink.active() {
            return None;
        }
        let sample = variants[self.rng.below(variants.len() as u32) as usize].clone();
        let id = self.sink.next_id();
        self.sink.send(Cmd::Play { id, sample, gain: volume as f32 / 127.0, pan: pan as f32 / 127.0, looped: false });
        Some(id)
    }

    /// Play `id` at a world pixel position.
    pub fn play_at(&mut self, id: u16, view: &View, world: [f32; 2]) -> Option<u64> {
        let (v, pan) = self.positional(view, world);
        self.play_near(Noise::Ours(id), v, pan, false)
    }

    /// `v` and `pan` are [`Self::positional`]'s.
    fn play_near(&mut self, noise: Noise, v: i32, pan: i32, work: bool) -> Option<u64> {
        let own = if let Noise::Ours(id) = noise { self.per_sound(id) } else { 100 };
        let mut volume = final_volume(self.settings.fx as i32, own, v);
        if work {
            volume = volume * i32::from(self.settings.work.min(100)) / 100;
        }
        match noise {
            Noise::Ours(id) => self.play_raw(id, volume, pan, false),
            Noise::Theirs(number) => self.play_theirs(number, volume, pan),
        }
    }

    /// Everything that begins in this picture.
    fn play_all(&mut self, view: &View, all: Vec<Due>) {
        let mut near: Vec<_> = all.into_iter().map(|d| (self.positional(view, d.at), d)).filter(|d| d.0.0 > 0).collect();
        if self.few_equal {
            near.sort_by_key(|d| std::cmp::Reverse(d.0.0));
        }
        let mut begun: Vec<Noise> = Vec::new();
        for ((v, pan), d) in near {
            let playing = || self.at_work.iter().filter(|w| w.1 == d.noise).count();
            if self.few_equal && d.work && (begun.contains(&d.noise) || playing() >= EQUAL) {
                continue;
            }
            if let Some(id) = self.play_near(d.noise, v, pan, d.work).filter(|_| d.work) {
                self.at_work.push((id, d.noise));
                begun.push(d.noise);
            }
        }
    }

    /// Play `id` at map cell `p`.
    pub fn play_at_cell(&mut self, game: &Game, view: &View, id: u16, p: Pos) -> Option<u64> {
        let w = &game.world;
        if !w.inside(p) {
            return None;
        }
        let at = point_pos(p.x as u32, p.y as u32, w.height[w.idx(p)]);
        self.play_at(id, view, at)
    }

    // ---- music ----

    /// Fighting happened this tick (`SetWarAction`): fight music for the
    /// next 32 ticks. `false` ends it immediately.
    pub fn set_fight(&mut self, on: bool) {
        self.war = if on { 1 } else { 0 };
    }

    /// Main-menu music (MENU / STARTMENU).
    pub fn menu_music(&mut self) {
        self.music
            .play_background(&mut self.sink, None, Style::StartMenu);
    }

    /// Output rate of the open device (None while silent).
    pub fn device_rate(&self) -> Option<u32> {
        self.sink.rate()
    }

    /// Play a stream of stereo chunks at the device rate (a video's sound);
    /// returns its id for [`Audio::stop_stream`].
    pub fn play_stream(&mut self, rx: std::sync::mpsc::Receiver<Vec<f32>>) -> Option<u64> {
        if !self.sink.active() {
            return None;
        }
        let id = self.sink.next_id();
        self.sink.send(Cmd::Stream { id, rx, gain: 1.0 });
        Some(id)
    }

    pub fn stop_stream(&mut self, id: u64) {
        self.sink.send(Cmd::StreamGain {
            id,
            gain: 0.0,
            ms: 0,
            stop: true,
        });
    }

    /// Somebody reads this file aloud, without music, until it ends or [`Audio::hush`].
    pub fn speak(&mut self, file: &Path) {
        self.hush();
        let Some(rate) = self.device_rate().filter(|_| self.is_active() && self.settings.fx > 0) else { return };
        self.stop_music();
        let id = self.sink.next_id();
        let rx = music::spawn_decoder(file.to_path_buf(), 0.0, rate);
        self.sink.send(Cmd::Stream { id, rx, gain: self.settings.fx as f32 / 100.0 });
        self.speech = Some(id);
    }

    /// Nobody reads any more: the music of the menu goes on.
    pub fn hush(&mut self) {
        if let Some(id) = self.speech.take() {
            self.stop_stream(id);
            self.menu_music();
        }
    }

    pub fn is_speaking(&self) -> bool {
        self.speech.is_some()
    }

    pub fn stop_music(&mut self) {
        self.music.unload(&mut self.sink);
        self.music_started = false;
    }

    fn start_game_music(&mut self) {
        self.music_started = true;
        if self.settings.user_mp3 && self.music.play_user_folder(&mut self.sink) {
            return;
        }
        self.music
            .play_background(&mut self.sink, Some(self.tribe), Style::Settle);
    }

    // ---- per frame ----

    /// Once per frame where there is no game: the music goes on with its next piece, and the
    /// device is opened again if the system took it away.
    pub fn keep_up(&mut self) {
        if let Some(d) = &self.output {
            d.look_after();
        }
        let Some(rx) = &self.events else { return };
        let events: Vec<Event> = rx.try_iter().collect();
        for e in events {
            match e {
                Event::StreamEnded(id) if self.speech == Some(id) => self.hush(),
                Event::StreamEnded(id) => {
                    self.music.stream_ended(&mut self.sink, id, &mut self.rng)
                }
                Event::VoiceEnded(id) => {
                    self.at_work.retain(|w| w.0 != id);
                    for s in &mut self.ambient {
                        if s.voice == Some(id) {
                            *s = AmbientSlot::default();
                        }
                    }
                }
            }
        }
    }

    /// Called once per rendered frame with the interpolated game tick. Nobody
    /// hears what `fog` hides.
    pub fn update(&mut self, game: &Game, view: &View, tick_f: f32, fog: Option<&Fog>, moving: &Moving) {
        self.keep_up();
        if !self.music_started && !self.no_music && self.sink.active() {
            self.start_game_music();
        }
        let new_ticks = match self.last_tick {
            Some(t) if game.tick >= t => (game.tick - t).min(8),
            _ => 1,
        };
        self.last_tick = Some(game.tick);
        self.frame_gen = self.frame_gen.wrapping_add(1);
        if !self.sink.active() {
            return;
        }
        self.tree_falls(game, view, fog);
        if new_ticks > 0 {
            // (nobody does anything between two ticks)
            self.entities(game, view, tick_f, new_ticks, fog, moving);
            self.ambient(game, view);
            for _ in 0..new_ticks {
                self.music_style(game, view);
            }
        }
    }

    fn entities(&mut self, game: &Game, view: &View, tick_f: f32, new_ticks: u32, fog: Option<&Fog>, moving: &Moving) {
        let rules = game.rules();
        let w = &game.world;
        let hpos = |p: Pos| point_pos(p.x as u32, p.y as u32, w.height[w.idx(p)]);
        let frame_gen = self.frame_gen;
        let hidden = |p: Pos| fog.is_some_and(|f| !f.visible(p));
        let mut fighting = false;
        let mut due: Vec<Due> = Vec::new();
        for e in game.entities.iter() {
            if !e.alive {
                continue;
            }
            match &e.kind {
                Kind::Settler(s) => {
                    let animated =
                        s.anim > 0 && !matches!(s.activity, Activity::Idle | Activity::GoTo { .. });
                    if !animated {
                        continue;
                    }
                    let fights = self.fight_parts.get(s.anim as usize).copied().unwrap_or(false);
                    fighting |= fights;
                    let ended = if self.tracks.is_empty() { None } else { self.tracks.get(&e.uid) };
                    let ended = ended.filter(|t| t.anim != s.anim && t.start < s.anim_start).map(|t| (t.anim, t.last, s.anim_start - t.start));
                    if let Some((anim, last, ticks)) = ended
                        && self.their_sound(e.owner, s.stype, anim).is_none()
                        && let Some(js) = self.job_sounds.get(&anim).copied()
                        && let frames = rules.frames(e.tribe, anim as i32, s.dir as i32).max(1) as i64
                        && heard_at_the_end(last.max(i64::from(ticks) - frames), i64::from(ticks), frames, js.frame as i64)
                    {
                        let at = crate::scene::work::place(game, e, s, tick_f);
                        if view.on_screen(at, 64) && !hidden(e.pos) {
                            due.push(Due { noise: Noise::Ours(js.sound as u16), at, work: true });
                        }
                    }
                    let js = self.job_sounds.get(&s.anim).copied();
                    let their = self.their_sound(e.owner, s.stype, s.anim);
                    if js.is_none() && their.is_none() {
                        continue;
                    }
                    let at = crate::scene::work::place(game, e, s, tick_f);
                    if !view.on_screen(at, 64) || hidden(e.pos) {
                        continue;
                    }
                    let frames = rules.frames(e.tribe, s.anim as i32, s.dir as i32).max(1) as i64;
                    let abs = (tick_f - s.anim_start as f32).max(0.0).floor() as i64;
                    let t = self.tracks.entry(e.uid).or_insert(Track {
                        anim: s.anim,
                        start: s.anim_start,
                        last: abs,
                        seen: frame_gen,
                    });
                    if t.anim != s.anim || t.start != s.anim_start {
                        t.anim = s.anim;
                        t.start = s.anim_start;
                        t.last = -1;
                    }
                    let from = (t.last + 1).max(abs - frames + 1);
                    let hit = |frame: i64| (from..=abs).any(|k| k % frames == frame);
                    t.last = abs;
                    t.seen = frame_gen;
                    if let Some((after, number)) = their {
                        if hit((after * frames as f32) as i64) {
                            due.push(Due { noise: Noise::Theirs(number), at, work: !fights });
                        }
                    } else if let Some(js) = js
                        && hit(js.frame as i64)
                        && (js.random >= 100 || js.random >= self.rng.below(100) as i32)
                    {
                        due.push(Due { noise: Noise::Ours(js.sound as u16), at, work: !fights });
                    }
                }
                Kind::Building(b) if b.site.is_none() => {
                    let Some(info) = rules
                        .data
                        .buildings
                        .get(e.tribe as usize)
                        .and_then(|m| m.get(&(b.btype as i32)))
                    else {
                        continue;
                    };
                    let at = hpos(e.pos);
                    if info.patches.is_empty() || !view.on_screen(at, 128) || hidden(e.pos) {
                        continue;
                    }
                    let drawn = wusel_game::folk::plan(e.tribe, b.btype).0;
                    // (a match that runs fast has several ticks in a picture; a part is heard once)
                    let mut heard: Vec<i32> = Vec::new();
                    for tick in (0..new_ticks).map(|k| game.tick.saturating_sub(k)) {
                        for p in moving.parts(e, b, info, drawn, tick, &mut |job| self.patch_frame_count(drawn, job) as usize) {
                            if let Some((sound, often)) = p.sound
                                && !heard.contains(&p.slot)
                                && (often >= 100 || often >= self.rng.below(100) as i32)
                            {
                                heard.push(p.slot);
                                due.push(Due { noise: Noise::Ours(sound as u16), at, work: true });
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if fighting {
            self.war = 1;
        }
        self.tracks.retain(|_, t| t.seen == frame_gen);
        self.play_all(view, due);
    }

    fn patch_frame_count(&mut self, tribe: u8, job: i32) -> u32 {
        let gfx = &self.building_gfx;
        *self.patch_frames.entry((tribe, job)).or_insert_with(|| {
            let Some(Some((dil, gil_len))) = gfx.get(tribe as usize) else {
                return 1;
            };
            let Some(&v) = dil.offsets.get(job.max(0) as usize) else {
                return 1;
            };
            if v == 0 {
                return 1;
            }
            let slot = |o: u32| (o as usize).saturating_sub(20) / 4;
            let next = dil.offsets.iter().copied().filter(|&o| o > v).min();
            let end = next.map_or(*gil_len, slot);
            end.saturating_sub(slot(v)).max(1) as u32
        })
    }

    /// WORK_TREEFALL when a visible tree starts falling (stage 3 → 4).
    fn tree_falls(&mut self, game: &Game, view: &View, fog: Option<&Fog>) {
        let w = &game.world;
        if w.deco_version == self.deco_version {
            return;
        }
        self.deco_version = w.deco_version;
        let before = std::mem::replace(&mut self.trees, w.deco_stage.clone());
        if before.len() != w.deco_stage.len() {
            return;
        }
        let (y0, y1, x_of) = visible_cells(view, w);
        let seen = |p: Pos| {
            let (xa, xb) = x_of(p.y);
            (y0..y1).contains(&p.y) && (xa..xb).contains(&p.x) && fog.is_none_or(|f| f.visible(p))
        };
        // (only what has changed is looked at, not all of the land)
        let felled = before.differences(&w.deco_stage).filter(|&(i, before, now)| *before == 3 && *now == 4 && w.deco[i] != 0);
        let at = |p: Pos| point_pos(p.x as u32, p.y as u32, w.height[w.idx(p)]);
        let falls = felled.map(|(i, ..)| w.pos(i)).filter(|&p| seen(p)).map(|p| Due { noise: Noise::Ours(SOUND_WORK_TREEFALL), at: at(p), work: true });
        self.play_all(view, falls.collect());
    }

    /// Map cell under the screen centre (ignoring height).
    fn center_cell(view: &View, w: &World) -> Pos {
        let y = (view.center[1] / TILE_H).floor() as i32;
        let x = (view.center[0] / TILE_W + y as f32 * 0.5).floor() as i32;
        Pos::new(x.clamp(0, w.w - 1), y.clamp(0, w.h - 1))
    }

    /// Landscape flags of the 16×16 block containing `p`. The original's
    /// block flags were not studied (open question 1); they are derived
    /// from the ground types: sea 0x02, river 0x04, desert 0x08,
    /// mountain/snow 0x20 (wind, a guess), other land 0x01.
    fn block_flags(game: &Game, p: Pos) -> u8 {
        let w = &game.world;
        let (bx, by) = (p.x & !15, p.y & !15);
        let mut f = 0;
        for y in by..(by + 16).min(w.h) {
            for x in bx..(bx + 16).min(w.w) {
                f |= match w.ground[w.idx(Pos::new(x, y))] {
                    0x00..=0x08 => 0x02,
                    0x60..=0x63 => 0x04,
                    0x40 | 0x41 => 0x08,
                    0x20..=0x2F | 0x80 | 0x81 => 0x20,
                    _ => 0x01,
                };
            }
        }
        f
    }

    fn ambient(&mut self, game: &Game, view: &View) {
        let c = Self::center_cell(view, &game.world);
        let flags = Self::block_flags(game, c);
        let center = [view.center[0], view.center[1]];
        let (v, pan) = self.positional(view, center);
        let now = Instant::now();
        for (slot, &(flag, id)) in AMBIENT.iter().enumerate() {
            if id == 0 {
                continue;
            }
            let mut t = final_volume(self.settings.fx as i32, self.per_sound(id), v);
            if t < 5 {
                t = 0;
            }
            let gain = t as f32 / 127.0;
            let pan_f = pan as f32 / 127.0;
            let s = &mut self.ambient[slot];
            if flags & flag != 0 {
                match s.voice {
                    None => {
                        if t == 0 {
                            continue;
                        }
                        if let Some(vid) = self.play_raw(id, 1, pan, true) {
                            self.sink.send(Cmd::Voice {
                                id: vid,
                                gain,
                                pan: pan_f,
                                ms: 500,
                                stop: false,
                            });
                            self.ambient[slot] = AmbientSlot {
                                voice: Some(vid),
                                fading_in_until: Some(now + Duration::from_millis(500)),
                                fading_out: false,
                            };
                        }
                    }
                    Some(vid) => {
                        if s.fading_in_until.is_some_and(|u| now >= u) {
                            s.fading_in_until = None;
                        }
                        if s.fading_in_until.is_none() {
                            s.fading_out = false;
                            self.sink.send(Cmd::Voice {
                                id: vid,
                                gain,
                                pan: pan_f,
                                ms: 0,
                                stop: false,
                            });
                        }
                    }
                }
            } else if let Some(vid) = s.voice {
                if !s.fading_out {
                    s.fading_out = true;
                    s.fading_in_until = None;
                    self.sink.send(Cmd::Voice {
                        id: vid,
                        gain: 0.0,
                        pan: pan_f,
                        ms: 500,
                        stop: true,
                    });
                }
            }
        }
    }

    /// One logic tick of the original's soundtrack handling.
    fn music_style(&mut self, game: &Game, view: &View) {
        if self.music.user_mode() || !self.music_started {
            return;
        }
        let style = if self.war > 0 {
            self.war += 1;
            if self.war <= WAR_TICKS {
                Style::Fight
            } else {
                self.war = 0;
                Style::Settle
            }
        } else {
            let c = Self::center_cell(view, &game.world);
            if game.world.flag(c, wusel_game::world::flag::DARK) {
                Style::Dark
            } else {
                Style::Settle
            }
        };
        if style != self.music.style {
            self.music.change_style(&mut self.sink, style);
        }
    }
}

impl Audio {
    /// Silent from now on.
    pub fn close(&mut self) {
        // stop sending, then close the device: the mixer (and with it the
        // stream receivers) is dropped, so decoder threads end on their own
        self.sink.send(Cmd::StopStreams);
        self.sink.send(Cmd::StopAllFx);
        self.sink.tx = None;
        self.output = None;
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.close();
    }
}

fn music_gain(volume: u8) -> f32 {
    (volume as i32 * 100 / 100).clamp(0, 127) as f32 / 127.0
}

/// Rows and per-row column ranges of map cells that can be on screen.
fn visible_cells(view: &View, world: &World) -> (i32, i32, impl Fn(i32) -> (i32, i32)) {
    let (w, h) = (world.w, world.h);
    let [half_w, half_h] = view.reach();
    let (left, right) = (view.center[0] - half_w, view.center[0] + half_w);
    let y0 = (((view.center[1] - half_h) / TILE_H).floor() as i32 - 2).clamp(0, h);
    // heights lift cells up to ~300 px
    let y1 = (((view.center[1] + half_h + 320.0) / TILE_H).ceil() as i32 + 2).clamp(0, h);
    let x_of = move |y: i32| {
        let xa = (left / TILE_W + y as f32 * 0.5).floor() as i32 - 2;
        let xb = (right / TILE_W + y as f32 * 0.5).ceil() as i32 + 2;
        (xa.clamp(0, w), xb.clamp(0, w))
    };
    (y0, y1, x_of)
}

// ---- self test (`wusel-engine --audio-test`) ----

/// Decode every effect and every soundtrack MP3, then (if a device is
/// available) play a few effects and 5 s of music.
pub fn self_test(root: &Path) -> anyhow::Result<()> {
    let t0 = Instant::now();
    let bank = SoundBank::open(&music::resolve_ci(root, "Snd").unwrap_or(root.join("Snd")))?;
    let mut n = 0;
    let mut secs = 0.0;
    for i in 0..bank.len() {
        if let Some(p) = bank.decode(i)? {
            n += 1;
            secs += p.samples.len() as f64 / p.channels as f64 / p.rate as f64;
        }
    }
    println!(
        "effects: {n} decoded, {secs:.1} s total ({:.2} s)",
        t0.elapsed().as_secs_f64()
    );
    let mut audio = Audio::new(root, 0);
    let mut titles: Vec<PathBuf> = Vec::new();
    for race in ["ROMAN", "VIKING", "MAYA", "DARK", "TROJAN", "MENU"] {
        audio.music.lists = vec![Default::default(); 6];
        audio.music.load_race(race);
        for l in &audio.music.lists {
            for t in &l.titles {
                if !titles.contains(&t.path) {
                    titles.push(t.path.clone());
                }
            }
        }
    }
    let t1 = Instant::now();
    for p in &titles {
        let mut frames = 0usize;
        let rate = music::decode_file(p, 0.0, 0, |c| {
            frames += c.len() / 2;
            true
        })?;
        println!(
            "music: {} {:.1} s",
            p.file_name().unwrap_or_default().to_string_lossy(),
            frames as f64 / rate as f64
        );
    }
    println!(
        "music: {} titles decoded ({:.2} s)",
        titles.len(),
        t1.elapsed().as_secs_f64()
    );
    let mut audio = Audio::new(root, 0);
    audio.start();
    if !audio.is_active() {
        println!("no audio device: decoding checks passed, playback skipped");
        return Ok(());
    }
    let view = View {
        center: [0.0, 0.0],
        zoom: 1.0,
        width: 1000,
        height: 600,
        turned: 0.0,
    };
    println!("playing GUI click, axe (left), hammer (right), tree fall (centre)");
    audio.gui_click();
    std::thread::sleep(Duration::from_millis(400));
    audio.play_at(12, &view, [-400.0, 0.0]);
    std::thread::sleep(Duration::from_millis(600));
    audio.play_at(5, &view, [400.0, 0.0]);
    std::thread::sleep(Duration::from_millis(600));
    audio.play_at(SOUND_WORK_TREEFALL, &view, [0.0, 0.0]);
    std::thread::sleep(Duration::from_millis(2500));
    println!("music: Roman settle, crossfade to fight after 3 s");
    audio.music_started = true;
    audio
        .music
        .play_background(&mut audio.sink, Some(0), Style::Settle);
    std::thread::sleep(Duration::from_secs(3));
    audio.music.change_style(&mut audio.sink, Style::Fight);
    std::thread::sleep(Duration::from_secs(4));
    drop(audio);
    println!("audio test done");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_picture_of_a_work_is_heard() {
        // steel in the water: six pictures in five ticks, the sound on the last; seen up to the fifth, or not at all
        assert!(heard_at_the_end(4, 5, 6, 5) && heard_at_the_end(-1, 5, 6, 5));
        // the Trojans' takes 13 ticks for twice seven pictures: both were heard on the way
        assert!(!heard_at_the_end(12, 13, 7, 5));
        // a hammer of twelve pictures, 23 ticks, on the seventh
        assert!(!heard_at_the_end(22, 23, 12, 6) && heard_at_the_end(17, 23, 12, 6));
        // the first picture belongs to what comes next
        assert!(!heard_at_the_end(5, 6, 6, 0));
    }

    #[test]
    fn volume_formula() {
        assert_eq!(final_volume(100, 100, 100), 100);
        assert_eq!(final_volume(100, 4, 100), 4);
        assert_eq!(final_volume(200, 100, 100), 127);
        assert_eq!(final_volume(100, -5, 100), 0);
    }

    #[test]
    fn positional_falloff_and_pan() {
        let a = Audio::new(Path::new("/nonexistent"), 0);
        let view = View {
            center: [0.0, 0.0],
            zoom: 1.0,
            width: 800,
            height: 600,
            turned: 0.0,
        };
        // in the middle: as loud as in the original at its usual zoom, and neither left nor right
        assert_eq!(a.positional(&view, [0.0, 0.0]), (37, 63));
        // half way to the right edge: quieter, panned right
        let (v, pan) = a.positional(&view, [200.0, 0.0]);
        assert!(v < 37 && v > 18 && pan > 90, "{v} {pan}");
        // off-screen to the left
        assert_eq!(a.positional(&view, [-500.0, 0.0]).0, 0);
        // whoever looks east has the south on the right, and the west behind
        let east = View { turned: std::f32::consts::FRAC_PI_2, ..view };
        assert!(a.positional(&east, [0.0, 100.0]).1 > 85 && a.positional(&east, [0.0, -100.0]).1 < 40);
        assert_eq!(a.positional(&east, [200.0, 0.0]).1, 63);
        assert!(east.screen([200.0, 0.0]).1 < 300 && east.reach()[1] < view.reach()[1] && east.reach()[0] > view.reach()[0]);
        // from farthest away to nearest
        let at = |zoom: f32| a.positional(&View { zoom, ..view }, [0.0, 0.0]).0;
        assert_eq!([0.25, 0.584, 2.0, 3.0, 5.0].map(at), [20, 20, 78, 120, 120]);
    }

    /// An `Audio` whose voices are mixed here instead of by a device: 1000 frames are a second.
    fn heard_here(root: &Path) -> (Audio, Mixer) {
        let mut a = Audio::new(root, 0);
        let ((tx, rx), (events, told)) = (channel(), channel());
        (a.sink.tx, a.sink.rate, a.events) = (Some(tx), Some(1000), Some(told));
        (a, Mixer::new(1000, rx, events))
    }

    /// Ten houses of a kind beside each other, and fighters.
    #[test]
    fn many_equal_sounds_of_work() {
        const { assert!(EQUAL == 3) };
        let view = View { center: [0.0, 0.0], zoom: 1.0, width: 800, height: 600, turned: 0.0 };
        let (mut a, mut mixer) = heard_here(Path::new("/nonexistent"));
        let sample = Arc::new(Sample { rate: 1000, channels: 1, data: vec![0.01; 1000] });
        let theirs = Theirs::default();
        _ = theirs.set([(7, vec![sample.clone()]), (8, vec![sample])].into());
        a.theirs = Some(theirs);
        let houses = |noise: u16, work: bool| (0..10).map(|i| Due { noise: Noise::Theirs(noise), at: [i as f32, 0.0], work }).collect::<Vec<_>>();
        // one sound in the middle, in hundredths of what 127 is
        let one = 37.0 / 127.0 * 0.01;
        let mut loud = || (mixer.mix(100)[100] / one).round();
        // the original plays them all
        a.play_all(&view, houses(7, true));
        assert!(loud() > 9.0);
        a.sink.send(Cmd::StopAllFx);
        loud();
        a.keep_up();
        // one of those that begin together, and no more than three
        a.few_equal = true;
        for playing in [1.0, 2.0, 3.0, 3.0, 3.0] {
            a.play_all(&view, houses(7, true));
            assert_eq!(loud(), playing);
        }
        // others are heard beside them, and all of a fight
        a.play_all(&view, houses(8, true));
        assert_eq!(loud(), 4.0);
        a.play_all(&view, houses(7, false));
        assert!(loud() > 13.0);
        // when they have ended there is room for new ones
        for _ in 0..10 {
            loud();
        }
        a.keep_up();
        assert!(a.at_work.is_empty());
        a.settings.work = 50;
        a.play_all(&view, houses(7, true));
        assert!((loud() - 0.5).abs() <= 0.5);
        assert_eq!(a.at_work.len(), 1);
        a.settings.work = 0;
        a.play_all(&view, houses(8, true));
        assert_eq!(a.at_work.len(), 1, "silent");
    }

    /// A woodcutter and a sawmill near the Roman start: builders, diggers and
    /// the woodcutter must trigger their job sounds on screen.
    #[test]
    fn job_sounds_fire_in_a_game() {
        use wusel_game::game::Command;
        let Some(root) = wusel_formats::install::find() else {
            eprintln!("game data not found; skipping");
            return;
        };
        let map = wusel_formats::map::MapFile::open(&root.join("Map/Campaign/roman01.map")).unwrap();
        let rules = Arc::new(wusel_game::rules::Rules::load(&root, false).unwrap());
        let mut game = Game::from_map(&map, rules.clone()).unwrap();
        let start = game.players[0].start;
        for name in ["BUILDING_WOODCUTTERHUT", "BUILDING_SAWMILL"] {
            let btype = rules.names().g(name) as u16;
            let at = wusel_game::grid::Spiral::get()
                .up_to(30)
                .iter()
                .map(|e| start.offset(e.dx as i32, e.dy as i32))
                .find(|&p| game.check_build(1, btype, p).is_some())
                .unwrap();
            game.apply(
                1,
                &Command::Build {
                    player: 1,
                    btype,
                    at,
                },
            );
        }
        let mut a = Audio::new(&root, 0);
        let (tx, rx) = channel();
        a.sink.tx = Some(tx);
        a.sink.rate = Some(48000);
        let h = game.world.height[game.world.idx(start)];
        let view = View {
            center: point_pos(start.x as u32, start.y as u32, h),
            zoom: 1.0,
            width: 1600,
            height: 900,
            turned: 0.0,
        };
        let mut sounds: HashMap<u16, usize> = HashMap::new();
        let mut moving = Moving::of(&game);
        for t in 0..3000 {
            game.step(&[]);
            moving.on_tick(&game);
            for sub in 0..2 {
                a.update(&game, &view, game.tick as f32 + sub as f32 * 0.5, None, &moving);
            }
            for c in rx.try_iter() {
                if let Cmd::Play { sample, .. } = c {
                    // map the sample back to its sound id via the cache
                    let entry = a
                        .cache
                        .iter()
                        .find(|(_, s)| s.as_ref().is_some_and(|s| Arc::ptr_eq(s, &sample)))
                        .map(|(e, _)| *e)
                        .unwrap();
                    let id = SOUND_IDS
                        .iter()
                        .find(|e| (e.2 as usize..(e.2 + e.3) as usize).contains(&entry))
                        .unwrap()
                        .0;
                    *sounds.entry(id).or_default() += 1;
                }
            }
            if t % 500 == 0 {
                eprintln!("tick {t}: {sounds:?}");
            }
        }
        eprintln!("{sounds:?}");
        assert!(sounds.get(&4).is_some_and(|&n| n > 3), "BUILD_DIG");
        assert!(sounds.get(&5).is_some_and(|&n| n > 3), "BUILD_HAMMER");
    }

    #[test]
    fn effects_and_music_decode() {
        let Some(root) = wusel_formats::install::find() else {
            eprintln!("game data not found; skipping");
            return;
        };
        let mut a = Audio::new(&root, 0);
        let mut n = 0;
        for i in 0..301 {
            if a.sample(i).is_some() {
                n += 1;
            }
        }
        assert_eq!(n, 299);
        assert!(!a.job_sounds.is_empty());
        assert_eq!(a.per_sound(1), 4); // SOUND_AMB_BIRD
        a.music.load_race("ROMAN");
        let settle = &a.music.lists[Style::Settle as usize].titles;
        assert_eq!(settle.len(), 4);
        assert_eq!(settle[0].fade_ms, 2500);
        // decode the first 3 s of one title, resampled to 48 kHz
        let mut frames = 0;
        music::decode_file(&settle[0].path, 0.0, 48000, |c| {
            frames += c.len() / 2;
            frames < 48000 * 3
        })
        .unwrap();
        assert!(frames >= 48000 * 3);
    }
}
