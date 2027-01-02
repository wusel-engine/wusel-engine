//! The community's HD graphics from the player's own installation, drawn in
//! place of the originals.
//!
//! [`Hd::get`] answers for one picture: with the HD one if it is on the card,
//! else with nothing, and then the original is drawn as ever. What was asked
//! for and is missing is loaded by worker threads, whole animations at a time,
//! and put on the card a few at a time ([`Hd::update`], once per frame).
//!
//! In a match nobody is to see a picture come, or change its kind. So whatever it can show is
//! loaded in its small size from the beginning ([`Hd::expect`]), and what is around the view in the
//! full one ([`Hd::look_ahead`]), both only while there is room and nothing else to do. Where
//! something is missing all the same, the picture of the whole screen waits for it, for a short time
//! that [`Wait`] gives; only then the original is drawn. A full picture that comes after its small
//! one takes its place little by little ([`SHARPER`]). `WUSEL_LATE=1` counts all of that ([`Late`]).
//!
//! What is one thing for the eye is drawn from one kind of pictures: a house
//! with everything that moves on it, somebody in all directions ([`Families`]).
//! They are shown when all of them are there.
//!
//! The full pictures have twice the originals' detail and are drawn at every
//! zoom that shows any of it. Where the card has no room for all of them, and
//! farther out, small ones do: half the size, a quarter of the memory. That is
//! decided for all houses in the view at once, and for all people ([`Grades`]),
//! so that nobody stands sharp beside a blurred one. Where not even the small
//! ones have room (a phone), a whole kind stays as the originals are. The small ones
//! are made here from the full ones, which is nearer to those than the
//! installation's own small files are; these serve only where there is
//! nothing else.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use wusel_formats::gfx::{GfxFile, is_player_colored, player_color};
use wusel_formats_hd::folder::{HdFolder, Size};
use wusel_formats_hd::place::{Original, Placement, partner};
use wusel_formats_hd::sprites::{Sprite, Sprites};
use wusel_gpu::fine::{CELL, Fine, FineStore, Finer, Form, InFiles, LEVELS, Maker, PAGE, Picture, Spot};
use wusel_gpu::sprite::{NO_PAGE, SpriteRef};
use wusel_looks::s4::pictures::large;
use wusel_match::{GameId, files};
use wusel_ui::text::Quickly;

/// Bytes put on the card in one frame.
const UPLOAD: usize = 4 << 20;
/// The same while the picture waits for them: nothing moves meanwhile.
const UPLOAD_WAITING: usize = 32 << 20;
/// So long a full picture takes to become as sharp as it is, after its small one was seen.
const SHARPER: Duration = Duration::from_millis(300);
/// What was drawn this recently was in the picture before this one, too.
const JUST_NOW: Duration = Duration::from_millis(250);
/// So many animations at most are handed to the threads, and wait for the card, before anybody needs them.
const LATER: usize = 8;
const EARLY: usize = 16;
/// How long not to ask again for something there was no room for.
const PAUSE: Duration = Duration::from_secs(2);
/// What was drawn this recently still counts as being in the view.
const RECENT: Duration = Duration::from_secs(3);
/// With less free memory on the whole machine (MB) nothing more is loaded.
const LITTLE: u32 = 300;
/// With less than this HD graphics give back what they have, and the originals are drawn for the
/// rest of the match: sooner or later the system would end the program.
const TOO_LITTLE: u32 = 180;
/// How often to look, and how often in a row it has to be too little.
const LOOK: Duration = Duration::from_secs(1);
const LOOKS: u32 = 3;
/// Screen pixels per game pixel from which on something of the full size can be seen: up to
/// here `fine.wgsl` draws from the halves alone.
const NEAR: f32 = 0.5;

/// The folders that the player has handed over, and what is in use.
#[derive(Default)]
struct Place {
    handed: Vec<PathBuf>,
    /// The player wants to see nothing of them, wherever they are.
    off: bool,
    /// `None`: not looked for yet.
    found: Option<Option<&'static HdFolder>>,
}

static PLACE: Mutex<Place> = Mutex::new(Place { handed: Vec::new(), off: false, found: None });

impl Place {
    /// Also while they are switched off.
    /// `installs`: the installation in use, then all others.
    fn there(&mut self, installs: impl FnOnce() -> Vec<PathBuf>) -> Option<&'static HdFolder> {
        let handed = &self.handed;
        *self.found.get_or_insert_with(|| {
            let mut all = installs().into_iter();
            let found = all.next().and_then(|f| HdFolder::find(&f)).or_else(|| handed.iter().find_map(|f| HdFolder::at(f)));
            // (a copy of the game may have been made without them)
            let found = found.or_else(|| all.find_map(|f| HdFolder::find(&f)));
            // (there are never more than a few of them in the life of a program)
            found.map(|f| &*Box::leak(Box::new(f)))
        })
    }

    fn used(&mut self, installs: impl FnOnce() -> Vec<PathBuf>) -> Option<&'static HdFolder> {
        if self.off { None } else { self.there(installs) }
    }

    fn set(&mut self, handed: Vec<PathBuf>, on: bool) {
        self.off = !on;
        if self.handed != handed {
            (self.handed, self.found) = (handed, None);
        }
    }
}

fn place() -> MutexGuard<'static, Place> {
    PLACE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn installs() -> Vec<PathBuf> {
    let used = wusel_formats::install::find();
    used.into_iter().chain(files::folders(GameId::S4)).collect()
}

/// The HD graphics of the installation in use, else those that the player has
/// handed over, if there are any and they are not switched off.
pub fn folder() -> Option<&'static HdFolder> {
    place().used(installs)
}

/// The same, also if they are switched off.
pub fn there() -> Option<&'static HdFolder> {
    place().there(installs)
}

/// All places where they are, those that are switched off, too.
pub fn all() -> Vec<PathBuf> {
    let handed = place().handed.clone();
    let mut all: Vec<PathBuf> = handed.iter().filter_map(|f| HdFolder::at(f)).chain(installs().iter().filter_map(|f| HdFolder::find(f))).map(|h| h.root).collect();
    all.sort();
    all.dedup();
    all
}

/// One of their pointers for the mouse. For a while copies of the pack were made without them:
/// then those of where it is from, or of any other one that is here.
pub fn pointer(name: &str) -> Option<wusel_formats::exe::Cursor> {
    let used = folder()?;
    used.pointer(name).or_else(|| {
        let handed = place().handed.clone();
        let origin = wusel_files::carry::origin(&used.root).map(|o| o.from);
        let others = origin.into_iter().chain(handed).filter_map(|f| HdFolder::at(&f));
        others.chain(installs().iter().filter_map(|f| HdFolder::find(f))).find_map(|f| f.pointer(name))
    })
}

/// Folders of the player with HD graphics, and whether any are to be seen; a
/// match that runs keeps its own.
pub fn use_folders(handed: Vec<PathBuf>, on: bool) {
    place().set(handed, on);
}

/// Another copy of the game is in use.
pub fn look_again() {
    place().found = None;
}

/// They are there and wanted.
pub fn on() -> bool {
    crate::options::on("hd_graphics") && folder().is_some()
}

/// Bytes on the card for the option `hd_memory`.
pub fn budget(option: i32, card: wgpu::DeviceType) -> u64 {
    let mb = match option {
        1..=4 => 64 << option,
        _ => by_itself(cfg!(target_os = "android"), card, wusel_map::memory::here()),
    };
    mb << 20
}

/// `half`: MB, half of the machine's memory; 0: not known.
fn by_itself(phone: bool, card: wgpu::DeviceType, half: u32) -> u64 {
    match half {
        _ if card == wgpu::DeviceType::DiscreteGpu => 512,
        // (a card without memory of its own takes the machine's)
        1..1300 => 64,
        1300..2500 => 128,
        _ if phone => 128,
        _ => 256,
    }
}

/// The machine has too little memory left to begin with something large.
pub fn no_room() -> bool {
    wusel_map::memory::free().is_some_and(|mb| mb < LITTLE)
}

/// Watches how much memory the machine has left.
#[derive(Default)]
struct Watch {
    next: Option<Instant>,
    /// So often in a row it was too little.
    low: u32,
    /// Nothing more is to be loaded.
    little: bool,
    /// What is there has to go, for good.
    over: bool,
}

impl Watch {
    /// `true`: now everything has to go. `free`: MB, if the system says it.
    fn look(&mut self, now: Instant, free: impl FnOnce() -> Option<u32>) -> bool {
        if self.over || self.next.is_some_and(|t| now < t) {
            return false;
        }
        self.next = Some(now + LOOK);
        let free = free().unwrap_or(u32::MAX);
        self.little = free < LITTLE;
        self.low = if free < TOO_LITTLE { self.low + 1 } else { 0 };
        self.over = self.low >= LOOKS;
        self.over
    }
}

/// Trees, plants and stones. Their pages are PNG files: each has to be unpacked and compressed
/// as a whole, which takes about a second.
const SLOW_SET: u32 = 5;

/// The sizes to take, the better one first. A card that cannot read compressed pictures (a
/// phone's) has no room for the full ones, and halves made of those need more ordinary memory.
fn sizes(form: Form) -> [Size; 2] {
    match form {
        Form::Blocks => [Size::Full, Size::Lite],
        Form::Pixels => [Size::Lite, Size::Full],
    }
}

/// What has more pixels than this is not loaded as a whole, see [`LARGE`].
fn most_at_once(form: Form) -> u64 {
    match form {
        Form::Blocks => u64::MAX,
        Form::Pixels => LARGE,
    }
}

