// SPDX-License-Identifier: GPL-3.0-or-later

//! The table: everybody at this screen, playing one match of Widelands.

mod signals;

use crate::act::{Act, Topic};
use crate::art::Art;
use crate::ask::{Mode, Who};
use crate::asked;
use crate::client::Client;
use crate::desk::{self, Cut};
use crate::dress::{Closet, Dressed};
use crate::guide;
use crate::keys::Keys;
use crate::node::Kind;
use crate::options::Options;
use crate::out::{FULL, Heard, Out};
use crate::pages;
use crate::seat::{Around, Place, Seat};
use crate::second::Second;
use crate::second::answers::Stand;
use crate::second::overlay::Above;
use crate::solid::{self, Find, Scenery, Seen, Solid, Work};
use crate::window::Window;
use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_wl::Files;
use wusel_formats_wl::po::Texts;
use wusel_formats_wl::sheet::Picture;
use wusel_gpu::fine::Maker;
use wusel_gpu::layout::{Area, views};
use wusel_gpu::sprite::Batch;
use wusel_gpu::{Camera, Gpu};
use wusel_input::action::{Action as Do, Context};
use wusel_input::cover::Cover;
use wusel_input::device::{KEYBOARD, MOUSE};
use wusel_input::devices::Devices;
use wusel_input::entry::Field;
use wusel_input::feel::{self, Rect};
use wusel_input::input::{self, Input};
use wusel_input::key::Mods;
use wusel_input::seat::{KeyboardMouse, SeatEvent};
use wusel_looks::wardrobe::Folders;
use wusel_players::marks::Mark;
use wusel_s2::geometry::{Dir, Pt};
use wusel_view_3d::view::Played;
use wusel_view_wl::pictures::{Index, Sign};
use wusel_view_wl::scene::{Scene, road};
use wusel_view_wl::second::MapLook;
use wusel_view_wl::{Eyes, View, minimap, view};
use wusel_wl::player::News;
use wusel_wl::{Note, STEP_MS, State};

/// What one player, or somebody who watches, can see.
pub(crate) struct Viewer {
    player: Option<u8>,
    pub eyes: Eyes,
    /// What allies show.
    marks: Vec<Mark>,
    /// With the pictures of other games, once somebody has wanted them.
    dressed: Option<Dressed>,
    /// In which everybody is seen: [`Table::wear`].
    colors: Vec<[u8; 3]>,
    /// The ground as it is seen now, for the small maps in the windows of Settlers II.
    terrain: Vec<[u8; 3]>,
    /// The land in 3D, once somebody has wanted it and it is ready.
    pub solid: Option<Scenery>,
}

impl Viewer {
    fn solid(&self, wanted: bool) -> Option<&Scenery> {
        self.solid.as_ref().filter(|_| wanted)
    }
}

/// Is the land to be seen in 3D as soon as it can be? `stays`: [`Table::solid_stays`].
fn wants_solid(options: &Options, stays: bool, bare: bool, blind: bool) -> bool {
    (options.solid || stays) && !bare && !blind
}

/// What the table needs besides the state.
#[derive(Clone)]
pub struct Beside {
    pub files: Arc<Files>,
    pub texts: Arc<Texts>,
    /// Of the scenario, in `files`; empty: no scenario.
    pub folder: String,
    /// All players of the match, the first one being number 1.
    pub who: Vec<Who>,
    /// Of the games whose pictures can be seen instead.
    pub others: Folders,
    /// The match is on a map of Settlers II, which looks like this with its pictures.
    pub map: Option<MapLook>,
}

/// What a seat's functions need. A macro because the borrow must not take the whole table.
macro_rules! around {
    ($table:expr, $state:expr, $viewer:expr) => {
        Around {
            state: $state,
            land: &$table.viewers[$viewer].eyes.land,
            texts: &$table.texts,
            who: &$table.who,
            mode: $table.mode,
            client: &$table.client,
            folder: &$table.folder,
            options: &$table.options,
            keys: &$table.keys,
            clock: $table.clock,
            solid: $table.viewers[$viewer]
                .solid(wants_solid(&$table.options, $table.solid_stays, $table.bare, $table.blind))
                .map(|s| &s.played),
            second: $table.second.as_ref().map(|s| {
                let Viewer { eyes, marks, colors, terrain, .. } = &$table.viewers[$viewer];
                Stand { book: &s.book, eyes, terrain, colors, index: &$table.index, marks, beat: beat(marks, $table.clock) }
            }),
        }
    };
}

/// Another number whenever marks look different. (Rings grow: ten times a second; for lines only when
/// there is more of them.)
fn beat(marks: &[Mark], clock: f64) -> u32 {
    if Mark::is_moving(marks) { 1 + (clock * 10.0) as u32 } else { marks.len() as u32 }
}

pub struct Table {
    texts: Arc<Texts>,
    folder: String,
    who: Vec<Who>,
    client: Client,
    options: Options,
    keys: Keys,
    mode: Mode,
    index: Arc<Index>,
    viewers: Vec<Viewer>,
    places: Vec<Place>,
    pub input: Input,
    view: View,
    closet: Closet,
    art: Art,
    /// The windows of Settlers II, for the whole match.
    second: Option<Second>,
    /// Gets the land in 3D ready.
    solid: solid::Builder,
    /// Nobody wants it in 3D any more, but the flat pictures for the next picture are not there yet.
    solid_stays: bool,
    batch: Batch,
    cuts: Vec<Cut>,
    banner: Option<String>,
    /// [`Table::keep_below`].
    below: f32,
    /// A question that waits for the next frame.
    question: Option<[String; 3]>,
    size: (u32, u32),
    /// The part of the window that is theirs: [`Table::keep_to`].
    area: Option<[u32; 4]>,
    /// [`Table::set_before`].
    before: Vec<&'static [Context]>,
    /// [`Table::lay_over`], for each seat.
    covers: Vec<Cover>,
    /// Of the running step.
    part: f32,
    /// Milliseconds of the state that was looked at last.
    seen: u32,
    /// Since the last picture.
    land_changed: bool,
    muted: bool,
    /// Only the land, without an interface.
    bare: bool,
    /// See [`Table::open_land`].
    open: bool,
    /// Only the interface is drawn, for weak machines.
    blind: bool,
    clock: f64,
    /// When the small maps were made, by window.
    maps: HashMap<u32, (u32, minimap::Layers, u32)>,
    out: Vec<Out>,
    /// The pictures drawn now may make noises, and when they did so last.
    listen: bool,
    listened: f64,
}

