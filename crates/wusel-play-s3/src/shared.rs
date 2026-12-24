// SPDX-License-Identifier: GPL-3.0-or-later

//! What all seats of a table use together: messages and numbers of the
//! players, what each of them sees, pictures, words.

use crate::answers::{ClientInfo, Minis};
use crate::census::{Census, Tally};
use crate::eyes::{Crowd, Eyes};
use crate::keys::Keys;
use crate::letters::Letters;
use crate::options::{Options, Style};
use crate::table::own_costume;
use crate::terrain::{Among, Terrain};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use wusel_formats_s3::contents::{Building, Direction, Good, People, Settler};
use wusel_formats_s3::picture::Picture;
use wusel_input::chord::Chord;
use wusel_input::kind::PadKind;
use wusel_looks::equals::Tribe;
use wusel_s3::player::Player;
use wusel_s3::state::State;
use wusel_view_s3::look::*;
use wusel_view_s3::scene::{PlayerView, SettlerView};
use wusel_view_s3::View;

/// One of the players of a match, also of those at other screens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Who {
    pub name: String,
    pub color: [u8; 3],
    /// No computer player.
    pub human: bool,
    /// Has left the match.
    pub gone: bool,
    /// Looks like a tribe of Settlers IV, if its files are there.
    pub guise: Option<Tribe>,
}

/// How the things of a player look with the files of Settlers IV.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Costume {
    pub tribe: Tribe,
    /// On the tribe's own ground plans, not on those of a people of Settlers III.
    pub home: bool,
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
    pub tally: Tally,
}

/// Looks of Settlers IV, one for each costume.
pub type Tribes = Vec<(Costume, Arc<dyn Look>)>;

/// The pictures of what one player, or somebody who watches, can see.
pub struct Viewer {
    pub player: Option<u8>,
    pub eyes: Eyes,
    pub view: View,
    pub minis: Minis,
    /// The seat whose picture is in the view: things can only be found under
    /// its pointer.
    pub shows: Option<usize>,
}

/// A look that several views use.
struct Shares(Arc<dyn Look>);

impl Look for Shares {
    fn name(&self) -> &str {
        self.0.name()
    }
    fn sound(&self, what: &SettlerInfo) -> Option<(f32, u16)> {
        self.0.sound(what)
    }
    fn image(&self, picture: PictureId) -> Option<Image> {
        self.0.image(picture)
    }
    fn native_zoom(&self) -> f32 {
        self.0.native_zoom()
    }
    fn building(&self, what: &BuildingInfo, at: Moment, out: &mut Parts) -> bool {
        self.0.building(what, at, out)
    }
    fn places(&self, kind: Building, people: People) -> Option<&BuildingPlaces> {
        self.0.places(kind, people)
    }
    fn places_of(&self, what: &BuildingInfo) -> Option<&BuildingPlaces> {
        self.0.places_of(what)
    }
    fn guard(&self, kind: Settler, people: People, right: bool, out: &mut Parts) -> bool {
        self.0.guard(kind, people, right, out)
    }
    fn bowl(&self, people: People, fill: f32, out: &mut Parts) -> bool {
        self.0.bowl(people, fill, out)
    }
    fn flag(&self, kind: FlagKind, people: People, at: Moment, out: &mut Parts) -> bool {
        self.0.flag(kind, people, at, out)
    }
    fn border_post(&self, people: People, out: &mut Parts) -> bool {
        self.0.border_post(people, out)
    }
    fn dock(&self, out: &mut Parts) -> bool {
        self.0.dock(out)
    }
    fn settler(&self, what: &SettlerInfo, out: &mut Parts) -> bool {
        self.0.settler(what, out)
    }
    fn ship(&self, what: &ShipInfo, layer: ShipLayer, out: &mut Parts) -> bool {
        self.0.ship(what, layer, out)
    }
    fn deck(&self, kind: Settler) -> Deck {
        self.0.deck(kind)
    }
    fn ship_site(&self, what: &ShipInfo, progress: f32, out: &mut Parts) -> bool {
        self.0.ship_site(what, progress, out)
    }
    fn stack(&self, good: Good, count: u8, out: &mut Parts) -> bool {
        self.0.stack(good, count, out)
    }
    fn nature(&self, what: &NatureInfo, at: Moment, out: &mut Parts) -> bool {
        self.0.nature(what, at, out)
    }
    fn shot(&self, what: ShotKind, to: Direction, progress: f32, out: &mut Parts) -> bool {
        self.0.shot(what, to, progress, out)
    }
    fn effect(&self, what: EffectInfo, progress: f32, out: &mut Parts) -> bool {
        self.0.effect(what, progress, out)
    }
    fn mark(&self, what: MarkInfo, out: &mut Parts) -> bool {
        self.0.mark(what, out)
    }
    fn ground(&self) -> Option<Ground> {
        self.0.ground()
    }
    fn ground_part(&self, what: &GroundTriangle) -> Option<GroundPart> {
        self.0.ground_part(what)
    }
}

