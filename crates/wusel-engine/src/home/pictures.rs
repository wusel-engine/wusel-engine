// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures the pages ask for, made on a thread of their own: people
//! scroll through hundreds of maps.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;
use wusel_catalog::Campaign;
use wusel_input::draw::Image;
use wusel_match::GameId;
use wusel_match::setup::Tribe;
use wusel_match::stats::Subject;
use wusel_menu::world::{Picture, tag};
use wusel_portraits::{Portrait, Portraits, Thing};
use wusel_ui::draw::Pic;

/// Pixels of a map's preview, at most.
const MAP: (u32, u32) = (640, 480);

/// Pixels of a land to point at.
const LAND: u32 = 1024;

/// Pixels of a building or a good, with the air around it: enough for a line of a list on a
/// phone, and in the shape lists have for pictures.
const THING: (u32, u32) = (240, 160);

/// How long the games' files stay open when nobody asks for more.
const KEEP: Duration = Duration::from_secs(2);

enum What {
    /// Of a map.
    Preview(PathBuf),
    /// All of a map and no more, to point at.
    Whole(PathBuf),
    /// The building of a tribe.
    Tribe(Tribe),
    /// Something of a game: of the tribe with this number, or of whoever has it.
    Thing(GameId, Option<u8>, Thing),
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
        let image = match &what {
            What::Preview(path) => preview(path),
            What::Whole(path) => drawn(path, wusel_catalog::whole(path, LAND)),
            What::Tribe(tribe) => portraits.get(*tribe, &Thing::Tribe).map(framed),
            What::Thing(game, tribe, thing) => portraits.find(*game, *tribe, thing).map(framed),
        };
        if let Some(image) = image
            && send.send((pic, image)).is_err()
        {
            return;
        }
    }
}

fn framed(p: Portrait) -> Image {
    let p = p.framed(THING.0, THING.1);
    Image { w: p.width, h: p.height, rgba: p.rgba }
}

fn preview(path: &Path) -> Option<Image> {
    if path.extension().is_some_and(|e| e == wusel_map::file::EXTENSION) {
        return super::bench::picture(path);
    }
    drawn(path, wusel_catalog::preview(path, MAP.0, MAP.1))
}

fn drawn<E: std::fmt::Display>(path: &Path, made: Result<wusel_catalog::Picture, E>) -> Option<Image> {
    match made {
        Ok(p) => Some(Image { w: p.width, h: p.height, rgba: p.rgba }),
        Err(e) => {
            log::info!("no picture of {}: {e}", path.display());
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
        let what = match what {
            Picture::Map(path) => Some(What::Preview(path.clone())),
            Picture::Campaign(c) => mission(c, None).map(|p| What::Preview(p.to_owned())),
            Picture::Mission(c, m) => mission(c, Some(m)).map(|p| What::Preview(p.to_owned())),
            Picture::Tribe(tribe) => Some(What::Tribe(*tribe)),
            Picture::Subject(game, tribe, kind, name) => {
                let game = GameId::ALL.into_iter().find(|g| tag(*g) == game);
                let thing = match kind {
                    Subject::Building => Some(Thing::Building(name.clone())),
                    Subject::Unit => Some(Thing::Unit(name.clone())),
                    Subject::Good => Some(Thing::Good(name.clone())),
                    Subject::Spell | Subject::General => None,
                };
                game.zip(thing).map(|(game, thing)| What::Thing(game, *tribe, thing))
            }
            _ => None,
        };
        if let Some(what) = what {
            let _ = self.ask.send((pic, what));
        }
    }

    /// The land of a map as it is pointed at.
    pub fn want_land(&self, pic: Pic, path: &Path) {
        let _ = self.ask.send((pic, What::Whole(path.to_owned())));
    }

    pub fn take(&self) -> impl Iterator<Item = (Pic, Image)> + '_ {
        self.made.try_iter()
    }
}