/// The interface's sets stay the originals: they are drawn 1:1.
fn drawn_in_hd(set: u32) -> bool {
    !matches!(set, 0 | 9 | 18 | 19 | 28 | 29 | 39 | 40)
}

/// Pictures that are worse in HD than the original ones: (set, picture).
/// The Viking warship, turning: its sail has lost the player's stripes.
const SPOILT: [(u32, usize); 1] = [(31, 16)];

/// There may be an HD picture that is to be shown.
fn may_be_finer(set: u32, image: usize) -> bool {
    drawn_in_hd(set) && !SPOILT.contains(&(set, image))
}

/// An animation (the first picture's number) of a set, full or small.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Key {
    set: u32,
    first: u32,
    full: bool,
}

struct Job {
    key: Key,
    count: u32,
    why: Why,
}

/// Who wants a picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Why {
    /// It is in the view.
    Seen,
    /// It is beside it.
    Near,
    /// The match can show it.
    Later,
}

/// How long the picture of the whole screen waits for HD graphics that are missing in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wait {
    /// Not at all.
    Not,
    /// The view is nearly the one of the last picture, so what is missing is little.
    Little,
    /// It is quite another one.
    Jump,
    /// The same, and others play along: who waits sends them nothing meanwhile, and they stand still.
    Shared,
    /// It is the first one of a match.
    First,
}

/// Who waits, and for how long.
struct Patience {
    /// So much there is for the next times. It comes back with the time that passes.
    spare: Duration,
    /// Until then the picture that is being made waits.
    until: Option<Instant>,
    /// It waits for the full ones, too, where the small ones are there.
    sharp: bool,
}

impl Patience {
    const LITTLE: Duration = Duration::from_millis(40);
    const JUMP: Duration = Duration::from_millis(400);
    const SHARED: Duration = Duration::from_millis(100);
    const FIRST: Duration = Duration::from_secs(8);
    /// Of all the time at most one part of so many is spent with waiting.
    const SHARE: u32 = 4;

    /// So much time has passed since the last picture.
    fn rest(&mut self, passed: Duration) {
        self.spare = (self.spare + passed / Self::SHARE).min(Self::JUMP);
    }

    fn begin(&mut self, wait: Wait, now: Instant) {
        let most = match wait {
            Wait::Not => Duration::ZERO,
            Wait::Little => Self::LITTLE.min(self.spare),
            Wait::Jump => self.spare,
            Wait::Shared => Self::SHARED.min(self.spare),
            Wait::First => Self::FIRST,
        };
        self.until = (!most.is_zero()).then(|| now + most);
        self.sharp = matches!(wait, Wait::Jump | Wait::Shared | Wait::First);
    }

    fn spend(&mut self, took: Duration) {
        self.spare = self.spare.saturating_sub(took);
    }
}

/// What the player could have noticed, with `WUSEL_LATE=1`: a line in the log every ten seconds.
struct Late {
    since: Instant,
    last: Option<Instant>,
    frames: u32,
    /// Pictures of the screen that took longer than 20 and 33 ms, and the longest one.
    slow: [u32; 2],
    longest: Duration,
    /// Things drawn as the originals, and from the small ones, because others were still to come (each counts
    /// in every picture), and things whose original was replaced before the eye.
    originals: u32,
    small: u32,
    changed: u32,
    /// How often and how long a picture waited, and the longest time.
    waits: u32,
    waited: Duration,
    longest_wait: Duration,
    /// Bytes handed to the card, and the most in one picture.
    bytes: usize,
    most_bytes: usize,
}

impl Late {
    const EVERY: Duration = Duration::from_secs(10);

    fn wanted() -> Option<Self> {
        std::env::var_os("WUSEL_LATE").is_some_and(|v| v != "0").then(|| Self::new(Instant::now()))
    }

    fn new(now: Instant) -> Self {
        let none = Duration::ZERO;
        Self { since: now, last: None, frames: 0, slow: [0; 2], longest: none, originals: 0, small: 0, changed: 0, waits: 0, waited: none, longest_wait: none, bytes: 0, most_bytes: 0 }
    }

    /// Another picture begins; what to write down, if it is time.
    fn frame(&mut self, now: Instant) -> Option<String> {
        if let Some(took) = self.last.replace(now).map(|last| now.duration_since(last)) {
            self.frames += 1;
            for (slow, ms) in self.slow.iter_mut().zip([20, 33]) {
                *slow += u32::from(took > Duration::from_millis(ms));
            }
            self.longest = self.longest.max(took);
        }
        if now.duration_since(self.since) < Self::EVERY {
            return None;
        }
        let Self { frames, slow: [over_20, over_33], longest, originals, small, changed, waits, waited, longest_wait, .. } = *self;
        let (mb, most) = (self.bytes >> 20, self.most_bytes >> 10);
        *self = Self { last: self.last, ..Self::new(now) };
        Some(format!(
            "late pictures: {frames} frames, {over_20} over 20 ms, {over_33} over 33 ms, longest {} ms; {originals} times an original, \
             {small} times a small one, {changed} changed before the eye; {waits} waits, {} ms, longest {} ms; {mb} MB to the card, most {most} KB in a frame",
            longest.as_millis(), waited.as_millis(), longest_wait.as_millis()
        ))
    }

    fn wait(&mut self, took: Duration) {
        (self.waits, self.waited, self.longest_wait) = (self.waits + 1, self.waited + took, self.longest_wait.max(took));
    }

    fn sent(&mut self, bytes: usize) {
        (self.bytes, self.most_bytes) = (self.bytes + bytes, self.most_bytes.max(bytes));
    }
}

/// A loaded picture on its way to the card.
struct Loaded {
    picture: Picture,
    /// What is drawn of it: x, y, w, h.
    inner: [f32; 4],
    offset: [f32; 2],
    size: [f32; 2],
}

struct Done {
    key: Key,
    why: Why,
    pictures: Vec<Option<Loaded>>,
}

/// An animation that has its places on the card, but not all of its pictures yet.
struct Going {
    key: Key,
    pictures: Vec<Loaded>,
    spots: Vec<Spot>,
    /// So many are there.
    sent: usize,
    ready: Ready,
}

/// A picture on the card.
#[derive(Clone, Copy)]
struct Shown {
    fine: Fine,
    /// Parts of it have the player's colour.
    coloured: bool,
}

/// What a loaded animation takes of a layer.
struct On {
    layer: u32,
    age: u32,
    pixels: u64,
}

struct Ready {
    pictures: Vec<Option<Shown>>,
    on: Vec<On>,
    /// When it was drawn last.
    seen: Instant,
}

impl Ready {
    /// It has not been dropped from the card.
    fn is_there(&self, store: &FineStore) -> bool {
        self.on.iter().all(|o| store.holds(o.layer, o.age))
    }
}

enum State {
    Ready(Ready),
    /// There are no HD pictures of it.
    Absent,
    /// The card was full.
    Later(Instant),
}

#[derive(Default)]
struct Queue {
    /// Taken from the end.
    jobs: Vec<Job>,
    /// What nobody needs yet, from the beginning on.
    later: VecDeque<Job>,
    stop: bool,
}

struct Shared {
    gfx: PathBuf,
    form: Form,
    queue: Mutex<Queue>,
    wake: Condvar,
    /// Which pictures to take, if they are installed.
    sizes: Vec<Size>,
    /// The next page of the slow set to read while there is nothing else to do ([`SLOW_SET`]).
    page: AtomicUsize,
    /// Opened sets of pictures.
    sets: Mutex<HashMap<u32, Opened>>,
}

/// A set, and whether its pictures are the full ones; `None`: it has none.
type Opened = Arc<OnceLock<Option<(Sprites, bool)>>>;

/// What of a set is one thing for the eye: a house with its flag and all that moves on it, somebody in all
/// directions. For everything else it is one animation.
#[derive(Clone, Debug, PartialEq)]
struct Family {
    id: u32,
    /// The first picture of each animation, and how many it has.
    parts: Vec<(u32, u32)>,
    /// About so many pixels its full pictures have.
    pixels: u64,
}

impl Family {
    /// A single picture that is drawn instead of one in the set.
    fn alone(image: u32) -> Self {
        Self { id: 1 << 31 | image, parts: vec![(image, 1)], pixels: 1 << 19 }
    }
}

/// A card that cannot read compressed pictures has room for some thirty millions of pixels, as the full pictures
/// count them. There what takes more than this (a ship in all directions) is loaded one animation at a time.
const LARGE: u64 = 8 << 20;

struct Families {
    /// First pictures of the animations, in order.
    starts: Vec<u32>,
    /// So many pictures are in the set.
    all: u32,
    /// For each animation its place in `families`.
    of: Vec<u32>,
    families: Vec<Family>,
}

impl Families {
    /// `most`: what has more pixels than this is not loaded as a whole.
    fn read(gfx: &GfxFile, most: u64) -> Self {
        let jobs = match gfx.number {
            8 | 10..=14 | 20..=25 | 30..=34 => gfx.job_count(),
            _ => 0,
        };
        let first = |slot| gfx.layer_frames(slot).map(|f| f.0 as u32);
        let jobs = (0..jobs).filter_map(|j| gfx.building_layers(j)).map(|slots| slots.map(first).collect());
        // (its frames are about as large as the one in the middle)
        let pixels = |(first, count): (u32, u32)| {
            let Some(o) = Original::read(gfx, (first + count / 2) as usize) else { return 0 };
            let side = |v: u32| u64::from((v * if o.half { 1 } else { 2 } + 4).next_multiple_of(CELL));
            side(o.width) * side(o.height) * u64::from(count)
        };
        Self::join(animation_starts(gfx), gfx.len() as u32, (10..=14).contains(&gfx.number), jobs, pixels, most)
    }

