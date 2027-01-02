// SPDX-License-Identifier: GPL-3.0-or-later

//! The land of Settlers I to IV in 3D ([`wusel_view_3d`]): whether this computer can show it, and what it is
//! made of. The people and houses are from The Settlers II 10th Anniversary, the ground is painted like that
//! of Settlers IV, and trees, stones and fine ground come from a folder of free ones that the library loads.

use crate::remembered;
use anyhow::{Context as _, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use wusel_gpu::Gpu;
use wusel_match::{GameId, files};
use wusel_play_s2::Detail;
use wusel_models_s2ng::Tenth;
use wusel_view_3d::free::Files;
use wusel_view_3d::view::Sources;

/// The window's card cannot draw it.
static UNABLE: AtomicBool = AtomicBool::new(false);

/// The window is drawn with this.
pub fn card(gpu: &Gpu) {
    let (backend, can) = (gpu.adapter.get_info().backend, gpu.adapter.get_downlevel_capabilities());
    let able = is_able(backend, &can);
    UNABLE.store(!able, Ordering::Relaxed);
    if !able {
        log::info!("the land in 3D cannot be drawn with {backend:?}: {can:?}");
    }
    let known = remembered::get(LEVELS)[&gpu.name].as_u64().and_then(|level| level.try_into().ok());
    // (only a card on a board of its own has memory of its own)
    let shared = matches!(gpu.adapter.get_info().device_type, wgpu::DeviceType::IntegratedGpu | wgpu::DeviceType::Cpu);
    *card_known() = Card { name: gpu.name.clone(), known, memory: if shared { wusel_map::memory::here() } else { 0 } };
}

/// What each card has turned out to have time for, by its name.
const LEVELS: &str = "view_3d_levels";

/// The window's card, and what is known of it.
struct Card {
    name: String,
    known: Option<usize>,
    /// See [`Detail::memory`]
    memory: u32,
}

static CARD: Mutex<Card> = Mutex::new(Card { name: String::new(), known: None, memory: 0 });

fn card_known() -> MutexGuard<'static, Card> {
    CARD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How much there is to be seen: what the player wants, or else what the card has time for.
pub fn detail() -> Detail {
    let wanted = crate::options::value("view_3d_detail") - 1;
    let card = card_known();
    Detail { wanted: wanted.try_into().ok(), known: card.known, memory: card.memory }
}

/// That is what the card has time for: the next match begins with it.
pub fn found(level: usize) {
    let mut card = card_known();
    if card.known.replace(level) != Some(level) {
        let mut all = remembered::get(LEVELS).as_object().cloned().unwrap_or_default();
        all.insert(card.name.clone(), level.into());
        remembered::set(LEVELS, all.into());
    }
}

/// The card can do whatever `wgpu` promises, but for a window seen in two formats: no telephone has that, and
/// nothing here needs it.
fn is_able(backend: wgpu::Backend, can: &wgpu::DownlevelCapabilities) -> bool {
    let flags = can.flags | wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS;
    let whole = wgpu::DownlevelCapabilities { flags, ..can.clone() }.is_webgpu_compliant();
    whole && backend != wgpu::Backend::Gl
}

/// What the library has for it, all of it switched on.
#[derive(Default)]
struct Given {
    models: Option<PathBuf>,
    /// The game is not wanted for this, wherever it is.
    without: bool,
    free: Option<PathBuf>,
}

static GIVEN: Mutex<Given> = Mutex::new(Given { models: None, without: false, free: None });

fn given() -> MutexGuard<'static, Given> {
    GIVEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The first of the folders with the 10th Anniversary, and that one of those with free trees and stones that has the
/// most. `on`: that game may be used, also where it is found by itself.
pub fn use_folders(models: Vec<PathBuf>, on: bool, free: Vec<PathBuf>) {
    *given() = Given { models: models.into_iter().next(), without: !on, free: fullest(free) };
}

/// Not simply the one that came last: an older version of this program loads the pack of its own time once more.
fn fullest(free: Vec<PathBuf>) -> Option<PathBuf> {
    free.into_iter().min_by_key(|f| std::cmp::Reverse(has(f).len()))
}

/// The 10th Anniversary.
fn models() -> Option<PathBuf> {
    let given = given();
    if given.without { None } else { given.models.clone().or_else(files::tenth) }
}

fn free() -> Option<PathBuf> {
    let named = std::env::var_os("WUSEL_DATA_3D").map(PathBuf::from).filter(|f| f.join("ground").is_dir());
    named.or_else(|| given().free.clone())
}

/// The folders it is made from.
#[derive(Clone, PartialEq, Eq)]
struct Folders {
    models: PathBuf,
    painted: PathBuf,
    free: PathBuf,
}

/// `None`: something is missing.
fn folders() -> Option<Folders> {
    Some(Folders { free: free()?, models: models()?, painted: files::folder(GameId::S4)? })
}

/// The 10th Anniversary and the free pack in the list of sources.
pub const MODELS: &str = "s2-10th";
pub const FREE: &str = "own-models";
/// Its ground is painted as in The Settlers IV.
pub const GROUND: &str = "s4";

/// The source of what is missing, if that is all there is to it. (First what has to be bought: nobody
/// loads the rest in vain.)
pub fn lacks() -> Option<&'static str> {
    if UNABLE.load(Ordering::Relaxed) {
        return None;
    }
    let all = [(MODELS, models().is_none()), (GROUND, files::folder(GameId::S4).is_none()), (FREE, free().is_none())];
    all.into_iter().find(|a| a.1).map(|a| a.0)
}