pub struct Shared {
    pub who: Vec<Who>,
    /// One per player.
    pub desks: Vec<Desk>,
    /// The messages of somebody who watches.
    pub nobody: Letters,
    pub terrain: Terrain,
    pub viewers: Vec<Viewer>,
    /// Everybody on the map, and how many there are of each kind, in the
    /// present state.
    pub crowd: Crowd,
    pub census: Census,
    look3: Arc<dyn Look>,
    /// The tribes of Settlers IV that somebody looks like. Their numbers in a view's
    /// [`Looks`] follow that of Settlers III.
    tribes: Tribes,
    colors: Vec<PlayerView>,
    peoples: Vec<wusel_s3::kinds::People>,
    /// Points of the map.
    size: (i32, i32),
    format: wgpu::TextureFormat,
    pub client: ClientInfo,
    pub options: Options,
    pub keys: Keys,
    pub look: Arc<wusel_ui_s3::look::Look>,
    pub mode: Mode,
    /// Nobody plays here, only the land is to be seen.
    pub bare: bool,
    /// See [`crate::Table::set_among`].
    pub among: Option<Among>,
    /// Seconds since the table was made.
    pub clock: f64,
    /// Pictures of buttons, by chord, kind of controller and height.
    pub buttons: RefCell<HashMap<(Chord, Option<PadKind>, u32), Arc<Picture>>>,
}

pub struct Setup {
    pub who: Vec<Who>,
    pub look3: Arc<dyn Look>,
    /// Without the files of Settlers IV: none.
    pub tribes: Tribes,
    pub format: wgpu::TextureFormat,
    pub options: Options,
    pub look: Arc<wusel_ui_s3::look::Look>,
}

/// What belongs to the land and not to a player.
fn prefer(looks: &mut Looks, options: &Options) {
    for group in [Group::Nature, Group::Ground] {
        // (0: Settlers III, which is there in any case)
        looks.prefer(group, usize::from(options.styles[group as usize] == Style::SettlersFour));
    }
}

impl Shared {
    pub fn new(state: &State, parts: Setup) -> Self {
        let Setup { who, look3, tribes, format, options, look } = parts;
        let mut shared = Self {
            who,
            desks: Vec::new(),
            nobody: Letters::default(),
            terrain: Terrain::new(state),
            viewers: Vec::new(),
            crowd: Crowd::default(),
            census: Census::default(),
            look3,
            tribes,
            colors: Vec::new(),
            peoples: Vec::new(),
            size: (0, 0),
            format,
            client: ClientInfo::default(),
            options,
            keys: Keys::default(),
            look,
            mode: Mode::default(),
            bare: false,
            among: None,
            clock: 0.0,
            buttons: RefCell::default(),
        };
        shared.begin(state);
        shared
    }

    /// Whether the state belongs to the match that was shown until now, as far
    /// as pictures are concerned: the same map and the same peoples.
    pub fn is_same_match(&self, state: &State) -> bool {
        let people = state.players.iter().map(|p| p.people);
        state.size() == self.size && people.eq(self.peoples.iter().copied())
    }

    /// Whether everybody's number is to be seen beside their colour.
    pub fn numbers(&self) -> bool {
        self.options.numbers.now(self.who.iter().map(|w| w.color))
    }

    /// Another match: nothing of the last one stays.
    pub fn begin(&mut self, state: &State) {
        // Every player has a name, also one nobody told about.
        for i in self.who.len()..state.players.len() {
            let color = wusel_formats_s3::contents::ui::player_color(i as u8);
            self.who.push(Who { name: format!("{}", i + 1), color, human: false, gone: false, guise: None });
        }
        self.size = state.size();
        self.peoples = state.players.iter().map(|p| p.people).collect();
        let dressed = |(w, p): (&Who, &Player)| PlayerView {
            color: w.color,
            people: crate::names::people(p.people),
            posts: true,
            looks: self.lent(w.guise, p.people),
        };
        self.colors = self.who.iter().zip(&state.players).map(dressed).collect();
        self.viewers.clear();
        self.terrain = Terrain::of(state, self.among.as_ref());
        self.desks.clear();
        self.census = Census::default();
        self.set_desks(state);
        self.count(state);
    }

