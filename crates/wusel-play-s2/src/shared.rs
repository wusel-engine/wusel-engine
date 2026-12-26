// SPDX-License-Identifier: GPL-3.0-or-later

//! What all seats of a table use together: letters and settings of the
//! players, what each of them sees, pictures, words.

use crate::answers::{Answers, ClientInfo, Minis};
use crate::eyes::{Among, Eyes};
use crate::keys::Keys;
use crate::letters::Letters;
use crate::mission::{Book, Texts};
use crate::options::Options;
use crate::orders::Wishes;
use crate::terrain::Terrain;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use wusel_formats_s2::Image;
use wusel_gpu::Gpu;
use wusel_gpu::fine::Maker;
use wusel_input::chord::Chord;
use wusel_input::kind::PadKind;
use wusel_looks::wardrobe::{Choice, Wardrobe};
use wusel_s2::State;
use wusel_s2::path::Finder;
use wusel_ui_s2::game::Point;
use wusel_view_s2::look::*;
use wusel_view_s2::scene::Player;
use wusel_view_s2::view::View;

/// One of the players of a match, also of those at other screens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Who {
    pub name: String,
    /// Any colour. The original's own ones get its own shades.
    pub color: [u8; 3],
    /// Milliseconds, of players at other machines.
    pub ping: Option<u16>,
}

/// How the client lets time pass, for what the interface shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mode {
    pub paused: bool,
    /// Times the normal speed.
    pub speed: f32,
    /// With other machines: nobody can load, or change the speed alone.
    pub network: bool,
    /// Somebody else can read what is written here.
    pub chat: bool,
    /// Whoever plays here plays alone and may try things in the match ([`crate::Out::TryThings`]).
    pub tries: bool,
}

impl Default for Mode {
    fn default() -> Self {
        Self { paused: false, speed: 1.0, network: false, chat: false, tries: false }
    }
}

/// What belongs to a player and not to the seat: two people can play one
/// player.
#[derive(Default)]
pub struct Desk {
    pub letters: Letters,
    pub wishes: Wishes,
}

/// The pictures of what one player, or somebody who watches, can see.
pub struct Viewer {
    pub player: Option<u8>,
    pub eyes: Eyes,
    pub view: View,
    pub minis: Minis,
}

/// Whose question it is, and what part of the map is in view.
#[derive(Clone, Copy, Debug)]
pub struct Viewpoint {
    pub player: Option<u8>,
    pub viewer: usize,
    pub center: Point,
    pub view: (u16, u16),
    /// The page of the mission's diary that has just opened.
    pub page: Option<usize>,
}

pub struct Shared {
    pub who: Vec<Who>,
    /// One per player.
    pub desks: Vec<Desk>,
    /// The letters of somebody who watches.
    pub nobody: Letters,
    pub viewers: Vec<Viewer>,
    pub(crate) wardrobe: Wardrobe,
    /// The looks in the order in which they are asked now.
    worn: Looks,
    colors: Vec<Player>,
    terrain: Terrain,
    format: wgpu::TextureFormat,
    /// Finer pictures for the looks of all views.
    finer: Option<Maker>,
    pub finder: RefCell<Finder>,
    pub client: ClientInfo,
    pub book: Book,
    pub options: Options,
    pub keys: Keys,
    pub look: Arc<wusel_ui_s2::look::Look>,
    pub mode: Mode,
    /// One per player; players without an entry have none.
    pub cheats: Vec<crate::cheats::Cheats>,
    /// Nobody plays here, only the land is to be seen.
    pub bare: bool,
    /// Only the interface is drawn, for weak machines.
    pub blind: bool,
    /// In a match with another game.
    pub among: Option<Among>,
    /// Seconds since the table was made.
    pub clock: f64,
    /// Pictures of buttons, by chord, kind of controller and height.
    pub buttons: RefCell<HashMap<(Chord, Option<PadKind>, u32), Arc<Image>>>,
}

pub struct Setup {
    pub who: Vec<Who>,
    pub wardrobe: Wardrobe,
    pub colors: Vec<Player>,
    pub terrain: Terrain,
    pub format: wgpu::TextureFormat,
    pub options: Options,
    pub keys: Keys,
    pub look: Arc<wusel_ui_s2::look::Look>,
    pub texts: Texts,
    pub among: Option<Among>,
}