    /// `jobs`: the first pictures of what belongs together. `houses`: they begin with the scaffold, which nobody sees
    /// any more when the house is there.
    fn join(starts: Vec<u32>, all: u32, houses: bool, jobs: impl Iterator<Item = Vec<Option<u32>>>, pixels: impl Fn((u32, u32)) -> u64, most: u64) -> Self {
        let mut families: Vec<Family> = Vec::new();
        let mut of: Vec<Option<u32>> = vec![None; starts.len()];
        let mut add = |parts: &[u32], whose: &[u32]| {
            let mut parts: Vec<(u32, u32)> = parts.iter().filter_map(|&first| animation(&starts, all, first)).collect();
            parts.sort_unstable();
            parts.dedup();
            let size: u64 = parts.iter().map(|p| pixels(*p)).sum();
            if size > most && parts.len() > 1 {
                return;
            }
            let id = families.len() as u32;
            let mut new = false;
            for at in whose.iter().filter_map(|first| starts.binary_search(first).ok()) {
                // (some animations are in two jobs)
                new |= of[at].is_none();
                of[at].get_or_insert(id);
            }
            if new {
                families.push(Family { id, pixels: size, parts });
            }
        };
        for slots in jobs {
            let parts: Vec<u32> = slots.iter().copied().flatten().collect();
            match slots.first() {
                Some(&Some(scaffold)) if houses => {
                    add(&parts[1..], &parts[1..]);
                    add(&parts, &[scaffold]);
                }
                _ => add(&parts, &parts),
            }
        }
        for &first in &starts {
            add(&[first], &[first]);
        }
        let of = of.into_iter().map(Option::unwrap_or_default).collect();
        Self { starts, all, of, families }
    }

    /// The first picture of the animation that this one belongs to, and its family.
    fn find(&self, image: u32) -> Option<(u32, Cow<'_, Family>)> {
        let (first, count) = animation(&self.starts, self.all, image)?;
        let known = self.starts.binary_search(&first).ok().and_then(|at| self.families.get(*self.of.get(at)? as usize));
        let known = known.filter(|f| f.parts.iter().any(|p| p.0 == first));
        Some((first, known.map_or_else(|| Cow::Owned(Family { id: 1 << 30 | first, parts: vec![(first, count)], pixels: 0 }), Cow::Borrowed)))
    }
}

/// Which pictures something is drawn from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Show {
    Full,
    Half,
    Original,
}

/// How much is there of the pictures of a thing, of one size.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum There {
    All,
    /// Some are not loaded yet, or gone.
    Missing,
    /// The card was full a moment ago.
    NoRoom,
}

/// What a thing is drawn from as a whole, and which size is to be loaded (`Some(true)`: the full one). `wanted`: the
/// full one is.
fn choose(wanted: bool, full: There, half: There) -> (Show, Option<bool>) {
    let other = if half == There::All { Show::Half } else { Show::Original };
    match (wanted, full, half) {
        (true, There::All, _) => (Show::Full, None),
        // (the other size does meanwhile)
        (true, There::Missing, _) => (other, Some(true)),
        (true, There::NoRoom, There::Missing) => (other, Some(false)),
        (true, There::NoRoom, _) | (false, _, There::All) => (other, None),
        (false, There::All, _) => (Show::Full, Some(false).filter(|_| half == There::Missing)),
        (false, ..) => (other, Some(false).filter(|_| half == There::Missing)),
    }
}

/// The player has just seen the original of it: it came too late, or there is no room for it.
fn was_original(last: Option<Show>, just_now: bool) -> bool {
    just_now && last == Some(Show::Original)
}

/// A thing that was in the view a moment ago.
struct Thing {
    /// In which frame it was looked at last, and what it is drawn from in that one.
    frame: u64,
    show: Show,
    /// Something better is on its way.
    comes: bool,
    /// What it was drawn from in the last frame that was shown, and whether that was just before this one.
    last: Option<Show>,
    just_now: bool,
    /// Since when the full pictures stand in the place of the small ones.
    sharper: Option<Instant>,
    seen: Instant,
    pixels: u64,
    kind: usize,
}

/// Houses (and what lies beside them), then everybody who walks, drives and sails, then what grows on the land.
fn kind(set: u32) -> usize {
    match set {
        SLOW_SET => 2,
        8 | 20..=25 | 30..=35 => 1,
        _ => 0,
    }
}

/// Which kinds of things have their full pictures, in the whole view: those there is room for, one after the other.
#[derive(Default)]
struct Grades {
    full: [bool; 3],
    /// Pixels of what is in the view.
    need: [u64; 3],
    /// So many were too many.
    limit: Option<u64>,
    /// Since when something did not fit any more, and when it was the last time.
    refused: Option<(Instant, Instant)>,
}

impl Grades {
    /// `room`: pixels for full pictures.
    fn look(&mut self, room: u64, need: [u64; 3]) {
        self.need = need;
        // (a quite different view)
        if self.limit.is_some_and(|l| need.iter().sum::<u64>() < l / 2) {
            self.limit = None;
        }
        let mut room = self.limit.map_or(room, |l| l.min(room));
        for (full, need) in self.full.iter_mut().zip(need) {
            // (so that it does not go to and fro)
            *full = need <= if *full { room } else { room / 5 * 4 };
            if *full {
                room -= need;
            }
        }
    }

    /// Something had no room. `true`: that has been so for a while, although what is not in the view any more has gone.
    fn refuse(&mut self, now: Instant) -> bool {
        let since = self.refused.filter(|r| now.duration_since(r.1) < PAUSE * 2).map_or(now, |r| r.0);
        self.refused = Some((since, now));
        let long = now.duration_since(since) > PAUSE * 2;
        if long {
            self.refused = None;
        }
        long
    }

    /// Less has to do.
    fn lower(&mut self) {
        let used: u64 = self.need.iter().zip(self.full).filter(|n| n.1).map(|n| n.0).sum();
        self.limit = Some(self.limit.map_or(used, |l| l.min(used)) / 10 * 9);
    }
}

/// What the match can show, in the order in which it is loaded while there is room.
#[derive(Default)]
struct Plan {
    /// (set, picture), then whole sets.
    images: VecDeque<(u32, u32)>,
    sets: VecDeque<u32>,
    jobs: VecDeque<Job>,
    /// What was already in `jobs`: many things share animations.
    known: HashSet<Key>,
    /// The store is to have all of its memory before the match begins.
    grow: bool,
}

impl Plan {
    /// Animations of a set (first picture, how many), in their small size.
    fn add(&mut self, set: u32, parts: Vec<(u32, u32)>) {
        for (first, count) in parts {
            let key = Key { set, first, full: false };
            if self.known.insert(key) {
                self.jobs.push_back(Job { key, count, why: Why::Later });
            }
        }
    }
}

/// Empty until a thread has read it; `None`: there is no such set.
type Lists = Arc<OnceLock<Option<Known>>>;

pub struct Hd {
    shared: Arc<Shared>,
    results: Receiver<Done>,
    states: HashMap<Key, State, Quickly>,
    /// Asked for since the last update, in that order.
    missing: Vec<Job>,
    asked: HashSet<Key>,
    /// Offered to the workers at the last update.
    offered: HashSet<Key>,
    /// Taken by them, up to being on the card.
    taken: HashSet<Key>,
    arrived: VecDeque<Done>,
    /// By set and family.
    things: HashMap<(u32, u32), Thing, Quickly>,
    /// What has to be known of each set, read by threads.
    sets: HashMap<u32, Lists>,
    /// What has arrived before anybody needed it.
    early: VecDeque<Done>,
    going: Option<Going>,
    plan: Plan,
    /// What is beside the view, if somebody has looked, and when there was no room for it.
    near: Option<Vec<Job>>,
    /// (small, full)
    crowded: [Option<Instant>; 2],
    /// Only to be loaded, not drawn ([`Self::look_ahead`]).
    ahead: bool,
    patience: Patience,
    /// What is missing in this frame is left out, and the frame made again when it is there.
    scouting: bool,
    /// The last picture asked for is missing and on its way.
    comes: bool,
    /// Some were missing in this frame, or there only as small ones.
    lacks: bool,
    blurred: bool,
    /// What the frame waits for.
    urgent: HashSet<Key>,
    late: Option<Late>,
    grades: Grades,
    /// The same for the small pictures of all others: what has no room for these either stays as it was.
    small: Grades,
    /// The pictures that are made now and when this one was begun: who waits begins it again.
    frame: u64,
    begun: u64,
    now: Instant,
    /// `None`: off. Else whether full pictures are wanted.
    full: Option<bool>,
    memory: Watch,
}