    /// Which looks show what belongs to a player.
    fn lent(&self, guise: Option<Tribe>, people: wusel_s3::kinds::People) -> Lent {
        let number = |c: Costume| self.tribes.iter().position(|(t, _)| *t == c).map(|n| n as u8 + 1);
        let own = own_costume(people);
        let worn = guise.map(|tribe| Costume { tribe, home: false }).or(own.home.then_some(own));
        if let Some(look) = worn.and_then(number) {
            return lent(look);
        }
        let usual = number(own);
        let mut all = usual.map_or(Lent::default(), lent);
        for (one, style) in all.iter_mut().zip(self.options.styles) {
            *one = one.filter(|_| style == Style::SettlersFour);
        }
        all
    }

    /// Which looks show what belongs to the player; for somebody who watches, the first one.
    pub fn lent_to(&self, player: Option<u8>) -> Lent {
        self.colors.get(player.unwrap_or(0) as usize).map_or(Lent::default(), |c| c.looks)
    }

    /// What is to be heard of a settler that looks like one of Settlers IV: after which part of
    /// the action, and the sound's number there.
    pub fn sound4(&self, s: &SettlerView) -> Option<(f32, u16)> {
        let look = self.colors.get(s.player as usize)?.looks[Group::Settlers as usize]?;
        let (_, look) = self.tribes.get((look as usize).checked_sub(1)?)?;
        let (kind, people, action, direction) = (s.kind, s.people, s.action, s.direction);
        look.sound(&SettlerInfo { kind, people, action, direction, good: s.good, progress: s.progress })
    }

    /// One desk for each player of the state.
    pub fn set_desks(&mut self, state: &State) {
        self.desks.resize_with(state.players.len(), Default::default);
        let language = Some(self.options.language);
        self.desks.iter_mut().for_each(|d| d.letters.language = language);
        self.nobody.language = language;
    }

    /// Looks at everybody once for all seats, after the state has changed.
    pub fn count(&mut self, state: &State) {
        self.crowd.gather(state);
        self.census.take(state);
        for (desk, player) in self.desks.iter_mut().zip(&state.players) {
            desk.tally.update(state.now, &player.statistics.produced);
        }
    }

    /// The eyes of a player, or of nobody, made when needed. Players' own ones
    /// are kept when somebody leaves: they may come back.
    pub fn viewer(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        state: &State,
        player: Option<u8>,
    ) -> anyhow::Result<usize> {
        if let Some(i) = self.viewers.iter().position(|v| v.player == player) {
            return Ok(i);
        }
        let mut looks = Looks::new(vec![Box::new(Shares(self.look3.clone()))]);
        for (_, look) in &self.tribes {
            looks.add(Box::new(Shares(look.clone())));
        }
        prefer(&mut looks, &self.options);
        let mut view = View::new(device, queue, self.format, looks)?;
        view.among = self.among.is_some();
        let mut eyes = Eyes::new(state, &self.terrain, self.colors.clone(), player);
        if let Some(among) = &self.among {
            eyes.set_among(state, &self.terrain, among.seen.clone());
        }
        self.viewers.push(Viewer { player, eyes, view, minis: Minis::default(), shows: None });
        Ok(self.viewers.len() - 1)
    }

    /// All looks by their numbers.
    pub fn looks(&self) -> Vec<Arc<dyn Look>> {
        std::iter::once(&self.look3).chain(self.tribes.iter().map(|t| &t.1)).cloned().collect()
    }

    pub fn has_costume(&self, costume: Costume) -> bool {
        self.tribes.iter().any(|t| t.0 == costume)
    }

    /// More tribes; the numbers of the others stay.
    pub fn add_tribes(&mut self, tribes: Tribes) {
        self.tribes.extend(tribes);
    }

    /// The pictures that the options say, in all views that there are.
    pub fn dress(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue)) -> anyhow::Result<()> {
        for i in 0..self.colors.len() {
            self.colors[i].looks = self.lent(self.who[i].guise, self.peoples[i]);
        }
        for viewer in &mut self.viewers {
            for (player, own) in viewer.eyes.scene.players.iter_mut().zip(&self.colors) {
                player.looks = own.looks;
            }
            viewer.view.change_looks(device, queue, |looks| {
                for (_, look) in &self.tribes[looks.len() - 1..] {
                    looks.add(Box::new(Shares(look.clone())));
                }
                prefer(looks, &self.options);
            })?;
            // (what was under a pointer was found among other pictures)
            viewer.shows = None;
        }
        Ok(())
    }

    pub fn letters(&self, player: Option<u8>) -> &Letters {
        player.and_then(|p| self.desks.get(p as usize)).map_or(&self.nobody, |d| &d.letters)
    }
}
