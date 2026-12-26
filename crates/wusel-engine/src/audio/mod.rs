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
    /// Play `Snd/User/*.mp3` instead of the soundtrack.
    pub user_mp3: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            master: 100,
            fx: 100,
            music: 100,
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
}

impl View {
    pub fn new(cam: &crate::camera::Camera, width: u32, height: u32) -> Self {
        Self {
            center: cam.center,
            zoom: cam.zoom,
            width,
            height,
        }
    }

    /// Screen pixel of a world pixel position.
    fn screen(&self, w: [f32; 2]) -> (i32, i32) {
        (
            ((w[0] - self.center[0]) * self.zoom + self.width as f32 / 2.0).floor() as i32,
            ((w[1] - self.center[1]) * self.zoom + self.height as f32 / 2.0).floor() as i32,
        )
    }

    fn on_screen(&self, w: [f32; 2], margin: i32) -> bool {
        let (x, y) = self.screen(w);
        x >= -margin
            && y >= -margin
            && x < self.width as i32 + margin
            && y < self.height as i32 + margin
    }

    /// The original's zoom as 16.16 fixed point in 14..72. Assumption: our
    /// zoom 1.0 corresponds to a zoom factor of 1.0 (raw 60.4); the factor
    /// then runs from 0.2 (zoom ≤ 0.23) to 1.2 (≥ 1.19).
    fn zoom_raw(&self) -> f32 {
        (self.zoom * 60.4).clamp(14.0, 72.0)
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
/// Ticks of fight music after the last fighting animation.
const WAR_TICKS: u32 = 32;

#[derive(Default, Clone, Copy)]
struct AmbientSlot {
    voice: Option<u64>,
    fading_in_until: Option<Instant>,
    fading_out: bool,
}

/// Per-settler job sound progress.
struct Track {
    anim: u16,
    start: u32,
    /// Last absolute animation step examined.
    last: i64,
    seen: u32,
}

/// Client-side state of a building patch animation that has a sound.
struct PatchAnim {
    frame: u32,
    running: bool,
    wait: i32,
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
    patches: HashMap<(u32, i32), PatchAnim>,
    /// [tribe] building gfx (.dil, .gil length) for patch frame counts.
    building_gfx: Vec<Option<(Index, usize)>>,
    /// By player: which people of The Settlers III he looks like ([`crate::guise`]).
    guises: Vec<Option<People>>,
    theirs: Option<Theirs>,
    patch_frames: HashMap<(u8, i32), u32>,
    trees: Vec<u8>,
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
            patches: HashMap::new(),
            building_gfx,
            guises: Vec::new(),
            theirs: None,
            patch_frames: HashMap::new(),
            trees: Vec::new(),
            deco_version: u64::MAX,
            ambient: [AmbientSlot::default(); 6],
            war: 0,
            last_tick: None,
            frame_gen: 0,
            music_started: false,
            speech: None,
            no_music: false,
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
        let zoom_pct = (view.zoom_raw() - 14.0) * 100.0 / 58.0;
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

    /// Play a sound of The Settlers III (a random variant) at a world pixel position.
    fn play_theirs_at(&mut self, number: u16, view: &View, world: [f32; 2]) {
        let (v, pan) = self.positional(view, world);
        let volume = final_volume(self.settings.fx as i32, 100, v);
        let variants = self.theirs.as_ref().and_then(|t| t.get()?.get(&number)).cloned().unwrap_or_default();
        if v <= 0 || volume <= 0 || variants.is_empty() || !self.sink.active() {
            return;
        }
        let sample = variants[self.rng.below(variants.len() as u32) as usize].clone();
        let id = self.sink.next_id();
        self.sink.send(Cmd::Play { id, sample, gain: volume as f32 / 127.0, pan: pan as f32 / 127.0, looped: false });
    }

    /// Play `id` at a world pixel position.
    pub fn play_at(&mut self, id: u16, view: &View, world: [f32; 2]) -> Option<u64> {
        let (v, pan) = self.positional(view, world);
        if v <= 0 {
            return None;
        }
        let vol = final_volume(self.settings.fx as i32, self.per_sound(id), v);
        self.play_raw(id, vol, pan, false)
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
    pub fn update(&mut self, game: &Game, view: &View, tick_f: f32, fog: Option<&Fog>) {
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
        self.entities(game, view, tick_f, new_ticks, fog);
        self.tree_falls(game, view, fog);
        if new_ticks > 0 {
            self.ambient(game, view);
            for _ in 0..new_ticks {
                self.music_style(game, view);
            }
        }
    }

    fn entities(&mut self, game: &Game, view: &View, tick_f: f32, new_ticks: u32, fog: Option<&Fog>) {
        let rules = game.rules();
        let w = &game.world;
        let hpos = |p: Pos| point_pos(p.x as u32, p.y as u32, w.height[w.idx(p)]);
        let frame_gen = self.frame_gen;
        let hidden = |p: Pos| fog.is_some_and(|f| !f.visible(p));
        let mut fighting = false;
        let mut plays: Vec<(u16, [f32; 2])> = Vec::new();
        let mut theirs: Vec<(u16, [f32; 2])> = Vec::new();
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
                    if self
                        .fight_parts
                        .get(s.anim as usize)
                        .copied()
                        .unwrap_or(false)
                    {
                        fighting = true;
                    }
                    let js = self.job_sounds.get(&s.anim).copied();
                    let their = self.their_sound(e.owner, s.stype, s.anim);
                    if js.is_none() && their.is_none() {
                        continue;
                    }
                    let at = hpos(s.vpos.unwrap_or(e.pos));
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
                            theirs.push((number, at));
                        }
                    } else if let Some(js) = js
                        && hit(js.frame as i64)
                        && (js.random >= 100 || js.random >= self.rng.below(100) as i32)
                    {
                        plays.push((js.sound as u16, at));
                    }
                }
                Kind::Building(b) if b.site.is_none() && new_ticks > 0 => {
                    let Some(info) = rules
                        .data
                        .buildings
                        .get(e.tribe as usize)
                        .and_then(|m| m.get(&(b.btype as i32)))
                    else {
                        continue;
                    };
                    if info.patches.iter().all(|p| p.sound <= 0) {
                        continue;
                    }
                    if info.inhabitant > 0 && b.worker == 0 {
                        continue;
                    }
                    let at = hpos(e.pos);
                    if !view.on_screen(at, 128) || hidden(e.pos) {
                        continue;
                    }
                    for p in info.patches.iter().filter(|p| p.sound > 0 && p.kind <= 1) {
                        let drawn = wusel_game::folk::plan(e.tribe, b.btype).0;
                        let frames = self.patch_frame_count(drawn, p.job);
                        for k in 0..new_ticks {
                            // Roman and Viking patches advance every 3rd update
                            let tick = game.tick.wrapping_sub(k);
                            if drawn <= 1 && tick % 3 != 0 {
                                continue;
                            }
                            if let Some(frame) = self.advance_patch(e.uid, p, frames, frame_gen) {
                                let chance = if p.sound_random <= 0 {
                                    100
                                } else {
                                    p.sound_random
                                };
                                if frame as i32 == p.sound_frame
                                    && (chance >= 100 || chance >= self.rng.below(100) as i32)
                                {
                                    plays.push((p.sound as u16, at));
                                }
                            }
                        }
                        if let Some(st) = self.patches.get_mut(&(e.uid, p.slot)) {
                            st.seen = frame_gen;
                        }
                    }
                }
                _ => {}
            }
        }
        if fighting && new_ticks > 0 {
            self.war = 1;
        }
        self.tracks.retain(|_, t| t.seen == frame_gen);
        if new_ticks > 0 {
            self.patches.retain(|_, p| p.seen == frame_gen);
        }
        for (id, at) in plays {
            self.play_at(id, view, at);
        }
        for (number, at) in theirs {
            self.play_theirs_at(number, view, at);
        }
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

    /// One update of a PERMANENT/TIMED patch; returns the new frame if the
    /// animation is showing.
    fn advance_patch(
        &mut self,
        uid: u32,
        p: &wusel_formats::gamedata::Patch,
        frames: u32,
        frame_gen: u32,
    ) -> Option<u32> {
        let pause = |rng: &mut Rng| {
            if p.ticks > 0 {
                p.ticks + rng.below(((p.ticks + 1) / 2) as u32) as i32
            } else {
                // not specified for ticks ≤ 0; pick a short random pause
                20 + rng.below(10) as i32
            }
        };
        let rng = &mut self.rng;
        let st = self
            .patches
            .entry((uid, p.slot))
            .or_insert_with(|| PatchAnim {
                frame: 0,
                running: p.kind == 0,
                wait: if p.kind == 0 { 0 } else { pause(rng) },
                seen: frame_gen,
            });
        if p.kind == 0 {
            st.frame = (st.frame + 1) % frames;
            return Some(st.frame);
        }
        if !st.running {
            st.wait -= 1;
            if st.wait <= 0 {
                st.running = true;
                st.frame = 0;
                return Some(0);
            }
            return None;
        }
        st.frame += 1;
        if st.frame >= frames {
            st.running = false;
            st.wait = pause(rng);
            return None;
        }
        Some(st.frame)
    }

    /// WORK_TREEFALL when a visible tree starts falling (stage 3 → 4).
    fn tree_falls(&mut self, game: &Game, view: &View, fog: Option<&Fog>) {
        let w = &game.world;
        if w.deco_version == self.deco_version {
            return;
        }
        self.deco_version = w.deco_version;
        if self.trees.len() != w.deco_stage.len() {
            self.trees = w.deco_stage.to_vec();
            return;
        }
        let (y0, y1, x_of) = visible_cells(view, w);
        let mut falls = Vec::new();
        for y in y0..y1 {
            let (xa, xb) = x_of(y);
            for x in xa..xb {
                let p = Pos::new(x, y);
                let i = w.idx(p);
                if self.trees[i] == 3 && w.deco_stage[i] == 4 && w.deco[i] != 0 && fog.is_none_or(|f| f.visible(p)) {
                    falls.push(p);
                }
            }
        }
        self.trees = w.deco_stage.to_vec();
        for p in falls {
            self.play_at_cell(game, view, SOUND_WORK_TREEFALL, p);
        }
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

impl Drop for Audio {
    fn drop(&mut self) {
        // stop sending, then close the device: the mixer (and with it the
        // stream receivers) is dropped, so decoder threads end on their own
        self.sink.send(Cmd::StopStreams);
        self.sink.send(Cmd::StopAllFx);
        self.sink.tx = None;
        self.output = None;
    }
}

fn music_gain(volume: u8) -> f32 {
    (volume as i32 * 100 / 100).clamp(0, 127) as f32 / 127.0
}

/// Rows and per-row column ranges of map cells that can be on screen.
fn visible_cells(view: &View, world: &World) -> (i32, i32, impl Fn(i32) -> (i32, i32)) {
    let (w, h) = (world.w, world.h);
    let half_w = view.width as f32 / 2.0 / view.zoom.max(0.01);
    let half_h = view.height as f32 / 2.0 / view.zoom.max(0.01);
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
        };
        // centre: full volume (zoom factor 1.0), centred pan
        assert_eq!(a.positional(&view, [0.0, 0.0]), (100, 63));
        // half way to the right edge: quieter, panned right
        let (v, pan) = a.positional(&view, [200.0, 0.0]);
        assert!(v < 100 && v > 50 && pan > 90, "{v} {pan}");
        // off-screen to the left
        assert_eq!(a.positional(&view, [-500.0, 0.0]).0, 0);
        // zoomed out: quieter
        let far = View { zoom: 0.25, ..view };
        assert!(a.positional(&far, [0.0, 0.0]).0 < 30);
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
        };
        let mut sounds: HashMap<u16, usize> = HashMap::new();
        for t in 0..3000 {
            game.step(&[]);
            for sub in 0..2 {
                a.update(&game, &view, game.tick as f32 + sub as f32 * 0.5, None);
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