impl Hd {
    /// `gfx`: the folder with the original graphics. `ready`: they will be drawn from the
    /// beginning, so begin with what takes long.
    pub fn new(gfx: &Path, form: Form, ready: bool) -> Option<Self> {
        let folder = folder()?;
        let shared = Arc::new(Shared {
            gfx: gfx.to_owned(),
            form,
            queue: Mutex::default(),
            wake: Condvar::new(),
            sizes: sizes(form).into_iter().filter(|&s| !folder.items(s).is_empty()).collect(),
            page: AtomicUsize::new(if ready { 0 } else { usize::MAX }),
            sets: Mutex::default(),
        });
        let (send, results) = channel();
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(2).clamp(1, 4));
        for n in 0..threads {
            // (one half of them is always there for what somebody sees)
            let helps = n < threads.div_ceil(2);
            let (shared, send) = (shared.clone(), send.clone());
            std::thread::Builder::new()
                .name("hd-graphics".into())
                .spawn(move || shared.work(folder, &send, helps))
                .map_err(|e| log::warn!("HD graphics: {e}"))
                .ok()?;
        }
        Some(Self {
            shared,
            results,
            states: HashMap::default(),
            missing: Vec::new(),
            asked: HashSet::new(),
            offered: HashSet::new(),
            taken: HashSet::new(),
            arrived: VecDeque::new(),
            things: HashMap::default(),
            sets: HashMap::new(),
            early: VecDeque::new(),
            going: None,
            plan: Plan::default(),
            near: None,
            crowded: [None; 2],
            ahead: false,
            patience: Patience { spare: Duration::ZERO, until: None, sharp: false },
            scouting: false,
            comes: false,
            lacks: false,
            blurred: false,
            urgent: HashSet::new(),
            late: Late::wanted(),
            grades: Grades::default(),
            small: Grades::default(),
            frame: 0,
            begun: 0,
            now: Instant::now(),
            full: Some(false),
            memory: Watch::default(),
        })
    }

    /// The HD picture to draw for an original one, `None` to draw that.
    /// `player` counts from 0.
    pub fn get(&mut self, store: &mut FineStore, gfx: &GfxFile, image: usize, player: u8) -> Option<SpriteRef> {
        self.comes = false;
        if self.full.is_none() || !may_be_finer(gfx.number, image) {
            return None;
        }
        let known = self.known(gfx.number);
        let Some(known) = known.get() else {
            (self.comes, self.lacks) = (true, true);
            return None;
        };
        let (first, family) = known.as_ref()?.families.find(image as u32)?;
        if self.ahead {
            self.soon(store, gfx.number, &family);
            return None;
        }
        let Shown { mut fine, coloured } = self.shown(store, gfx.number, image as u32, first, &family)?;
        let sharper = self.things.get(&(gfx.number, family.id)).and_then(|t| t.sharper);
        if let Some(since) = sharper {
            fine = fine.softer(1.0 - self.now.saturating_duration_since(since).as_secs_f32() / SHARPER.as_secs_f32());
        }
        if coloured && is_player_colored(gfx.number) {
            let [r, g, b] = player_color(player as usize);
            fine.team = [r, g, b, 255];
        }
        let o = Original::read(gfx, image)?;
        let k = if o.half { 0.5 } else { 1.0 };
        Some(SpriteRef {
            page: NO_PAGE,
            uv: [0.0; 4],
            size: [o.width as f32 * k, o.height as f32 * k],
            offset: [-o.left as f32 * k, -o.top as f32 * k],
            fine: Some(fine),
        })
    }

    /// What has to be known of a set to draw its HD pictures; a thread reads it if nobody has asked before.
    fn known(&mut self, set: u32) -> Lists {
        if let Some(known) = self.sets.get(&set) {
            return known.clone();
        }
        let known = Lists::default();
        self.sets.insert(set, known.clone());
        self.read(vec![(set, known.clone())]);
        known
    }

    fn read(&self, sets: Vec<(u32, Lists)>) {
        let (gfx, most, all) = (self.shared.gfx.clone(), most_at_once(self.shared.form), sets.clone());
        let read = move || sets.into_iter().for_each(|(set, known)| _ = known.get_or_init(|| guarded(|| Known::read(&gfx, set, most)).flatten()));
        if let Err(e) = std::thread::Builder::new().name("hd-set".into()).spawn(read) {
            log::warn!("HD graphics: {e}");
            all.iter().for_each(|(_, known)| _ = known.set(None));
        }
    }

    /// A match begins that can show these pictures (set, number) and whole sets, the most important ones first. They
    /// are loaded in their small size while there is room and nothing else to do.
    pub fn expect(&mut self, images: Vec<(u32, u32)>, sets: Vec<u32>) {
        // (switched off, they are read when somebody wants them)
        let wanted = crate::options::value("hd_graphics") != 0;
        let all = images.first().map(|i| i.0).into_iter().chain(sets.iter().copied());
        let all: Vec<u32> = all.filter(|s| wanted && drawn_in_hd(*s) && !self.sets.contains_key(s)).collect();
        let new: Vec<(u32, Lists)> = all.into_iter().map(|set| (set, self.sets.entry(set).or_default().clone())).collect();
        if !new.is_empty() {
            self.read(new);
        }
        let sets = sets.into_iter().filter(|&s| drawn_in_hd(s)).collect();
        self.plan = Plan { images: images.into(), sets, grow: true, ..Default::default() };
    }

    /// From now on what is asked for is only beside the view: it is loaded in the size it would have there, if there is
    /// room, and [`Self::get`] gives nothing. `again`: it is another look around.
    /// `false`: no HD graphics are wanted, or there is too little memory.
    pub fn look_ahead(&mut self, on: bool, again: bool) -> bool {
        self.ahead = on && self.full.is_some() && !self.memory.little;
        if self.ahead && (again || self.near.is_none()) {
            self.near = Some(Vec::new());
        }
        self.ahead
    }

    /// What was asked for last is not to be drawn in any way in this frame.
    pub fn is_left_out(&self) -> bool {
        self.ahead || self.scouting && self.comes
    }

    /// A thing beside the view.
    fn soon(&mut self, store: &FineStore, set: u32, family: &Family) {
        let full = self.may_be_full() && self.grades.full[kind(set)];
        if !full && !self.small.full[kind(set)] || self.there(store, set, family, full) != There::Missing {
            return;
        }
        let keys = family.parts.iter().map(|&(first, count)| (Key { set, first, full }, count));
        let missing: Vec<(Key, u32)> = keys.filter(|k| !self.has(store, k.0)).collect();
        let near = self.near.get_or_insert_default();
        for (key, count) in missing {
            if !near.iter().any(|j| j.key == key) {
                near.push(Job { key, count, why: Why::Near });
            }
        }
    }

    /// The player wants the full ones where they can be seen, and this card can have them.
    fn may_be_full(&self) -> bool {
        crate::options::value("hd_graphics") == 2 && self.shared.form == Form::Blocks && self.shared.sizes.first() == Some(&Size::Full)
    }

    /// Nothing has to be loaded for it.
    fn has(&self, store: &FineStore, key: Key) -> bool {
        match self.states.get(&key) {
            Some(State::Ready(r)) => r.is_there(store),
            Some(State::Absent) => true,
            _ => false,
        }
    }

    /// The next one of the plan that is not there.
    fn planned(&mut self, store: &FineStore) -> Option<Job> {
        loop {
            if let Some(job) = self.plan.jobs.pop_front() {
                if self.has(store, job.key) {
                    continue;
                }
                return Some(job);
            }
            let (set, image) = match self.plan.images.front() {
                Some(&(set, image)) => (set, Some(image)),
                None => (*self.plan.sets.front()?, None),
            };
            let known = self.known(set);
            // (it is being read)
            let known = known.get()?;
            match image {
                Some(_) => _ = self.plan.images.pop_front(),
                None => _ = self.plan.sets.pop_front(),
            }
            let Some(known) = known else { continue };
            let parts: Vec<(u32, u32)> = match image {
                Some(image) => known.families.find(image).map(|f| f.1.parts.clone()).unwrap_or_default(),
                None => known.families.families.iter().flat_map(|f| f.parts.iter().copied()).collect(),
            };
            self.plan.add(set, parts);
        }
    }

    /// A view is gathered now, which waits so long for what is missing.
    pub fn begin_view(&mut self, wait: Wait) {
        self.patience.begin(wait, Instant::now());
        self.scouting = self.patience.until.is_some() && self.full.is_some() && !self.memory.little;
        self.start_view();
    }

    fn start_view(&mut self) {
        (self.lacks, self.blurred) = (false, false);
        self.urgent.clear();
    }

    /// The view is gathered. `true`: something is missing in it. It has come meanwhile, or the time is up, and
    /// everything has to be gathered again.
    pub fn wait(&mut self, store: &mut FineStore, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        let scouting = std::mem::take(&mut self.scouting);
        let Some(until) = self.patience.until.filter(|_| scouting) else { return false };
        if !self.lacks && !(self.patience.sharp && self.blurred) {
            return false;
        }
        let begun = Instant::now();
        if begun >= until {
            // (what was left out is drawn from the originals then)
            self.frame += 1;
            return std::mem::take(&mut self.lacks);
        }
        self.needed_now();
        self.hand_on(store, true);
        loop {
            let left = until.saturating_duration_since(Instant::now()).min(Duration::from_millis(2));
            match self.results.recv_timeout(left) {
                Ok(done) => self.arrive(done),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            let new: Vec<Done> = self.results.try_iter().collect();
            new.into_iter().for_each(|done| self.arrive(done));
            self.now = Instant::now();
            if self.put_on(store, device, queue, UPLOAD_WAITING) > 0 {
                // (or all of it would be kept in the machine's memory until the picture is drawn)
                queue.submit([]);
            }
            let settled = |k: &Key| self.has(store, *k) || matches!(self.states.get(k), Some(State::Later(_)));
            if self.now >= until || self.urgent.iter().all(settled) && self.sets.values().all(|s| s.get().is_some()) {
                break;
            }
        }
        let took = begun.elapsed();
        self.patience.spend(took);
        if let Some(late) = &mut self.late {
            late.wait(took);
        }
        // the same frame begins anew
        self.frame += 1;
        self.asked.clear();
        self.scouting = true;
        self.start_view();
        true
    }

    /// The HD picture, if it is there; `first`: the first one of its animation.
    fn shown(&mut self, store: &mut FineStore, set: u32, image: u32, first: u32, family: &Family) -> Option<Shown> {
        let full = self.full? && self.grades.full[kind(set)];
        let full = match self.show(store, set, family, full) {
            Show::Full => true,
            Show::Half => false,
            Show::Original => return None,
        };
        match self.states.get(&Key { set, first, full }) {
            Some(State::Ready(r)) => r.pictures.get((image - first) as usize).copied().flatten(),
            _ => None,
        }
    }

    /// What a thing is drawn from in this frame. Keeps its pictures on the card, and asks for those that are missing.
    fn show(&mut self, store: &mut FineStore, set: u32, family: &Family, wanted: bool) -> Show {
        let before = self.things.get(&(set, family.id));
        if let Some((show, comes, known)) = before.filter(|t| t.frame == self.frame).map(|t| (t.show, t.comes, was_original(t.last, t.just_now))) {
            self.note(show, comes, known);
            return show;
        }
        let (last, since, just_now) = match before {
            Some(t) => (t.last, t.sharper, t.just_now && t.frame + 1 == self.frame || self.now.saturating_duration_since(t.seen) < JUST_NOW),
            None => (None, None, false),
        };
        let (show, ask) = match wanted || self.small.full[kind(set)] {
            true => choose(wanted, self.there(store, set, family, true), self.there(store, set, family, false)),
            false => (Show::Original, None),
        };
        let comes = ask.is_some() && show != Show::Full && !self.memory.little;
        let sharper = match (last.filter(|_| just_now), show) {
            (Some(Show::Half), Show::Full) => Some(since.unwrap_or(self.now)),
            (Some(Show::Full), Show::Full) => since.filter(|s| self.now.saturating_duration_since(*s) < SHARPER),
            _ => None,
        };
        // (the full one of something that is there in small makes only those wait who have gone elsewhere)
        let known = was_original(last, just_now);
        let urgent = comes && self.scouting && (show == Show::Original && !known || self.patience.sharp);
        self.note(show, comes, known);
        for full in [true, false] {
            let kept = ask == Some(full) || show == if full { Show::Full } else { Show::Half };
            for &(first, count) in family.parts.iter().filter(|_| kept) {
                let key = Key { set, first, full };
                match self.states.get_mut(&key) {
                    Some(State::Ready(r)) if r.is_there(store) => {
                        r.seen = self.now;
                        for o in &r.on {
                            store.alive(o.layer, o.age);
                        }
                    }
                    Some(State::Absent) => {}
                    _ => {
                        if urgent && ask == Some(full) {
                            self.urgent.insert(key);
                        }
                        if self.asked.insert(key) {
                            self.missing.push(Job { key, count, why: Why::Seen });
                        }
                    }
                }
            }
        }
        let thing = Thing { frame: self.frame, show, comes, last, just_now, sharper, seen: self.now, pixels: family.pixels, kind: kind(set) };
        self.things.insert((set, family.id), thing);
        show
    }

    /// `known`: [`was_original`]. To wait for that again in every picture would only make all of them late.
    fn note(&mut self, show: Show, comes: bool, known: bool) {
        match show {
            Show::Original if known && !self.patience.sharp => {}
            Show::Original if comes => (self.comes, self.lacks) = (true, true),
            Show::Half if comes => self.blurred = true,
            _ => {}
        }
    }

    fn there(&self, store: &FineStore, set: u32, family: &Family, full: bool) -> There {
        let mut there = There::All;
        for &(first, _) in &family.parts {
            match self.states.get(&Key { set, first, full }) {
                Some(State::Ready(r)) if r.is_there(store) => {}
                Some(State::Absent) => {}
                Some(State::Later(until)) if *until > self.now => return There::NoRoom,
                _ => there = There::Missing,
            }
        }
        there
    }

    /// Pictures did not fit on the card: room is made where hardly anything of a layer is still in the view, or
    /// small ones have to do for the full ones, and the originals for those.
    fn no_room(&mut self, store: &mut FineStore, full: bool) {
        let grades = if full { &mut self.grades } else { &mut self.small };
        if !grades.refuse(self.now) {
            return;
        }
        let mut alive: HashMap<u32, u64> = HashMap::new();
        for state in self.states.values() {
            let State::Ready(r) = state else { continue };
            if self.now.duration_since(r.seen) < RECENT && r.is_there(store) {
                for o in &r.on {
                    *alive.entry(o.layer).or_default() += o.pixels;
                }
            }
        }
        let page = u64::from(PAGE) * u64::from(PAGE);
        let mut empty = store.layers(full);
        empty.retain(|l| alive.get(l).copied().unwrap_or(0) < page / 3);
        log::debug!("HD graphics: no room for {:?} pixels (full: {full}), {} layers are nearly empty", grades.need, empty.len());
        if empty.is_empty() {
            grades.lower();
        }
        for layer in empty {
            store.clear(layer);
        }
    }

    /// Once per frame, before anything is asked for: put what has arrived on
    /// the card and hand on what was missing in the last frame. `scale`:
    /// screen pixels per game pixel of the nearest view.
    pub fn update(&mut self, store: &mut FineStore, device: &wgpu::Device, queue: &wgpu::Queue, scale: f32) {
        store.begin_frame();
        // what the last frame has shown
        for t in self.things.values_mut().filter(|t| t.frame >= self.begun) {
            if let Some(late) = &mut self.late {
                late.originals += u32::from(t.show == Show::Original && t.comes);
                late.small += u32::from(t.show == Show::Half && t.comes);
                late.changed += u32::from(t.just_now && t.last == Some(Show::Original) && t.show != Show::Original);
            }
            (t.last, t.just_now) = (Some(t.show), true);
        }
        let passed = self.now.elapsed();
        (self.now, self.frame, self.scouting) = (Instant::now(), self.frame + 1, false);
        self.begun = self.frame;
        self.patience.rest(passed);
        if let Some(line) = self.late.as_mut().and_then(|l| l.frame(self.now)) {
            log::info!("{line}");
        }
        if self.memory.look(Instant::now(), wusel_map::memory::free) {
            log::warn!("HD graphics: less than {TOO_LITTLE} MB of memory are free, so the original pictures are drawn");
            self.give_back(store, device);
        }
        if self.memory.over {
            return;
        }
        self.full = match crate::options::value("hd_graphics") {
            0 => None,
            _ => Some(scale > NEAR && self.may_be_full()),
        };
        if self.full.is_some() && std::mem::take(&mut self.plan.grow) {
            let needs = u32::try_from(store.most_bytes() >> 20).unwrap_or(u32::MAX).saturating_add(LITTLE);
            if wusel_map::memory::free().is_none_or(|mb| mb > needs) {
                store.grow_whole(device, queue);
            }
        }
        let now = self.now;
        self.things.retain(|_, t| now.duration_since(t.seen) < RECENT);
        let mut need = [0; 3];
        for t in self.things.values() {
            need[t.kind] += t.pixels;
        }
        // (between the pictures there are gaps)
        self.grades.look(store.extra_pixels() / 10 * 7, need);
        // (a quarter of the pixels, and what their borders take)
        let sharp: [bool; 3] = self.grades.full.map(|full| full && self.full == Some(true));
        let taken: u64 = need.iter().zip(sharp).filter(|n| n.1).map(|n| n.0).sum();
        let rest = std::array::from_fn(|k| if sharp[k] { 0 } else { need[k] / 3 });
        self.small.look((store.pixels() / 10 * 7).saturating_sub(taken), rest);
        let new: Vec<Done> = self.results.try_iter().collect();
        new.into_iter().for_each(|done| self.arrive(done));
        self.needed_now();
        self.put_on(store, device, queue, UPLOAD);
        self.hand_on(store, false);
        if !(self.asked.is_empty() && self.arrived.is_empty()) {
            let small = self.asked.iter().filter(|k| !k.full).count();
            let (asked, busy, arrived) = (self.asked.len(), self.taken.len(), self.arrived.len());
            let mb = store.bytes() >> 20;
            log::trace!(
                "HD graphics: {asked} animations missing ({small} small), {busy} being loaded, {arrived} arrived, {mb} MB on the card"
            );
        }
        self.asked.clear();
    }

    /// What came early and has been asked for since goes before all that nobody needs yet.
    fn needed_now(&mut self) {
        for done in std::mem::take(&mut self.early) {
            if self.asked.contains(&done.key) { self.arrived.push_back(done) } else { self.early.push_back(done) }
        }
    }

    /// The threads have loaded something.
    fn arrive(&mut self, done: Done) {
        match done.why {
            Why::Seen => self.arrived.push_back(done),
            _ if self.asked.contains(&done.key) => self.arrived.push_back(done),
            _ => self.early.push_back(done),
        }
    }

    /// Puts on the card what has arrived, up to about so many bytes: first what is in the view. So many it was.
    fn put_on(&mut self, store: &mut FineStore, device: &wgpu::Device, queue: &wgpu::Queue, most: usize) -> usize {
        let (mut sent, mut refused) = (0, [false; 2]);
        'all: loop {
            if let Some(mut going) = self.going.take() {
                // (its places are not to be given to others meanwhile)
                let kept = going.ready.on.iter().fold(true, |kept, o| store.alive(o.layer, o.age) && kept);
                while kept && let (Some(p), Some(&spot)) = (going.pictures.get(going.sent), going.spots.get(going.sent)) {
                    let bytes = p.picture.bytes();
                    if sent > 0 && sent + bytes > most {
                        self.going = Some(going);
                        break 'all;
                    }
                    store.write(queue, &p.picture, spot);
                    (sent, going.sent) = (sent + bytes, going.sent + 1);
                }
                self.offered.remove(&going.key);
                self.taken.remove(&going.key);
                if kept {
                    self.states.insert(going.key, State::Ready(going.ready));
                }
            }
            let (done, ahead) = match self.arrived.pop_front() {
                Some(done) => (done, false),
                None => match self.early.pop_front() {
                    Some(done) => (done, true),
                    None => break,
                },
            };
            let key = done.key;
            // (it was loaded for two reasons)
            let state = match self.has(store, key) {
                true => None,
                false => match place_all(store, device, queue, done, ahead, self.now) {
                    Ok(going) => {
                        self.going = Some(going);
                        continue;
                    }
                    Err(state) => Some(state),
                },
            };
            self.offered.remove(&key);
            self.taken.remove(&key);
            match state {
                Some(State::Later(_)) if ahead => self.crowd(key.full),
                Some(state) => {
                    refused[usize::from(key.full)] |= matches!(state, State::Later(_));
                    self.states.insert(key, state);
                }
                None => {}
            }
        }
        if let Some(late) = self.late.as_mut().filter(|_| sent > 0) {
            late.sent(sent);
        }
        for full in [true, false] {
            if refused[usize::from(full)] {
                self.no_room(store, full);
            }
        }
        sent
    }

    /// There is no room for what nobody needs yet.
    fn crowd(&mut self, full: bool) {
        self.crowded[usize::from(full)] = Some(self.now);
        if !full {
            log::debug!("HD graphics: no more room for small pictures ahead, {} sets and {} animations are left out", self.plan.sets.len(), self.plan.jobs.len());
            self.plan = Plan::default();
        }
    }

    /// Hands to the threads what is missing. `more`: the same frame goes on. Else only what was asked for in the last
    /// one: things that have left the view need not be loaded any more.
    fn hand_on(&mut self, store: &FineStore, more: bool) {
        if self.memory.little {
            self.missing.clear();
            self.shared.page.store(usize::MAX, Relaxed);
            (self.plan, self.near) = (Plan::default(), None);
        }
        // (or the same would be read and thrown away at every look around)
        let crowded = self.crowded.map(|t| t.is_some_and(|t| self.now.saturating_duration_since(t) < PAUSE * 5));
        let fits = |j: &Job| !crowded[usize::from(j.key.full)];
        if let Some(near) = &mut self.near {
            near.retain(fits);
        }
        // (what threads have read meanwhile is needed for the plan, which needs all of this)
        let (shared, mut plan) = (self.shared.clone(), Vec::new());
        let waiting = shared.queue.lock().unwrap_or_else(PoisonError::into_inner).later.len();
        if self.full.is_some() && self.small.full[0] && self.early.len() < EARLY {
            plan.extend((waiting..LATER).map_while(|_| self.planned(store)));
        }
        let mut q = shared.queue.lock().unwrap_or_else(PoisonError::into_inner);
        let old = std::mem::take(&mut q.jobs);
        for job in &old {
            self.offered.remove(&job.key);
        }
        self.taken.extend(self.offered.drain());
        if more {
            self.missing.extend(old.into_iter().filter(|j| self.asked.insert(j.key)));
        }
        // first the small ones: they stand in where there is no room
        self.missing.sort_by_key(|j| j.key.full);
        q.jobs.extend(self.missing.drain(..).rev().filter(|j| !self.taken.contains(&j.key)));
        self.offered.extend(q.jobs.iter().map(|j| j.key));
        if let Some(mut near) = self.near.take() {
            q.later.retain(|j| j.why == Why::Later);
            near.retain(|j| !self.taken.contains(&j.key) && !self.early.iter().any(|d| d.key == j.key));
            for job in near.into_iter().rev() {
                q.later.push_front(job);
            }
        }
        q.later.extend(plan);
        q.later.retain(|j| fits(j) && !self.asked.contains(&j.key));
        drop(q);
        shared.wake.notify_all();
    }

    /// Something in the view just drawn is still to come.
    pub fn busy(&self) -> bool {
        let asked = || !self.asked.is_empty() && !self.memory.little;
        self.full.is_some() && (asked() || !self.arrived.is_empty() || self.going.is_some() || self.sets.values().any(|s| s.get().is_none()))
    }

    /// There is no more HD in this match.
    fn give_back(&mut self, store: &mut FineStore, device: &wgpu::Device) {
        self.full = None;
        self.shared.stop();
        self.states.clear();
        self.things.clear();
        self.arrived.clear();
        self.early.clear();
        (self.going, self.near, self.plan) = (None, None, Plan::default());
        (self.missing, self.asked) = Default::default();
        store.give_back(device);
    }
}

