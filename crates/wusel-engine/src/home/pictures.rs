// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures the pages ask for, made on a thread of their own: people
//! scroll through hundreds of maps.

use crate::gpu::Gpu;
use crate::online::HostMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use wusel_catalog::{Campaign, Ground, Part};
use wusel_input::draw::Image;
use wusel_match::GameId;
use wusel_match::repeat::Repeat;
use wusel_match::setup::Tribe;
use wusel_match::stats::Subject;
use wusel_menu::world::{Picture, is_on_trial, tag};
use wusel_portraits::{Portrait, Portraits, Thing, Worn};
use wusel_skin_glass::Paintings;
use wusel_ui::draw::Pic;

/// Pixels of a map's preview, at most.
const MAP: (u32, u32) = (640, 480);

/// The same where it stands alone.
const MAP_LARGE: (u32, u32) = (1536, 1152);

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

const NONE: Image = Image { w: 0, h: 0, rgba: Vec::new() };

enum What {
    /// Of a map, at most so many pixels.
    Preview(PathBuf, (u32, u32)),
    /// The large one of a map of Settlers IV, with the wall of peace between these sides.
    Walled(PathBuf, Vec<Option<(u8, u8)>>),
    /// Of the map of this mission of this campaign, with everybody's place.
    Briefing(PathBuf, String, String),
    /// The world of Settlers II as the game shows it, with a camp at each of these places; if it cannot
    /// be read, the map of a mission.
    World(Vec<(u16, u16)>, Option<PathBuf>),
    /// One of our emblems.
    Emblem(&'static str),
    /// What a game has painted of this campaign, or this emblem of ours.
    Painting(String, &'static str),
    /// All of the land that is open and no more, to point at.
    Land(Box<HostMap>, Repeat),
    /// The same for a map that is not open here.
    Repeated(PathBuf, Repeat),
    /// The building of a tribe.
    Tribe(Tribe),
    /// Something of a game: of the tribe with this number, or of whoever has it.
    Thing(GameId, Option<u8>, Thing),
    /// Its name as it writes it itself, in this language; with this, and with a ribbon that says it is experimental.
    Game(GameId, &'static str, Option<Gpu>),
    /// What the map does while the mouse pulls it.
    Drag(bool),
    /// Our own sign for it, and whether it is installed.
    Sign(String, bool),
    /// In the pictures of others, if they have some for it.
    Dressed(Tribe, Thing, Worn),
}

/// So long the emblems of the games wait for the slowest of them.
const TOGETHER: Duration = Duration::from_secs(10);

pub struct Pictures {
    ask: Sender<(Pic, What)>,
    made: Receiver<(Pic, Image)>,
    walls: Receiver<(Pic, Vec<Part>)>,
    emblems: Together,
}

/// Pictures that stand side by side and are seen all at once or not yet: some of them with the
/// others still empty would look like a mistake.
#[derive(Default)]
struct Together {
    awaited: Vec<Pic>,
    held: Vec<(Pic, Image)>,
    since: Option<Instant>,
}

impl Together {
    fn wait_for(&mut self, pic: Pic, now: Instant) {
        if !self.awaited.contains(&pic) {
            self.awaited.push(pic);
        }
        self.since.get_or_insert(now);
    }

    /// Of what was made, what may be seen now.
    fn pass(&mut self, made: impl Iterator<Item = (Pic, Image)>, now: Instant) -> Vec<(Pic, Image)> {
        let mut seen = Vec::new();
        for (pic, i) in made {
            match self.awaited.iter().position(|p| *p == pic) {
                Some(n) => {
                    self.awaited.swap_remove(n);
                    self.held.push((pic, i));
                }
                None => seen.push((pic, i)),
            }
        }
        if self.awaited.is_empty() || self.since.is_some_and(|s| now.duration_since(s) >= TOGETHER) {
            seen.append(&mut self.held);
            // (whatever comes after all comes by itself)
            *self = Self::default();
        }
        seen
    }
}

impl Default for Pictures {
    fn default() -> Self {
        let (ask, asked) = channel();
        let (send, made) = channel();
        let (tell, walls) = channel();
        let thread = std::thread::Builder::new().name("pictures".into()).spawn(move || make(&asked, &send, &tell));
        if let Err(e) = thread {
            log::error!("no thread for pictures: {e}");
        }
        Self { ask, made, walls, emblems: Together::default() }
    }
}

fn make(asked: &Receiver<(Pic, What)>, send: &Sender<(Pic, Image)>, tell: &Sender<(Pic, Vec<Part>)>) {
    let mut portraits = Portraits::default();
    let mut waiting: Vec<(Pic, What)> = Vec::new();
    // the map that was repeated last: often it is wanted again
    let mut open: Option<HostMap> = None;
    // (the pages of the menu are large, and a list shows several of them)
    let mut paintings: Option<Paintings> = None;
    let emblem = |name| wusel_drawings::emblems::emblem(name, MAP.0, MAP.1).map(|e| Image { w: e.width, h: e.height, rgba: e.rgba });
    loop {
        if waiting.is_empty() {
            let next = match portraits.is_open() || paintings.is_some() {
                true => asked.recv_timeout(KEEP),
                false => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match next {
                Ok(next) => waiting.push(next),
                Err(RecvTimeoutError::Timeout) => {
                    portraits.close();
                    paintings = None;
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        // what somebody looks at now was asked for last
        waiting.extend(asked.try_iter());
        let Some((pic, what)) = waiting.pop() else { continue };
        let image = match what {
            What::Preview(path, size) => super::seen::or_make(&path, size, || preview(&path, size)),
            What::Walled(path, sides) => match wusel_catalog::walled(&path, &sides, MAP_LARGE.0, MAP_LARGE.1) {
                Ok(w) => {
                    let _ = tell.send((pic, w.parts));
                    Some(Image { w: w.picture.width, h: w.picture.height, rgba: w.picture.rgba })
                }
                Err(e) => {
                    log::info!("no wall on {}: {e}", path.display());
                    super::seen::or_make(&path, MAP_LARGE, || preview(&path, MAP_LARGE))
                }
            },
            What::Briefing(path, campaign, mission) => match super::briefing::picture(&path, &campaign, &mission) {
                Ok(i) => Some(i),
                Err(e) => {
                    log::info!("no places on {}: {e:#}", path.display());
                    super::seen::or_make(&path, MAP, || preview(&path, MAP))
                }
            },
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
            What::World(won, or) => {
                let folder = wusel_match::files::folder(GameId::S2).ok_or_else(|| "not installed".to_string());
                let made = folder.and_then(|f| wusel_skin_glass::world(&f, wusel_catalog::campaigns::WORLD, &won)).inspect_err(|e| log::info!("no picture of the world: {e}"));
                made.ok().or_else(|| or.and_then(|p| preview(&p, MAP)))
            }
            What::Emblem(name) => emblem(name),
            What::Painting(campaign, name) => {
                if paintings.is_none() {
                    paintings = wusel_match::files::folder(GameId::S4).map(|f| Paintings::new(&f));
                }
                let made = paintings.as_mut().and_then(|p| p.get(&campaign).inspect_err(|e| log::info!("no painting of {campaign}: {e}")).ok());
                made.or_else(|| emblem(name))
            }
            // (one without a size says that there is none)
            What::Sign(game, here) => Some(wusel_menu::choice::drawn_sign(&game, here).map_or(NONE, |(w, h, rgba)| Image { w, h, rgba })),
            What::Drag(with) => Some(wusel_menu::choice::drag(with).map_or(NONE, |(w, h, rgba)| Image { w, h, rgba })),
            What::Game(game, language, trial) => {
                // (all of them are to be seen at once: see `Together`)
                let send = send.clone();
                std::thread::spawn(move || {
                    let folder = super::look::with_name(game, language);
                    // (Widelands has only the one)
                    let made = folder.and_then(|f| {
                        let name = wusel_skin_glass::name(game, &f, language, super::seen::name_or_make);
                        name.or_else(|| wusel_skin_glass::logo(game, &f, language))
                    });
                    let made = made.map(|i| match trial {
                        Some(gpu) => super::previews::on_trial(&gpu, &i),
                        None => i,
                    });
                    send.send((pic, made.unwrap_or(NONE)))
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

pub(super) fn preview(path: &Path, (w, h): (u32, u32)) -> Option<Image> {
    // (one of our own files has a small picture in it, but that is a square, whatever the land is like: they are
    // drawn like all others)
    match wusel_catalog::preview(path, w, h) {
        Ok(p) => Some(Image { w: p.width, h: p.height, rgba: p.rgba }),
        Err(e) => {
            log::info!("no picture of {}: {e}", path.display());
            super::bench::picture(path).filter(|_| path.extension().is_some_and(|e| e.eq_ignore_ascii_case(wusel_map::file::EXTENSION)))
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
    /// Ask for a picture. What cannot be drawn stays the skin's empty frame; that a game has
    /// neither an icon nor a name is said with a picture without a size.
    pub fn want(&mut self, gpu: &Gpu, pic: Pic, what: &Picture, campaigns: &[Campaign]) {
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
            Picture::Map(path) => Some(What::Preview(path.clone(), MAP)),
            Picture::MapLarge(path) => Some(What::Preview(path.clone(), MAP_LARGE)),
            Picture::Walled(path, sides) => Some(What::Walled(path.clone(), sides.clone())),
            Picture::Emblem(name) => Some(What::Emblem(name)),
            Picture::Painting(campaign, name) => Some(What::Painting(campaign.clone(), name)),
            Picture::Campaign(id, won) => {
                let c = campaigns.iter().find(|c| c.id == *id);
                let won = c.into_iter().flat_map(|c| won.iter().filter_map(|m| c.mission(m)?.place)).collect();
                c.map(|c| What::World(won, c.missions.iter().find_map(|m| m.path()).map(Path::to_owned)))
            }
            Picture::Mission(c, m) => mission(c, Some(m)).map(|p| What::Preview(p.to_owned(), MAP)),
            Picture::Briefing(c, m) => mission(c, Some(m)).map(|p| What::Briefing(p.to_owned(), c.clone(), m.clone())),
            Picture::Tribe(tribe) => Some(What::Tribe(*tribe)),
            Picture::Subject(game, tribe, kind, name) => of(game, kind, name).map(|(game, thing)| What::Thing(game, *tribe, thing)),
            Picture::Dressed(game, number, kind, name, _) => {
                of(game, kind, name).map(|(game, thing)| What::Dressed(Tribe { game, number: *number }, thing, super::chains::worn(game)))
            }
            Picture::Drag(with) => Some(What::Drag(*with)),
            Picture::Sign(game, here) => Some(What::Sign(game.clone(), *here)),
            Picture::Game(game) => GameId::ALL.into_iter().find(|g| tag(*g) == game).map(|g| What::Game(g, wusel_skin_glass::language_of(&crate::tr::language()), is_on_trial(g).then(|| gpu.clone()))),
            _ => None,
        };
        if let Some(what) = what {
            if matches!(what, What::Game(..) | What::Sign(..)) {
                self.emblems.wait_for(pic, Instant::now());
            }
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

    /// What was found out about the land of the sides, by the picture that shows it.
    pub fn take_walls(&self) -> Vec<(Pic, Vec<Part>)> {
        self.walls.try_iter().collect()
    }

    pub fn take(&mut self) -> Vec<(Pic, Image)> {
        self.emblems.pass(self.made.try_iter(), Instant::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_ui::node::id;

    fn made(names: &[&str]) -> Vec<(Pic, Image)> {
        names.iter().map(|n| (id(n), Image { w: 1, h: 1, rgba: vec![0; 4] })).collect()
    }

    fn names(seen: &[(Pic, Image)]) -> Vec<Pic> {
        seen.iter().map(|(p, _)| *p).collect()
    }

    /// A map of our editor is seen like those of its game, also a wide or a high one: slanted, all of it, and nothing
    /// around it.
    #[test]
    fn our_own_maps_are_slanted_too() {
        use wusel_map::doc::{Document, Game};
        let folder = std::env::temp_dir().join(format!("wusel-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for (w, h) in [(256, 256), (320, 192), (192, 320)] {
            let path = folder.join(format!("{w}x{h}.wuselmap"));
            wusel_map::file::save(&Document::new(Game::S4, 16, w, h).unwrap(), &path).unwrap();
            let i = preview(&path, MAP).unwrap();
            assert_eq!((i.w, i.h), MAP);
            let clear = |x: u32, y: u32| i.rgba[((y * i.w + x) * 4 + 3) as usize] == 0;
            let row = |y: u32| (0..i.w).filter(|x| !clear(*x, y)).collect::<Vec<_>>();
            let rows: Vec<u32> = (0..i.h).filter(|y| !row(*y).is_empty()).collect();
            let (top, bottom) = (row(rows[1]), row(rows[rows.len() - 2]));
            // it leans to the right, and is as wide above as below
            assert!(top[0] > bottom[0] + 60, "{w}x{h}: {} {}", top[0], bottom[0]);
            assert!(top.len().abs_diff(bottom.len()) <= 4, "{w}x{h}: {} {}", top.len(), bottom.len());
            // it fills the picture in one direction
            assert!(rows.len() as u32 >= i.h - 2 || top[top.len() - 1] + 4 >= i.w, "{w}x{h}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn emblems_are_seen_all_at_once() {
        let (mut all, now) = (Together::default(), Instant::now());
        ["one", "two", "three"].iter().for_each(|n| all.wait_for(id(n), now));
        // (a map does not wait for them)
        assert_eq!(names(&all.pass(made(&["two", "map"]).into_iter(), now)), [id("map")]);
        assert!(all.pass(made(&["one"]).into_iter(), now).is_empty());
        assert!(all.pass(made(&[]).into_iter(), now).is_empty());
        // one without a picture says so with an empty one, and is waited for no longer
        let last = all.pass([(id("three"), NONE)].into_iter(), now);
        assert_eq!(names(&last), [id("two"), id("one"), id("three")]);
        assert!(all.pass(made(&[]).into_iter(), now).is_empty());
    }

    #[test]
    fn a_lost_emblem_does_not_keep_the_others_away() {
        let (mut all, now) = (Together::default(), Instant::now());
        ["one", "lost"].iter().for_each(|n| all.wait_for(id(n), now));
        assert!(all.pass(made(&["one"]).into_iter(), now).is_empty());
        assert_eq!(names(&all.pass(made(&[]).into_iter(), now + TOGETHER)), [id("one")]);
        assert_eq!(names(&all.pass(made(&["lost"]).into_iter(), now + TOGETHER)), [id("lost")]);
        // the next ones wait for each other again
        ["one", "two"].iter().for_each(|n| all.wait_for(id(n), now + TOGETHER));
        assert!(all.pass(made(&["one"]).into_iter(), now + TOGETHER).is_empty());
    }
}
