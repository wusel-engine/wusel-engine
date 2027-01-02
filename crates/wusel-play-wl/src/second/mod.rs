// SPDX-License-Identifier: GPL-3.0-or-later

//! A match of Widelands with the windows of Settlers II.
//!
//! The windows are the ones of `wusel-ui-s2`. Here is what they ask about the match, and what they want from it.
//! Whoever does not have Settlers II gets the windows in [`crate::pages`], and so do the scenarios.
//!
//! | Module | What |
//! |---|---|
//! | [`names`] | what things are called, in every language |
//! | [`pictures`] | what of Settlers II stands for the things of Widelands |
//! | [`answers`] | what the windows get to know of the match |
//! | [`pages`] | what the windows show that only Widelands has |
//! | [`market`] | offers to other players and what was agreed on |
//! | [`questions`] | what they ask before something that cannot be taken back |
//! | [`orders`] | from what somebody does in them to an order for the rules |
//! | [`seat`] | the windows of one seat: its input, what comes of it |
//! | [`overlay`] | what is written over the land |

pub mod answers;
pub mod market;
pub mod names;
pub mod orders;
pub mod overlay;
pub mod pages;
pub mod pictures;
pub mod questions;
pub mod seat;

use crate::seat::Around;
use anyhow::{Context, Result};
use pictures::{Likes, Mixed};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wusel_formats_s2::content::{Nation, io};
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_wl::model::{BuildingKind, BuildingSize, Data, HelpTexts, Item, WorkerKind};
use wusel_ui_s2::art::{self, Art};
use wusel_ui_s2::game::{Building, Entry, Extra, Good, Job, Kept, Kinds};
use wusel_ui_s2::gpu::Renderer;
use wusel_ui_s2::look::{Look, Other, Others};
use wusel_ui_s2::words::Language;
use wusel_view_wl::second::{equals, split};
use wusel_wl::State;

/// Whose houses can be seen.
const NATIONS: [Nation; 4] = [Nation::Romans, Nation::Vikings, Nation::Africans, Nation::Japanese];

/// What a client lets people choose of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Windows {
    /// Of the player, such as `de`.
    pub language: String,
    pub ui: wusel_ui_s2::Options,
    /// What the window for the keys says, if they are not those of the original.
    pub key_help: Option<Arc<str>>,
}

/// What everybody at the screen shares.
pub struct Book {
    pub look: Arc<Look>,
    /// Such as `de`.
    pub language: String,
    /// By the numbers of the players; the first one is nobody.
    pub kinds: Vec<Kinds>,
    pub nations: Vec<Nation>,
    /// The curve of the statistics that each ware belongs to, by its number in the data.
    pub groups: Vec<Option<wusel_ui_s2::game::Merchandise>>,
}

/// The same with the pictures on the graphics card.
pub struct Second {
    pub book: Book,
    pub renderer: Renderer,
}

/// The language of Settlers II that is nearest to the player's.
pub fn words_in(language: &str) -> Language {
    match language.get(..2).unwrap_or("") {
        "de" => Language::German,
        "fr" => Language::French,
        _ => Language::English,
    }
}

impl Second {
    /// `two`: the folder of Settlers II.
    pub fn open(device: &wgpu::Device, format: wgpu::TextureFormat, two: &Path, landscape: Landscape, state: &State, language: &str) -> Result<Second> {
        let data = &state.data;
        let art = Art::open(two, landscape, &NATIONS).context("the windows of Settlers II")?;
        let asked = words_in(language);
        let mut look = art.look(two, asked);
        // An edition with other languages only: its own are better than none.
        for other in [Language::English, Language::German, Language::French] {
            if look.texts.game.is_empty() {
                look = art.look(two, other);
            }
        }
        if look.texts.game.is_empty()
            && let Some(own) = art::own_texts(two, asked)
        {
            (look.language, look.texts) = (asked, own);
        }
        let likes = Likes::new(data);
        likes.measure(&mut look, &NATIONS);
        look.texts.others = others(data, &likes, language);
        let nations = state.players.iter().map(|p| data.tribes.get(usize::from(p.tribe)).map_or(Nation::Romans, |t| equals::nation(&t.name))).collect();
        let kinds = (0..state.players.len()).map(|n| kinds(state, n as u8, language)).collect();
        let groups = data.wares.iter().map(|w| answers::group(&w.object.name)).collect();
        let book = Book { look: Arc::new(look), language: language.into(), kinds, nations, groups };
        Ok(Second { book, renderer: Renderer::new(device, format, Box::new(Mixed { art, likes })) })
    }
}

/// One of the texts that belong to a thing of a tribe.
pub(crate) fn topic<'a>(texts: &'a HelpTexts, key: &str) -> &'a str {
    texts.iter().find(|t| t.0 == key).map_or("", |t| &t.1)
}