impl Drop for Hd {
    fn drop(&mut self) {
        self.shared.stop();
    }
}

/// What has to be known of a set's own pictures to draw HD ones in their place.
struct Known {
    families: Families,
    /// For each picture: it is stored twice as large as it is drawn.
    half: Vec<bool>,
}

impl Known {
    fn read(gfx: &Path, set: u32, most: u64) -> Option<Self> {
        let gfx = GfxFile::open(gfx, set).ok()?;
        let half = (0..gfx.len()).map(|i| Original::read(&gfx, i).is_some_and(|o| o.half)).collect();
        Some(Self { families: Families::read(&gfx, most), half })
    }
}

/// HD graphics for the views of other games, whose things can look like those here: a look names
/// its pictures by set and number.
struct ForLooks {
    hd: Hd,
}

impl Finer for ForLooks {
    fn update(&mut self, store: &mut FineStore, device: &wgpu::Device, queue: &wgpu::Queue, scale: f32) {
        self.hd.update(store, device, queue, scale);
    }

    fn get(&mut self, store: &mut FineStore, which: InFiles, color: [u8; 3]) -> Option<Fine> {
        let InFiles { set, number } = which;
        if self.hd.full.is_none() || !may_be_finer(set, number as usize) {
            return None;
        }
        if large(which).is_some() {
            return Some(self.hd.shown(store, set, number, number, &Family::alone(number))?.fine);
        }
        let known = self.hd.known(set);
        let known = known.get()?.as_ref()?;
        let (first, family) = known.families.find(number)?;
        let k = if *known.half.get(number as usize)? { 2.0 } else { 1.0 };
        let Shown { fine, coloured } = self.hd.shown(store, set, number, first, &family)?;
        let [r, g, b] = color;
        let team = if coloured && is_player_colored(set) { [r, g, b, 255] } else { fine.team };
        Some(Fine { size: fine.size.map(|v| v * k), offset: fine.offset.map(|v| v * k), team, ..fine })
    }