impl Table {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, state: &State, beside: Beside, seats: Vec<Seat>, options: Options) -> Result<Self> {
        let Beside { files, texts, folder, mut who, others, map } = beside;
        for n in who.len()..state.players.len().saturating_sub(1) {
            let color = wusel_view_wl::scene::color(n);
            who.push(Who { name: format!("{}", n + 1), color, computer: false });
        }
        let view = View::new(gpu, format, files.clone(), state, &who.iter().map(|w| w.color).collect::<Vec<_>>())?;
        let keys = Keys::new(options.keys, Default::default());
        let mut input = Input::new(Devices::simulated(), keys.bindings(options.pad, options.quick_orders, false), false);
        input.actions = keys.actions.clone();
        let second = crate::second::wanted(&options.second_windows, &others.two, &folder).and_then(|(language, two)| {
            let landscape = map.as_ref().map_or(Landscape::Greenland, |m| m.landscape);
            let opened = Second::open(&gpu.device, format, &two, landscape, state, &language);
            opened.inspect_err(|e| log::warn!("{e:#}")).ok()
        });
        let mut closet = Closet::new(format, files.clone(), view.index(), others, map, state);
        closet.open(state, &options);
        let mut table = Self {
            texts,
            folder,
            who,
            client: Client::default(),
            options,
            keys,
            mode: Mode::default(),
            index: view.index(),
            viewers: Vec::new(),
            places: Vec::new(),
            input,
            art: Art::new(gpu, format, files, state.data.clone()),
            view,
            closet,
            second,
            solid: Default::default(),
            solid_stays: false,
            batch: Batch::default(),
            cuts: Vec::new(),
            banner: None,
            below: 0.0,
            question: None,
            size: (640, 480),
            area: None,
            before: Vec::new(),
            covers: Vec::new(),
            part: 0.0,
            seen: state.time,
            land_changed: false,
            muted: false,
            bare: false,
            open: false,
            blind: false,
            clock: 0.0,
            maps: HashMap::new(),
            out: Vec::new(),
            listen: false,
            listened: 0.0,
        };
        table.set_seats(state, seats);
        Ok(table)
    }

    // --- What the client tells ---

    /// Pictures that are not read yet are waited for: for single pictures.
    pub fn patient(&mut self, on: bool) {
        self.view.patient = on;
    }

    /// The keys the players have changed.
    pub fn set_controls(&mut self, changes: wusel_input::controls::Controls) {
        self.keys.changes = changes;
        self.bind();
    }

    fn bind(&mut self) {
        for (i, place) in self.places.iter().enumerate() {
            self.input.player_mut(i).bindings = self.keys.bindings(self.options.pad, self.options.quick_orders, place.alone);
        }
    }

    /// Who finds the models with which the land is shown in 3D while [`Options::solid`] is on; `None`: it
    /// stays flat. Only for a match on a map of Settlers II. Until they are ready, seconds later, the
    /// flat picture is shown, and nobody is asked before somebody wants that. After [`Solid::Failed`] this
    /// tries it again.
    pub fn set_solid(&mut self, find: Option<Find>) {
        self.solid.set_find(find);
    }

    /// How much there is to be seen of it.
    pub fn set_solid_detail(&mut self, detail: solid::Detail) {
        self.solid.set_detail(detail);
    }

    /// What this card has time for, if that has been found out: something for [`solid::Detail::known`].
    pub fn solid_level(&self) -> Option<usize> {
        self.solid.found(&self.viewers)
    }

    /// Is the land shown in 3D?
    pub fn solid(&self) -> Solid {
        self.solid.state(&self.viewers, wants_solid(&self.options, self.solid_stays, self.bare, self.blind))
    }

    /// The land in 3D for somebody's eyes, if that is what they see.
    fn shown(&self, viewer: usize) -> Option<&Scenery> {
        self.viewers.get(viewer)?.solid(wants_solid(&self.options, self.solid_stays, self.bare, self.blind))
    }

    /// The part of the window's size the land in 3D is drawn in, each way, and the milliseconds the card took
    /// for the last picture it has told of.
    pub fn solid_size(&self) -> Option<(f32, f32)> {
        let shown = self.places.iter().find_map(|p| self.shown(p.viewer))?;
        let pace = &shown.played.show.renderer.pace;
        Some((pace.part(), pace.last))
    }

    /// Where something grows or lies that is missing in 3D because nobody has a model of it.
    pub fn solid_gaps(&self) -> Vec<(u16, u16)> {
        self.places.iter().filter_map(|p| self.shown(p.viewer)).flat_map(|solid| solid.played.realm.gaps()).collect()
    }

    /// Waits until it can be shown in 3D, if it shall be: for pictures and tests.
    pub fn finish_solid(&mut self, gpu: &Gpu, state: &State) {
        self.solid_goes_on(gpu, state, true);
    }

    fn solid_goes_on(&mut self, gpu: &Gpu, state: &State, wait: bool) {
        let wanted = wants_solid(&self.options, self.solid_stays, self.bare, self.blind);
        self.solid.go_on(&mut Work { gpu, viewers: &mut self.viewers, closet: &self.closet, state, wanted, wait });
        let turns = matches!(self.solid(), Solid::Coming | Solid::On);
        if std::mem::replace(&mut self.keys.solid, turns) != turns {
            self.bind();
        }
    }

    /// The devices of this computer: `Devices::open(..)`. Until then only the
    /// window's events count.
    pub fn set_devices(&mut self, devices: Devices) {
        self.input.devices = devices;
    }

    /// For the next match.
    pub fn take_devices(&mut self) -> Devices {
        std::mem::take(&mut self.input.devices)
    }

    fn viewer(&mut self, state: &State, player: Option<u8>) -> usize {
        if let Some(n) = self.viewers.iter().position(|v| v.player == player) {
            return n;
        }
        let colors = self.who.iter().map(|w| w.color).collect();
        let (eyes, terrain) = (Eyes::new(state, self.index.clone(), player), self.view.colors().to_vec());
        self.viewers.push(Viewer { player, eyes, marks: Vec::new(), dressed: None, colors, terrain, solid: None });
        self.viewers.len() - 1
    }

    /// The colours in which everybody is drawn on the land and on the small maps, in the order of the
    /// players, for each pair of eyes (`None`: somebody who only looks on). Lists and windows keep those
    /// of [`Who`].
    pub fn wear(&mut self, colors: impl Fn(Option<u8>) -> Vec<[u8; 3]>) {
        let mut changed = false;
        for viewer in &mut self.viewers {
            let colors = colors(viewer.player);
            changed |= std::mem::replace(&mut viewer.colors, colors) != viewer.colors;
        }
        if changed {
            self.forget_maps();
        }
    }

    /// The small maps are drawn anew.
    fn forget_maps(&mut self) {
        self.maps.clear();
        if self.second.is_none() {
            return;
        }
        for v in &mut self.viewers {
            let dressed = v.dressed.as_ref().filter(|_| !self.closet.is_plain());
            v.terrain = dressed.and_then(Dressed::colors).unwrap_or_else(|| self.view.colors().to_vec());
        }
        self.places.iter().filter_map(|p| p.second.as_ref()).for_each(|p| p.minis.forget());
    }

    /// Of how many players the land is seen.
    pub fn viewers(&self) -> usize {
        self.viewers.len()
    }

    /// Everybody here sees the whole land without fog, whoever's windows they have. For the next
    /// [`Self::set_seats`].
    pub fn open_land(&mut self, on: bool) {
        self.open = on;
    }

    /// Who sits here, up to 12. Those who stay keep their windows and views.
    pub fn set_seats(&mut self, state: &State, seats: Vec<Seat>) {
        let count = seats.len().clamp(1, wusel_input::seat::MAX_SEATS);
        let mut old: Vec<Option<Place>> = std::mem::take(&mut self.places).into_iter().map(Some).collect();
        for (i, seat) in seats.into_iter().take(count).enumerate() {
            let viewer = self.viewer(state, seat.player.filter(|_| !self.open));
            let same = old.get_mut(i).and_then(Option::take).filter(|p| p.seat.player == seat.player);
            let place = match same {
                Some(mut place) => {
                    (place.seat, place.viewer) = (seat, viewer);
                    place
                }
                None => Place::new(around!(self, state, viewer), seat, viewer, i),
            };
            self.places.push(place);
        }
        // the eyes that nobody uses any more
        let used: Vec<bool> = (0..self.viewers.len()).map(|n| self.places.iter().any(|p| p.viewer == n)).collect();
        let place_of: Vec<usize> = used.iter().scan(0, |n, u| Some(std::mem::replace(n, *n + usize::from(*u)))).collect();
        solid::hand_on(&mut self.viewers, &used);
        self.solid.renumber(|n| used.get(n).is_some_and(|used| *used).then(|| place_of[n]));
        for (viewer, _) in self.viewers.iter_mut().zip(&used).filter(|(_, used)| !**used) {
            // (whoever comes next gets its pictures)
            viewer.dressed.take().into_iter().for_each(|d| self.closet.put_back(d));
        }
        let mut each = used.iter();
        self.viewers.retain(|_| *each.next().unwrap_or(&true));
        self.places.iter_mut().for_each(|p| p.viewer = place_of[p.viewer]);
        let seats = &mut self.input.seats;
        seats.single = count == 1;
        seats.limit = count;
        if count > 1 {
            seats.reserve(&vec![String::new(); count]);
        }
        for (i, place) in self.places.iter_mut().enumerate() {
            place.waiting = self.input.seats.is_waiting(i);
        }
        self.arrange();
    }

    /// Who plays with what, by [`Devices::launcher_name`] (empty: not known): they
    /// need not press a button first. `only`: others at this screen play another
    /// game, so no further device is taken here unless it is handed out.
    pub fn expect(&mut self, devices: &[String], only: bool) {
        let count = self.places.len();
        let seats = &mut self.input.seats;
        seats.known = true;
        if only {
            (seats.single, seats.strict) = (false, true);
            let owned = devices.iter().any(|d| d == "keyboard");
            seats.keyboard_mouse = if owned { KeyboardMouse::Together } else { KeyboardMouse::Shared };
        }
        if !seats.single {
            seats.reserve(&vec![String::new(); count]);
        }
        for (i, name) in devices.iter().enumerate().take(count) {
            seats.want(i, name);
        }
        for (i, place) in self.places.iter_mut().enumerate() {
            place.waiting = self.input.seats.is_waiting(i);
        }
    }

    /// From now on this device is a seat's.
    pub fn hand_out(&mut self, seat: usize, device: &str) {
        self.input.seats.want(seat, device);
    }

    /// The table is only in this part of the window (x, y, width and height); what is
    /// around it stays as it is.
    pub fn keep_to(&mut self, area: [u32; 4]) {
        self.area = Some(area);
    }

    pub fn seats(&self) -> impl Iterator<Item = &Seat> {
        self.places.iter().map(|p| &p.seat)
    }

    /// The state was replaced: a savegame, or a match that was put right again.
    pub fn reset(&mut self, state: &State) {
        (self.seen, self.land_changed) = (state.time, true);
        self.client.reset();
        for v in &mut self.viewers {
            v.eyes = Eyes::new(state, self.index.clone(), v.player);
            if let Some(dressed) = &mut v.dressed {
                self.closet.reset(dressed, state, &v.eyes);
            }
            if let Some(solid) = &mut v.solid {
                solid.reset(&self.closet, state, &v.eyes);
            }
        }
        for place in &mut self.places {
            place.road = None;
            place.typing = None;
            place.shown.areas.clear();
            guide::reset(place);
            asked::reset(place);
            place.windows.retain(|w| !matches!(w.topic, Topic::Building(_) | Topic::Attack(_) | Topic::Economy(_) | Topic::Ship(_) | Topic::Luggage(_) | Topic::Story(_)));
            place.worlds.values_mut().for_each(|w| w.follow = None);
            place.second.iter_mut().for_each(|p| p.reset());
        }
    }

    pub fn mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    pub fn who(&self) -> &[Who] {
        &self.who
    }

    /// How things went over the time.
    pub fn client(&mut self) -> &mut Client {
        &mut self.client
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    /// Other options while the match goes on. The pictures of other games are opened in a thread
    /// the first time they are wanted. The others stay until those for the next picture are ready
    /// (or [`Self::finish_looks`]). The keys follow with [`Self::set_controls`].
    pub fn set_options(&mut self, gpu: &Gpu, state: &State, options: Options) {
        let solid = self.solid() == Solid::On;
        let old = std::mem::replace(&mut self.options, options);
        if old == self.options {
            return;
        }
        if let Some(windows) = self.options.second_windows.as_ref().filter(|w| old.second_windows.as_ref() != Some(*w)) {
            self.places.iter_mut().filter_map(|p| p.second.as_mut()).for_each(|p| p.set_options(windows));
        }
        self.keys.layout = self.options.keys;
        self.bind();
        let mut all: Vec<&mut Dressed> = self.viewers.iter_mut().filter_map(|v| v.dressed.as_mut()).collect();
        self.closet.change(gpu, state, &self.options, &mut all);
        // (or the flat pictures from before would be seen until the others are there)
        self.solid_stays = solid && !self.options.solid && self.closet.is_changing();
    }

    /// How large the interface of the first view would be with so many percent: another number wherever it looks different.
    pub fn size_at(&self, percent: u32) -> u32 {
        self.places.first().map_or(0, |p| (p.size_at(percent as f32 / 100.0) * 100.0) as u32)
    }

    /// The pictures of [`Self::set_options`] are not to be seen yet.
    pub fn is_changing_looks(&self) -> bool {
        self.closet.is_changing()
    }

    /// Things that look like another game's may be shown with finer pictures than that has;
    /// `None`: no more. Each view makes its own store for them when there is something to show.
    pub fn set_finer(&mut self, maker: Option<Maker>) {
        let mut all: Vec<&mut Dressed> = self.viewers.iter_mut().filter_map(|v| v.dressed.as_mut()).collect();
        self.closet.set_finer(maker, &mut all);
    }

    /// Finer pictures of what was seen last are on their way.
    pub fn is_loading(&self) -> bool {
        let solid = self.solid() == Solid::On;
        let unsettled = |solid: &Scenery| !solid.played.show.settled();
        self.viewers.iter().any(|v| v.dressed.as_ref().is_some_and(Dressed::is_loading) || v.solid(solid).is_some_and(unsettled))
    }

    /// Waits until the pictures of [`Self::set_options`] are there: for pictures and tests.
    pub fn finish_looks(&mut self, gpu: &Gpu, state: &State) {
        let mut all: Vec<&mut Dressed> = self.viewers.iter_mut().filter_map(|v| v.dressed.as_mut()).collect();
        self.closet.finish(gpu, state, &self.options, &mut all);
        self.solid_stays = false;
        self.forget_maps();
    }

    /// Whoever has no other pictures yet gets them when they are needed.
    fn dress(&mut self, gpu: &Gpu, state: &State) {
        if !self.closet.is_needed() {
            return;
        }
        if self.viewers.iter().all(|v| v.dressed.is_some()) {
            return;
        }
        for v in self.viewers.iter_mut().filter(|v| v.dressed.is_none()) {
            match self.closet.dress(gpu, state, &v.eyes) {
                Ok(mut dressed) => {
                    self.closet.join(gpu, state, &self.options, &mut dressed);
                    v.dressed = Some(dressed);
                }
                Err(error) => log::warn!("other pictures: {error:#}"),
            }
        }
        self.forget_maps();
    }

    /// After every picture, until the next pictures can be shown.
    fn go_on_dressing(&mut self, gpu: &Gpu, state: &State) {
        let mut all: Vec<&mut Dressed> = self.viewers.iter_mut().filter_map(|v| v.dressed.as_mut()).collect();
        if self.closet.go_on(gpu, state, &self.options, &mut all, !self.view.is_waiting()) {
            self.solid_stays = false;
            self.forget_maps();
        }
        self.solid_stays &= self.closet.is_changing();
    }

    /// Something to read for everybody here, such as chat.
    pub fn message(&mut self, text: &str) {
        let clock = self.clock;
        self.places.iter_mut().for_each(|p| p.say(clock, text));
    }

    /// Asks whether to load the game saved last: the question, what it is about, and the keys for
    /// the answer. Yes is [`Out::LoadNow`]. `kept`: the running match writes itself down, so that it
    /// is not lost. `false`: the windows of Settlers II do not ask then, and it is loaded at once.
    pub fn ask_to_load(&mut self, words: [String; 3], kept: bool) -> bool {
        if kept && self.second.is_some() {
            return false;
        }
        self.question = Some(words);
        true
    }

    /// A message is no longer true.
    pub fn take_back(&mut self, text: &str) {
        self.places.iter_mut().for_each(|p| p.unsay(text));
    }

    /// The bar of the time reaches so far down in the middle of the window, in its pixels (0: there is
    /// none): signs and messages stand below it.
    pub fn keep_below(&mut self, y: f32) {
        self.below = y;
    }

    /// A text that stays until it is taken away: "Waiting for ...".
    pub fn banner(&mut self, text: Option<&str>) {
        self.banner = text.map(str::to_string);
    }

    /// Without the world: the match goes on, and only the interface is drawn.
    pub fn blind(&mut self, on: bool) {
        self.blind = on;
    }

    /// No sounds while the window is in the background.
    pub fn mute(&mut self, on: bool) {
        self.muted = on;
    }

    /// The rules did not accept an order that came from here.
    pub fn refused(&mut self, player: u8, words: &str) {
        let clock = self.clock;
        for (i, place) in self.places.iter_mut().enumerate().filter(|p| p.1.seat.player == Some(player)) {
            if self.options.explain_refusals {
                place.say(clock, words);
            }
            if self.options.rumble {
                self.input.rumble(i, feel::REFUSED);
            }
        }
    }

    /// The messages a player has read and put away, as text for savegames.
    pub fn memory(&self, player: u8) -> Option<String> {
        let place = self.places.iter().find(|p| p.seat.player == Some(player))?;
        let list = |all: &HashSet<u32>| {
            let mut all: Vec<String> = all.iter().map(|k| format!("{k:x}")).collect();
            all.sort();
            all.join(" ")
        };
        Some(format!("read {}\narchived {}\n", list(&place.read.read), list(&place.read.archived)))
    }

    pub fn remember(&mut self, player: u8, text: &str) {
        for line in text.lines() {
            let mut words = line.split(' ');
            let archived = match words.next() {
                Some("read") => false,
                Some("archived") => true,
                _ => continue,
            };
            let keys: HashSet<u32> = words.filter_map(|w| u32::from_str_radix(w, 16).ok()).collect();
            for p in self.places.iter_mut().filter(|p| p.seat.player == Some(player)) {
                *(if archived { &mut p.read.archived } else { &mut p.read.read }) = keys.clone();
            }
        }
    }

    pub fn window_event(&mut self, event: &winit::event::WindowEvent) {
        use winit::event::WindowEvent as E;
        let outside = match event {
            E::CursorLeft { .. } | E::Focused(false) => Some(true),
            E::CursorMoved { .. } => Some(false),
            _ => None,
        };
        if let Some(outside) = outside {
            self.places.iter_mut().for_each(|p| p.outside = outside);
        }
        self.input.devices.window_event(event);
    }

    pub fn device_event(&mut self, id: winit::event::DeviceId, event: &winit::event::DeviceEvent) {
        self.input.devices.device_event(id, event);
    }

    /// Text goes to a seat: the client's own keys have to wait.
    pub fn is_typing(&self) -> bool {
        self.places.iter().any(|p| p.contexts(&self.options).contains(&Context::Text))
    }

    /// The field that the keyboard of the system is for.
    pub fn entry(&self) -> Option<Field> {
        self.places.iter().find_map(|p| p.entry())
    }

    /// The table paints the pointers itself; the system's own is hidden.
    pub fn hides_pointer(&self) -> bool {
        true
    }

    /// Where the pointers of the people are in the window and what they say, for somebody who paints them
    /// (`pointer_size` of the options is 0 then).
    pub fn pointers(&self) -> Vec<(wusel_drawings::pointers::Sign, (f32, f32))> {
        let hidden = |p: &Place| p.touch || p.waiting || self.options.hide_dragging && p.drags_map().is_some();
        self.places.iter().filter(|p| !hidden(p)).map(|p| (p.sign(), p.drags_map().unwrap_or(p.pointer))).collect()
    }

    /// Where the hand with the window's mouse began to drag the land, if it does: the pointer
    /// has to stay there.
    pub fn holds_pointer(&self) -> Option<(f32, f32)> {
        self.places.iter().enumerate().find_map(|(i, p)| p.drags_map().filter(|_| self.input.has_mouse(i)))
    }

    // --- A match that nobody plays here ---

    /// The places where buildings stand, in pixels of the land.
    pub fn sights(&self, state: &State) -> Vec<[f32; 2]> {
        let Some(place) = self.places.first() else { return Vec::new() };
        let land = &self.viewers[place.viewer].eyes.land;
        let all = state.things().filter_map(|(id, _)| state.as_building(id));
        all.map(|b| land.place(b.at.x.into(), b.at.y.into())).collect()
    }

    /// Shows the first seat a place of the land.
    pub fn show_place(&mut self, x: u16, y: u16) {
        if let Some(place) = self.places.first_mut() {
            place.eye.look_at(&self.viewers[place.viewer].eyes.land, Pt::new(x, y));
        }
    }

    /// Somebody else moves a seat's view: as in [`Self::views`].
    pub fn look_at(&mut self, seat: usize, camera: wusel_gpu::Camera) {
        let Some(place) = self.places.get_mut(seat) else { return };
        place.eye.put(&self.viewers[place.viewer].eyes.land, place.near, camera);
    }

    /// From now on the first seat's view is all there is, without an interface,
    /// around a place in pixels of the land; `zoom`: pixels of the screen for
    /// one of these. To be told before [`Self::frame`].
    pub fn show_land(&mut self, center: [f32; 2], zoom: f32) {
        self.show_lands(&[(center, zoom)]);
    }

    /// The same with a place and a zoom for the view of every seat.
    pub fn show_lands(&mut self, eyes: &[([f32; 2], f32)]) {
        self.bare = true;
        for (place, &(center, zoom)) in self.places.iter_mut().zip(eyes) {
            place.eye.center = center;
            place.eye.zoom = zoom / place.near;
        }
    }

    // --- Every picture ---

    fn arrange(&mut self) {
        let [x, y, w, h] = self.area.unwrap_or([0, 0, self.size.0, self.size.1]);
        let people = self.places.len() + usize::from(self.area.is_some());
        let areas = views(self.places.len(), (w, h));
        for (i, (place, area)) in self.places.iter_mut().zip(areas).enumerate() {
            place.touch = self.input.is_touch(i);
            let before = place.near;
            place.place(&self.options, Area { x: area.x + x, y: area.y + y, ..area }, people);
            if self.bare {
                // (`show_lands` said it for the screen, whatever the interface's size)
                place.eye.zoom *= before / place.near;
            }
        }
    }

    /// Takes in what happened since the last picture: `notes`, each once.
    /// `part`: how much of the running step is over, 0 to 1. `size`: of the
    /// window, in pixels.
    pub fn frame<'n>(&mut self, state: &State, notes: impl IntoIterator<Item = &'n Note>, dt: f32, part: f32, size: (u32, u32)) -> Vec<Out> {
        self.clock += f64::from(dt);
        self.part = part;
        self.size = (size.0.max(1), size.1.max(1));
        if state.time < self.seen {
            self.reset(state);
        }
        self.arrange();
        if !self.bare {
            self.take_input(state, dt);
        }
        if state.time != self.seen {
            self.seen = state.time;
            self.viewers.iter_mut().for_each(|v| v.eyes.look(state));
        }
        for note in notes {
            self.news(state, note);
        }
        if !self.bare {
            self.desks(state);
        }
        let mut out = std::mem::take(&mut self.out);
        for place in &mut self.places {
            out.append(&mut place.out);
        }
        if self.muted {
            out.retain(|o| !matches!(o, Out::Sound(_)));
        }
        out
    }

    /// Makes all windows anew.
    fn desks(&mut self, state: &State) {
        let can_warp = self.input.can_warp;
        if self.second.is_some() {
            for i in 0..self.places.len() {
                let a = around!(self, state, self.places[i].viewer);
                if let Some(words) = self.question.take() {
                    self.places[i].with_second(a, |panel, place, h| panel.ask_to_load(place, h, words));
                }
                self.places[i].with_second(a, |panel, place, h| panel.frame(place, h, can_warp));
                self.take_pointer(i, can_warp);
            }
            return;
        }
        for i in 0..self.places.len() {
            let a = around!(self, state, self.places[i].viewer);
            if let Some(words) = self.question.take() {
                self.places[i].show(a, crate::act::Topic::Sure(crate::act::Sure::Load(words)));
            }
            desk::arrange(&mut self.places[i], a, &mut self.art, can_warp);
            // (of several people with one player the first one looks for all)
            let first = self.places[..i].iter().all(|p| p.seat.player != self.places[i].seat.player);
            guide::guide(&mut self.places[i], a, first);
            asked::follow(&mut self.places[i], a);
            self.take_pointer(i, can_warp);
        }
        self.small_maps(state);
    }

    /// To where a seat wants to have its pointer.
    fn take_pointer(&mut self, i: usize, can_warp: bool) {
        let Some((x, y)) = self.places[i].warp.take() else { return };
        self.places[i].pointer = (x, y);
        self.input.player_mut(i).pointer.place(x, y);
        if i == 0 && can_warp {
            self.out.push(Out::Pointer { x, y });
        }
    }

    fn small_maps(&mut self, state: &State) {
        let nodes = state.ground.size.count() as u32;
        // (soldiers blink twice a second; large maps take longer to draw)
        let pace = 500 * nodes.div_ceil(1 << 15).min(6);
        let numbers = self.options.numbers.now(self.who.iter().map(|w| w.color));
        let mut open = Vec::new();
        for place in &self.places {
            for w in place.windows.iter().filter(|w| w.topic == Topic::SmallMap && !w.minimal) {
                open.push(w.id);
                let marks = &self.viewers[place.viewer].marks;
                let now = (state.time / pace, place.shown.layers, beat(marks, self.clock));
                if self.maps.insert(w.id, now) == Some(now) {
                    continue;
                }
                let eyes = &self.viewers[place.viewer].eyes;
                self.index.wear(&self.viewers[place.viewer].colors);
                let (width, height) = minimap::size(eyes);
                let begun = std::time::Instant::now();
                let dressed = self.viewers[place.viewer].dressed.as_ref().filter(|_| !self.closet.is_plain());
                let other = dressed.and_then(Dressed::colors);
                let colors = other.as_deref().unwrap_or(self.view.colors());
                let mut rgba = minimap::draw(eyes, state, colors, minimap::Layers { numbers, ..place.shown.layers });
                for m in marks {
                    m.draw(&mut rgba, (width, height), [f32::from(m.at.0) * 2.0 + f32::from(m.at.1 & 1), m.at.1.into()], true, 1.0);
                }
                log::debug!("the small map took {:?}", begun.elapsed());
                self.art.put(w.id, 0, Picture { width, height, rgba });
            }
        }
        self.maps.retain(|id, _| open.contains(id));
    }

    /// The building whose window a seat has open, by the name of its kind in the data, and where that
    /// window is in the whole one (x, y, width and height).
    pub fn house(&self, state: &State, seat: usize) -> Option<(String, [f32; 4])> {
        let place = self.places.get(seat)?;
        if let Some(panel) = &place.second {
            return Some((panel.open_kind(state)?, panel.on_screen(place, panel.house()?)));
        }
        let (window, id) = place.windows.iter().rev().find_map(|w| if let Topic::Building(id) = w.topic { Some((w.id, id)) } else { None })?;
        let kind = state.as_building(id)?.meant();
        Some((state.data.buildings[kind.index()].object.name.clone(), place.on_screen(window)?))
    }

    /// Something of the client lies over this part of the window (x, y, width and height) in a seat's
    /// view: what they do there is for the client ([`Out::Covered`]). `None`: no longer.
    pub fn lay_over(&mut self, seat: usize, at: Option<[f32; 4]>) {
        if self.covers.len() <= seat {
            self.covers.resize_with(seat + 1, Cover::default);
        }
        self.covers[seat].lay(at.map(|[x, y, w, h]| Rect::new(x, y, w, h)));
    }

    /// What confirms and goes back in the menus of the client, for a seat that uses a controller now.
    pub fn menu_signs(&self, seat: usize) -> Option<input::MenuSigns> {
        self.input.menu_signs(seat)
    }

    /// Something of the client goes before what the devices of each seat do here, such as the bar
    /// of a replay: [`Out::Before`]. (Not while somebody writes.)
    pub fn set_before(&mut self, all: Vec<&'static [Context]>) {
        self.before = all;
    }

    fn contexts(&self, place: &Place) -> Vec<Context> {
        let own = place.contexts(&self.options);
        match self.before.get(place.number).filter(|_| !own.contains(&Context::Text)) {
            Some(before) => before.iter().copied().chain(own).collect(),
            None => own,
        }
    }

    fn take_input(&mut self, state: &State, dt: f32) {
        let all = self.places.iter().map(|place| {
            let area = place.area;
            input::View {
                rect: Rect::new(area.x as f32, area.y as f32, area.w as f32, area.h as f32),
                contexts: self.contexts(place),
                targets: place.targets().into_iter().map(|[x, y, w, h]| Rect::new(x, y, w, h)).collect(),
            }
        });
        let all: Vec<input::View> = all.collect();
        // (two fingers turn the view)
        for (i, place) in self.places.iter().enumerate() {
            self.input.player_mut(i).touch.turns = self.shown(place.viewer).is_some();
        }
        let clock = self.clock;
        let left = |a| match a {
            Do::Select | Do::Click => Some(true),
            Do::Order | Do::RightClick => Some(false),
            _ => None,
        };
        for (i, out) in self.input.update(clock, &all) {
            if i >= self.places.len() {
                // Somebody new, for whom the client has to add a seat.
                if let input::Out::Seat(event) = out {
                    self.out.push(Out::Seat { seat: i, event });
                }
                continue;
            }
            if let input::Out::Act(act) = &out
                && self.before.get(i).is_some_and(|b| b.contains(&act.context))
            {
                self.out.push(Out::Before { seat: i, act: *act });
                continue;
            }
            if let Some(c) = self.covers.get_mut(i) {
                let (done, goes_on) = c.takes(&out, left);
                self.out.extend(done.map(|done| Out::Covered { seat: i, done }));
                if !goes_on {
                    continue;
                }
            }
            self.input_of(state, i, out);
        }
        let only = self.places.len() == 1 && self.area.is_none();
        for i in 0..self.places.len() {
            let (scroll, zoom, turn) = (self.input.scroll(i), self.input.zoom(i), self.input.turn(i));
            let a = around!(self, state, self.places[i].viewer);
            let place = &mut self.places[i];
            place.glide(a, scroll, zoom, turn, dt, only);
            place.draw_on(a);
            place.mark_places(a.options.places);
            place.end_frame(self.input.can_warp);
        }
    }

    fn input_of(&mut self, state: &State, i: usize, out: input::Out) {
        let touch = self.input.is_touch(i);
        let own = self.input.seats.devices(i);
        let keyboard = self.places.len() == 1 || own.contains(&KEYBOARD) || own.contains(&MOUSE);
        let a = around!(self, state, self.places[i].viewer);
        let place = &mut self.places[i];
        place.touch = touch;
        place.ctrl = keyboard && self.input.devices.holds(Mods::CTRL);
        place.shift = keyboard && self.input.devices.holds(Mods::SHIFT);
        match out {
            input::Out::Act(act) => place.input(a, act),
            input::Out::Pointer { x, y, warp } => {
                place.pointer_moved(a, x, y);
                if warp {
                    self.out.push(Out::Pointer { x, y });
                }
            }
            input::Out::Text(text) => place.typed(a, &text),
            input::Out::Entry(what) => place.entered(a, what),
            input::Out::Hints(hints) => place.hints = hints,
            input::Out::Heard(_) | input::Out::Key { .. } => {}
            input::Out::Seat(event) => {
                match event {
                    SeatEvent::Joined(_) | SeatEvent::Returned(_) => {
                        (place.lost, place.waiting) = (false, false);
                        self.choose_keys(i);
                    }
                    SeatEvent::Lost(_) => {
                        place.lost = true;
                        if !self.mode.network && !self.mode.paused {
                            self.out.push(Out::Pause(true));
                        }
                    }
                    SeatEvent::Left => place.waiting = true,
                }
                self.out.push(Out::Seat { seat: i, event });
            }
        }
    }

    /// Who has a keyboard without a mouse moves the pointer with keys.
    fn choose_keys(&mut self, i: usize) {
        let devices = self.input.seats.devices(i);
        let alone = !self.input.seats.single && devices.contains(&KEYBOARD) && !devices.contains(&MOUSE);
        if self.places[i].alone != alone {
            self.places[i].alone = alone;
            self.input.player_mut(i).bindings = self.keys.bindings(self.options.pad, self.options.quick_orders, alone);
        }
    }

    fn news(&mut self, state: &State, note: &Note) {
        match note {
            Note::Message { player, message } => {
                for i in 0..self.places.len() {
                    if self.places[i].seat.player != Some(*player) {
                        continue;
                    }
                    let a = around!(self, state, self.places[i].viewer);
                    let own = Window::new(0, Topic::Messages);
                    let paper = pages::paper(&self.places[i].ask(a, &own), message);
                    let line = if paper.heading.is_empty() || paper.heading == paper.title { paper.title } else { format!("{}: {}", paper.title, paper.heading) };
                    self.places[i].say(self.clock, line);
                    if matches!(message.news, News::Text { popup: true, .. }) {
                        let a = around!(self, state, self.places[i].viewer);
                        self.places[i].show_message(a, pages::key(message));
                    }
                    if let Some(at) = message.at {
                        let sound = match message.news {
                            News::Occupied(_) => "sound/military/site_occupied",
                            News::EnemySeen(_) | News::Attacked(_) => "sound/military/under_attack",
                            _ => "sound/message",
                        };
                        let at = self.viewers[self.places[i].viewer].eyes.land.place(at.x.into(), at.y.into());
                        self.out.extend(self.heard(i, at, sound, FULL, true).map(|h| Out::Sound(Heard { interface: true, ..h })));
                    }
                }
            }
            Note::Sound { at, sound } => {
                // for the seat whose view is nearest
                let all = (0..self.places.len()).filter(|i| self.places[*i].seat.player.is_none_or(|p| state.sees(p, *at)));
                let all = all.filter_map(|i| {
                    let there = self.viewers[self.places[i].viewer].eyes.land.place(at.x.into(), at.y.into());
                    self.heard(i, there, &sound.path, sound.priority, sound.allow_multiple)
                });
                let best = all.max_by(|a, b| a.volume.total_cmp(&b.volume));
                self.out.extend(best.map(Out::Sound));
            }
            Note::Land { .. } => self.land_changed = true,
            Note::Deed(_) => {}
            Note::Wish(wish) => {
                let one = matches!(wish, wusel_wl::script::screen::Wish::Speed(_) | wusel_wl::script::screen::Wish::Keep { .. });
                for i in 0..self.places.len() {
                    let a = around!(self, state, self.places[i].viewer);
                    guide::wish(&mut self.places[i], a, wish);
                    if one {
                        break;
                    }
                }
            }
        }
    }

    /// How a sound at a place of the land, in its pixels, is heard at a seat; `None`: it is too
    /// far away.
    fn heard(&self, i: usize, at: [f32; 2], sound: &str, priority: u16, several: bool) -> Option<Heard> {
        let place = &self.places[i];
        let whole = self.viewers[place.viewer].eyes.land.extent();
        // from the middle of the view
        let away = [0, 1].map(|n| (at[n] - place.eye.center[n] + whole[n] / 2.0).rem_euclid(whole[n]) - whole[n] / 2.0);
        let far = away[0].hypot(away[1]) / 4.0;
        let far = if priority == FULL { far.min(255.0) / 2.0 } else { far };
        if far >= 255.0 {
            return None;
        }
        let x = place.area.x as f32 + place.area.w as f32 / 2.0 + away[0] * place.eye.zoom * place.near;
        let pan = (x / self.size.0 as f32 * 2.0 - 1.0).clamp(-1.0, 1.0);
        Some(Heard { sound: sound.into(), seat: i, priority, several, interface: false, volume: 1.0 - far / 255.0, pan })
    }

    /// Some pictures make a noise with their first frame.
    fn noises(&mut self, i: usize, scene: &Scene) {
        for s in &scene.sprites {
            let Some(a) = self.index.animations.get(s.animation as usize) else { continue };
            let Some(sound) = &a.sound else { continue };
            let frame = s.time / a.frame_time.max(1);
            if s.alpha == 255 && if a.play_once { frame == 0 } else { frame % self.index.frames[s.animation as usize].max(1) == 0 } {
                self.out.extend(self.heard(i, s.place, &sound.path, sound.priority, sound.allow_multiple).map(Out::Sound));
            }
        }
    }

    // --- Drawing ---

    /// Draws everything. `target` is the whole window of the size given to
    /// [`Self::frame`]; it is cleared first, except where [`Self::keep_to`] says otherwise.
    pub fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), state: &State) {
        if size != self.size {
            self.size = (size.0.max(1), size.1.max(1));
            self.arrange();
            if !self.bare {
                self.desks(state);
            }
        }
        if std::mem::take(&mut self.land_changed)
            && let Err(e) = self.view.land_changed(gpu, state)
        {
            log::warn!("{e:#}");
        }
        let mut load = match self.area {
            Some(_) => wgpu::LoadOp::Load,
            None => wgpu::LoadOp::Clear(wgpu::Color::BLACK),
        };
        {
            let mut all: Vec<&mut Dressed> = self.viewers.iter_mut().filter_map(|v| v.dressed.as_mut()).collect();
            self.closet.take(gpu, state, &self.options, &mut all, false);
        }
        self.dress(gpu, state);
        self.solid_goes_on(gpu, state, false);
        // (the original draws at most so often)
        self.listen = !self.bare && !self.mode.paused && self.clock - self.listened >= 0.03;
        if self.listen {
            self.listened = self.clock;
        }
        // On phones and tablets each pass over the whole screen takes milliseconds: the last one of
        // the worlds goes on with the interface.
        let goes_on = !self.bare;
        let mut from = 0;
        let solids = self.places.iter().filter(|p| self.shown(p.viewer).is_some()).count();
        for i in 0..self.places.len() {
            let Area { x, y, w, h } = self.places[i].area;
            let camera = self.places[i].camera();
            let area = [x, y, w, h];
            let (viewer, last) = (self.places[i].viewer, goes_on && i + 1 == self.places.len());
            if let Some(solid) = &mut self.viewers[viewer].solid {
                let show = &mut solid.played.show;
                // (the size of the land in 3D goes by all that is drawn, the interface as well)
                (show.whole, show.days) = (last, self.options.days);
                // (they share the time)
                show.renderer.pace.aim(solid::GOAL / solids.max(1) as f32);
            }
            let ready = self.ready_world(gpu, state, i, camera, area, false);
            if last && self.second.is_some() {
                self.second_interfaces(gpu, state);
            } else if last {
                self.interfaces(gpu, state);
                from = self.cuts.first().map_or(self.batch.len(), |c| c.before);
            }
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            {
                let watch = self.shown(viewer).filter(|_| last).and_then(|solid| solid.played.show.renderer.last());
                let mut pass = watched(&mut encoder, target, load, watch);
                if ready {
                    self.paint_world(&mut pass, i, area, false);
                }
                let second = self.second.as_ref().filter(|_| last);
                if from > 0 || second.is_some() {
                    pass.set_viewport(0.0, 0.0, target.texture().width() as f32, target.texture().height() as f32, 0.0, 1.0);
                    pass.set_scissor_rect(0, 0, target.texture().width(), target.texture().height());
                }
                if let Some(second) = second {
                    second.renderer.draw(&mut pass, 0);
                }
                if from > 0 {
                    self.art.draw(&mut pass, &self.batch, 0..from);
                }
            }
            let solid = &mut self.viewers[viewer].solid;
            if let Some(solid) = solid.as_mut().filter(|_| last) {
                solid.played.show.renderer.done(&mut encoder);
            }
            let orders = encoder.finish();
            if let Some(solid) = solid {
                solid.played.show.handed();
            }
            gpu.queue.submit([orders]);
            load = wgpu::LoadOp::Load;
        }
        if self.bare {
            return self.go_on_dressing(gpu, state);
        }
        if self.second.is_some() {
            self.layers(gpu, target, state);
            return self.go_on_dressing(gpu, state);
        }
        let cuts = std::mem::take(&mut self.cuts);
        for cut in &cuts {
            self.interface(gpu, target, from..cut.before);
            from = cut.before;
            let place = &self.places[cut.seat];
            if let Some(world) = place.worlds.get(&cut.window) {
                let camera = world.eye.camera(place.k);
                if self.ready_world(gpu, state, cut.seat, camera, cut.rect, true) {
                    let mut encoder = gpu.device.create_command_encoder(&Default::default());
                    self.paint_world(&mut pass(&mut encoder, target, wgpu::LoadOp::Load), cut.seat, cut.rect, true);
                    gpu.queue.submit([encoder.finish()]);
                }
            }
        }
        self.interface(gpu, target, from..self.batch.len());
        self.cuts = cuts;
        self.go_on_dressing(gpu, state);
    }

    /// The windows of Settlers II above the first layer, which is there already, and what the observation
    /// windows show.
    fn layers(&mut self, gpu: &Gpu, target: &wgpu::TextureView, state: &State) {
        for layer in 0..self.second.as_ref().map_or(0, |s| s.renderer.layers()) {
            let Some(second) = &self.second else { return };
            if layer > 0 {
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                second.renderer.draw(&mut pass(&mut encoder, target, wgpu::LoadOp::Load), layer);
                gpu.queue.submit([encoder.finish()]);
            }
            let Some(world) = second.renderer.world(layer) else { continue };
            let seen = self.places.get(world.player).and_then(|p| Some(p.worlds.get(&world.window)?.eye.camera(p.k)));
            if let Some(camera) = seen
                && self.ready_world(gpu, state, world.player, camera, world.area, true)
            {
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                self.paint_world(&mut pass(&mut encoder, target, wgpu::LoadOp::Load), world.player, world.area, true);
                gpu.queue.submit([encoder.finish()]);
            }
        }
    }

    /// The same as [`Self::interfaces`] with the windows of Settlers II.
    fn second_interfaces(&mut self, gpu: &Gpu, state: &State) {
        let framed = self.places.len() > 1 || self.area.is_some();
        let mut all = Vec::new();
        for i in 0..self.places.len() {
            let a = around!(self, state, self.places[i].viewer);
            let above = Above { banner: self.banner.as_deref(), below: self.below, framed };
            let draws = self.places[i].with_second(a, |panel, place, h| panel.paint(place, h, above)).unwrap_or_default();
            let place = &self.places[i];
            all.push((draws, (place.area.x, place.area.y), place.k as u32));
        }
        let Some(Second { renderer, .. }) = &mut self.second else { return };
        renderer.begin();
        for (draws, origin, scale) in &all {
            renderer.add(&gpu.device, &gpu.queue, draws, *origin, *scale);
        }
        renderer.prepare(&gpu.device, &gpu.queue, self.size.0, self.size.1);
    }

    /// Prepares the interfaces of all seats.
    fn interfaces(&mut self, gpu: &Gpu, state: &State) {
        self.art.begin(gpu);
        self.batch.clear();
        self.cuts.clear();
        for i in 0..self.places.len() {
            let a = around!(self, state, self.places[i].viewer);
            let mut pen = crate::art::Pen { art: &mut self.art, gpu, batch: &mut self.batch, clip: [0.0; 4] };
            let eyes = &self.viewers[self.places[i].viewer].eyes;
            let sees = |p| eyes.owner(state, p).is_some_and(|known| known.1);
            crate::overlay::numbers(&self.places[i], a, sees, &mut pen);
            desk::paint(&self.places[i], a, &mut pen, self.banner.as_deref(), self.below, &mut self.cuts);
            if self.places.len() > 1 || self.area.is_some() {
                border(&self.places[i], &mut pen);
            }
        }
        self.art.prepare(gpu, &self.batch, self.size);
    }

    fn interface(&self, gpu: &Gpu, target: &wgpu::TextureView, which: std::ops::Range<usize>) {
        if which.is_empty() {
            return;
        }
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        self.art.draw(&mut pass(&mut encoder, target, wgpu::LoadOp::Load), &self.batch, which);
        gpu.queue.submit([encoder.finish()]);
    }

    /// Prepares a view of the land for a seat, in a part of the target. False: nothing of it can
    /// be seen (a window can be partly outside while the screen changes its size). `window`: it is an
    /// observation window, which is always flat.
    fn ready_world(&mut self, gpu: &Gpu, state: &State, i: usize, camera: Camera, [x, y, w, h]: [u32; 4], window: bool) -> bool {
        if x >= self.size.0 || y >= self.size.1 || w == 0 || h == 0 {
            return false;
        }
        let place = &self.places[i];
        self.index.wear(&self.viewers[place.viewer].colors);
        let plan = if self.bare { HashMap::new() } else { plan(state, place, &self.viewers[place.viewer].eyes, self.shown(place.viewer).map(|s| &s.played)) };
        let signs = if self.bare { Vec::new() } else { signs(state, place, &self.options) };
        let wanted = !window && wants_solid(&self.options, self.solid_stays, self.bare, self.blind);
        let Viewer { eyes, dressed, solid, .. } = &mut self.viewers[place.viewer];
        eyes.show.places = place.shown.places && !self.bare;
        eyes.show.soldiers = place.shown.soldiers && !self.bare;
        eyes.signs = signs;
        if eyes.plan != plan {
            eyes.plan = plan;
            eyes.look(state);
            if let Some(dressed) = dressed {
                dressed.look(state, eyes);
            }
            if let Some(solid) = solid {
                solid.look(state, eyes);
            }
        }
        if let Some(solid) = solid.as_mut().filter(|_| !window && !wanted) {
            solid.forget();
        }
        let solid = solid.as_mut().filter(|_| wanted);
        let ahead = (self.part.clamp(0.0, 1.0) * STEP_MS as f32) as u32;
        let size = (w, h);
        // The own view shows everything, or only the land; or it gets ready to do so.
        let is_plain = self.closet.is_plain();
        let mut behind = None;
        let mut shown = None;
        // (behind the land in 3D the flat pictures get ready that come after it)
        let blind = self.blind || solid.is_some() && !self.closet.is_changing();
        if let Some(dressed) = dressed.as_mut().filter(|_| !blind) {
            match is_plain {
                false => {
                    dressed.prepare(gpu, size, state, eyes, &camera, ahead);
                    shown = Some(&*dressed);
                }
                true if self.closet.is_needed() => behind = Some(dressed),
                true => {}
            }
        }
        let whole = !blind && (shown.is_none() || self.closet.becomes_plain());
        let scene = if whole || self.listen { eyes.scene(state, view::window(&camera, size), ahead) } else { Scene::default() };
        if whole || shown.is_some_and(|d| !d.has_ground()) {
            let nothing = Scene::default();
            self.view.prepare(gpu, size, &eyes.land, if whole { &scene } else { &nothing }, &camera, state.time + ahead);
        }
        if let Some(dressed) = behind {
            dressed.prepare_behind(gpu, size, state, eyes, &camera, ahead);
        }
        if let Some(solid) = solid {
            let marks = solid.prepare(gpu, &self.closet, state, eyes, place, ahead);
            self.places[i].near_marks = marks;
        }
        if self.listen {
            self.noises(i, &scene);
        }
        true
    }

    /// What was prepared last.
    fn paint_world(&self, pass: &mut wgpu::RenderPass, i: usize, [x, y, w, h]: [u32; 4], window: bool) {
        if self.blind {
            return;
        }
        pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
        pass.set_scissor_rect(x, y, (x + w).min(self.size.0) - x, (y + h).min(self.size.1) - y);
        if let Some(solid) = self.shown(self.places[i].viewer).filter(|_| !window) {
            return solid.paint(pass);
        }
        match self.viewers[self.places[i].viewer].dressed.as_ref().filter(|_| !self.closet.is_plain()) {
            None => self.view.paint(pass),
            Some(dressed) => {
                if !dressed.has_ground() {
                    self.view.paint_ground(pass);
                }
                dressed.paint(pass);
            }
        }
    }

    // --- For tools and tests ---

    /// All pictures of Widelands.
    pub fn index(&self) -> Arc<Index> {
        self.index.clone()
    }

    pub fn place(&self, seat: usize) -> &Place {
        &self.places[seat]
    }

    pub fn place_mut(&mut self, seat: usize) -> &mut Place {
        &mut self.places[seat]
    }

    /// Does something as if somebody had pressed a control for it.
    pub fn act(&mut self, state: &State, seat: usize, act: Act) {
        let a = around!(self, state, self.places[seat].viewer);
        self.places[seat].act(a, None, act);
    }

    /// The same in a window.
    pub fn act_in(&mut self, state: &State, seat: usize, window: u32, act: Act) {
        let a = around!(self, state, self.places[seat].viewer);
        self.places[seat].act(a, Some(window), act);
    }

    /// Presses a place of the land.
    pub fn press_place(&mut self, state: &State, seat: usize, p: Pt) {
        let a = around!(self, state, self.places[seat].viewer);
        self.places[seat].press_place(a, p);
    }

    /// Where a node is in the window.
    pub fn screen(&self, seat: usize, node: Pt) -> [f32; 2] {
        let place = &self.places[seat];
        let land = &self.viewers[place.viewer].eyes.land;
        if let Some(at) = self.shown(place.viewer).and_then(|solid| Seen::new(place, land, &solid.played).spot(node)) {
            return crate::overlay::in_window(place, at);
        }
        crate::overlay::screen(place, &place.camera(), land.place(node.x.into(), node.y.into()))
    }

    /// Whether all pictures that were needed are there.
    pub fn finds(&self, seat: usize, wanted: impl Fn(&Kind) -> bool) -> bool {
        self.places[seat].seen.iter().flat_map(|s| &s.items).any(|i| wanted(&i.kind))
    }
}

