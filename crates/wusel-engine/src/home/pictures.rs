// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures the pages ask for, made on a thread of their own: people
//! scroll through hundreds of maps.

use crate::online::HostMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;
use wusel_catalog::{Campaign, Ground};
use wusel_input::draw::Image;
use wusel_match::GameId;
use wusel_match::repeat::Repeat;
use wusel_match::setup::Tribe;
use wusel_match::stats::Subject;
use wusel_menu::world::{Picture, tag};
use wusel_portraits::{Portrait, Portraits, Thing, Worn};
use wusel_ui::draw::Pic;

/// Pixels of a map's preview, at most.
const MAP: (u32, u32) = (640, 480);

/// Pixels of a land to point at.
const LAND: u32 = 1024;

/// Land with more points than this is drawn without making it: only what the
/// picture shows of the map, again and again.
const MADE: usize = 1 << 24;

/// Pixels of a building or a good, with the air around it: enough for a line of a list on a
/// phone, and in the shape lists have for pictures.
const THING: (u32, u32) = (240, 160);

/// How long the games' files stay open when nobody asks for more.
const KEEP: Duration = Duration::from_secs(2);

enum What {
    /// Of a map.
    Preview(PathBuf),
    /// All of the land that is open and no more, to point at.
    Land(Box<HostMap>, Repeat),
    /// The same for a map that is not open here.
    Repeated(PathBuf, Repeat),
    /// The building of a tribe.
    Tribe(Tribe),
    /// Something of a game: of the tribe with this number, or of whoever has it.
    Thing(GameId, Option<u8>, Thing),
    /// Its main menu, in this language.
    Game(GameId, &'static str, bool),
    /// In the pictures of others, if they have some for it.
    Dressed(Tribe, Thing, Worn),
}

pub struct Pictures {
    ask: Sender<(Pic, What)>,
    made: Receiver<(Pic, Image)>,
}

impl Default for Pictures {
    fn default() -> Self {
        let (ask, asked) = channel();
        let (send, made) = channel();
        let thread = std::thread::Builder::new().name("pictures".into()).spawn(move || make(&asked, &send));
        if let Err(e) = thread {
            log::error!("no thread for pictures: {e}");
        }
        Self { ask, made }
    }
}

fn make(asked: &Receiver<(Pic, What)>, send: &Sender<(Pic, Image)>) {
    let mut portraits = Portraits::default();
    let mut waiting: Vec<(Pic, What)> = Vec::new();
    // the map that was repeated last: often it is wanted again
    let mut open: Option<HostMap> = None;
    loop {
        if waiting.is_empty() {
            let next = match portraits.is_open() {
                true => asked.recv_timeout(KEEP),
                false => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match next {
                Ok(next) => waiting.push(next),
                Err(RecvTimeoutError::Timeout) => {
                    portraits.close();
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        // what somebody looks at now was asked for last
        waiting.extend(asked.try_iter());
        let Some((pic, what)) = waiting.pop() else { continue };
        let image = match what {
            What::Preview(path) => super::seen::or_make(&path, || preview(&path)),
            What::Land(map, repeat) => land(&map, &repeat),
            What::Repeated(path, repeat) => {
                if open.as_ref().is_none_or(|m| m.path != path) {
                    open = HostMap::open(&path).inspect_err(|e| log::info!("no picture of {}: {e:#}", path.display())).ok();
                }
                open.as_ref().and_then(|m| land(m, &repeat))
            }
            What::Tribe(tribe) => portraits.get(tribe, &Thing::Tribe).map(|p| framed(&p, false)),
            What::Thing(game, tribe, thing) => portraits.find(game, tribe, &thing).map(|p| framed(&p, matches!(thing, Thing::Good(_)))),
            What::Dressed(tribe, thing, worn) => {
                let found = portraits.dressed(tribe, &thing, &worn).or_else(|| portraits.find(tribe.game, Some(tribe.number), &thing));
                found.map(|p| framed(&p, matches!(thing, Thing::Good(_))))
            }
            What::Game(game, language, fine) => {
                // (all of them are to be seen at once, and nobody waits for the slowest)
                let send = send.clone();
                std::thread::spawn(move || {
                    let made = wusel_match::files::folder(game).and_then(|f| wusel_skin_original::poster(game, &f, language, fine));
                    made.map(|i| send.send((pic, i)))
                });
                None
            }
        };
        if let Some(image) = image
            && send.send((pic, image)).is_err()
        {
            return;
        }
    }
}

/// `large`: as large as it can be, for things that are shown very small.
fn framed(p: &Portrait, large: bool) -> Image {
    let p = if large { p.framed_large(THING.0, THING.1) } else { p.framed(THING.0, THING.1) };
    Image { w: p.width, h: p.height, rgba: p.rgba }
}

fn preview(path: &Path) -> Option<Image> {
    if path.extension().is_some_and(|e| e == wusel_map::file::EXTENSION) {
        return super::bench::picture(path);
    }
    match wusel_catalog::preview(path, MAP.0, MAP.1) {
        Ok(p) => Some(Image { w: p.width, h: p.height, rgba: p.rgba }),
        Err(e) => {
            log::info!("no picture of {}: {e}", path.display());
            None
        }
    }
}

/// The land as it is played on.
fn land(map: &HostMap, repeat: &Repeat) -> Option<Image> {
    let text = |e: anyhow::Error| format!("{e:#}");
    let points = repeat.sides().map_or(usize::MAX, |(w, h)| usize::from(w) * usize::from(h));
    let ground = match points > MADE && !repeat.is_once() {
        true => Ground::of(&map.data).map(|g| g.moved(map.data.moved_for_mirrors(repeat)).repeated(repeat.across, repeat.down, repeat.mirrored, MADE)),
        false => map.land(repeat).map_err(text).and_then(|land| Ground::of(&land)),
    };
    match ground {
        Ok(g) => {
            let p = g.whole(LAND);
            Some(Image { w: p.width, h: p.height, rgba: p.rgba })
        }
        Err(e) => {
            log::warn!("no picture of the land of {}: {e}", map.title);
            None
        }
    }
}

impl Pictures {
    /// Ask for a picture. What cannot be drawn stays the skin's empty frame.
    pub fn want(&self, pic: Pic, what: &Picture, campaigns: &[Campaign]) {
        let mission = |campaign: &str, mission: Option<&str>| {
            let c = campaigns.iter().find(|c| c.id == campaign)?;
            match mission {
                Some(id) => c.mission(id)?.path(),
                None => c.missions.iter().find_map(|m| m.path()),
            }
        };
        let of = |game: &str, kind: &Subject, name: &str| {
            let game = GameId::ALL.into_iter().find(|g| tag(*g) == game)?;
            let thing = match kind {
                Subject::Building => Thing::Building(name.into()),
                Subject::Unit => Thing::Unit(name.into()),
                Subject::Good => Thing::Good(name.into()),
                Subject::Spell | Subject::General => return None,
            };
            Some((game, thing))
        };
        let what = match what {
            Picture::Map(path) => Some(What::Preview(path.clone())),
            Picture::Campaign(c) => mission(c, None).map(|p| What::Preview(p.to_owned())),
            Picture::Mission(c, m) => mission(c, Some(m)).map(|p| What::Preview(p.to_owned())),
            Picture::Tribe(tribe) => Some(What::Tribe(*tribe)),
            Picture::Subject(game, tribe, kind, name) => of(game, kind, name).map(|(game, thing)| What::Thing(game, *tribe, thing)),
            Picture::Dressed(game, number, kind, name, _) => {
                of(game, kind, name).map(|(game, thing)| What::Dressed(Tribe { game, number: *number }, thing, super::chains::worn(game)))
            }
            Picture::Game(game) => GameId::ALL.into_iter().find(|g| tag(*g) == game).map(|g| What::Game(g, wusel_skin_original::language_of(&crate::tr::language()), super::look::fine())),
            _ => None,
        };
        if let Some(what) = what {
            let _ = self.ask.send((pic, what));
        }
    }

    /// Something of a tribe, in the pictures it has in a match now.
    pub fn want_thing(&self, pic: Pic, tribe: Tribe, thing: Thing) {
        let _ = self.ask.send((pic, What::Dressed(tribe, thing, super::chains::worn(tribe.game))));
    }

    /// The land of the open map as it is pointed at.
    pub fn want_land(&self, pic: Pic, map: HostMap, repeat: Repeat) {
        let _ = self.ask.send((pic, What::Land(map.into(), repeat)));
    }

    /// The same of a map a host has chosen.
    pub fn want_repeated(&self, pic: Pic, path: PathBuf, repeat: Repeat) {
        let _ = self.ask.send((pic, What::Repeated(path, repeat)));
    }

    pub fn take(&self) -> impl Iterator<Item = (Pic, Image)> + '_ {
        self.made.try_iter()
    }
}
