//! The community's HD graphics from the player's own installation, drawn in
//! place of the originals.
//!
//! [`Hd::get`] answers for one picture: with the HD one if it is on the card,
//! else with nothing, and then the original is drawn as ever. What was asked
//! for and is missing is loaded by worker threads, whole animations at a time
//! so that a walk never mixes old and new pictures, and put on the card a few
//! at a time ([`Hd::update`], once per frame). The main thread never waits.
//!
//! The full pictures have twice the originals' detail and are drawn at every
//! zoom that shows any of it. Where the card has no room for all of them, and
//! farther out, small ones do: half the size, a quarter of the memory. They
//! are made here from the full ones, which is nearer to those than the
//! installation's own small files are; these serve only where there is
//! nothing else.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use wusel_formats::gfx::{GfxFile, is_player_colored, player_color};
use wusel_formats_hd::folder::{HdFolder, Size};
use wusel_formats_hd::place::{Original, partner};
use wusel_formats_hd::sprites::{Sprite, Sprites};
use wusel_gpu::fine::{Fine, FineStore, Form, LEVELS, Picture};
use wusel_gpu::sprite::{NO_PAGE, SpriteRef};
use wusel_ui::text::Quickly;

/// Bytes put on the card in one frame.
const UPLOAD: usize = 4 << 20;
/// How long not to ask again for something there was no room for.
const PAUSE: Duration = Duration::from_secs(2);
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
    used.into_iter().chain(wusel_match::files::folders(wusel_match::GameId::S4)).collect()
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
        _ if cfg!(target_os = "android") => 128,
        _ if card == wgpu::DeviceType::DiscreteGpu => 512,
        _ => 256,
    };
    mb << 20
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

/// The interface's sets stay the originals: they are drawn 1:1.
fn drawn_in_hd(set: u32) -> bool {
    !matches!(set, 0 | 9 | 18 | 19 | 28 | 29 | 39 | 40)
}

/// Pictures that are worse in HD than the original ones: (set, picture).
/// The Viking warship, turning: its sail has lost the player's stripes.
const SPOILT: [(u32, usize); 1] = [(31, 16)];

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
    pictures: Vec<Option<Loaded>>,
}

/// A picture on the card.
#[derive(Clone, Copy)]
struct Shown {
    fine: Fine,
    /// Parts of it have the player's colour.
    coloured: bool,
}

enum State {
    /// The pictures, and the layers they lie on with their ages.
    Ready(Vec<Option<Shown>>, Vec<(u32, u32)>),
    /// There are no HD pictures of it.
    Absent,
    /// The card was full.
    Later(Instant),
}

