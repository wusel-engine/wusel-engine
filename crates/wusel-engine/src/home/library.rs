// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps, campaigns and free game data to download. `wusel-library` knows what
//! there is and where it comes from; this shows it on the page.

use super::{Home, gather, maps_to_read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use wusel_input::draw::Image;
use wusel_library::{Config, Entry, Error, Filter, Foreign, Index, Installed, Kind, Library, Preview, SortBy, State, Versions, collections, find, known};
use wusel_match::GameId;
use wusel_menu::world::{Net, Offer, OfferKind, OfferState};
use wusel_ui::draw::Pic;

/// Pixels of a picture, at most.
const PICTURE: (u32, u32) = (480, 360);
/// A download reports more often than anybody can read.
const PAUSE: Duration = Duration::from_millis(150);

pub struct Shelf {
    pub(super) library: Library,
    index: Arc<Index>,
    installed: Arc<Vec<Installed>>,
    /// Pictures that are still being drawn.
    drawing: Vec<(Pic, String)>,
    looked: Instant,
    /// Something has changed since then.
    stale: bool,
    /// Files have come or gone that the list of all maps does not know yet.
    unread: bool,
    /// What was on the disk when the menu opened has been seen here, too.
    known: bool,
    /// Somebody has opened the page: only then are the maps on the disk compared with it.
    visited: bool,
}

impl Shelf {
    pub fn open() -> Self {
        let mut config = Config::new(&crate::platform::get().save_dir());
        config.folders = gather::library_folders();
        config.collections = collections::known();
        let library = Library::start(config);
        library.collect_for(collected());
        Self {
            library,
            index: Arc::default(),
            installed: Arc::default(),
            drawing: Vec::new(),
            looked: Instant::now(),
            stale: false,
            unread: false,
            known: false,
            visited: false,
        }
    }

    fn state(&self, e: &Entry) -> OfferState {
        let part = |done: u64, total: u64| OfferState::Loading(done as f32 / total.max(1) as f32);
        let here = |newer| OfferState::Here { map: if e.kind == Kind::Map { self.map(&e.id) } else { None }, newer, own: false };
        match self.library.state(&e.id) {
            State::Unknown | State::Available => OfferState::Away,
            State::OnlyOnPage | State::Offline => OfferState::Linked,
            State::Waiting => OfferState::Loading(0.0),
            State::Loading { done, total } | State::Paused { done, total } => part(done, total),
            State::Unpacking { .. } | State::Checking => OfferState::Loading(1.0),
            State::Installed => here(false),
            State::AlreadyThere(path) => OfferState::Here { map: Some(path).filter(|_| e.kind == Kind::Map), newer: false, own: true },
            State::Update => here(true),
            State::Failed(e) => OfferState::Failed(why(&e)),
        }
    }

    fn map(&self, id: &str) -> Option<PathBuf> {
        let i = self.installed.iter().find(|i| i.entry.id == id)?;
        Some(i.path(i.maps.first()?))
    }

    fn offer(&self, e: &Entry) -> Offer {
        let language = gather::language();
        let source = self.index.sources.get(&e.source);
        // what the page says about its number is not known is no licence
        let licence = Some(&e.licence).filter(|l| !l.is_empty() && *l != "not-stated").cloned();
        Offer {
            id: e.id.clone(),
            kind: match e.kind {
                Kind::Map => OfferKind::Map,
                Kind::Campaign => OfferKind::Campaign,
                Kind::Data | Kind::AddOn => OfferKind::Data,
            },
            title: e.title.show(language).into(),
            authors: e.authors.clone(),
            group: e.group.clone(),
            collector: e.collected_by.clone(),
            tag: e.game.clone(),
            missions: e.missions.len() as u32,
            players: e.players,
            size: (e.width, e.height),
            class: e.size_class(),
            single_player: e.single_player,
            scripted: e.scripted,
            random: e.tags.iter().any(|t| t == collections::RANDOM),
            date: e.date.clone(),
            text: e.about.show(language).into(),
            site: source.map_or_else(String::new, |s| s.name.clone()),
            from: known::all().iter().find(|k| e.id.split('/').nth(1).is_some_and(|part| k.owns(part))).map(|k| k.id.clone()),
            press: e.get.is_some(),
            page: if e.page.is_empty() { source.map_or_else(String::new, |s| s.page.clone()) } else { e.page.clone() },
            licence,
            source: e.source_code.clone(),
            bytes: e.get.as_ref().map_or(0, |g| g.bytes),
            drawn: self.library.has_preview(&e.id),
            state: self.state(e),
        }
    }

    fn offers(&self) -> Vec<Offer> {
        let here = |e: &Entry| self.library.is_installed(&e.id);
        let order = find(&self.index.entries, &Filter::default(), SortBy::Title, false, gather::language(), here);
        // nobody plays maps of a game they do not have; a free game can be loaded
        let playable = |e: &&Entry| e.kind == Kind::Data || here(e) || e.game_id().is_some_and(|g| wusel_match::files::folder(g).is_some());
        let mut all: Vec<Offer> = order.into_iter().map(|i| &self.index.entries[i]).filter(playable).map(|e| self.offer(e)).collect();
        // first what can be played today
        all.sort_by_key(|o| o.state == OfferState::Linked);
        all
    }
}

/// The games whose maps by others are looked for in the collections: nobody plays those of a game
/// they do not have, and in the original there are none.
fn collected() -> Vec<GameId> {
    let on = crate::options::on("community_maps");
    [GameId::S3, GameId::S4].into_iter().filter(|g| on && wusel_match::files::folder(*g).is_some()).collect()
}

/// Whether the page of maps has a list of those of this source.
pub(super) fn is_listed(k: &known::Known) -> bool {
    k.index.is_some() && collected().iter().any(|g| k.games.iter().any(|x| *x == wusel_menu::world::tag(*g)))
}

/// A site as people call it.
fn site(host: &str) -> &str {
    if host.ends_with("githubusercontent.com") { "GitHub" } else { host }
}

/// Why something was not downloaded or taken in, in the player's words.
pub(super) fn why(e: &Error) -> String {
    match e {
        Error::NoConnection { host, .. } => tr!("lib-no-connection", site = site(host)),
        Error::Later { host, .. } => tr!("lib-later", site = site(host)),
        Error::Gone | Error::Refused(_) | Error::Address(_) | Error::OnlyOnPage => tr!("lib-gone"),
        Error::Changed => tr!("lib-changed"),
        Error::TooLarge | Error::DiskFull => tr!("lib-disk-full"),
        Error::ForeignArchive(Foreign::Program) => tr!("lib-program"),
        Error::ForeignArchive(Foreign::Setup) => tr!("lib-setup"),
        Error::ForeignArchive(_) => tr!("lib-unpack"),
        Error::Part(name) => tr!("lib-part", name = name.as_str()),
        Error::Encrypted => tr!("lib-password"),
        Error::BrokenArchive(_) => tr!("lib-archive"),
        Error::UnsafeArchive(_) => tr!("lib-unsafe"),
        Error::NoMap | Error::NotAMap(_) => tr!("lib-no-map"),
        Error::SavedGame => tr!("lib-saved-game"),
        Error::Unknown => tr!("lib-unknown"),
        Error::AddOn => tr!("lib-add-on"),
        Error::AlreadyHere => tr!("lib-already"),
        e => e.to_string(),
    }
}

/// A file with presets, random maps or computer players as text.
fn text_with_codes(path: &Path) -> Option<String> {
    const LONGEST: u64 = 32 << 20;
    if std::fs::metadata(path).ok()?.len() > LONGEST {
        return None;
    }
    let text = String::from_utf8(std::fs::read(path).ok()?).ok()?;
    wusel_menu::shared::has_codes(&text).then_some(text)
}

impl Home {
    /// The page is open, or somebody wants to know what is new.
    pub(super) fn look_for_offers(&mut self, at_once: bool) {
        self.shelf.library.collect_for(collected());
        self.shelf.library.refresh(at_once);
        self.shelf.visited = true;
        self.shelf.stale = true;
        self.compare_maps();
    }

    /// Which of the maps offered are on this computer already, whatever their files are called.
    pub(super) fn compare_maps(&mut self) {
        if self.shelf.visited && self.maps.done {
            let of = |m: &wusel_catalog::MapEntry| m.path().filter(|_| matches!(m.game, GameId::S3 | GameId::S4)).map(PathBuf::from);
            self.shelf.library.compare(self.maps.maps.iter().filter_map(of).collect());
        }
    }

    pub(super) fn download(&mut self, id: &str) {
        self.shelf.library.download(id);
        self.shelf.stale = true;
    }

    pub(super) fn stop_download(&mut self, id: &str) {
        self.shelf.library.cancel(id);
        self.shelf.stale = true;
    }

    pub(super) fn remove(&mut self, id: &str) {
        self.shelf.library.remove(id, Versions::All);
    }

    /// A map or an archive somebody has loaded with a browser, or got from a
    /// friend; or a text with codes.
    pub fn add_file(&mut self, path: PathBuf) {
        match text_with_codes(&path) {
            // (several files at once are one text)
            Some(text) => self.dropped = format!("{}{text}\n", self.dropped),
            None => {
                let source = self.menu.hand_for();
                self.hand_over(vec![path], source, false);
            }
        }
    }

    pub(super) fn look_dropped(&mut self) {
        if !self.dropped.is_empty() {
            let text = std::mem::take(&mut self.dropped);
            self.menu.pasted(&mut self.ui, &text);
        }
    }

    /// Everything of a source is seen in the game, or nothing.
    pub(super) fn switch(&mut self, source: &str, on: bool) {
        self.shelf.library.switch(source, on);
    }

    pub(super) fn is_campaign(&mut self, id: &str, yes: bool) {
        self.shelf.library.is_campaign(id, yes);
    }

    pub(super) fn forget(&mut self, id: &str) {
        self.shelf.library.forget(id);
    }

    /// What has come from the library. True if the page has to be drawn again.
    pub(super) fn look_library(&mut self) -> bool {
        let shelf = &mut self.shelf;
        shelf.stale |= shelf.library.poll();
        if !shelf.stale || shelf.looked.elapsed() < PAUSE {
            return false;
        }
        (shelf.stale, shelf.looked) = (false, Instant::now());

        // pictures that were not ready when the page asked for them
        for (pic, id) in std::mem::take(&mut shelf.drawing) {
            self.offered_picture(pic, &id);
        }

        let shelf = &mut self.shelf;
        let status = shelf.library.status();
        let w = &mut self.menu.world;
        let empty = shelf.index.entries.iter().all(|e| e.kind == Kind::Data);
        w.library_state = match status.problem {
            _ if !status.ready || status.refreshing && empty => Net::Busy,
            // (the list we have stays in use)
            Some(e) => Net::Failed(why(&e)),
            None => Net::Ready,
        };
        let (index, installed) = (shelf.library.index(), shelf.library.installed());
        let other_list = !Arc::ptr_eq(&index, &shelf.index);
        let other_files = !Arc::ptr_eq(&installed, &shelf.installed);
        (shelf.index, shelf.installed) = (index, installed);
        let known = shelf.known;
        shelf.known |= status.ready;
        if !known {
            // the games, their campaigns and the maps have just been read with these files
            self.library_campaigns();
            self.shelf_changed();
            return true;
        }
        if other_files {
            wusel_match::files::forget();
            if gather::games() != w.games {
                // a whole game is here (or gone), with its campaigns and all
                self.games_changed();
                return true;
            }
        }
        let w = &mut self.menu.world;
        let shelf = &mut self.shelf;
        if other_list || other_files {
            self.menu.set_library(&mut self.ui, shelf.offers());
            let w = &mut self.menu.world;
            // campaigns of the community stand behind those of the games
            w.campaigns = gather::campaigns(gather::language());
            w.campaigns.extend(shelf.library.campaigns(gather::language(), &wusel_match::files::installed()));
        } else {
            for o in &mut w.library {
                if let Some(e) = shelf.library.entry(&o.id) {
                    (o.state, o.drawn) = (shelf.state(&e), shelf.library.has_preview(&o.id));
                }
            }
        }
        // (a group of a hundred maps is read once, not after each of them)
        self.shelf.unread |= other_files;
        if self.shelf.unread && !self.shelf.library.is_loading() {
            self.shelf.unread = false;
            self.maps = wusel_catalog::MapList::start(maps_to_read());
        }
        self.shelf_changed();
        true
    }

    /// The campaigns that are downloaded, after the others were read again.
    pub(super) fn library_campaigns(&mut self) {
        let more = self.shelf.library.campaigns(gather::language(), &wusel_match::files::installed());
        let w = &mut self.menu.world;
        let new = more.into_iter().filter(|m| w.campaigns.iter().all(|c| c.id != m.id)).collect::<Vec<_>>();
        w.campaigns.extend(new);
        self.menu.world.library = self.shelf.offers();
    }

    pub(super) fn offered_picture(&mut self, pic: Pic, id: &str) {
        match self.shelf.library.preview(id, PICTURE.0, PICTURE.1) {
            Preview::Ready(p) => {
                let i = Image { w: p.width, h: p.height, rgba: p.rgba.clone() };
                self.ui.lend(pic, i.w as f32, i.h as f32);
                self.ui.land(pic, &i);
                self.fresh.push_back((pic, i));
            }
            Preview::Drawing => self.shelf.drawing.push((pic, id.into())),
            Preview::Missing => {}
        }
    }
}
