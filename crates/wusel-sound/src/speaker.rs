// SPDX-License-Identifier: GPL-3.0-or-later

//! What a program that shows matches needs: say every frame who does what where, and what
//! is seen of it; the [`Speaker`] decides what is heard.

use crate::bank::Bank;
use crate::desk::Desk;
use crate::ear::{Hearing, View};
use crate::mixer::{Cmd, Event, Group};
use crate::music::{self, Instruments, Jukebox, People, Playlist, Source};
use crate::{Game, Notice, Result, Rng, Sound, s1, s2, s3};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// So many equal sounds of a world at a time,
const EQUAL: usize = 3;
/// and of the landscape of Settlers III, whose quiet waves overlap.
const EQUAL_NATURE: usize = 6;
/// Voices follow the views within this time.
const FOLLOW_MS: u32 = 60;
/// Loudness of a full sound; leaves room for others and for the music.
const LOUD: f32 = 0.6;
/// The group of the interface's sounds. Worlds use their own number.
pub const INTERFACE: Group = Group::MAX;
/// How loud the signals of allies are among the sounds of the games.
pub(crate) const SIGNAL: f32 = 0.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// 0 to 100.
    pub master: u8,
    pub effects: u8,
    pub music: u8,
    /// How loud work is among the effects, 0 to 100.
    pub work: u8,
    /// Birds, waves and so on.
    pub ambience: bool,
    /// Settlers I and II: sounds come from where they are on the screen. The original was
    /// mono.
    pub stereo: bool,
    /// Music of Settlers II.
    pub source: Source,
    pub instruments: Instruments,
}

impl Default for Settings {
    /// As in the originals.
    fn default() -> Self {
        Self {
            master: 100,
            effects: 80,
            music: 60,
            work: 100,
            ambience: true,
            stereo: false,
            source: Source::Auto,
            instruments: Instruments::Auto,
        }
    }
}

/// A match (or anything else with places) to be heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct World {
    /// Whose way of hearing and whose landscape; for [`Game::S1`], also whose sounds make
    /// the actions of [`What::S2`].
    pub sounds: Game,
    /// Size in land pixels if the world goes on at its edges, else 0.
    pub size: [f32; 2],
    /// 0 to 1. A world behind a menu may be quieter, or 0.
    pub volume: f32,
    /// Nothing moves: no birds and waves.
    pub paused: bool,
}

/// Somebody or something that may be heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heard {
    pub world: u32,
    /// Stays the same while it is the same settler or building.
    pub who: u64,
    /// In land pixels.
    pub at: [f32; 2],
    pub what: What,
    /// How far the action is, 0 to 1. Does not matter for what goes on and on.
    pub progress: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum What {
    S2(s2::Doing),
    S3(s3::Doing),
    /// Say this only once.
    S3Event(s3::Event),
    /// A sound of Settlers IV by its number, after this many thousandths of the action.
    S4 { after: u16, number: u16 },
}

impl What {
    /// Somebody at work, or a house: neither fights nor magic.
    fn is_work(self) -> bool {
        match self {
            Self::S2(d) => d.is_work(),
            Self::S3(d) => d.is_work(),
            Self::S3Event(e) => e == s3::Event::Slaughter,
            // swords, bows, the dying, magic fire and machines of war
            Self::S4 { number, .. } => !matches!(number, 18 | 19 | 41 | 49 | 102 | 103),
        }
    }
}

/// What is remembered of a [`Heard`] from one frame to the next.
struct Figure {
    what: What,
    /// The last step, or thousandth of the action, that was looked at.
    step: u32,
    /// When something that goes on and on is heard again.
    next: f64,
    frame: u64,
}

struct Place {
    world: World,
    /// By number, and whether it goes on and on.
    figures: HashMap<(u64, bool), Figure>,
    /// When the last bird was heard, and the pause after it in milliseconds.
    bird: (f64, u32),
    sea: Option<(u64, f32)>,
    /// Until when the landscape of Settlers III was listened to.
    listened: f64,
}

struct Voice {
    id: u64,
    world: u32,
    game: Game,
    number: u16,
    who: u64,
    at: [f32; 2],
    /// Without the distance.
    volume: f32,
    gain: f32,
    pan: f32,
}