#[derive(Default)]
struct Queue {
    /// Taken from the end.
    jobs: Vec<Job>,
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

/// What is missing of an animation.
enum Found {
    Picture(Shown),
    /// The original has to be drawn, now or always.
    Nothing,
    /// Not loaded yet, or gone.
    Missing,
    /// The card was full a moment ago.
    NoRoom,
}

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
    /// First pictures of each set's animations.
    starts: HashMap<u32, Vec<u32>, Quickly>,
    /// `None`: off. Else whether full pictures are wanted.
    full: Option<bool>,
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
        for _ in 0..threads {
            let (shared, send) = (shared.clone(), send.clone());
            std::thread::Builder::new()
                .name("hd-graphics".into())
                .spawn(move || shared.work(folder, &send))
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
            starts: HashMap::default(),
            full: Some(false),
        })
    }

    /// The HD picture to draw for an original one, `None` to draw that.
    /// `player` counts from 0.
    pub fn get(&mut self, store: &mut FineStore, gfx: &GfxFile, image: usize, player: u8) -> Option<SpriteRef> {
        let full = self.full?;
        if !drawn_in_hd(gfx.number) || SPOILT.contains(&(gfx.number, image)) {
            return None;
        }
        let (first, count) = self.animation(gfx, image as u32)?;
        let n = image as u32 - first;
        let [wanted, other] = [full, !full].map(|full| Key { set: gfx.number, first, full });
        let (shown, ask) = match self.look(store, wanted, n) {
            Found::Picture(s) => (Some(s), None),
            Found::Nothing => (None, None),
            // the other size does meanwhile, for the small one even for good
            Found::Missing => match self.look(store, other, n) {
                Found::Picture(s) => (Some(s), Some(wanted).filter(|k| k.full)),
                _ => (None, Some(wanted)),
            },
            Found::NoRoom => match self.look(store, other, n) {
                Found::Picture(s) => (Some(s), None),
                Found::Missing if full => (None, Some(other)),
                _ => (None, None),
            },
        };
        if let Some(key) = ask.filter(|&k| self.asked.insert(k)) {
            self.missing.push(Job { key, count });
        }
        let Shown { mut fine, coloured } = shown?;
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

    fn look(&mut self, store: &mut FineStore, key: Key, n: u32) -> Found {
        match self.states.get(&key) {
            None => Found::Missing,
            Some(State::Absent) => Found::Nothing,
            Some(State::Later(until)) if *until > Instant::now() => Found::NoRoom,
            Some(State::Later(_)) => {
                self.states.remove(&key);
                Found::Missing
            }
            Some(State::Ready(pictures, layers)) => {
                if !layers.iter().all(|&(layer, age)| store.alive(layer, age)) {
                    self.states.remove(&key);
                    return Found::Missing;
                }
                pictures.get(n as usize).copied().flatten().map_or(Found::Nothing, Found::Picture)
            }
        }
    }

    /// First picture and length of the animation a picture belongs to.
    fn animation(&mut self, gfx: &GfxFile, image: u32) -> Option<(u32, u32)> {
        let all = gfx.len() as u32;
        if image >= all {
            return None;
        }
        let starts = self.starts.entry(gfx.number).or_insert_with(|| animation_starts(gfx));
        let next = starts.partition_point(|&s| s <= image);
        if next == 0 || starts.len() < 2 {
            return Some((image, 1));
        }
        let end = starts.get(next).copied().unwrap_or(all).min(all);
        Some((starts[next - 1], end - starts[next - 1]))
    }

    /// Once per frame, before anything is asked for: put what has arrived on
    /// the card and hand on what was missing in the last frame. `scale`:
    /// screen pixels per game pixel of the nearest view.
    pub fn update(&mut self, store: &mut FineStore, device: &wgpu::Device, queue: &wgpu::Queue, scale: f32) {
        store.begin_frame();
        self.full = match crate::options::value("hd_graphics") {
            0 => None,
            2 => Some(scale > NEAR && self.shared.form == Form::Blocks && self.shared.sizes.first() == Some(&Size::Full)),
            _ => Some(false),
        };
        self.arrived.extend(self.results.try_iter());
        let mut left = UPLOAD;
        while let Some(done) = self.arrived.front() {
            let bytes: usize = done.pictures.iter().flatten().map(|l| l.picture.bytes()).sum();
            if bytes > left && left < UPLOAD {
                break;
            }
            left = left.saturating_sub(bytes);
            let Some(done) = self.arrived.pop_front() else { break };
            self.offered.remove(&done.key);
            self.taken.remove(&done.key);
            let state = put(store, device, queue, &done.pictures, done.key.full);
            self.states.insert(done.key, state);
        }
        // Only what was asked for in the last frame: things that have left
        // the view need not be loaded any more.
        let mut q = self.shared.queue.lock().unwrap_or_else(|e| e.into_inner());
        for job in q.jobs.drain(..) {
            self.offered.remove(&job.key);
        }
        self.taken.extend(self.offered.drain());
        // first the small ones: they stand in where there is no room
        self.missing.sort_by_key(|j| j.key.full);
        q.jobs.extend(self.missing.drain(..).rev().filter(|j| !self.taken.contains(&j.key)));
        self.offered.extend(q.jobs.iter().map(|j| j.key));
        drop(q);
        if !(self.asked.is_empty() && self.arrived.is_empty()) {
            let small = self.asked.iter().filter(|k| !k.full).count();
            let (asked, busy, arrived) = (self.asked.len(), self.taken.len(), self.arrived.len());
            let mb = store.bytes() >> 20;
            log::trace!(
                "HD graphics: {asked} animations missing ({small} small), {busy} being loaded, {arrived} arrived, {mb} MB on the card"
            );
        }
        self.asked.clear();
        self.shared.wake.notify_all();
    }

    /// Something in the view just drawn is still to come.
    pub fn busy(&self) -> bool {
        self.full.is_some() && !(self.asked.is_empty() && self.arrived.is_empty())
    }
}