    fn is_busy(&self) -> bool {
        self.hd.busy()
    }
}

/// For the views of other games, as long as HD graphics are there and wanted. `views`: so many of
/// a match may want them; they share the memory.
pub fn for_looks(views: usize) -> Option<Maker> {
    if !on() {
        return None;
    }
    let gfx = wusel_formats::install::resolve(&files::folder(GameId::S4)?.join("Gfx"));
    Some(Arc::new(move |device| {
        let form = Form::of(device);
        let budget = budget(crate::options::value("hd_memory"), device.adapter_info().device_type) / views.max(1) as u64;
        log::info!("HD graphics for the look of another game: up to {} MB on the card, {form:?}", budget >> 20);
        let hd = Hd::new(&gfx, form, true)?;
        Some((Box::new(ForLooks { hd }), budget))
    }))
}

/// First picture and length of the animation a picture belongs to; `all`: so many are in the set.
fn animation(starts: &[u32], all: u32, image: u32) -> Option<(u32, u32)> {
    if image >= all {
        return None;
    }
    let next = starts.partition_point(|&s| s <= image);
    if next == 0 || starts.len() < 2 {
        return Some((image, 1));
    }
    let end = starts.get(next).copied().unwrap_or(all).min(all);
    Some((starts[next - 1], end - starts[next - 1]))
}