/// The road that is being planned, and the way from its end to the pointer.
fn plan(state: &State, place: &Place, eyes: &Eyes, solid: Option<&Played>) -> HashMap<Pt, u8> {
    let mut all = HashMap::new();
    let (Some(road), Some(player)) = (&place.road, place.seat.player) else { return all };
    let mut lay = |mut at: Pt, dirs: &[Dir], kind: u8| {
        for d in dirs {
            let next = state.ground.next(at, *d);
            // each piece belongs to the node at its left or upper end
            let (node, shift) = match d {
                Dir::E => (at, 0),
                Dir::SE => (at, 2),
                Dir::SW => (at, 4),
                Dir::W => (next, 0),
                Dir::NW => (next, 2),
                Dir::NE => (next, 4),
            };
            *all.entry(node).or_insert(0) |= kind << shift;
            at = next;
        }
    };
    let kinds = if road.water.is_some() { [road::WATER; 2] } else { [road::BUSY, road::USUAL] };
    lay(road.nodes[0], &road.dirs, kinds[0]);
    // (a window between its buttons is no place for a way with Settlers II's)
    let covered = if place.second.is_some() { place.covers(place.local()) } else { place.item(place.local()).is_some() };
    if !place.touch && !covered {
        let way = place.node_of(&eyes.land, solid, place.local()).and_then(|to| road.way(state, player, to));
        lay(road.end(), &way.unwrap_or_default(), kinds[1]);
    }
    all
}