impl Drop for Hd {
    fn drop(&mut self) {
        let mut q = self.shared.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.jobs.clear();
        q.stop = true;
        drop(q);
        self.shared.wake.notify_all();
    }
}

/// First pictures of a set's animations, in order.
fn animation_starts(gfx: &GfxFile) -> Vec<u32> {
    let slots = gfx.dil.as_ref().map_or(0, |d| d.len());
    let mut v: Vec<u32> = (0..slots).filter_map(|s| Some(gfx.layer_frames(s)?.0 as u32)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// `extra`: the small ones do as well, at need.
fn put(store: &mut FineStore, device: &wgpu::Device, queue: &wgpu::Queue, pictures: &[Option<Loaded>], extra: bool) -> State {
    let mut layers: Vec<(u32, u32)> = Vec::new();
    let mut shown = Vec::with_capacity(pictures.len());
    for p in pictures {
        let Some(p) = p else {
            shown.push(None);
            continue;
        };
        let Some(spot) = store.add(device, queue, &p.picture, extra) else {
            return State::Later(Instant::now() + if extra { PAUSE * 5 } else { PAUSE });
        };
        if !layers.contains(&(spot.layer, spot.age)) {
            layers.push((spot.layer, spot.age));
        }
        shown.push(Some(Shown {
            fine: Fine { layer: spot.layer, uv: spot.uv(p.inner), size: p.size, offset: p.offset, team: [0; 4] },
            coloured: p.picture.mask.is_some(),
        }));
    }
    if layers.is_empty() { State::Absent } else { State::Ready(shown, layers) }
}

impl Shared {
    fn work(&self, folder: &HdFolder, send: &Sender<Done>) {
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
                    q = self.wake.wait(q).unwrap_or_else(|e| e.into_inner());
                    continue;
                }
                self.page.store(page + 1, Relaxed);
                drop(q);
                if !self.set(folder, SLOW_SET).get().and_then(|s| s.as_ref()).is_some_and(|(s, _)| s.prepare(page)) {
                    self.page.store(usize::MAX, Relaxed);
                }
                q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
            };
            drop(q);
            let pictures = self.load(folder, &job);
            if send.send(Done { key: job.key, pictures }).is_err() {
                return;
            }
        }
    }

    fn load(&self, folder: &HdFolder, job: &Job) -> Vec<Option<Loaded>> {
        let Key { set, first, full } = job.key;
        let cell = self.set(folder, set);
        let Some(Some((sprites, from_full))) = cell.get() else { return Vec::new() };
        // the small one is the second level of the full one
        let leave_out = u32::from(!full && *from_full);
        let load = |image: u32| match sprites.load(image as usize, LEVELS + leave_out).map(|s| s.map(|s| self.convert(s, leave_out))) {
            Ok(None) => None,
            Ok(Some(Ok(l))) => Some(l),
            Ok(Some(Err(e))) | Err(e) => {
                log::warn!("HD graphics: set {set}, picture {image}: {e}");
                None
            }
        };
        (first..first + job.count).map(load).collect()
    }

    /// A set, opened.
    fn set(&self, folder: &HdFolder, set: u32) -> Opened {
        let cell = {
            let mut sets = self.sets.lock().unwrap_or_else(|e| e.into_inner());
            sets.entry(set).or_default().clone()
        };
        cell.get_or_init(|| self.open(folder, set));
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
                Err(e) => log::info!("HD graphics: no set {set} ({size:?}): {e}"),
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