/// What has come last into the free pack for the land of these games. A folder without it was loaded for an older
/// version of this program: much of that land would be missing. (Whatever comes later into the pack for a game
/// takes the place of its line here.)
const LAST: [(&[GameId], &str); 4] = [
    (&[GameId::S1, GameId::S2], "houses/roman-tent.glb"),
    (&[GameId::S4], "machines/viking-cart.glb"),
    (&[GameId::S3], "things/rice.glb"),
    (&[GameId::Wl], "houses/chinese-armor-smithy.glb"),
];

fn last(games: &[GameId]) -> impl Iterator<Item = &'static str> + '_ {
    LAST.iter().filter(|l| l.0.iter().any(|g| games.contains(g))).map(|l| l.1)
}

/// The free pack that is here is new enough for a match with these games. (Asked before every picture: the
/// folder is looked into once.)
pub fn suits(games: &[GameId]) -> bool {
    static KNOWN: Mutex<(PathBuf, Vec<&str>)> = Mutex::new((PathBuf::new(), Vec::new()));
    let Some(folder) = free() else { return false };
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if known.0 != folder {
        *known = (folder.clone(), has(&folder));
    }
    last(games).all(|file| known.1.contains(&file))
}

/// Those of [`LAST`] that are there.
fn has(folder: &Path) -> Vec<&'static str> {
    LAST.iter().map(|l| l.1).filter(|file| folder.join(file).is_file()).collect()
}

/// Which pack such a match needs, by what has come last into it.
pub fn newest(games: &[GameId]) -> String {
    last(games).collect::<Vec<_>>().join(" ")
}

/// Pictures are taken one by one here: each waits until everything in 3D is ready.
static WAITS: AtomicBool = AtomicBool::new(false);

pub fn wait() {
    WAITS.store(true, Ordering::Relaxed);
}

pub fn waits() -> bool {
    WAITS.load(Ordering::Relaxed)
}

/// The land can be shown in 3D here.
pub fn offered() -> bool {
    !UNABLE.load(Ordering::Relaxed) && folders().is_some()
}

/// What it is made of. The first time this reads for a moment.
pub fn sources() -> Result<Arc<Sources>> {
    static KNOWN: Mutex<Option<(Folders, Arc<Sources>)>> = Mutex::new(None);
    let folders = folders().context("files are missing")?;
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, sources)) = known.as_ref().filter(|k| k.0 == folders) {
        return Ok(sources.clone());
    }
    let models = Tenth::open(&folders.models).with_context(|| folders.models.display().to_string())?;
    let free = Files::folder(&folders.free);
    let houses = models.painted(free.clone());
    let sources = Arc::new(Sources::new(vec![Box::new(models), Box::new(houses)], &folders.painted, free));
    *known = Some((folders, sources.clone()));
    Ok(sources)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::Backend;

    /// A pack from before Settlers III and IV, or from before Widelands, goes on for the others.
    #[test]
    fn a_pack_of_an_older_version() {
        let folder = std::env::temp_dir().join(format!("wusel-older-pack-{}", std::process::id()));
        let put = |file: &str| {
            std::fs::create_dir_all(folder.join(file).parent().unwrap()).unwrap();
            std::fs::write(folder.join(file), []).unwrap();
        };
        let fits = |games: &[GameId]| last(games).all(|file| has(&folder).contains(&file));
        let each = || [GameId::S1, GameId::S2, GameId::S4, GameId::S3, GameId::Wl].map(|g| fits(&[g]));
        assert_eq!(each(), [false; 5]);
        put(LAST[0].1);
        assert_eq!(each(), [true, true, false, false, false]);
        assert!(!fits(&[GameId::S2, GameId::S4]) && !fits(&[GameId::S2, GameId::Wl]));
        put(LAST[1].1);
        assert_eq!(each(), [true, true, true, false, false]);
        put(LAST[2].1);
        put(LAST[3].1);
        assert_eq!(each(), [true; 5]);
        // the one with everything, wherever it stands in the row; of two alike the first
        let (older, other) = (folder.join("older"), folder.join("other"));
        assert_eq!(fullest(vec![older.clone(), folder.clone(), other.clone()]), Some(folder.clone()));
        assert_eq!(fullest(vec![older.clone(), other]), Some(older));
        _ = std::fs::remove_dir_all(&folder);
        assert_ne!(newest(&[GameId::S2]), newest(&[GameId::S4]));
    }

    /// Old cards and OpenGL lack what it draws with: nobody is offered it there.
    #[test]
    fn a_card_that_cannot_do_it() {
        let whole = wgpu::DownlevelCapabilities::default();
        let without = |flags| wgpu::DownlevelCapabilities { flags: whole.flags - flags, ..whole.clone() };
        assert!([Backend::Vulkan, Backend::Dx12, Backend::Metal].iter().all(|&b| is_able(b, &whole)));
        assert!(!is_able(Backend::Gl, &whole));
        assert!(is_able(Backend::Vulkan, &without(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS)));
        assert!(!is_able(Backend::Vulkan, &without(wgpu::DownlevelFlags::INDEPENDENT_BLEND)));
    }
}