enum Shelf {
    Closed(PathBuf),
    Loading(PathBuf, Receiver<Result<Bank>>),
    Open(PathBuf, Bank),
}

/// Something that could begin now.
struct Candidate {
    world: u32,
    who: u64,
    at: [f32; 2],
    game: Game,
    sound: Sound,
    gain: f32,
    pan: f32,
    most: usize,
}

/// The music that was asked for: what else than this makes it begin again.
type Tune = (Game, Option<People>, Source, Instruments);

pub struct Speaker {
    desk: Desk,
    rng: Rng,
    settings: Settings,
    muted: bool,
    shelves: BTreeMap<Game, Shelf>,
    /// Where the music is, if not beside the sounds.
    records: BTreeMap<Game, PathBuf>,
    places: BTreeMap<u32, Place>,
    voices: Vec<Voice>,
    jukebox: Jukebox,
    tune: Option<Tune>,
    frame: u64,
    clicked: Option<(u16, f64)>,
    others: Vec<Event>,
}

impl Speaker {
    /// With the default output device; without one everything works, but silently.
    pub fn new(settings: Settings) -> Self {
        let desk = Desk::open().unwrap_or_else(|e| {
            log::warn!("no sound: {e}");
            Desk::silent()
        });
        Self::with(desk, Rng::from_time(), settings)
    }

    /// For tests and films: sound comes only from [`Speaker::render`], and the same calls
    /// give the same sound (apart from how quickly files are loaded).
    pub fn without_device(rate: u32, seed: u64, settings: Settings) -> Self {
        Self::with(Desk::without_device(rate), Rng::new(seed), settings)
    }

    fn with(desk: Desk, rng: Rng, settings: Settings) -> Self {
        let mut s = Self {
            desk,
            rng,
            settings,
            muted: false,
            shelves: BTreeMap::new(),
            records: BTreeMap::new(),
            places: BTreeMap::new(),
            voices: Vec::new(),
            jukebox: Jukebox::default(),
            tune: None,
            frame: 0,
            clicked: None,
            others: Vec::new(),
        };
        s.levels();
        s
    }

    /// The next stereo frames of a speaker without a device.
    pub fn render(&mut self, frames: usize) -> &[f32] {
        self.desk.render(frames)
    }

    /// Says where a game is. Its sounds are read when they are needed first.
    pub fn open(&mut self, game: Game, folder: &Path) {
        let known = match self.shelves.get(&game) {
            Some(Shelf::Closed(f) | Shelf::Loading(f, _) | Shelf::Open(f, _)) => f == folder,
            None => false,
        };
        if !known {
            self.shelves.insert(game, Shelf::Closed(folder.to_owned()));
        }
    }

    /// The music of a game is taken from another copy of it.
    pub fn music_from(&mut self, game: Game, folder: &Path) {
        self.records.insert(game, folder.to_owned());
    }

    /// Reads the sounds of a game now, on another thread: before the first click that is to
    /// be heard. [`Speaker::world`] does it, too.
    pub fn load(&mut self, game: Game) {
        let Some(Shelf::Closed(folder)) = self.shelves.get(&game) else { return };
        let folder = folder.clone();
        let (tx, rx) = channel();
        let from = folder.clone();
        let read = move || {
            let _ = tx.send(Bank::open(game, &from));
        };
        if let Err(e) = std::thread::Builder::new().name("sounds".into()).spawn(read) {
            log::warn!("sounds: {e}");
        }
        self.shelves.insert(game, Shelf::Loading(folder, rx));
    }

    /// Waits until everything asked for is loaded.
    pub fn finish_loading(&mut self) {
        for shelf in self.shelves.values_mut() {
            if let Shelf::Loading(folder, rx) = shelf {
                let bank = rx.recv().unwrap_or_else(|_| Ok(Bank::default()));
                *shelf = Shelf::Open(std::mem::take(folder), or_empty(bank));
            }
        }
    }

    fn collect(&mut self) {
        for shelf in self.shelves.values_mut() {
            if let Shelf::Loading(folder, rx) = shelf {
                let bank = match rx.try_recv() {
                    Ok(bank) => or_empty(bank),
                    Err(TryRecvError::Disconnected) => Bank::default(),
                    Err(TryRecvError::Empty) => continue,
                };
                *shelf = Shelf::Open(std::mem::take(folder), bank);
            }
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings
    }

    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
        self.levels();
        if let Some((game, people, ..)) = self.tune {
            self.music(game, people);
        }
    }

