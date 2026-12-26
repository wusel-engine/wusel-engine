// SPDX-License-Identifier: GPL-3.0-or-later

//! What comes along with a new program (the page `setup`): the player's settings and savegames from
//! before, or a new beginning beside them, and the games as copies in its folder. Nothing is ever
//! deleted here: what is not wanted any more is put aside ([`crate::whereabouts::OLD`]).

use super::{beside, own};
use crate::{edition, paths, setup, settings, whereabouts};
use std::collections::BTreeMap;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use wusel_files::carry::{self, Watch};
use wusel_formats::home;
use wusel_match::{GameId, files};
use wusel_menu::world::{Installing, Older, OwnCopy, tag};
use wusel_setup::{Trouble, Wish};

/// What the page asks about, looked up beside it.
#[derive(Default)]
pub(super) struct Found {
    before: [Option<Older>; 2],
    games: Vec<OwnCopy>,
    room: [Option<u64>; 2],
    /// How large everything is, too.
    whole: bool,
}

impl Found {
    /// What somebody has ticked meanwhile stays so.
    pub(super) fn show(self, s: &mut Installing) {
        let was = std::mem::replace(&mut s.games.rows, self.games);
        for r in &mut s.games.rows {
            if let Some(w) = was.iter().find(|w| w.tag == r.tag) {
                (r.on, r.done) = (w.on, w.done);
            }
        }
        (s.before, s.room, s.games.looking) = (self.before, self.room, !self.whole);
    }
}

/// Tells twice: at once what there is, and then how large it is. `folders`: for the program, the
/// usual way and with everything in one folder.
pub(super) fn look(folders: [PathBuf; 2], tell: &Sender<Found>) {
    for whole in [false, true] {
        let size = |f: &Path| if whole { of_the_player(f) } else { 0 };
        // (a program that goes into the old folder itself cannot begin afresh beside it)
        let older = |f: PathBuf, elsewhere| (whereabouts::is_data(&f) && !folders.iter().any(|to| whereabouts::holds(&f, to))).then(|| Older { bytes: size(&f), folder: f.display().to_string(), elsewhere });
        let usual = home::usual();
        let games = GameId::ALL.into_iter().filter_map(|g| Some((tag(g), source(tag(g))?)));
        let hd = source(edition::HD).map(|f| (edition::HD, f));
        let row = |(tag, from): (&str, PathBuf)| OwnCopy {
            tag: tag.into(),
            bytes: if whole { plan(tag, &from).map_or(0, |p| p.bytes()) } else { 0 },
            used: own::is_kept(&from),
            ..OwnCopy::default()
        };
        let found = Found {
            before: [older(usual.clone(), false), older(folders[1].join(home::PORTABLE), false).or_else(|| older(usual, true))],
            games: games.chain(hd).map(row).collect(),
            room: [carry::room(&folders[0]), carry::room(&folders[1])],
            whole,
        };
        _ = tell.send(found);
    }
}

/// Without the games, and what is made again by itself.
fn of_the_player(data: &Path) -> u64 {
    let parts = std::fs::read_dir(data).into_iter().flatten().flatten().filter(|e| !e.file_name().to_str().is_some_and(|n| beside::LEFT_OUT.contains(&n)));
    parts.map(|e| if e.path().is_dir() { whereabouts::size(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) }).sum()
}

/// The folder a game is read from now.
fn source(tag: &str) -> Option<PathBuf> {
    match super::gather::game_of(tag) {
        Some(game) => files::folder(game).or_else(|| files::folders(game).into_iter().next()),
        None => crate::hd::there().map(|h| h.root.clone()),
    }
}

/// Everything we read of it, with what only another edition of it has.
fn plan(tag: &str, from: &Path) -> Option<carry::Plan> {
    let plan = match super::gather::game_of(tag) {
        Some(game) => edition::game_plan(game, from, &wusel_match::lends::files_for(game, from)),
        None => edition::hd_plan(from),
    };
    Some(plan).filter(|p| !p.is_empty())
}

/// Whether nothing stands in the way of putting this aside. Asked before anything is changed.
pub(super) fn free(data: &Path) -> std::result::Result<(), Trouble> {
    edition::free_to_change(data)
}