fn signs(state: &State, place: &Place, options: &Options) -> Vec<(Pt, Sign)> {
    let mut all = Vec::new();
    for id in &place.shown.areas {
        let Some(b) = state.as_building(*id) else { continue };
        for r in crate::ask::reach(&state.data, b.meant()) {
            let ring = state.ground.region(b.at, r).filter(|p| state.ground.distance(b.at, *p) == r);
            all.extend(ring.map(|p| (p, Sign::Area)));
        }
    }
    if let (Some(road), Some(player)) = (&place.road, place.seat.player) {
        all.push((road.nodes[0], Sign::Flag));
        if options.road_steps {
            for d in Dir::ALL {
                let p = state.ground.next(road.end(), d);
                if road.nodes.contains(&p) || road.way(state, player, p).is_none_or(|w| w.len() != 1) {
                    continue;
                }
                let (land, water) = match state.ground.slope(road.end(), d) {
                    ..=-4 => (Sign::SteepDown, Sign::WaterSteepDown),
                    4.. => (Sign::SteepUp, Sign::WaterSteepUp),
                    ..=-2 => (Sign::Down, Sign::WaterDown),
                    2.. => (Sign::Up, Sign::WaterUp),
                    _ => (Sign::Even, Sign::WaterEven),
                };
                let sign = if road.water.is_some() { water } else { land };
                all.push((p, sign));
            }
        }
    }
    all
}

/// Between the views of several people.
fn border(place: &Place, pen: &mut crate::art::Pen) {
    let a = place.area;
    let (x, y, w, h) = (a.x as f32, a.y as f32, a.w as f32, a.h as f32);
    for r in [[x, y, w, 1.0], [x, y + h - 1.0, w, 1.0], [x, y, 1.0, h], [x + w - 1.0, y, 1.0, h]] {
        pen.fill(r, [0, 0, 0, 255]);
    }
}

fn pass<'a>(encoder: &'a mut wgpu::CommandEncoder, target: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>) -> wgpu::RenderPass<'a> {
    watched(encoder, target, load, None)
}

/// One that tells when it is over.
fn watched<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
    timestamp_writes: Option<wgpu::RenderPassTimestampWrites>,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("table"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        timestamp_writes,
        ..Default::default()
    })
}