    /// Silences everything, for example while the window is in the background.
    pub fn mute(&mut self, muted: bool) {
        self.muted = muted;
        self.levels();
    }

    fn levels(&mut self) {
        let part = |v: u8| v.min(100) as f32 / 100.0;
        let master = if self.muted { 0.0 } else { part(self.settings.master) };
        self.desk.send(Cmd::Master(master));
        let effects = LOUD * part(self.settings.effects);
        self.desk.send(Cmd::Group { group: INTERFACE, gain: effects, ms: 0 });
        for (&group, p) in &self.places {
            let gain = effects * p.world.volume.clamp(0.0, 1.0);
            self.desk.send(Cmd::Group { group, gain, ms: 100 });
        }
        // Settlers IV counts to 127 and so leaves some room
        self.jukebox.set_gain(&mut self.desk, part(self.settings.music) * 100.0 / 127.0);
    }

    /// Adds or changes a world. The number is the caller's; anything but [`INTERFACE`].
    pub fn world(&mut self, number: u32, world: World) {
        let now = self.desk.now();
        let old = self.places.get(&number).map(|p| p.world);
        if old == Some(world) {
            return;
        }
        let new =
            Place { world, figures: HashMap::new(), bird: (now, 1000), sea: None, listened: now };
        self.places.entry(number).or_insert(new).world = world;
        self.load(world.sounds);
        if old.is_none_or(|o| o.volume != world.volume) {
            self.levels();
        }
    }

    pub fn close_world(&mut self, number: u32) {
        if self.places.remove(&number).is_some() {
            self.desk.send(Cmd::StopVoices(Some(number)));
            self.voices.retain(|v| v.world != number);
        }
    }

    /// Something of the interface, in the style of a game. `pan`: 0 left, 0.5 middle, 1
    /// right, for several people at one screen.
    pub fn notice(&mut self, game: Game, notice: Notice, pan: f32) {
        self.load(game);
        self.collect();
        let sound = match game {
            Game::S1 => s2::notice(notice).and_then(|s| s1::translate(s, &mut self.rng)),
            Game::S2 => s2::notice(notice),
            Game::S3 => s3::notice(notice, &mut self.rng),
            Game::S4 => None,
        };
        let now = self.desk.now();
        let Some(s) = sound else { return };
        // several people at once: one sound is enough
        if self.clicked.is_some_and(|(n, at)| n == s.number && now - at < 0.03) {
            return;
        }
        if let Some(Shelf::Open(_, bank)) = self.shelves.get(&game)
            && let Some(sample) = bank.sample(s.number, &mut self.rng)
        {
            self.clicked = Some((s.number, now));
            self.desk.play(INTERFACE, sample.clone(), s.volume[1], pan, false);
        }
    }

    /// Allies show something: a sound of our own.
    pub fn signal(&mut self, kind: crate::signal::Kind) {
        self.desk.play(INTERFACE, crate::signal::sample(kind), SIGNAL, 0.5, false);
    }

    /// A sound of a game by its number, once. For games that know themselves
    /// what is heard; `gain` from 0 to 1, `pan` as in [`Speaker::notice`].
    pub fn sound(&mut self, game: Game, number: u16, gain: f32, pan: f32) {
        self.load(game);
        self.collect();
        if let Some(Shelf::Open(_, bank)) = self.shelves.get(&game)
            && let Some(sample) = bank.sample(number, &mut self.rng)
        {
            let pan = if self.settings.stereo { pan.clamp(0.0, 1.0) } else { 0.5 };
            self.desk.play(INTERFACE, sample.clone(), gain.clamp(0.0, 1.0), pan, false);
        }
    }

    /// The sound of Settlers I that stands for one of Settlers II, if there is one: its
    /// matches are heard with the ears of the second game.
    pub fn sound_of_first(&mut self, number: u16, gain: f32, pan: f32) {
        if let Some(s) = s1::translate(Sound::full(number), &mut self.rng) {
            self.sound(Game::S1, s.number, gain, pan);
        }
    }