/// First pictures of a set's animations, in order.
fn animation_starts(gfx: &GfxFile) -> Vec<u32> {
    let slots = gfx.dil.as_ref().map_or(0, |d| d.len());
    let mut v: Vec<u32> = (0..slots).filter_map(|s| Some(gfx.layer_frames(s)?.0 as u32)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Places for a whole animation, or for nothing of it: then what is known of it from now on. Where there are small
/// ones, too, the full ones are not given the last room. `ahead`: nobody needs it yet.
fn place_all(store: &mut FineStore, device: &wgpu::Device, queue: &wgpu::Queue, done: Done, ahead: bool, now: Instant) -> Result<Going, State> {
    let Done { key, pictures, .. } = done;
    let there: Vec<&Picture> = pictures.iter().flatten().map(|p| &p.picture).collect();
    if there.is_empty() {
        return Err(State::Absent);
    }
    let Some(spots) = store.place(device, queue, &there, key.full, ahead) else { return Err(State::Later(now + PAUSE)) };
    let mut on: Vec<On> = Vec::new();
    for (p, spot) in there.iter().zip(&spots) {
        let pixels = u64::from(p.size[0]) * u64::from(p.size[1]);
        match on.iter_mut().find(|o| (o.layer, o.age) == (spot.layer, spot.age)) {
            Some(o) => o.pixels += pixels,
            None => on.push(On { layer: spot.layer, age: spot.age, pixels }),
        }
    }
    let mut places = spots.iter();
    let shown = pictures.iter().map(|p| {
        let (p, spot) = (p.as_ref()?, places.next()?);
        Some(Shown {
            fine: Fine { layer: spot.layer, uv: spot.uv(p.inner), size: p.size, offset: p.offset, team: [0; 4] },
            coloured: p.picture.mask.is_some(),
        })
    });
    let ready = Ready { pictures: shown.collect(), on, seen: now };
    Ok(Going { key, pictures: pictures.into_iter().flatten().collect(), spots, sent: 0, ready })
}

/// A file nobody can read costs its own pictures, not the thread that reads all the others. (The panic is reported.)
fn guarded<T>(read: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(read)).ok()
}

impl Shared {
    /// The threads end, and the opened files with them.
    fn stop(&self) {
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.jobs.clear();
        q.later.clear();
        q.stop = true;
        drop(q);
        self.sets.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.wake.notify_all();
    }

    /// `helps`: also with what nobody needs yet.
    fn work(&self, folder: &HdFolder, send: &Sender<Done>, helps: bool) {
        loop {
            let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
            let job = loop {
                if q.stop {
                    return;
                }
                if let Some(j) = q.jobs.pop() {
                    break j;
                }
                let page = self.page.load(Relaxed);
                if page == usize::MAX {
                    if let Some(j) = q.later.pop_front_if(|_| helps) {
                        break j;
                    }
                    q = self.wake.wait(q).unwrap_or_else(|e| e.into_inner());
                    continue;
                }
                self.page.store(page + 1, Relaxed);
                drop(q);
                let more = || self.set(folder, SLOW_SET).get().and_then(|s| s.as_ref()).is_some_and(|(s, _)| s.prepare(page));
                if !guarded(more).unwrap_or_default() {
                    self.page.store(usize::MAX, Relaxed);
                }
                q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
            };
            drop(q);
            // (without an answer it would count as on its way for ever, and every picture would wait for it)
            let pictures = guarded(|| self.load(folder, &job)).unwrap_or_default();
            if send.send(Done { key: job.key, why: job.why, pictures }).is_err() {
                return;
            }
        }
    }

    fn load(&self, folder: &HdFolder, job: &Job) -> Vec<Option<Loaded>> {
        let Key { set, first, full } = job.key;
        if let Some(own) = large(InFiles { set, number: first }) {
            return vec![self.own(own, u32::from(!full))];
        }
        let cell = self.set(folder, set);
        let Some(Some((sprites, from_full))) = cell.get() else { return Vec::new() };
        // the small one is the second level of the full one
        let leave_out = u32::from(!full && *from_full);
        let ready = |image: u32, s: Sprite| {
            let s = if crate::foam::is(set, image as usize) { crate::foam::soft(&s, LEVELS + leave_out)? } else { s };
            self.convert(s, leave_out)
        };
        let load = |image: u32| match sprites.load(image as usize, LEVELS + leave_out).map(|s| s.map(|s| ready(image, s))) {
            Ok(None) => None,
            Ok(Some(Ok(l))) => Some(l),
            Ok(Some(Err(e))) | Err(e) => {
                log::warn!("HD graphics: set {set}, picture {image}: {e}");
                None
            }
        };
        (first..first + job.count).map(load).collect()
    }

    /// A building of our own, drawn with twice the detail.
    fn own(&self, picture: &wusel_drawings::Picture, leave_out: u32) -> Option<Loaded> {
        let wusel_drawings::Pixels { width, height, rgba } = picture.read()?;
        let place = Placement {
            offset: picture.origin.map(|v| v as f32 / -2.0),
            size: [width, height].map(|v| v as f32 / 2.0),
            detail: 2.0,
        };
        let sprite = Sprite::made(&wusel_formats_hd::picture::Picture { width, height, rgba }, LEVELS + leave_out, place);
        self.convert(sprite, leave_out).ok()
    }

    /// A set, opened.
    fn set(&self, folder: &HdFolder, set: u32) -> Opened {
        let cell = {
            let mut sets = self.sets.lock().unwrap_or_else(|e| e.into_inner());
            sets.entry(set).or_default().clone()
        };
        cell.get_or_init(|| guarded(|| self.open(folder, set)).flatten());
        cell
    }

    /// The pictures of a set: the full ones, else the small ones.
    fn open(&self, folder: &HdFolder, set: u32) -> Option<(Sprites, bool)> {
        let started = Instant::now();
        let own = GfxFile::open(&self.gfx, set).ok()?;
        let other = partner(set).and_then(|n| GfxFile::open(&self.gfx, n).ok());
        for &size in &self.sizes {
            match Sprites::open(folder, size, &own, other.as_ref()) {
                Ok(s) => {
                    log::debug!("HD graphics: set {set} ({size:?}) opened in {:?}", started.elapsed());
                    return Some((s, size == Size::Full));
                }
                // (nothing is wrong: the set is drawn as it was)
                Err(e) => log::debug!("HD graphics: no set {set} ({size:?}): {e}"),
            }
        }
        None
    }

    /// Without the first `leave_out` levels.
    fn convert(&self, mut s: Sprite, leave_out: u32) -> wusel_formats_hd::Result<Loaded> {
        s.leave_out(leave_out as usize);
        let size = [s.levels[0].width, s.levels[0].height];
        let (r, k) = (s.inner, 1.0 / (1u32 << leave_out) as f32);
        let (inner, offset, drawn) = ([r.x, r.y, r.w, r.h].map(|v| v as f32 * k), s.place.offset, s.place.size);
        let picture = match self.form {
            Form::Blocks => Picture { size, levels: s.levels.iter().map(|l| l.blocks().to_vec()).collect(), mask: s.mask },
            Form::Pixels => {
                let (levels, mask) = s.unpacked()?;
                Picture { size, levels, mask }
            }
        };
        Ok(Loaded { picture, inner, offset, size: drawn })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animations_are_loaded_whole() {
        let of = |image| animation(&[0, 4, 10], 12, image);
        assert_eq!([0, 3, 4, 9, 11, 12].map(of), [Some((0, 4)), Some((0, 4)), Some((4, 6)), Some((4, 6)), Some((10, 2)), None]);
        // a set without a list of them
        assert_eq!(animation(&[], 12, 5), Some((5, 1)));
    }

    /// A house is loaded with all that moves on it, somebody with every direction.
    #[test]
    fn things_are_loaded_whole() {
        let count = |(_, count): (u32, u32)| u64::from(count);
        // scaffold, house, a puppet; the second one has nothing to build; the last animation belongs to nobody
        let starts = vec![0, 1, 2, 10, 11, 20];
        let jobs = [vec![Some(0), Some(1), None, Some(2)], vec![None, Some(10), Some(11)]];
        let houses = Families::join(starts.clone(), 25, true, jobs.clone().into_iter(), count, u64::MAX);
        let parts = |f: &Families, image| f.find(image).map(|(first, f)| (first, f.parts.clone(), f.pixels));
        assert_eq!(parts(&houses, 5), Some((2, vec![(1, 1), (2, 8)], 9)));
        assert_eq!(parts(&houses, 1), Some((1, vec![(1, 1), (2, 8)], 9)));
        assert_eq!(parts(&houses, 0), Some((0, vec![(0, 1), (1, 1), (2, 8)], 10)));
        assert_eq!(parts(&houses, 19), Some((11, vec![(10, 1), (11, 9)], 10)));
        assert_eq!(parts(&houses, 24), Some((20, vec![(20, 5)], 5)));
        assert_eq!(parts(&houses, 25), None);
        let people = Families::join(starts.clone(), 25, false, jobs.clone().into_iter(), count, u64::MAX);
        assert_eq!(parts(&people, 0), Some((0, vec![(0, 1), (1, 1), (2, 8)], 10)));
        assert_eq!(people.find(0).unwrap().1.id, people.find(9).unwrap().1.id);
        assert_ne!(people.find(0).unwrap().1.id, people.find(10).unwrap().1.id);
        // with little room only what is not too large; a scaffold without the rest then, too
        let some = Families::join(starts, 25, true, jobs.into_iter(), count, 9);
        assert_eq!(parts(&some, 5), Some((2, vec![(1, 1), (2, 8)], 9)));
        assert_eq!(parts(&some, 0), Some((0, vec![(0, 1)], 1)));
        assert_eq!(parts(&some, 19), Some((11, vec![(11, 9)], 9)));
    }

    #[test]
    fn nothing_is_drawn_half_sharp() {
        use There::{All, Missing, NoRoom};
        for other in [All, Missing, NoRoom] {
            assert_eq!(choose(true, All, other), (Show::Full, None));
            assert_eq!(choose(false, other, All), (Show::Half, None));
        }
        assert_eq!(choose(true, Missing, All), (Show::Half, Some(true)));
        assert_eq!(choose(true, Missing, Missing), (Show::Original, Some(true)));
        assert_eq!(choose(true, NoRoom, All), (Show::Half, None));
        assert_eq!(choose(true, NoRoom, Missing), (Show::Original, Some(false)));
        assert_eq!(choose(true, NoRoom, NoRoom), (Show::Original, None));
        assert_eq!(choose(false, All, Missing), (Show::Full, Some(false)));
        assert_eq!(choose(false, All, NoRoom), (Show::Full, None));
        assert_eq!(choose(false, Missing, Missing), (Show::Original, Some(false)));
    }

    /// All houses of a view have the same size of pictures, and so have all people.
    #[test]
    fn the_whole_view_is_as_sharp() {
        let mut g = Grades::default();
        let mut after = |need| {
            g.look(100, need);
            g.full
        };
        assert_eq!(after([0, 0, 0]), [true; 3]);
        assert_eq!(after([60, 30, 5]), [true; 3]);
        assert_eq!(after([60, 45, 5]), [true, false, true], "too many people");
        assert_eq!(after([60, 35, 5]), [true, false, true], "they do not come back at once");
        assert_eq!(after([60, 30, 5]), [true; 3]);
        assert_eq!(after([101, 30, 5]), [false, true, true]);
        assert_eq!(after([70, 0, 0]), [true; 3]);
        // the card was full sooner than thought, for more than a moment
        let start = Instant::now();
        assert!(!g.refuse(start) && !g.refuse(start + PAUSE));
        assert!(!g.refuse(start + PAUSE * 9), "another time");
        assert!(!g.refuse(start + PAUSE * 10) && !g.refuse(start + PAUSE * 11) && g.refuse(start + PAUSE * 12));
        g.lower();
        g.look(100, [70, 0, 0]);
        assert_eq!((g.limit, g.full), (Some(63), [false, true, true]));
        g.look(100, [20, 0, 0]);
        assert_eq!((g.limit, g.full), (None, [true; 3]));
    }

    #[test]
    fn nobody_waits_twice_for_the_same() {
        assert!(was_original(Some(Show::Original), true));
        assert!(!was_original(Some(Show::Original), false), "it has been away");
        assert!(!was_original(None, true), "it is new in the view");
        assert!(!was_original(Some(Show::Half), true));
    }

    #[test]
    fn a_broken_file_does_not_end_the_thread() {
        assert_eq!(guarded(|| 7), Some(7));
        let none: [u8; 0] = [];
        assert_eq!(guarded(|| none[std::hint::black_box(3)]), None);
    }

    /// Waiting takes a quarter of the time at most, however often somebody jumps about.
    #[test]
    fn the_picture_does_not_wait_for_long() {
        let now = Instant::now();
        let mut p = Patience { spare: Duration::ZERO, until: None, sharp: false };
        let waits = |p: &mut Patience, wait| {
            p.begin(wait, now);
            p.until.map_or(Duration::ZERO, |t| t - now)
        };
        assert_eq!(waits(&mut p, Wait::First), Patience::FIRST);
        assert!(p.sharp);
        assert_eq!(waits(&mut p, Wait::Jump), Duration::ZERO, "nothing is spare yet");
        p.rest(Duration::from_millis(80));
        assert_eq!(waits(&mut p, Wait::Little), Duration::from_millis(20));
        assert!(!p.sharp);
        p.rest(Duration::from_secs(60));
        assert_eq!(waits(&mut p, Wait::Little), Patience::LITTLE);
        assert_eq!(waits(&mut p, Wait::Jump), Patience::JUMP);
        assert_eq!(waits(&mut p, Wait::Shared), Patience::SHARED, "others play along");
        assert_eq!(waits(&mut p, Wait::Not), Duration::ZERO);
        p.spend(Duration::from_millis(300));
        assert_eq!(waits(&mut p, Wait::Jump), Duration::from_millis(100));
        p.spend(Duration::from_secs(9));
        assert_eq!(p.spare, Duration::ZERO);
    }

    #[test]
    fn what_is_shared_is_loaded_ahead_once() {
        let mut plan = Plan::default();
        plan.add(10, vec![(1, 1), (2, 8), (0, 1), (1, 1), (2, 8)]);
        plan.add(11, vec![(1, 1)]);
        let jobs: Vec<_> = plan.jobs.iter().map(|j| (j.key.set, j.key.first, j.count)).collect();
        assert_eq!(jobs, [(10, 1, 1), (10, 2, 8), (10, 0, 1), (11, 1, 1)]);
        assert!(plan.jobs.iter().all(|j| !j.key.full && j.why == Why::Later));
    }

    #[test]
    fn late_pictures_are_counted() {
        let start = Instant::now();
        let ms = |n| start + Duration::from_millis(n);
        let mut late = Late::new(start);
        assert!([0, 16, 41, 91].into_iter().all(|t| late.frame(ms(t)).is_none()));
        assert_eq!((late.frames, late.slow, late.longest), (3, [2, 1], Duration::from_millis(50)));
        late.wait(Duration::from_millis(7));
        late.sent(3 << 20);
        let line = late.frame(ms(10_000)).unwrap();
        assert!(line.contains("4 frames, 3 over 20 ms, 2 over 33 ms, longest 9909 ms"), "{line}");
        assert!(line.contains("1 waits, 7 ms, longest 7 ms; 3 MB to the card, most 3072 KB"), "{line}");
        assert_eq!((late.frames, late.last, late.since), (0, Some(ms(10_000)), ms(10_000)));
    }

    #[test]
    fn little_memory_ends_hd_and_a_moment_of_it_does_not() {
        let start = Instant::now();
        let mut w = Watch::default();
        // (second, MB free, everything goes, nothing more is loaded)
        let story = [(0, 900, false, false), (1, 250, false, true), (2, 100, false, true), (3, 100, false, true), (4, 400, false, false),
            (5, 100, false, true), (6, 90, false, true), (7, 80, true, true)];
        for (at, free, goes, little) in story {
            assert_eq!(w.look(start + LOOK * at, || Some(free)), goes, "second {at}");
            assert_eq!(w.little, little, "second {at}");
        }
        assert!(w.over && !w.look(start + LOOK * 9, || panic!("it is over for this match")));
        // systems that do not say it
        let mut w = Watch::default();
        assert!((0..9).all(|n| !w.look(start + LOOK * n, || None) && !w.little));
    }

    #[test]
    fn small_devices_give_less() {
        use wgpu::DeviceType::{DiscreteGpu, IntegratedGpu};
        assert_eq!([1000, 1900, 4000, 0].map(|half| by_itself(true, IntegratedGpu, half)), [64, 128, 128, 128]);
        assert_eq!([1000, 1900, 8000, 0].map(|half| by_itself(false, IntegratedGpu, half)), [64, 128, 256, 256]);
        assert_eq!(by_itself(false, DiscreteGpu, 1900), 512);
    }

    /// What another game shows as a house, a settler or a tree of Settlers IV is replaced by the same
    /// thing in the same place, as large as in the files.
    #[test]
    fn looks_get_the_same_things_finer() {
        let (Some(game), Some(_)) = (files::folder(GameId::S4), folder()) else { return };
        let Ok(gpu) = crate::gpu::Gpu::new(None, crate::gpu::Gpu::instance(None)) else { return };
        let gfx = wusel_formats::install::resolve(&game.join("Gfx"));
        let hd = Hd::new(&gfx, Form::of(&gpu.device), false).unwrap();
        let mut looks = ForLooks { hd };
        let mut store = FineStore::new(&gpu.device, 64 << 20);
        let sets: Vec<GfxFile> = [10, 11, 20, 21].into_iter().map(|set| GfxFile::open(&gfx, set).unwrap()).collect();
        // (the first ones that are large enough to compare)
        let large = |g: &GfxFile| (0..g.len()).find(|&i| Original::read(g, i).is_some_and(|o| o.width.min(o.height) >= 24));
        let things: Vec<_> = sets.iter().map(|g| (g, large(g).unwrap())).collect();
        let since = Instant::now();
        loop {
            looks.update(&mut store, &gpu.device, &gpu.queue, 1.0);
            let ask = |&(g, i): &(&GfxFile, usize)| looks.get(&mut store, InFiles { set: g.number, number: i as u32 }, [1, 2, 3]);
            let got: Vec<_> = things.iter().map(ask).collect();
            if looks.is_busy() && since.elapsed().as_secs() < 60 {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }
            for ((g, i), fine) in things.iter().zip(got) {
                let what = format!("picture {i} of set {}", g.number);
                let (fine, o) = (fine.expect(&what), Original::read(g, *i).unwrap());
                // (finer ones have their shadow beside them)
                let [near, size] = [[-o.left as f32, -o.top as f32], [o.width as f32, o.height as f32]];
                for k in 0..2 {
                    assert!((fine.offset[k] - near[k]).abs() < 0.25 * size[k] + 4.0, "{what}: {fine:?}, {near:?} {size:?}");
                    let beyond = fine.offset[k] + fine.size[k] - near[k] - size[k];
                    assert!((-0.25 * size[k] - 4.0..size[k]).contains(&beyond), "{what}: {fine:?}, {near:?} {size:?}");
                }
                assert!(fine.team[3] == 0 || fine.team == [1, 2, 3, 255], "{what}");
            }
            break;
        }
    }

    /// Those next to the game come first; whoever switches them off sees none,
    /// wherever they are, and still finds them on the page.
    #[test]
    fn switched_off_is_off_everywhere() {
        let own = std::env::temp_dir().join(format!("wusel-hd-{}", std::process::id()));
        let (game, handed) = (own.join("game"), own.join("handed"));
        let installed = game.join("Plugins/HDPatch");
        for folder in [&installed, &handed] {
            std::fs::create_dir_all(folder.join("paks-lite")).unwrap();
        }
        let root = |f: Option<&HdFolder>| f.map(|f| f.root.clone());

        let mut p = Place::default();
        assert_eq!(root(p.used(|| vec![game.clone()])), Some(installed.clone()));
        p.set(Vec::new(), false);
        assert_eq!(root(p.used(|| vec![game.clone()])), None);
        assert_eq!(root(p.there(|| vec![game.clone()])), Some(installed.clone()));
        p.set(vec![handed.clone()], true);
        assert_eq!(root(p.used(|| vec![game.clone()])), Some(installed.clone()));
        // a game without any
        p.set(Vec::new(), true);
        assert_eq!(root(p.used(Vec::new)), None);
        p.set(vec![handed.clone()], true);
        assert_eq!(root(p.used(Vec::new)), Some(handed));
        // a copy of the game without them: those of the original
        p.set(Vec::new(), true);
        assert_eq!(root(p.used(|| vec![own.join("copy"), game.clone()])), Some(installed));
        std::fs::remove_dir_all(own).unwrap();
    }
}