/// Names and a word about what they are for.
fn others(data: &Data, likes: &Likes, language: &str) -> Others {
    let help = |texts: Option<&HelpTexts>| texts.map_or(String::new(), |t| crate::pages::plain(topic(t, "purpose")));
    let mut list = Others::default();
    for (n, b) in data.buildings.iter().enumerate() {
        let (_, name) = split(data, &b.object.name);
        let like = likes.buildings[n];
        let own = if like.same && !names::keeps_name(name) { names::building(like.like, language) } else { None };
        let texts = data.tribes.iter().flat_map(|t| &t.buildings).find(|t| t.0.index() == n).map(|t| &t.1);
        list.buildings.push(Other { name: own.map_or_else(|| b.object.descname.clone(), str::to_string), help: help(texts) });
    }
    // Two houses of a tribe with one name would be hard to tell apart.
    for tribe in &data.tribes {
        let mut seen: Vec<String> = Vec::new();
        for (kind, _) in &tribe.buildings {
            let own = &data.buildings[kind.index()].object.descname;
            if seen.contains(&list.buildings[kind.index()].name) {
                list.buildings[kind.index()].name = own.clone();
            }
            seen.push(list.buildings[kind.index()].name.clone());
        }
    }
    for (n, w) in data.wares.iter().enumerate() {
        let like = likes.goods[n];
        let own = if like.same { names::good(like.like, language) } else { None };
        let texts = data.tribes.iter().flat_map(|t| t.wares.iter().flatten()).find(|t| t.ware.index() == n).map(|t| &t.help);
        list.goods.push(Other { name: own.map_or_else(|| w.object.descname.clone(), str::to_string), help: help(texts) });
    }
    for (n, w) in data.workers.iter().enumerate() {
        let like = likes.jobs[n];
        let own = if like.same && w.kind != WorkerKind::Soldier { names::job(like.like, language) } else { None };
        let texts = data.tribes.iter().flat_map(|t| t.workers.iter().flatten()).find(|t| t.worker.index() == n).map(|t| &t.help);
        list.jobs.push(Other { name: own.map_or_else(|| w.object.descname.clone(), str::to_string), help: help(texts) });
    }
    list
}

pub(crate) fn kept(item: Item) -> Kept {
    match item {
        Item::Ware(w) => Kept::Good(Good::Other(w.0)),
        Item::Worker(w) => Kept::Job(Job::Other(w.0)),
    }
}

/// What a player can build, and everything there is in the windows, in the order of its tribe.
fn kinds(state: &State, player: u8, language: &str) -> Kinds {
    let mut kinds = Kinds::default();
    if !state.players[usize::from(player)].plays {
        return kinds;
    }
    let tribe = state.tribe(player);
    for (kind, _) in &tribe.buildings {
        let (b, this) = (&state.data.buildings[kind.index()], Building::Other(kind.0));
        if matches!(b.kind, BuildingKind::ConstructionSite | BuildingKind::DismantleSite) {
            continue;
        }
        kinds.buildings.push(this);
        if matches!(b.kind, BuildingKind::ProductionSite(_) | BuildingKind::TrainingSite(..)) {
            kinds.producers.push(this);
        }
        let waits = (b.needs_seafaring && !state.seafaring) || (b.needs_waterways && state.longest_waterway < 2);
        if b.buildcost.is_none() || waits {
            continue;
        }
        match b.size {
            Some(BuildingSize::Small) => kinds.huts.push(this),
            Some(BuildingSize::Medium) => kinds.houses.push(this),
            Some(BuildingSize::Big) => kinds.castles.push(this),
            Some(BuildingSize::Mine) => kinds.mines.push(this),
            Some(BuildingSize::Port) => kinds.harbors.push(this),
            None => {}
        }
    }
    kinds.goods = tribe.wares.iter().flatten().map(|w| Good::Other(w.ware.0)).collect();
    kinds.people = tribe.workers.iter().flatten().map(|w| Kept::Job(Job::Other(w.worker.0))).collect();
    let entry = |pic: usize, name: names::Word, kind: u16| Entry { pic, name: name.get(language).into(), page: Extra { kind, ..Extra::default() } };
    kinds.adjust = [
        entry(134, names::Word::Stocks, pages::STOCKS),
        entry(io::TOOLS, names::Word::Soldiers, pages::SOLDIERS),
        entry(198, names::Word::SeaTravel, pages::SEA),
        entry(133, names::Word::Help, pages::HELP),
    ];
    kinds
}

/// What somebody has chosen in the windows that only Widelands has, until an order comes of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Memo {
    /// The soldiers for an attack by their numbers, and where it goes.
    pub chosen: Vec<u32>,
    pub target: Option<wusel_s2::geometry::Pt>,
    /// Rather burn the house than take it.
    pub destroy: bool,
    /// The house whose wares shall not be saved when it is taken down or rebuilt.
    pub lose: Option<wusel_s2::geometry::Pt>,
    /// The trade that is about to be offered.
    pub draft: crate::act::Draft,
    /// Whether to load the match saved last: the question, what it is about, and the keys.
    pub load: Option<[String; 3]>,
}

impl Memo {
    /// Whether the wares in a house are saved.
    pub fn keeps(&self, at: wusel_s2::geometry::Pt) -> bool {
        self.lose != Some(at)
    }
}

/// Where Settlers II is, if the windows of a match can come from it.
pub fn wanted(windows: &Option<Windows>, two: &Option<PathBuf>, folder: &str) -> Option<(String, PathBuf)> {
    // (the story of a scenario tells people to press the buttons of Widelands)
    if !folder.is_empty() {
        return None;
    }
    Some((windows.as_ref()?.language.clone(), two.clone()?))
}

/// The map's nodes as the windows know them, and back.
pub(crate) fn point(p: wusel_s2::geometry::Pt) -> wusel_ui_s2::game::Point {
    wusel_ui_s2::game::Point { x: p.x, y: p.y }
}

pub(crate) fn pt(p: wusel_ui_s2::game::Point) -> wusel_s2::geometry::Pt {
    wusel_s2::geometry::Pt::new(p.x, p.y)
}

/// The player whose orders count at a place.
pub(crate) fn orders_for(a: &Around, player: Option<u8>) -> Option<u8> {
    player.filter(|p| a.state.players.get(usize::from(*p)).is_some_and(|q| q.plays && !q.gave_up))
}