    /// The music of a game from one of its pieces on, for a jukebox. (Numbers as
    /// in [`music::pieces`].)
    pub fn play_piece(&mut self, game: Game, number: usize) {
        self.music(game, None);
        self.jukebox.jump(&mut self.desk, number, 300);
    }

    /// The number of the piece that is playing.
    pub fn piece(&self) -> Option<usize> {
        let (list, _) = self.jukebox.playing()?;
        Some(self.jukebox.lists()[list].current)
    }

    /// Plays the music of a game: in the menu, or of a people in a match (that matters only
    /// for Settlers III). Goes on if it is playing already.
    pub fn music(&mut self, game: Game, people: Option<People>) {
        let people = people.filter(|_| game == Game::S3);
        let tune = (game, people, self.settings.source, self.settings.instruments);
        if self.tune == Some(tune) {
            return;
        }
        let Some(Shelf::Closed(f) | Shelf::Loading(f, _) | Shelf::Open(f, _)) =
            self.shelves.get(&game)
        else {
            return;
        };
        let from = self.records.get(&game).unwrap_or(f);
        let pieces = music::pieces(game, from, people, tune.2, tune.3);
        let mut list = Playlist::new(pieces, 1500);
        if game == Game::S3 {
            list = list.shuffled(&mut self.rng);
        }
        self.jukebox.switch(&mut self.desk, vec![list], 1500);
        self.tune = Some(tune);
    }

    pub fn stop_music(&mut self, fade_ms: u32) {
        self.jukebox.stop(&mut self.desk, fade_ms);
        self.tune = None;
    }

    /// Name of the piece that is playing.
    pub fn title(&self) -> Option<String> {
        self.jukebox.playing().map(|(_, t)| t.piece.name())
    }

    /// Number of sounds of the worlds that are playing.
    pub fn voices(&self) -> usize {
        self.voices.len()
    }

    /// For sounds of other kinds: videos, a game with an own way of hearing. What ends
    /// there comes back from [`Speaker::others`].
    pub fn desk(&mut self) -> &mut Desk {
        &mut self.desk
    }