/// The settings and savegames in `data` go into a folder beside it. Copies of games stay.
pub(super) fn put_aside(data: &Path, day: &str) -> std::result::Result<PathBuf, Trouble> {
    free(data)?;
    let top = data.parent().ok_or_else(|| Error::from(ErrorKind::NotFound))?;
    let name = |n: u32| top.join(if n == 1 { format!("{}{day}", whereabouts::OLD) } else { format!("{}{day}-{n}", whereabouts::OLD) });
    let place = (1..100).map(name).find(|p| !p.exists()).ok_or_else(|| Error::from(ErrorKind::AlreadyExists))?;
    wusel_files::rename(data, &place)?;
    if place.join("games").is_dir() {
        std::fs::create_dir_all(data)?;
        wusel_files::rename(&place.join("games"), &data.join("games"))?;
    }
    for cache in whereabouts::CACHES {
        _ = std::fs::remove_dir_all(place.join(cache));
    }
    log::info!("{} is in {} now", data.display(), place.display());
    Ok(place)
}

/// How far the games are, for the page.
#[derive(Clone, Default)]
pub(super) struct Carried {
    pub(super) watch: Arc<Watch>,
    /// Of `tags` the one that is copied now, plus one; 0: the program itself is not there yet.
    pub(super) at: Arc<AtomicUsize>,
    pub(super) bytes: Arc<AtomicU64>,
    pub(super) tags: Vec<String>,
}

impl Carried {
    pub(super) fn now(&self) -> Option<(String, f32)> {
        let tag = self.tags.get(self.at.load(Ordering::Relaxed).checked_sub(1)?)?;
        let part = self.watch.done.load(Ordering::Relaxed) as f32 / self.bytes.load(Ordering::Relaxed).max(1) as f32;
        Some((tag.clone(), (part.min(1.0) * 100.0).round() / 100.0))
    }
}

/// What has come of it.
#[derive(Default)]
pub(super) struct Came {
    pub(super) aside: Option<PathBuf>,
    pub(super) games: Vec<String>,
    /// Why not all of the games did.
    pub(super) failed: Option<String>,
}

/// The program is there: now what somebody has chosen to go with it. `keeps`: the settings from
/// before.
pub(super) fn bring(wish: &Wish, keeps: bool, carried: &Carried, hands: &Hands) -> std::result::Result<Came, Trouble> {
    let data = setup::data_of(wish);
    let mut came = Came::default();
    let keeps = keeps || whereabouts::holds(&data, &wish.folder);
    if !keeps && whereabouts::is_data(&data) {
        came.aside = Some(put_aside(&data, &crate::dates::day_at(crate::replay::unix_now()).to_string())?);
    } else if keeps && wish.portable && !whereabouts::is_data(&data) && whereabouts::is_data(&home::usual()) {
        // (the program has made this folder, with nothing in it)
        _ = std::fs::remove_dir(&data);
        beside::copy_all(&home::usual(), &wish.folder, &Default::default())?;
    }
    std::fs::create_dir_all(&data)?;
    hands.on();
    match copy_games(&wish.folder, carried, hands) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::Interrupted => log::info!("without the rest of the games"),
        Err(e) => {
            log::warn!("copies of the games: {e}");
            came.failed = Some(own::why(&e));
        }
    }
    came.games = hands.placed.lock().unwrap().keys().cloned().collect();
    Ok(came)
}

fn copy_games(folder: &Path, carried: &Carried, hands: &Hands) -> Result<()> {
    let games = folder.join("games");
    let all: Vec<(usize, &String, PathBuf, carry::Plan)> = carried.tags.iter().enumerate().filter_map(|(n, tag)| {
        let from = source(tag).filter(|f| !f.starts_with(&games))?;
        let plan = plan(tag, &from)?;
        Some((n, tag, from, plan))
    }).collect();
    carried.bytes.store(all.iter().map(|a| a.3.bytes()).sum(), Ordering::Relaxed);
    for (n, tag, from, plan) in all {
        carried.at.store(n + 1, Ordering::Relaxed);
        let game = super::gather::game_of(tag);
        let title = game.map_or("HD", GameId::title);
        let place = match game {
            Some(_) => games.join(title),
            // (they are read with their game)
            None => edition::HD_PLACE.iter().fold(games.join(GameId::S4.title()), |p, n| p.join(n)),
        };
        log::info!("{title}: {} bytes to {}", plan.bytes(), place.display());
        if game.is_none() && carry::origin(&games.join(GameId::S4.title())).is_none() {
            _ = carried.watch.done.fetch_add(plan.bytes(), Ordering::Relaxed);
            continue;
        }
        match carry::origin(&place) {
            _ if !place.exists() => plan.carry(&games, title, &place, &carried.watch)?,
            // (a copy of ours from another time)
            Some(_) => plan.bring(&place, false, &carried.watch)?,
            None => return Err(ErrorKind::AlreadyExists.into()),
        }
        hands.placed.lock().unwrap().insert(tag.clone(), (place, from));
        hands.on();
    }
    Ok(())
}

