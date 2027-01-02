// SPDX-License-Identifier: GPL-3.0-or-later

//! Somebody has chosen 3D among the graphics for Settlers I to IV ([`crate::look_choice`]), or for a map of Settlers
//! II with the rules of Widelands, and it is not switched on yet: they are asked whether they want it. What it still needs is loaded while the match goes on, and then the
//! land is in 3D by itself. Whoever plays in 3D and has trees and stones from an older version, which lack what this
//! match needs, is asked the same as soon as it begins.

use super::{library, over, sources};
use crate::options::{self, Pictures, Shown};
use crate::{Running, remembered, solid};
use wusel_library::{Library, State, Versions};
use wusel_match::{GameId, Match, files};
use wusel_menu::Solid;

/// The free trees and stones in the library, and how much that is to load.
const PACK: &str = "s2/own-models/wild";
const MEGABYTES: u32 = 61;

/// The newest pack that somebody with an older one has been asked about by itself, in `remembered.json`: nobody is
/// asked twice.
const RENEW: &str = "view_3d_renew";

/// Somebody has read what 3D is and wanted it, in `remembered.json`: nobody has to read that again.
const KNOWN: &str = "view_3d_known";

/// What it takes to see the land in 3D.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    /// Everything is here.
    Nothing,
    Pack,
    /// The pack that is here is too old for this match.
    NewPack,
    /// A game it is made of: its people and houses, or its ground.
    Game(&'static str),
}

impl Needs {
    /// In a match with these games. `None`: it cannot be shown on this computer.
    fn now(games: &[GameId]) -> Option<Needs> {
        match solid::lacks() {
            None if !solid::offered() => None,
            None => Some(if solid::suits(games) { Needs::Nothing } else { Needs::NewPack }),
            Some(solid::FREE) => Some(Needs::Pack),
            Some(game) => Some(Needs::Game(game)),
        }
    }

    /// For the page that asks.
    pub(super) fn told(self) -> Solid<'static> {
        match self {
            Needs::Nothing => Solid::Ready,
            Needs::Pack => Solid::Load(MEGABYTES),
            // (to whoever has never played in 3D that is as good as nothing)
            Needs::NewPack if !options::wants_solid() => Solid::Load(MEGABYTES),
            Needs::NewPack => Solid::Renew(MEGABYTES),
            Needs::Game(game) => Solid::Buy(game),
        }
    }
}

/// Matches with these games can be seen in 3D.
fn is_able(games: &[GameId]) -> bool {
    let all = |of: &[GameId]| !games.is_empty() && games.iter().all(|g| of.contains(g));
    all(&[GameId::S1, GameId::S2]) || all(&[GameId::S3]) || all(&[GameId::S4]) || games == SECOND
}

/// What [`kind`] says of a map of Settlers II with the rules of Widelands.
const SECOND: [GameId; 2] = [GameId::S2, GameId::Wl];

/// Is it such a match? Its land and its people can be shown with the models for Settlers II, by whoever has that.
pub(crate) fn is_second(m: &Match) -> bool {
    m.games() == [GameId::Wl] && m.map_of() == Some(GameId::S2) && files::folder(GameId::S2).is_some()
}

/// The games that count for 3D in a match: those whose rules it has, and Settlers II if [`is_second`].
pub(crate) fn kind(m: &Match) -> Vec<GameId> {
    if is_second(m) { SECOND.into() } else { m.games() }
}

/// The land of a match with these games can be seen in 3D on this computer, or could be with what is missing.
pub(crate) fn is_possible(games: &[GameId]) -> bool {
    is_able(games) && crate::simple::instead("view_3d").is_none() && Needs::now(games).is_some()
}

/// It is switched on, and nothing is missing for it.
pub(crate) fn is_ready(games: &[GameId]) -> bool {
    is_able(games) && options::wants_solid() && solid::suits(games)
}

/// Nothing but the switch is missing, and the player knows what comes.
pub(crate) fn is_known(games: &[GameId]) -> bool {
    Needs::now(games) == Some(Needs::Nothing) && remembered::get(KNOWN) == true
}

/// It is switched on, for as long as the player wants the graphics they choose.
fn switch_on() {
    match options::keeps_look() {
        Some(false) => options::show_pictures([(Pictures::Solid, Shown::Others)]),
        _ => options::choose([("view_3d", 1)]),
    }
}

/// The [`kind`] of the match.
pub(crate) fn games(r: &Running) -> Vec<GameId> {
    let table = r.table.as_ref().map(|t| t.session.running());
    table.or(r.scene.as_ref().map(|s| s.session.running())).map(kind).unwrap_or_default()
}

/// Somebody has chosen it, and something is missing for it, or it is switched off.
pub(crate) fn ask(r: &mut Running) {
    // (it is on its way already)
    if r.fetch.is_some() {
        return;
    }
    if let Some(needs) = Needs::now(&games(r)) {
        log::info!("the land in 3D needs {needs:?}");
        over::open(r, over::Goal::Solid(needs));
    }
}

/// The pages have closed over it.
pub(super) fn answered(r: &mut Running, yes: bool) {
    if !yes {
        return;
    }
    let needs = Needs::now(&games(r));
    remembered::set(KNOWN, true.into());
    switch_on();
    match needs {
        Some(Needs::Pack | Needs::NewPack) => r.fetch = Some(Fetch::new(PACK, Some(solid::FREE))),
        _ => tell(r, None, Some(&tr!("look-now-3d"))),
    }
}