    /// Voices and streams of the [`Speaker::desk`] that ended and were not ours.
    pub fn others(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.others)
    }

    /// Once per frame: all views on the screen, and everything in them that may be heard.
    /// Whoever is seen in several views may be in the list only once.
    pub fn update(&mut self, views: &[View], heard: &[Heard]) {
        self.frame += 1;
        self.collect();
        for e in self.desk.events() {
            let mine = match e {
                Event::VoiceEnded(id) => {
                    let n = self.voices.len();
                    self.voices.retain(|v| v.id != id);
                    n != self.voices.len()
                }
                Event::StreamEnded(id) => self.jukebox.ended(&mut self.desk, id, &mut self.rng),
            };
            if !mine {
                self.others.push(e);
            }
        }
        self.follow(views, heard);
        let mut found = Vec::new();
        for h in heard {
            found.extend(self.listen(views, h));
        }
        let frame = self.frame;
        for p in self.places.values_mut() {
            p.figures.retain(|_, f| f.frame == frame);
        }
        for number in self.places.keys().copied().collect::<Vec<_>>() {
            self.ambience(number, views, &mut found);
        }
        // the loudest first; equal ones that begin together would only be louder
        found.sort_by(|a, b| b.gain.total_cmp(&a.gain));
        let mut begun: Vec<(u32, Game, u16)> = Vec::new();
        for c in found {
            let key = (c.world, c.game, c.sound.number);
            if !begun.contains(&key) && self.begin(c) {
                begun.push(key);
            }
        }
    }

    fn hearing(&self, game: Game) -> Hearing {
        match game {
            Game::S3 => s3::HEARING,
            _ if self.settings.stereo => Hearing { stereo: s2::STEREO, ..s2::HEARING },
            _ => s2::HEARING,
        }
    }

    /// Playing voices get louder and quieter when the views or their makers move.
    fn follow(&mut self, views: &[View], heard: &[Heard]) {
        for i in 0..self.voices.len() {
            let v = &self.voices[i];
            let Some(world) = self.places.get(&v.world).map(|p| p.world) else { continue };
            let maker = heard.iter().find(|h| (h.world, h.who) == (v.world, v.who));
            let at = maker.map_or(v.at, |h| h.at);
            let ear = self.hearing(world.sounds);
            let best = ear.best(views, v.world, world.size, at);
            let (gain, pan) = best.map_or((0.0, v.pan), |h| (h.gain * v.volume, h.pan));
            let moved = (gain - v.gain).abs() > 0.004 || (pan - v.pan).abs() > 0.01;
            if moved || (gain == 0.0 && v.gain != 0.0) {
                self.desk.voice(v.id, gain, pan, FOLLOW_MS);
                let v = &mut self.voices[i];
                (v.at, v.gain, v.pan) = (at, gain, pan);
            }
        }
    }

    /// Does somebody make a sound now?
    fn listen(&mut self, views: &[View], h: &Heard) -> Option<Candidate> {
        let now = self.desk.now();
        let p = self.places.get_mut(&h.world)?;
        let world = p.world;
        let mut sound = match h.what {
            What::S3Event(e) => Some(e.sound()),
            _ => p.action(h, now, self.frame, &mut self.rng),
        }?;
        if h.what.is_work() {
            let part = self.settings.work.min(100) as f32 / 100.0;
            sound.volume = sound.volume.map(|v| v * part);
        }
        if sound.volume[1] <= 0.0 {
            return None;
        }
        let game = match h.what {
            What::S2(_) if world.sounds == Game::S1 => {
                sound = s1::translate(sound, &mut self.rng)?;
                Game::S1
            }
            What::S2(_) => Game::S2,
            What::S3(_) | What::S3Event(_) => Game::S3,
            What::S4 { .. } => Game::S4,
        };
        let best = self.hearing(world.sounds).best(views, h.world, world.size, h.at)?;
        let (world, who, at) = (h.world, h.who, h.at);
        let (gain, pan) = (best.gain, best.pan);
        Some(Candidate { world, who, at, game, sound, gain, pan, most: EQUAL })
    }

    fn begin(&mut self, c: Candidate) -> bool {
        self.load(c.game);
        let equal = (c.world, c.game, c.sound.number);
        let playing = self.voices.iter().filter(|v| (v.world, v.game, v.number) == equal);
        if playing.count() >= c.most {
            return false;
        }
        let Some(Shelf::Open(_, bank)) = self.shelves.get(&c.game) else { return false };
        let Some(sample) = bank.sample(c.sound.number, &mut self.rng) else { return false };
        let [low, high] = c.sound.volume;
        let volume = low + (high - low) * self.rng.unit();
        let gain = c.gain * volume;
        let id = self.desk.play(c.world, sample.clone(), gain, c.pan, false);
        let Candidate { world, who, at, game, pan, .. } = c;
        let number = c.sound.number;
        self.voices.push(Voice { id, world, game, number, who, at, volume, gain, pan });
        true
    }

    fn ambience(&mut self, number: u32, views: &[View], found: &mut Vec<Candidate>) {
        let now = self.desk.now();
        let on = self.settings.ambience;
        let Some(p) = self.places.get_mut(&number) else { return };
        let world = p.world;
        let views: Vec<&View> =
            views.iter().filter(|v| v.world == number && v.volume > 0.0).collect();
        let quiet = !on || world.paused || views.is_empty();
        let game = world.sounds;
        if game == Game::S3 {
            let ticks = ((now - p.listened) * 1000.0 / s3::LISTEN as f64) as u32;
            p.listened += (ticks * s3::LISTEN) as f64 / 1000.0;
            // after a pause of the program not everything at once
            for _ in 0..if quiet { 0 } else { ticks.min(4) } {
                let v = views[self.rng.below(views.len() as u32) as usize];
                let Some(sound) = s3::nature(&v.nature, &mut self.rng) else { continue };
                let place = [0, 1].map(|i| v.centre[i] + v.size[i] * (self.rng.unit() - 0.5));
                let h = s3::HEARING.of(v, place, world.size);
                found.push(Candidate {
                    world: number,
                    who: u64::MAX,
                    at: place,
                    game,
                    sound,
                    gain: h.gain,
                    pan: h.pan,
                    most: EQUAL_NATURE,
                });
            }
            return;
        }
        let trees = views.iter().max_by_key(|v| v.nature.trees);
        if let Some(v) = trees.filter(|v| !quiet && v.nature.trees > 0) {
            let pause = s2::bird_pause(v.nature.trees, p.bird.1);
            if now - p.bird.0 >= pause as f64 / 1000.0 {
                p.bird = (now, 150 + self.rng.below(851));
                let mut sound = Some(s2::bird(&mut self.rng));
                if game == Game::S1 {
                    sound = sound.and_then(|s| s1::translate(s, &mut self.rng));
                }
                let ear = if self.settings.stereo { s2::STEREO } else { 0.0 };
                let pan = 0.5 + (self.rng.unit() - 0.5) * ear;
                found.extend(sound.map(|sound| Candidate {
                    world: number,
                    who: u64::MAX,
                    at: v.centre,
                    game,
                    sound,
                    gain: v.volume.min(1.0),
                    pan,
                    most: EQUAL,
                }));
            }
        }
        let sea = views.iter().map(|v| s2::sea(v.nature.water) * v.volume.min(1.0));
        let sea = if quiet { 0.0 } else { sea.fold(0.0, f32::max) };
        match p.sea {
            Some((id, _)) if sea == 0.0 => {
                self.desk.stop_voice(id, 0.5, 500);
                p.sea = None;
            }
            Some((id, gain)) if (gain - sea).abs() > 0.004 => {
                self.desk.voice(id, sea, 0.5, 300);
                p.sea = Some((id, sea));
            }
            None if sea > 0.0 => {
                let mut wave = Some(Sound::full(s2::wave(&mut self.rng)));
                if game == Game::S1 {
                    wave = wave.and_then(|s| s1::translate(s, &mut self.rng));
                }
                if let Some(Shelf::Open(_, bank)) = self.shelves.get(&game)
                    && let Some(sample) = wave.and_then(|w| bank.sample(w.number, &mut self.rng))
                {
                    let id = self.desk.play(number, sample.clone(), 0.0, 0.5, true);
                    self.desk.voice(id, sea, 0.5, 500);
                    p.sea = Some((id, sea));
                }
            }
            _ => {}
        }
    }
}

