// SPDX-License-Identifier: GPL-3.0-or-later

//! What all seats of a table use together: letters and settings of the
//! players, what each of them sees, pictures, words.

use crate::answers::{Answers, ClientInfo, Minis};
use crate::eyes::{Among, Eyes};
use crate::keys::Keys;
use crate::letters::Letters;
use crate::mission::{Book, Texts};
use crate::options::{Options, Style};
use crate::orders::Wishes;
use crate::terrain::Terrain;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use wusel_formats_s2::Image;
use wusel_formats_s2::content::{Building, Good, Nation};
use wusel_gpu::Gpu;
use wusel_input::chord::Chord;
use wusel_input::kind::PadKind;
use wusel_s2::State;
use wusel_s2::ground::Ground as _;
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
}

impl Default for Mode {
    fn default() -> Self {
        Self { paused: false, speed: 1.0, network: false, chat: false }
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

/// A look that several views use.
struct Lent(Arc<dyn Look>);

impl Look for Lent {
    fn name(&self) -> &str {
        self.0.name()
    }
    fn image(&self, picture: PictureId) -> Option<wusel_view_s2::look::Image> {
        self.0.image(picture)
    }
    fn native_zoom(&self) -> f32 {
        self.0.native_zoom()
    }
    fn building(&self, what: &BuildingInfo, at: Moment, out: &mut Parts) -> bool {
        self.0.building(what, at, out)
    }
    fn door(&self, kind: Building, nation: Nation) -> Door {
        self.0.door(kind, nation)
    }
    fn door_of(&self, what: &BuildingInfo) -> Door {
        self.0.door_of(what)
    }
    fn fire(&self, what: &FireInfo, at: Moment, out: &mut Parts) -> bool {
        self.0.fire(what, at, out)
    }
    fn flag(&self, kind: FlagKind, nation: Nation, at: Moment, out: &mut Parts) -> bool {
        self.0.flag(kind, nation, at, out)
    }
    fn goods_at_flag(&self) -> [[f32; 2]; 8] {
        self.0.goods_at_flag()
    }
    fn border_stone(&self, nation: Nation, out: &mut Parts) -> bool {
        self.0.border_stone(nation, out)
    }
    fn border_post(&self, ground: u8, climb: i32, out: &mut Parts) -> bool {
        self.0.border_post(ground, climb, out)
    }
    fn settler(&self, what: &SettlerInfo, at: Moment, out: &mut Parts) -> bool {
        self.0.settler(what, at, out)
    }
    fn ship(&self, what: &ShipInfo, at: Moment, out: &mut Parts) -> bool {
        self.0.ship(what, at, out)
    }
    fn ship_site(&self, percent: u8, out: &mut Parts) -> bool {
        self.0.ship_site(percent, out)
    }
    fn good(&self, good: Good, place: GoodPlace, out: &mut Parts) -> bool {
        self.0.good(good, place, out)
    }
    fn nature(&self, what: &NatureInfo, at: Moment, out: &mut Parts) -> bool {
        self.0.nature(what, at, out)
    }
    fn shot(&self, what: &ShotInfo, out: &mut Parts) -> bool {
        self.0.shot(what, out)
    }
    fn mark(&self, what: MarkInfo, out: &mut Parts) -> bool {
        self.0.mark(what, out)
    }
    fn ground(&self) -> Option<Ground> {
        self.0.ground()
    }
}

fn lent(look: &Arc<dyn Look>) -> Box<dyn Look> {
    Box::new(Lent(look.clone()))
}

fn prefer(looks: &mut Looks, styles: [Style; Group::ALL.len()]) {
    for (group, style) in Group::ALL.into_iter().zip(styles) {
        looks.prefer(group, style as usize);
    }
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
    /// The looks in the order Settlers II, Settlers IV.
    looks: Vec<Arc<dyn Look>>,
    colors: Vec<Player>,
    terrain: Terrain,
    format: wgpu::TextureFormat,
    pub finder: RefCell<Finder>,
    pub client: ClientInfo,
    pub book: Book,
    pub options: Options,
    pub keys: Keys,
    pub look: Arc<wusel_ui_s2::look::Look>,
    pub mode: Mode,
    /// Nobody plays here, only the land is to be seen.
    pub bare: bool,
    /// In a match with another game.
    pub among: Option<Among>,
    /// Seconds since the table was made.
    pub clock: f64,
    /// Pictures of buttons, by chord, kind of controller and height.
    pub buttons: RefCell<HashMap<(Chord, Option<PadKind>, u32), Arc<Image>>>,
}

pub struct Setup {
    pub who: Vec<Who>,
    pub looks: Vec<Arc<dyn Look>>,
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
        let Setup { who, looks, colors, terrain, format, options, keys, look, texts, among } = parts;
        let mut book = Book::new(texts, options.language);
        book.read(state);
        Self {
            who,
            desks: state.players.iter().map(|_| Desk::default()).collect(),
            nobody: Letters::default(),
            viewers: Vec::new(),
            looks,
            colors,
            terrain,
            format,
            finder: RefCell::default(),
            client: ClientInfo::default(),
            book,
            options,
            keys,
            look,
            mode: Mode::default(),
            bare: false,
            among,
            clock: 0.0,
            buttons: RefCell::default(),
        }
    }

    /// The eyes of a player, or of nobody, made when needed. Players' own ones
    /// are kept when somebody leaves: they may come back.
    pub fn viewer(&mut self, gpu: &Gpu, state: &State, player: Option<u8>) -> anyhow::Result<usize> {
        if let Some(i) = self.viewers.iter().position(|v| v.player == player) {
            return Ok(i);
        }
        let mut looks = Looks::new(self.looks.iter().map(lent).collect());
        // (on the land of Settlers I its own look comes first)
        if !state.world.land.steep() {
            prefer(&mut looks, self.options.styles);
        }
        let mut view = View::new(gpu, self.format, looks)?;
        view.smooth = self.options.smooth;
        view.soft_fog = self.options.soft_fog;
        let mut eyes = Eyes::new(state, &self.terrain, self.colors.clone(), player);
        if let Some(among) = &self.among {
            eyes.set_among(state, among.clone());
        }
        self.viewers.push(Viewer { player, eyes, view, minis: Minis::default() });
        Ok(self.viewers.len() - 1)
    }

    /// Whether everybody's number is to be seen beside their colour.
    pub fn numbers(&self) -> bool {
        self.options.numbers.now(self.who.iter().map(|w| w.color))
    }

    pub fn landscape(&self) -> wusel_formats_s2::terrain::Landscape {
        self.terrain.landscape
    }

    /// One more look for everybody, asked last.
    pub fn add_look(&mut self, look: Arc<dyn Look>) {
        self.looks.push(look);
    }

    /// The pictures that the options say, in all views that there are. (Not in a match of
    /// Settlers I: it has its own.)
    pub fn dress(&mut self, gpu: &Gpu) -> anyhow::Result<()> {
        for viewer in &mut self.viewers {
            viewer.view.change_looks(gpu, |looks| {
                for look in &self.looks[looks.len()..] {
                    looks.add(lent(look));
                }
                prefer(looks, self.options.styles);
            })?;
            viewer.view.soft_fog = self.options.soft_fog;
            viewer.minis.forget();
        }
        Ok(())
    }

    pub fn answers<'a>(&'a self, state: &'a State, at: Viewpoint) -> Answers<'a> {
        let viewer = &self.viewers[at.viewer];
        let player = at.player.filter(|&p| (p as usize) < state.players.len());
        Answers {
            state,
            player: player.unwrap_or(0),
            watches: player.is_none(),
            who: &self.who,
            numbers: self.numbers(),
            letters: player.map_or(&self.nobody, |p| &self.desks[p as usize].letters),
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