/// `loads`: how far it is, for as long as that takes.
pub(super) fn tell(r: &mut Running, loads: Option<String>, message: Option<&str>) {
    if let Some(t) = &mut r.table {
        t.loads = loads;
        message.iter().for_each(|m| t.message(m));
    } else if let (Some(s), Some(text)) = (&mut r.scene, loads.or(message.map(Into::into))) {
        s.ui.push_state(text);
    }
}

/// What is being loaded for a match while it goes on.
pub(crate) struct Fetch {
    pub(super) library: Library,
    entry: String,
    /// Its source, if that is switched on for it.
    switch: Option<&'static str>,
    asked: bool,
}

/// How far it is.
pub(super) enum Step {
    /// In percent.
    Loads(u32),
    Done,
    Failed(String),
}

impl Fetch {
    /// `entry` of the library. `switch`: the source to switch on; without one it is left as it is.
    pub(super) fn new(entry: impl Into<String>, switch: Option<&'static str>) -> Fetch {
        Fetch { library: library::start(), entry: entry.into(), switch, asked: false }
    }

    /// `None`: as before.
    pub(super) fn step(&mut self) -> Option<Step> {
        if !self.asked {
            if !self.library.status().ready {
                return None;
            }
            self.asked = true;
            // (somebody may have switched it off, or their download stopped half-way)
            if let Some(source) = self.switch {
                self.library.switch(source, true);
            }
            self.library.download(&self.entry);
        } else if !self.library.poll() {
            return None;
        }
        Some(match self.library.state(&self.entry) {
            State::Installed | State::AlreadyThere(_) => Step::Done,
            State::Failed(e) => Step::Failed(library::why(&e)),
            State::Unknown | State::OnlyOnPage | State::Offline => Step::Failed(tr!("lib-gone")),
            State::Available | State::Update | State::Waiting => Step::Loads(0),
            State::Loading { done, total } | State::Paused { done, total } => Step::Loads((done * 100 / total.max(1)) as u32),
            State::Unpacking { .. } | State::Checking => Step::Loads(100),
        })
    }
}

/// Somebody who plays in 3D has a pack that is too old for this match: they are asked once whether to load the new
/// one. Else they would wonder why it is flat.
fn offer_new(r: &mut Running) {
    if r.over.is_some() || r.fetch.is_some() || !options::wants_solid() || !options::on("view_3d") {
        return;
    }
    let games = games(r);
    if !is_able(&games) || Needs::now(&games) != Some(Needs::NewPack) {
        return;
    }
    let newest = solid::newest(&games);
    if remembered::get(RENEW).as_str() != Some(&newest) {
        log::info!("the pack for 3D is too old for a match with {games:?}");
        remembered::set(RENEW, newest.into());
        over::open(r, over::Goal::Solid(Needs::NewPack));
    }
}

/// An older version of the pack is of no use once the next one is here, which has all that is in it. Only while
/// nothing is shown out of it.
pub(super) fn tidy(library: &Library) {
    library.remove(PACK, Versions::Old);
}

/// Before each frame of a match.
pub(super) fn look(r: &mut Running) {
    offer_new(r);
    let Some(fetch) = r.fetch.as_mut().filter(|_| r.table.is_some() || r.scene.is_some()) else {
        r.fetch = None; // (the match has ended: what is here of it stays)
        return;
    };
    match fetch.step() {
        None => return,
        Some(Step::Loads(percent)) => return tell(r, Some(tr!("look-3d-loads", percent = percent)), None),
        Some(Step::Done) => {
            sources::know_packs(&fetch.library);
            // (the match was flat until now)
            tidy(&fetch.library);
            // (it has changed what the match can show)
            switch_on();
            tell(r, None, Some(&tr!("look-now-3d")));
        }
        Some(Step::Failed(why)) => {
            tell(r, None, Some(&tr!("look-3d-not-loaded", why = why.as_str())));
        }
    }
    r.fetch = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Settlers I and II are one kind of land, and so is a map of II with the rules of Widelands; whatever else is
    /// mixed stays flat.
    #[test]
    fn which_matches() {
        use GameId::*;
        assert!([&[S1][..], &[S2], &[S1, S2], &[S3], &[S4], &[S2, Wl]].into_iter().all(is_able));
        assert!(![&[][..], &[Wl], &[S3, S4], &[S2, S3], &[S2, S4], &[S4, Wl], &[S1, S2, Wl], &[S2, S4, Wl]].into_iter().any(is_able));
    }

    /// The question says how much it is, and the library knows it by this name.
    #[test]
    fn what_is_loaded() {
        let home = std::env::temp_dir().join(format!("wusel-into-3d-{}", std::process::id()));
        let library = Library::start(wusel_library::Config::new(&home));
        let since = Instant::now();
        while !library.status().ready && since.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let bytes = library.entry(PACK).and_then(|e| e.get).expect("the pack is in the list").bytes;
        assert_eq!((bytes as f64 / f64::from(1 << 20)).round() as u32, MEGABYTES);
        drop(library);
        _ = std::fs::remove_dir_all(home);
    }
}