impl Shared {
    pub fn new(state: &State, parts: Setup) -> Self {
        let Setup { who, wardrobe, colors, terrain, format, options, keys, look, texts, among } = parts;
        let mut book = Book::new(texts, options.language);
        book.read(state);
        Self {
            who,
            desks: state.players.iter().map(|_| Desk::default()).collect(),
            nobody: Letters::default(),
            viewers: Vec::new(),
            worn: wardrobe.looks(&options.looks(wardrobe.is_first())),
            wardrobe,
            colors,
            terrain,
            format,
            finer: None,
            finder: RefCell::default(),
            client: ClientInfo::default(),
            book,
            options,
            keys,
            look,
            mode: Mode::default(),
            cheats: Vec::new(),
            bare: false,
            blind: false,
            among,
            clock: 0.0,
            buttons: RefCell::default(),
        }
    }

    /// See [`crate::Table::set_finer`].
    pub fn set_finer(&mut self, maker: Option<Maker>) {
        self.viewers.iter_mut().for_each(|v| v.view.set_finer(maker.clone()));
        self.finer = maker;
    }

    /// The eyes of a player, or of nobody, made when needed. Players' own ones
    /// are kept when somebody leaves: they may come back.
    pub fn viewer(&mut self, gpu: &Gpu, state: &State, player: Option<u8>) -> anyhow::Result<usize> {
        if let Some(i) = self.viewers.iter().position(|v| v.player == player) {
            return Ok(i);
        }
        let mut view = View::new(gpu, self.format, self.worn.clone())?;
        view.set_finer(self.finer.clone());
        view.smooth = self.options.smooth;
        view.soft_fog = self.options.soft_fog;
        let mut eyes = Eyes::new(state, &self.terrain, self.colors.clone(), player);
        if let Some(among) = &self.among {
            eyes.set_among(state, among.clone());
        }
        self.viewers.push(Viewer { player, eyes, view, minis: Minis::default() });
        Ok(self.viewers.len() - 1)
    }

    pub fn cheats_of(&self, player: Option<u8>) -> crate::cheats::Cheats {
        player.and_then(|p| self.cheats.get(usize::from(p))).copied().unwrap_or_default()
    }

    /// Whether everybody's number is to be seen beside their colour.
    pub fn numbers(&self) -> bool {
        self.options.numbers.now(self.who.iter().map(|w| w.color))
    }

    pub fn landscape(&self) -> wusel_formats_s2::terrain::Landscape {
        self.terrain.landscape
    }

    /// Whose pictures the options want.
    pub(crate) fn choice(&self) -> Choice {
        self.options.looks(self.wardrobe.is_first())
    }

    /// The pictures that the options say, in all views that there are.
    pub fn dress(&mut self, gpu: &Gpu) -> anyhow::Result<()> {
        self.worn = self.wardrobe.looks(&self.choice());
        for viewer in &mut self.viewers {
            viewer.view.change_looks(gpu, self.worn.clone())?;
            viewer.minis.forget();
        }
        Ok(())
    }

    /// All views make ready what the options say, for [`Self::dress`]. False: it is shown already.
    pub fn rehearse(&mut self, gpu: &Gpu) -> bool {
        let next = self.wardrobe.looks(&self.choice());
        let other = !next.is_like(&self.worn);
        for viewer in &mut self.viewers {
            match other {
                true => viewer.view.rehearse(gpu, next.clone()),
                false => viewer.view.stop_rehearsal(),
            }
        }
        other
    }

    pub fn answers<'a>(&'a self, state: &'a State, at: Viewpoint) -> Answers<'a> {
        let viewer = &self.viewers[at.viewer];
        let player = at.player.filter(|&p| (p as usize) < state.players.len());
        Answers {
            state,
            player: player.unwrap_or(0),
            watches: player.is_none(),
            tries: self.mode.tries,
            who: &self.who,
            numbers: self.numbers(),
            letters: player.map_or(&self.nobody, |p| &self.desks[p as usize].letters),
            cheats: self.cheats_of(player),
            eyes: &viewer.eyes,
            ground: viewer.view.ground(),
            minis: &viewer.minis,
            finder: &self.finder,
            client: &self.client,
            texts: &self.look.texts,
            book: &self.book,
            page: at.page,
            center: at.center,
            view: at.view,
        }
    }
}