fn or_empty(bank: Result<Bank>) -> Bank {
    bank.unwrap_or_else(|e| {
        log::warn!("no sounds: {e}");
        Bank::default()
    })
}

impl Place {
    /// Follows what somebody does; the sound that is due, if any.
    fn action(&mut self, h: &Heard, now: f64, frame: u64, rng: &mut Rng) -> Option<Sound> {
        let again = match h.what {
            What::S2(d) => d.pauses(),
            What::S3(d) => d.pauses(),
            What::S3Event(_) | What::S4 { .. } => None,
        };
        let key = (h.who, again.is_some());
        let known = self.figures.get(&key).filter(|f| f.frame + 1 >= frame);
        if let Some((sound, [least, most])) = again {
            let pause = |rng: &mut Rng, least: u32| {
                now + (least + rng.below(most - least + 1)) as f64 / 1000.0
            };
            let next = match known.filter(|f| f.what == h.what) {
                Some(f) => f.next,
                // begins at once when it is really beginning; everything that comes into
                // view together must not
                None if known.is_some() => now,
                None => pause(rng, 0),
            };
            let due = now >= next && !self.world.paused;
            let next = if due { pause(rng, least) } else { next };
            self.figures.insert(key, Figure { what: h.what, step: 0, next, frame });
            return due.then_some(sound);
        }
        let steps = match h.what {
            What::S2(d) => d.steps(),
            _ => 1000,
        };
        let progress = h.progress.clamp(0.0, 1.0);
        let step = ((progress * steps as f32 + 1e-3) as u32).min(steps.saturating_sub(1));
        let at = |n: u32| match h.what {
            What::S2(d) => d.sound(n),
            What::S3(d) => d.sound().filter(|s| (s.0 * 1000.0) as u32 == n).map(|s| s.1),
            What::S4 { after, number } => (after as u32 == n).then(|| Sound::full(number)),
            What::S3Event(_) => None,
        };
        let due = match known {
            // has just come into view: what began earlier is over
            None => at(step),
            Some(f) if f.what != h.what => (0..=step).find_map(at),
            Some(f) if step < f.step => (f.step + 1..steps).chain(0..=step).find_map(at),
            Some(f) => (f.step + 1..=step).find_map(at),
        };
        self.figures.insert(key, Figure { what: h.what, step, next: 0.0, frame });
        due
    }
}
