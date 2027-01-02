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
use wusel_formats_s3::picture::Picture;
use wusel_input::chord::Chord;
use wusel_input::kind::PadKind;
use wusel_gpu::fine::Maker;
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
    /// What to say beside the clock: times the normal speed, and what the machine reaches of that
    /// if it is less.
    pub told: Option<(f32, Option<f32>)>,
    /// Whoever plays here plays alone and may try things in the match ([`crate::Out::TryThings`]).
    pub tries: bool,
}

impl Default for Mode {
    fn default() -> Self {
        Self { paused: false, speed: 1.0, network: false, chat: false, told: None, tries: false }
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
    /// What they see in 3D, if that is ready.
    pub(crate) solid: Option<crate::solid::Scenery>,
}

/// How everything looks.
#[derive(Clone)]
struct Dress {
    /// What belongs to the land: nature and the ground.
    land: Looks,
    players: Vec<Lent>,
}

impl PartialEq for Dress {
    fn eq(&self, other: &Self) -> bool {
        self.land.is_like(&other.land) && self.players == other.players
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
    /// What is to be seen now.
    worn: Dress,
    colors: Vec<PlayerView>,
    peoples: Vec<wusel_s3::kinds::People>,
    /// Points of the map.
    size: (i32, i32),
    pub(crate) format: wgpu::TextureFormat,
    /// Finer pictures for the looks of all views.
    finer: Option<Maker>,
    /// See [`View::still`].
    still: bool,
    pub client: ClientInfo,
    pub options: Options,
    pub keys: Keys,
    pub look: Arc<wusel_ui_s3::look::Look>,
    pub mode: Mode,
    /// Nobody plays here, only the land is to be seen.
    pub bare: bool,
    /// See [`crate::Table::open_land`].
    pub open: bool,
    /// Only the interface is drawn, for weak machines.
    pub blind: bool,
    /// The flat pictures that come next are not ready: until then it stays in 3D.
    pub solid_stays: bool,
    /// See [`crate::Table::set_among`].
    pub among: Option<Among>,
    /// Seconds since the table was made.
    pub clock: f64,
    /// Pictures of buttons, by chord, kind of controller and height.
    pub buttons: RefCell<HashMap<(Chord, Option<PadKind>, u32), Arc<Picture>>>,
    /// Dots for places to build, by step and width.
    pub dots: RefCell<HashMap<(wusel_players::sites::Palette, usize, u32), Arc<Picture>>>,
    /// Signs over houses.
    pub signs: RefCell<HashMap<crate::signs::Key, Arc<Picture>>>,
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

impl Shared {
    pub fn new(state: &State, parts: Setup) -> Self {
        let Setup { who, look3, tribes, format, options, look } = parts;
        let worn = Dress { land: Looks::new(Vec::new()), players: Vec::new() };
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
            worn,
            colors: Vec::new(),
            peoples: Vec::new(),
            size: (0, 0),
            format,
            finer: None,
            still: false,
            client: ClientInfo::default(),
            options,
            keys: Keys::default(),
            look,
            mode: Mode::default(),
            bare: false,
            open: false,
            blind: false,
            solid_stays: false,
            among: None,
            clock: 0.0,
            buttons: RefCell::default(),
            dots: RefCell::default(),
            signs: RefCell::default(),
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

    /// Shall the land be seen in 3D?
    pub fn wants_solid(&self) -> bool {
        (self.options.solid || self.solid_stays) && self.among.is_none() && !self.bare && !self.blind
    }

    /// What a viewer sees in 3D, if they do.
    pub(crate) fn solid(&self, viewer: usize) -> Option<&crate::solid::Show> {
        self.viewers[viewer].solid.as_ref().filter(|_| self.wants_solid()).map(|s| &s.played)
    }

    /// Whether everybody's number is to be seen beside their colour.
    pub fn numbers(&self) -> bool {
        self.options.numbers.now(self.who.iter().map(|w| w.color))
    }

    /// See [`crate::Table::wear`].
    pub fn wear(&mut self, colors: impl Fn(Option<u8>) -> Vec<[u8; 3]>) {
        for viewer in &mut self.viewers {
            let mut other = false;
            for (player, color) in viewer.eyes.scene.players.iter_mut().zip(colors(viewer.player)) {
                other |= std::mem::replace(&mut player.color, color) != color;
            }
            if other {
                viewer.minis.forget();
            }
        }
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
        self.worn = self.wanted();
        let dressed = |((w, p), &looks): ((&Who, &Player), &Lent)| PlayerView {
            color: w.color,
            people: crate::names::people(p.people),
            posts: true,
            looks,
        };
        self.colors = self.who.iter().zip(&state.players).zip(&self.worn.players).map(dressed).collect();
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
        self.census.take(state, self.client.counters.is_some());
        for (desk, player) in self.desks.iter_mut().zip(&state.players) {
            desk.tally.update(state.now, &player.statistics.produced);
        }
    }

    /// See [`crate::Table::set_finer`].
    pub fn set_finer(&mut self, maker: Option<Maker>) {
        self.viewers.iter_mut().for_each(|v| v.view.set_finer(maker.clone()));
        self.finer = maker;
    }

    /// See [`View::still`].
    pub fn set_still(&mut self, still: bool) {
        self.viewers.iter_mut().for_each(|v| v.view.still = still);
        self.still = still;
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
        let mut view = View::new(device, queue, self.format, self.worn.land.clone())?;
        view.set_finer(self.finer.clone());
        view.among = self.among.is_some();
        view.still = self.still;
        let mut eyes = Eyes::new(state, &self.terrain, self.colors.clone(), player);
        if let Some(among) = &self.among {
            eyes.set_among(state, &self.terrain, among.seen.clone());
        }
        self.viewers.push(Viewer { player, eyes, view, minis: Minis::default(), shows: None, solid: None });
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

    /// What the options say.
    fn wanted(&self) -> Dress {
        let mut land = Looks::new(Vec::new());
        for look in self.looks() {
            land.share(look);
        }
        // Settlers III is there in any case; the tribes only where somebody says so.
        for group in Group::ALL {
            land.prefer(group, 0);
        }
        for group in [Group::Nature, Group::Ground] {
            land.prefer(group, usize::from(self.options.styles[group as usize] == Style::SettlersFour));
        }
        let players = self.who.iter().zip(&self.peoples).map(|(w, &people)| self.lent(w.guise, people)).collect();
        Dress { land, players }
    }

    fn put_on(&mut self, players: &[Lent]) {
        self.colors.iter_mut().zip(players).for_each(|(c, &looks)| c.looks = looks);
    }

    /// The pictures that the options say, in all views that there are.
    pub fn dress(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue)) -> anyhow::Result<()> {
        self.worn = self.wanted();
        self.put_on(&self.worn.players.clone());
        for viewer in &mut self.viewers {
            for (player, own) in viewer.eyes.scene.players.iter_mut().zip(&self.colors) {
                player.looks = own.looks;
            }
            viewer.view.change_looks(device, queue, self.worn.land.clone())?;
            // (what was under a pointer was found among other pictures)
            viewer.shows = None;
        }
        Ok(())
    }

    /// All views make ready what the options say, for [`Self::dress`]. False: it is worn already.
    pub fn rehearse(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue)) -> bool {
        let next = self.wanted();
        let other = next != self.worn;
        for viewer in &mut self.viewers {
            match other {
                true => viewer.view.rehearse(device, queue, next.land.clone(), next.players.clone()),
                false => viewer.view.stop_rehearsal(),
            }
        }
        other
    }

    /// What `f` finds when the players look as the options say.
    pub fn in_next_dress<R>(&mut self, f: impl FnOnce(&Self) -> R) -> R {
        let (now, next) = (self.worn.players.clone(), self.wanted().players);
        self.put_on(&next);
        let found = f(self);
        self.put_on(&now);
        found
    }

    pub fn letters(&self, player: Option<u8>) -> &Letters {
        player.and_then(|p| self.desks.get(p as usize)).map_or(&self.nobody, |d| &d.letters)
    }
}