/// Gives the installed program what was chosen here: at once, and again when this one ends.
#[derive(Clone, Default)]
pub(super) struct Hands {
    pub(super) data: PathBuf,
    /// It begins afresh: of the settings from before it only gets where the games are.
    pub(super) afresh: bool,
    /// Copies of games in its folder, by their tags, and where they are from.
    placed: Arc<std::sync::Mutex<BTreeMap<String, (PathBuf, PathBuf)>>>,
}

impl Hands {
    pub(super) fn new(data: PathBuf, afresh: bool) -> Hands {
        Hands { data, afresh, ..Hands::default() }
    }

    pub(super) fn on(&self) {
        setup::hand_on(&self.data, self.afresh);
        let placed = self.placed.lock().unwrap();
        // (unless somebody has shown another folder since then)
        let chosen = |game: GameId, from: &Path| files::folder(game).is_none_or(|f| f == from);
        let all = placed.iter().filter_map(|(t, (place, from))| super::gather::game_of(t).filter(|g| chosen(*g, from)).map(|g| (g, place)));
        let places: BTreeMap<&str, String> = all.map(|(g, place)| (tag(g), edition::seen(place, &self.data))).collect();
        if places.is_empty() {
            return;
        }
        let file = self.data.join("settings.cfg");
        let text = settings::with_folders(&paths::text_of(&file), places);
        if let Err(e) = wusel_files::replace(&file, text.as_bytes()) {
            log::warn!("writing {}: {e}", file.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updater;

    #[test]
    fn afresh_deletes_nothing() {
        let top = std::env::temp_dir().join(format!("wusel-afresh-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let data = top.join("wusel-engine");
        let put = |name: &str| {
            std::fs::create_dir_all(data.join(name).parent().unwrap()).unwrap();
            std::fs::write(data.join(name), name).unwrap();
        };
        let all = |f: &Path| {
            let mut all: Vec<String> = updater::walk(f).iter().map(|p| p.strip_prefix(f).unwrap().display().to_string().replace('\\', "/")).collect();
            all.sort();
            all
        };
        for f in ["settings.cfg", "saves/a.s4save", "library/s4/a.map", "cache/big", "games/The Settlers II/DATA/a"] {
            put(f);
        }
        let old = put_aside(&data, "2026-12-26").unwrap();
        assert_eq!(old, top.join("wusel-engine-old-2026-12-26"));
        assert_eq!(all(&old), ["library/s4/a.map", "saves/a.s4save", "settings.cfg"]);
        // copies of games are no memories
        assert_eq!(all(&data), ["games/The Settlers II/DATA/a"]);
        put("settings.cfg");
        assert_eq!(put_aside(&data, "2026-12-26").unwrap(), top.join("wusel-engine-old-2026-12-26-2"));
        // nobody's settings are taken away from a program that runs
        put("settings.cfg");
        let turn = data.join("running/1");
        std::fs::create_dir_all(turn.parent().unwrap()).unwrap();
        let held = home::lock(&turn);
        assert!(matches!(held, home::Lock::Ours(_)) && matches!(put_aside(&data, "2026-12-26"), Err(Trouble::Running)));
        drop(held);
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn a_game_in_a_folder_that_moves() {
        let top = Path::new("/media/anna/STICK/Wusel Engine");
        let copy = top.join("games/The Settlers II");
        assert_eq!(edition::seen(&copy, &top.join("portable")), "./games/The Settlers II");
        assert_eq!(edition::seen(&copy, Path::new("/home/anna/.local/share/wusel-engine")), copy.display().to_string());
    }
}
