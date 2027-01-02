// SPDX-License-Identifier: GPL-3.0-or-later

//! The table: everybody at this screen, playing one match.

mod signals;

use crate::answers::ClientInfo;
use crate::census::Tally;
use crate::eyes::{Frame, Now, Stranger, TICK};
use crate::layout;
use crate::lent::lender;
use crate::letters::News;
use crate::names;
use crate::options::{Options, Sites, Style};
use crate::orders;
use crate::out::Out;
use crate::overlay;
use crate::rings;
use crate::seat::{Around, Place, SENT, Seat, speed};
use crate::shared::{Costume, Mode, Setup, Shared, Tribes, Who};
use crate::terrain::{Among, Terrain};
use crate::signs;
use crate::solid::{self, Find, Scope, Solid};
use crate::sounds::{self, Listening};
use crate::words::{self, Word};
use anyhow::Context as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use wusel_drawings::pointers::Sign;
use wusel_formats_s3::contents::{Building, People as Shown};
use wusel_gpu::ahead::Patience;
use wusel_gpu::fine::Maker;
use wusel_gpu::{Gpu, Other, WorldView};
use wusel_input::action::Context;
use wusel_input::cover::Cover;
use wusel_input::device::{KEYBOARD, MOUSE};
use wusel_input::devices::Devices;
use wusel_input::entry::Field;
use wusel_input::feel::{self, Rect};
use wusel_input::hints::Hints;
use wusel_input::input::{self, Input};
use wusel_input::lookup::Asked;
use wusel_input::seat::{KeyboardMouse, SeatEvent};
use wusel_looks::equals::Tribe;
use wusel_looks::s4_for_s3::{Plan, S4Look, Source, Ways, table::tribe_for};
use wusel_players::ranges::Show as Rings;
use wusel_s3::arena::MovableId;
use wusel_s3::building::Phase;
use wusel_s3::command::{Command, CommandError};
use wusel_s3::geo::Pos;
use wusel_s3::kinds::{BuildingKind, People};
use wusel_s3::notify::Notice;
use wusel_s3::state::State;
use wusel_sound::ear;
use wusel_sound::s3::Event as SoundEvent;
use wusel_ui_s3::art::Art;
use wusel_ui_s3::game::{Action, Click, Game as _, Go as How, Hearers, Setting, Spot, Words};
use wusel_ui_s3::gpu::Renderer;
use wusel_ui_s3::look::{Fonts, Size};
use wusel_ui_s3::pages::{Mode as Aim, Page};
use wusel_ui_s3::paint::Painter;
use wusel_ui_s3::told;
use wusel_view_s3::grid::Visible;
use wusel_view_s3::look::Look;
use wusel_view_s3::s3look::S3Look;
use wusel_view_s3::scene::{Marks, Placement};
use wusel_view_s3::{Thing, View};

/// What the functions of a seat need. A macro because the borrow must not take
/// the whole table.
macro_rules! around {
    ($table:expr, $state:expr) => {
        Around { shared: &$table.shared, state: $state, can_warp: $table.input.can_warp }
    };
}

/// Where one goes into a building and works before it, in land pixels from its point.
pub fn ways(kind: Building, people: Shown) -> Option<Ways> {
    let (people, kind) = (names::rules_people(people)?, names::rules_building(kind)?);
    let data = wusel_s3::data::building(people, kind)?;
    let land = |(x, y): (f32, f32)| wusel_view_s3::grid::to_land(x, y, 0.0);
    let ((x, y), stand) = (data.door, data.anvil);
    // The anvil is within the reach of the arms.
    let (dx, dy) = stand.dir.delta();
    let reach = |at: i32, step: i32| at as f32 + step as f32 * 0.8;
    Some(Ways { door: land((x as f32, y as f32)), anvil: land((reach(stand.at.0, dx), reach(stand.at.1, dy))) })
}

/// Who a guest is at home.
pub(crate) fn home(people: People) -> Option<Tribe> {
    Some(match people {
        People::Viking => Tribe::Viking,
        People::Mayan => Tribe::Mayan,
        People::Trojan => Tribe::Trojan,
        People::RomanFour => Tribe::Roman,
        People::Roman | People::Egyptian | People::Asian | People::Amazon => return None,
    })
}

/// How a player looks who chooses nothing: a guest as at home, on its own ground plans.
pub fn own_costume(people: People) -> Costume {
    let like = || tribe_for(names::people(people));
    Costume { tribe: home(people).unwrap_or_else(like), home: home(people).is_some() }
}

/// The ground plan of the tribe's own building.
pub fn plan(kind: Building, tribe: Tribe) -> Option<Plan> {
    let people = People::ALL.iter().copied().find(|&p| home(p) == Some(tribe))?;
    let data = wusel_s3::data::building(people, names::own_building(kind, people)?)?;
    let (x, y) = (data.flag.0 as f32, data.flag.1 as f32);
    let flag = wusel_view_s3::look::Place { at: wusel_view_s3::grid::to_land(x, y, 0.0), row: y };
    Some(Plan { scale: data.scale as f32 / 100.0, flag })
}

/// What somebody of the match wears of Settlers IV.
fn worn(state: &State, who: &[Who], options: &Options) -> Vec<Costume> {
    let guise = |w: &Who| Some(Costume { tribe: w.guise?, home: false });
    let mut wanted: Vec<Costume> = who.iter().filter_map(guise).collect();
    let four = options.styles.contains(&Style::SettlersFour);
    let usual = state.players.iter().filter(|p| four || home(p.people).is_some());
    wanted.extend(usual.map(|p| own_costume(p.people)));
    wanted.sort_by_key(|c| (c.home, c.tribe as usize));
    wanted.dedup();
    wanted
}

/// These looks; none without the files.
fn dresses(files: &Files, original: Arc<dyn Look>, wanted: &[Costume]) -> Vec<(Costume, Arc<S4Look>)> {
    let Some(root) = files.s4.as_ref().filter(|_| !wanted.is_empty()) else { return Vec::new() };
    match Source::open(root, original, ways) {
        Ok(source) => {
            let look = |c: Costume| {
                let look = S4Look::new(source.clone(), c.tribe);
                Arc::new(if c.home { look.at_home(plan) } else { look })
            };
            wanted.iter().map(|&costume| (costume, look(costume))).collect()
        }
        Err(error) => {
            log::warn!("no graphics of Settlers IV: {error:#}");
            Vec::new()
        }
    }
}

fn shared(dresses: Vec<(Costume, Arc<S4Look>)>) -> Tribes {
    dresses.into_iter().map(|(costume, look)| (costume, look as Arc<dyn Look>)).collect()
}

/// The folders of the games.
#[derive(Clone, Debug)]
pub struct Files {
    pub s3: PathBuf,
    /// For its tribes, players with a guise and [`Style::SettlersFour`].
    pub s4: Option<PathBuf>,
}

pub struct Table {
    shared: Shared,
    places: Vec<Place>,
    pub input: Input,
    renderer: Renderer,
    sharpen: wusel_gpu::sharpen::Sharpen,
    /// To draw the picture of a seat again when something under its pointer is
    /// looked for.
    gpu: Gpu,
    banner: Option<String>,
    /// [`Table::keep_below`].
    below: f32,
    /// How long the peace lasts, for example. `true`: a warning.
    sign: Option<(String, bool)>,
    size: (u32, u32),
    /// The part of the window that is theirs: [`Table::keep_to`].
    area: Option<[u32; 4]>,
    /// [`Table::set_before`].
    before: Vec<&'static [Context]>,
    /// [`Table::lay_over`], for each seat.
    covers: Vec<Cover>,
    /// Of the running game frame.
    part: f32,
    /// Milliseconds of the game at the last picture.
    seen: u32,
    muted: bool,
    /// What happened since the client last asked, with a number each.
    events: Vec<(u64, [f32; 2], SoundEvent)>,
    happened: u64,
    out: Vec<Out>,
    files: Files,
    /// Tribes of Settlers IV that a thread opens while the match goes on.
    coming: Option<Receiver<Tribes>>,
    /// They have been there or were tried in vain.
    has_four: bool,
    /// Other pictures are being made ready.
    rehearses: Option<Patience>,
    /// How often other pictures were put on.
    dressed: u32,
    solid: solid::Builder,
}

impl Table {
    /// `who`: all players of the match, in the state's order.
    pub fn new(
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        files: &Files,
        state: &State,
        who: Vec<Who>,
        seats: Vec<Seat>,
        options: Options,
    ) -> anyhow::Result<Self> {
        anyhow::ensure!(state.land().is_some(), "a state without its land cannot be shown");
        let folder = &files.s3;
        let look3: Arc<dyn Look> = Arc::new(S3Look::open(folder).context("graphics of Settlers III")?);
        let tribes = shared(dresses(files, look3.clone(), &worn(state, &who, &options)));
        let has_four = options.styles.contains(&Style::SettlersFour);
        let art = Art::open(folder).context("interface of Settlers III")?;
        let fonts = Fonts::built_in();
        let look = Arc::new(art.look(options.language, fonts.clone())?);
        let mut shared = Shared::new(state, Setup { who, look3, tribes, format, options, look });
        shared.keys.layout = shared.options.keys;
        let options = &shared.options;
        let bindings = shared.keys.bindings(options.pad, options.more_keys, false);
        let mut input = Input::new(Devices::simulated(), bindings, false);
        input.actions = shared.keys.actions.clone();
        let mut renderer = Renderer::new(&gpu.device, format, art, fonts);
        renderer.lend(lender(shared.looks()));
        let mut table = Self {
            shared,
            places: Vec::new(),
            input,
            renderer,
            sharpen: Default::default(),
            gpu: gpu.clone(),
            banner: None,
            below: 0.0,
            sign: None,
            size: (640, 480),
            area: None,
            before: Vec::new(),
            covers: Vec::new(),
            part: 0.0,
            seen: state.now,
            muted: false,
            events: Vec::new(),
            happened: 0,
            out: Vec::new(),
            files: files.clone(),
            coming: None,
            has_four,
            rehearses: None,
            dressed: 0,
            solid: Default::default(),
        };
        table.set_seats(state, seats)?;
        Ok(table)
    }

    // --- What the client tells ---

    /// The keys the players have changed.
    pub fn set_controls(&mut self, changes: wusel_input::controls::Controls) {
        self.shared.keys.changes = changes;
        self.bind();
    }

    fn bind(&mut self) {
        let options = &self.shared.options;
        for (i, place) in self.places.iter().enumerate() {
            let bindings = self.shared.keys.bindings(options.pad, options.more_keys, place.alone);
            self.input.player_mut(i).bindings = bindings;
        }
    }

    /// Who finds the models with which the land is shown in 3D while [`Options::solid`] is on; `None`: it
    /// stays flat. Until they are ready, seconds later, the flat picture is shown, and nobody is asked
    /// before somebody wants that. After [`Solid::Failed`] this tries it again.
    pub fn set_solid(&mut self, find: Option<Find>) {
        self.solid.set_find(find);
    }

    /// How much there is to be seen of it.
    pub fn set_solid_detail(&mut self, detail: solid::Detail) {
        self.solid.set_detail(detail);
    }

    /// What this card has time for, if that has been found out: something for [`solid::Detail::known`].
    pub fn solid_level(&self) -> Option<usize> {
        self.solid.found(&self.shared)
    }

    /// Is the land shown in 3D?
    pub fn solid(&self) -> Solid {
        self.solid.state(&self.shared)
    }

    /// The part of the window's size the land in 3D is drawn in, each way, and the milliseconds the card took
    /// for the last picture it has told of.
    pub fn solid_size(&self) -> Option<(f32, f32)> {
        let shown = self.places.iter().find_map(|p| self.shared.solid(p.me.viewer))?;
        let pace = &shown.show.renderer.pace;
        Some((pace.part(), pace.last))
    }

    /// Where something grows or lies that is missing in 3D because nobody has a model of it.
    pub fn solid_gaps(&self) -> Vec<(u16, u16)> {
        self.places.iter().filter_map(|p| self.shared.solid(p.me.viewer)).flat_map(|played| played.realm.gaps()).collect()
    }

    /// Waits until it can be shown in 3D, if it shall be: for pictures and tests.
    pub fn finish_solid(&mut self, gpu: &Gpu, state: &State) {
        self.solid_goes_on(gpu, state, true);
    }

    fn solid_goes_on(&mut self, gpu: &Gpu, state: &State, wait: bool) {
        let used: Vec<usize> = self.places.iter().map(|p| p.me.viewer).collect();
        self.solid.go_on(gpu, &mut self.shared, state, &used, wait);
        let turns = matches!(self.solid(), Solid::Coming | Solid::On);
        if std::mem::replace(&mut self.shared.keys.solid, turns) != turns {
            self.bind();
        }
    }

    /// Other options while the match goes on: pages, views and what people are doing stay as
    /// they are. So does the language; the interface was made with it. The pictures of
    /// Settlers IV are opened in a thread the first time they are wanted. The others stay until
    /// those for the next picture are ready (or [`Self::finish_looks`]).
    pub fn set_options(&mut self, state: &State, options: Options) {
        let options = Options { language: self.shared.options.language, ..options };
        let solid = self.solid() == Solid::On;
        let old = std::mem::replace(&mut self.shared.options, options);
        let new = &self.shared.options;
        if old == *new {
            return;
        }
        self.shared.keys.layout = new.keys;
        for (i, place) in self.places.iter_mut().enumerate() {
            if (old.pad, old.more_keys, old.keys) != (new.pad, new.more_keys, new.keys) {
                let bindings = self.shared.keys.bindings(new.pad, new.more_keys, place.alone);
                self.input.player_mut(i).bindings = bindings;
            }
            place.ui.options = new.ui;
            // (what somebody has set in the game's own settings stays, unless this is about it)
            let own = &mut place.me.own;
            if old.edge_scroll != new.edge_scroll {
                own.edge_scroll = new.edge_scroll;
            }
            if old.scroll_speed != new.scroll_speed {
                own.scroll_speed = new.scroll_speed;
            }
            if (old.zoom, old.free_zoom) != (new.zoom, new.free_zoom) {
                place.me.eye.fit_zoom(new);
            }
        }
        if new.styles.contains(&Style::SettlersFour) && !std::mem::replace(&mut self.has_four, true) {
            self.open_four(state);
        }
        self.shared.solid_stays = solid && !self.shared.options.solid;
        self.rehearse();
        // (nothing is to come: the flat pictures are there)
        self.shared.solid_stays &= self.is_changing_looks();
    }

    /// The other pictures are made ready behind those that are shown.
    fn rehearse(&mut self) {
        // (until their files are there everything stays as it is)
        let other = self.coming.is_none() && self.shared.rehearse((&self.gpu.device, &self.gpu.queue));
        self.rehearses = other.then(Patience::default);
    }

    /// After every picture, until they can be shown.
    fn go_on_rehearsing(&mut self, gpu: &Gpu, state: &State) {
        let Some(patience) = &mut self.rehearses else { return };
        let places = &self.places;
        let draws = self.shared.in_next_dress(|shared| {
            places.iter().flat_map(|p| p.ui.paint(&p.me.answers(shared, state))).collect::<Vec<_>>()
        });
        match self.renderer.look_ahead(&gpu.device, &gpu.queue, &draws) {
            true => patience.missing(0),
            false => patience.not_yet(),
        }
        let mut ready = patience.is_over();
        let seen: std::collections::BTreeSet<usize> = places.iter().map(|p| p.me.viewer).collect();
        for i in seen {
            ready &= self.shared.viewers[i].view.is_rehearsed();
        }
        if ready {
            self.dress();
        }
    }

    fn dress(&mut self) {
        self.rehearses = None;
        self.shared.solid_stays = false;
        self.dressed += 1;
        if let Err(error) = self.shared.dress((&self.gpu.device, &self.gpu.queue)) {
            log::warn!("other pictures: {error:#}");
        }
    }

    /// The tribes of Settlers IV that are not there yet, in a thread.
    fn open_four(&mut self, state: &State) {
        let mut wanted = worn(state, &self.shared.who, &self.shared.options);
        wanted.retain(|&c| !self.shared.has_costume(c));
        if wanted.is_empty() || self.files.s4.is_none() {
            return;
        }
        let peoples: Vec<People> = state.players.iter().map(|p| p.people).collect();
        let (files, original) = (self.files.clone(), self.shared.looks().swap_remove(0));
        let (send, coming) = channel();
        let open = move || {
            let looks = dresses(&files, original, &wanted);
            for (i, (costume, look)) in looks.iter().enumerate() {
                let theirs = People::ALL.iter().filter(|p| peoples.contains(p) && own_costume(**p) == *costume);
                let own: Vec<Shown> = theirs.map(|&p| names::people(p)).collect();
                look.warm(&own, i == 0);
            }
            // (nobody waits any more if the match is over)
            let _ = send.send(shared(looks));
        };
        match std::thread::Builder::new().name("looks".into()).spawn(open) {
            Ok(_) => self.coming = Some(coming),
            Err(error) => log::warn!("no graphics of Settlers IV: {error}"),
        }
    }

    /// What a thread has opened since the last picture.
    fn take_looks(&mut self, wait: bool) {
        let Some(coming) = &self.coming else { return };
        let tribes = match coming.try_recv() {
            Err(TryRecvError::Empty) if wait => coming.recv().unwrap_or_default(),
            Err(TryRecvError::Empty) => return,
            other => other.unwrap_or_default(),
        };
        self.coming = None;
        if !tribes.is_empty() {
            self.shared.add_tribes(tribes);
            self.renderer.lend(lender(self.shared.looks()));
        }
        self.rehearse();
    }

    /// The colours in which everybody is drawn on the land and on the small maps, in the order of the
    /// players, for each pair of eyes (counted from 0; `None`: somebody who only looks on). Lists and
    /// windows keep those of [`crate::shared::Who`].
    pub fn wear(&mut self, colors: impl Fn(Option<u8>) -> Vec<[u8; 3]>) {
        self.shared.wear(colors);
    }

    /// Of how many players the land is seen.
    pub fn viewers(&self) -> usize {
        self.shared.viewers.len()
    }

    /// Things that look like another game's may be shown with finer pictures than that has;
    /// `None`: no more. Each view makes its own store for them when there is something to show.
    pub fn set_finer(&mut self, maker: Option<Maker>) {
        self.shared.set_finer(maker);
    }

    /// For machines that draw without a card: the ground stays from one picture to the next.
    pub fn set_still(&mut self, still: bool) {
        self.shared.set_still(still);
    }

    /// Finer pictures of what was seen last are on their way.
    pub fn is_loading(&self) -> bool {
        let solid = self.solid() == Solid::On;
        self.shared.viewers.iter().any(|v| v.view.is_loading() || solid && v.solid.as_ref().is_some_and(|s| !s.played.show.settled()))
    }

    /// The pictures of [`Self::set_options`] are not to be seen yet.
    pub fn is_changing_looks(&self) -> bool {
        self.coming.is_some() || self.rehearses.is_some()
    }

    /// How large the interface of the first view would be with so many percent: another number wherever it looks different.
    pub fn size_at(&self, percent: u32) -> u32 {
        self.places.first().map_or(0, |p| p.ui.size_at(percent))
    }

    /// Another number whenever other pictures were put on.
    pub fn looks_put_on(&self) -> u32 {
        self.dressed
    }

    /// Waits until the pictures of [`Self::set_options`] are there: for pictures and tests.
    pub fn finish_looks(&mut self) {
        self.take_looks(true);
        if self.rehearses.is_some() {
            self.dress();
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

    /// Everybody here sees the whole land without fog, whoever's pages they have. For the next
    /// [`Self::set_seats`].
    pub fn open_land(&mut self, on: bool) {
        self.shared.open = on;
    }

    /// Who sits here, up to 12. Those who stay keep their pages and views.
    pub fn set_seats(&mut self, state: &State, seats: Vec<Seat>) -> anyhow::Result<()> {
        let count = seats.len().clamp(1, wusel_input::seat::MAX_SEATS);
        let mut old: Vec<Option<Place>> = std::mem::take(&mut self.places).into_iter().map(Some).collect();
        for (i, seat) in seats.into_iter().take(count).enumerate() {
            let sees = seat.player.filter(|_| !self.shared.open);
            let viewer = self.shared.viewer((&self.gpu.device, &self.gpu.queue), state, sees)?;
            let same = old.get_mut(i).and_then(Option::take).filter(|p| p.me.seat.player == seat.player);
            let mut place = match same {
                Some(place) => place,
                None => Place::new(&self.shared, state, seat.clone(), viewer, i),
            };
            (place.me.seat, place.me.viewer) = (seat, viewer);
            self.places.push(place);
        }
        let seats = &mut self.input.seats;
        seats.single = count == 1;
        seats.limit = count;
        if count > 1 {
            seats.reserve(&vec![String::new(); count]);
        }
        for (i, place) in self.places.iter_mut().enumerate() {
            place.waiting = self.input.seats.is_waiting(i);
        }
        self.shared.viewers.iter_mut().for_each(|v| v.shows = None);
        self.arrange();
        Ok(())
    }

    /// Who plays with what, by [`Devices::launcher_name`] (empty: not known): they
    /// need not press a button first. `only`: others at this screen play another
    /// game, so no further device is taken here unless it is handed out
    /// ([`Self::hand_out`]); keyboard and mouse serve the view that the pointer
    /// is in if they are nobody's here.
    pub fn expect(&mut self, devices: &[String], only: bool) {
        let count = self.places.len();
        let seats = &mut self.input.seats;
        seats.known = true;
        if only {
            (seats.single, seats.strict) = (false, true);
            let owned = devices.iter().any(|d| d == "keyboard");
            seats.keyboard_mouse = if owned { KeyboardMouse::Together } else { KeyboardMouse::Shared };
            seats.reserve(&vec![String::new(); count]);
        }
        for (i, name) in devices.iter().enumerate().take(count) {
            seats.want(i, name);
        }
        if only {
            for (i, place) in self.places.iter_mut().enumerate() {
                place.waiting = self.input.seats.is_waiting(i);
            }
        }
    }

    /// From now on this device is a seat's.
    pub fn hand_out(&mut self, seat: usize, device: &str) {
        self.input.seats.want(seat, device);
    }

    /// The table is only in this part of the window (x, y, width and height);
    /// what is around it stays as it is.
    pub fn keep_to(&mut self, area: [u32; 4]) {
        self.area = Some(area);
    }

    /// Shows the first seat a point of the map.
    pub fn show_place(&mut self, x: u16, y: u16) {
        if let Some(place) = self.places.first_mut() {
            place.me.eye.look_at((x, y));
        }
    }

    /// Somebody else moves a seat's view: as in [`Self::views`].
    pub fn look_at(&mut self, seat: usize, camera: wusel_gpu::Camera) {
        if let Some(place) = self.places.get_mut(seat) {
            place.me.eye.put(camera);
        }
    }

    // --- A match with another game, on its land ---

    /// There is this other land, or something of it has changed.
    pub fn set_among(&mut self, state: &State, among: Among) {
        let shared = &mut self.shared;
        if shared.among.is_none() {
            shared.terrain = Terrain::of(state, Some(&among));
            for viewer in &mut shared.viewers {
                let land = &mut viewer.eyes.scene.land;
                (land.height_step, land.rows) = (among.step, among.rows);
                viewer.view.among = true;
                viewer.minis.forget();
            }
            for place in &mut self.places {
                place.me.eye.set_rows(among.rows);
            }
        } else {
            shared.terrain.set_heights(&among.heights);
        }
        for viewer in &mut shared.viewers {
            // (a player's own sight stays: [`Self::set_sight`])
            let seen = among.seen.clone().or_else(|| viewer.eyes.sight());
            viewer.eyes.set_among(state, &shared.terrain, seen);
        }
        shared.among = Some(among);
    }

    /// What a player sees by the other game's fog; `None`: what the state says.
    pub fn set_sight(&mut self, state: &State, player: u8, sight: Option<Vec<u8>>) {
        let shared = &mut self.shared;
        for viewer in shared.viewers.iter_mut().filter(|v| v.player == Some(player)) {
            viewer.eyes.set_among(state, &shared.terrain, sight.clone());
        }
    }

    /// Who there is of the other games, for the small map.
    pub fn set_strangers(&mut self, strangers: Vec<Stranger>) {
        self.shared.crowd.strangers = strangers;
    }

    /// Where the seats' views are in the window, and what they show: for
    /// [`Self::render_among`].
    pub fn views(&self) -> Vec<WorldView> {
        let one = |p: &Place| WorldView {
            area: [p.area.x, p.area.y, p.area.w, p.area.h],
            camera: p.me.eye.camera(),
            player: self.shared.viewers[p.me.viewer].player,
        };
        self.places.iter().map(one).collect()
    }

    /// Like [`Self::render`]; `others`: for each view the other game's part of
    /// the picture.
    pub fn render_among(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), state: &State, others: &[&dyn Other]) {
        self.render_with(gpu, target, size, state, others);
    }

    /// The first half of a picture of [`Self::show_land`], for a render pass of
    /// the other game.
    pub fn prepare_land(&mut self, size: (u32, u32), state: &State) {
        if size != self.size {
            self.size = (size.0.max(1), size.1.max(1));
            self.arrange();
        }
        self.world(state, 0);
    }

    /// The second half: what is to be painted into the pass's viewport.
    pub fn land_view(&self) -> &View {
        &self.shared.viewers[self.places[0].me.viewer].view
    }

    pub fn seats(&self) -> impl Iterator<Item = &Seat> {
        self.places.iter().map(|p| &p.me.seat)
    }

    /// Names, colours in the lists and who has left, in the state's order.
    pub fn who(&mut self) -> &mut Vec<Who> {
        &mut self.shared.who
    }

    /// The state was replaced: a savegame, or a match that was put right again.
    pub fn reset(&mut self, state: &State) {
        if !self.shared.is_same_match(state) {
            return self.begin(state);
        }
        // The same moment of the same match, or another part of it?
        let is_near = state.now.abs_diff(self.seen) < 5000;
        self.seen = state.now;
        self.shared.set_desks(state);
        self.shared.desks.iter_mut().for_each(|d| d.letters.reset(state));
        self.shared.count(state);
        self.shared.terrain.look_everywhere(state);
        for viewer in &mut self.shared.viewers {
            viewer.eyes.look_everywhere(state, &self.shared.terrain);
            viewer.minis.forget();
            viewer.shows = None;
        }
        for place in &mut self.places {
            place.sent.clear();
            place.sites.forget();
            if !is_near {
                place.me.selection.reset();
            }
            place.me.selection.refresh(state, place.me.seat.player);
        }
        self.events.clear();
    }

    /// A state of another map or other players. Clients rather make a new
    /// table, but nothing breaks.
    fn begin(&mut self, state: &State) {
        self.seen = state.now;
        self.events.clear();
        self.shared.begin(state);
        self.solid.forget();
        let seats: Vec<Seat> = self.places.drain(..).map(|p| p.me.seat).collect();
        if let Err(error) = self.set_seats(state, seats) {
            log::error!("the views could not be made again: {error:#}");
        }
    }

    pub fn mode(&mut self, mode: Mode) {
        self.shared.mode = mode;
    }

    /// Saved games, volumes, the time that is left.
    pub fn client(&mut self) -> &mut ClientInfo {
        &mut self.shared.client
    }

    /// Somebody reads how the match stands: [`ClientInfo::standing`] is wanted.
    pub fn reads_standing(&self) -> bool {
        self.places.iter().any(|p| p.ui.page() == Some(Page::Standing))
    }

    /// Something to read for everybody here.
    pub fn message(&mut self, text: &str) {
        self.chat(None, text, &[]);
    }

    /// A message is no longer true.
    pub fn take_back(&mut self, text: &str) {
        let text = Words::Plain(text.to_string());
        self.places.iter_mut().for_each(|p| p.unsay(&text));
    }

    /// A line somebody wrote. `from`: the player, from 0. `to`: the seats that
    /// can read it, by the numbers of their players; empty: all.
    pub fn chat(&mut self, from: Option<u8>, text: &str, to: &[u8]) {
        let clock = self.shared.clock;
        for place in &mut self.places {
            if to.is_empty() || place.me.seat.player.is_some_and(|p| to.contains(&p)) {
                place.say(clock, from, Words::Plain(text.to_string()));
            }
        }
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

    /// A small sign at the top that stays until it is taken away; `true`: a warning.
    pub fn sign(&mut self, text: Option<(String, bool)>) {
        self.sign = text;
    }

    /// The speed stands beside the clock or at the small map, not in the sign.
    pub fn tells_speed(&self) -> bool {
        crate::overlay::has_clock(&self.shared) || !self.shared.client.numbers.is_empty()
    }

    /// Without the world: the match goes on, and only the interface is drawn.
    pub fn blind(&mut self, on: bool) {
        self.shared.blind = on;
    }

    /// No sounds while the window is in the background.
    pub fn mute(&mut self, on: bool) {
        self.muted = on;
    }

    /// The rules did not accept an order that came from here.
    pub fn refused(&mut self, player: u8, _command: &Command, why: CommandError) {
        for i in 0..self.places.len() {
            if self.places[i].me.seat.player == Some(player) {
                self.refuse(i, words::refused(why, self.shared.options.language));
            }
        }
    }

    /// Beeps, and explains if that is wanted.
    fn refuse(&mut self, i: usize, why: &str) {
        self.out.push(Out::Sound { seat: i, notice: wusel_sound::Notice::Refused });
        if self.shared.options.explain_refusals {
            self.places[i].say(self.shared.clock, None, Words::Plain(why.to_string()));
        }
        if self.shared.options.rumble {
            self.input.rumble(i, feel::REFUSED);
        }
    }

    /// What a savegame should keep besides the state, for each player at this
    /// screen: messages, and what was made in the last hour.
    pub fn memory(&self) -> Vec<(u8, String)> {
        let mut players: Vec<u8> = self.places.iter().filter_map(|p| p.me.seat.player).collect();
        players.sort();
        players.dedup();
        let text = |p: u8| {
            let desk = self.shared.desks.get(p as usize)?;
            Some((p, format!("{}{}{}\n", desk.letters.to_text(), TALLY, desk.tally.to_text())))
        };
        players.into_iter().filter_map(text).collect()
    }

    /// The opposite, after the state was loaded. Text of other versions is
    /// taken as far as it is understood.
    pub fn remember(&mut self, state: &State, memory: &[(u8, String)]) {
        for (player, text) in memory {
            let Some(desk) = self.shared.desks.get_mut(*player as usize) else { continue };
            let (tally, letters): (Vec<&str>, Vec<&str>) = text.lines().partition(|l| l.starts_with(TALLY));
            desk.letters.restore(&letters.join("\n"));
            if let Some(tally) = tally.first().and_then(|l| Tally::from_text(l.strip_prefix(TALLY)?)) {
                desk.tally = tally;
            }
        }
        self.reset(state);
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

    /// Text goes to a seat that has no letters on the screen.
    pub fn is_typing(&self) -> bool {
        let own = |p: &Place| p.ui.page() == Some(Page::Letters);
        self.places.iter().any(|p| p.contexts(&self.shared).contains(&Context::Text) && !own(p))
    }

    /// The field that the keyboard of the system is for.
    pub fn entry(&self) -> Option<Field> {
        self.places.iter().find_map(|p| p.entry())
    }

    /// Whether the system has a keyboard on the screen, for tests.
    pub fn uses_system_keyboard(&mut self, on: bool) {
        self.places.iter_mut().for_each(|p| p.system_keyboard = on);
    }

    // --- A match that nobody plays here ---

    /// The places where finished buildings stand, in pixels of the land.
    pub fn sights(&self, state: &State) -> Vec<[f32; 2]> {
        let Some(place) = self.places.first() else { return Vec::new() };
        let heights = place.land(&self.shared).heights();
        let finished = state.buildings.iter().filter(|b| b.phase == Phase::Finished);
        finished.map(|b| b.pos.xy()).map(|(x, y)| heights.place(x, y)).collect()
    }

    /// From now on the first seat's view is all there is, without an interface,
    /// around a place in pixels of the land; `zoom`: pixels of the screen for
    /// one of these. To be told before [`Self::frame`].
    pub fn show_land(&mut self, center: [f32; 2], zoom: f32) {
        self.show_lands(&[(center, zoom)]);
    }

    /// The same with a place and a zoom for the view of every seat.
    pub fn show_lands(&mut self, eyes: &[([f32; 2], f32)]) {
        self.shared.bare = true;
        self.events.clear();
        for (place, eye) in self.places.iter_mut().zip(eyes) {
            (place.me.eye.center, place.me.eye.zoom) = *eye;
        }
    }

    // --- Every picture ---

    fn arrange(&mut self) {
        let [x, y, w, h] = self.area.unwrap_or([0, 0, self.size.0, self.size.1]);
        // (somebody else at the screen makes it one that is looked at from afar)
        let people = self.places.len() + usize::from(self.area.is_some());
        let areas = layout::views(self.places.len(), (w, h));
        for (i, (place, area)) in self.places.iter_mut().zip(areas).enumerate() {
            let area = layout::Area { x: area.x + x, y: area.y + y, ..area };
            place.touch = self.input.is_touch(i);
            place.ui.touch = place.touch;
            place.place(&self.shared, area, people);
        }
    }

    /// Takes in what happened since the last picture: `news`, each once.
    /// `part`: how much of the running game frame is over, 0 to 1. `size`: of the
    /// window, in pixels.
    pub fn frame<'n>(
        &mut self,
        state: &State,
        news: impl IntoIterator<Item = &'n Notice>,
        dt: f32,
        part: f32,
        size: (u32, u32),
    ) -> Vec<Out> {
        self.shared.clock += dt as f64;
        self.part = part;
        self.size = (size.0.max(1), size.1.max(1));
        if state.now < self.seen {
            self.reset(state);
        }
        self.arrange();
        self.take_input(state, dt);
        if state.now != self.seen {
            self.seen = state.now;
            self.shared.count(state);
            self.look(state);
        }
        self.news(state, news);
        for i in 0..self.places.len() {
            self.places[i].tick(around!(self, state));
            self.settle(state, i);
        }
        let mut out = std::mem::take(&mut self.out);
        for (i, place) in self.places.iter_mut().enumerate() {
            out.append(&mut place.out);
            if let Some((x, y)) = place.warp.take() {
                self.input.player_mut(i).pointer.place(x, y);
                self.input.devices.warped(x, y);
                out.push(Out::Pointer { x, y });
            }
        }
        if self.muted {
            out.retain(|o| !matches!(o, Out::Sound { .. }));
        }
        out
    }

    /// Something of the client lies over this part of the window (x, y, width and height) in a seat's
    /// view: what they do there is for the client ([`Out::Covered`]). `None`: no longer.
    pub fn lay_over(&mut self, seat: usize, at: Option<[f32; 4]>) {
        if self.covers.len() <= seat {
            self.covers.resize_with(seat + 1, Cover::default);
        }
        self.covers[seat].lay(at.map(|[x, y, w, h]| Rect::new(x, y, w, h)));
    }

    /// Something of the client goes before what the devices of each seat do here, such as the bar
    /// of a replay: [`Out::Before`]. (Not while somebody writes.)
    pub fn set_before(&mut self, all: Vec<&'static [Context]>) {
        self.before = all;
    }

    fn contexts(&self, place: &Place) -> Vec<Context> {
        let own = place.contexts(&self.shared);
        match self.before.get(place.number).filter(|_| !own.contains(&Context::Text)) {
            Some(before) => before.iter().copied().chain(own).collect(),
            None => own,
        }
    }

    fn take_input(&mut self, state: &State, dt: f32) {
        let view = |place: &Place| {
            let area = place.area;
            input::View {
                rect: Rect::new(area.x as f32, area.y as f32, area.w as f32, area.h as f32),
                contexts: self.contexts(place),
                targets: Vec::new(),
            }
        };
        let views: Vec<input::View> = self.places.iter().map(view).collect();
        for (i, place) in self.places.iter().enumerate() {
            let ring = place.may_ring(around!(self, state));
            let touch = &mut self.input.player_mut(i).touch;
            (touch.ring, touch.turns) = (ring, self.shared.solid(place.me.viewer).is_some());
        }
        for (i, out) in self.input.update(self.shared.clock, &views) {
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
                let (done, goes_on) = c.takes(&out, |a| self.shared.keys.click(a).map(|c| c.0));
                self.out.extend(done.map(|done| Out::Covered { seat: i, done }));
                if !goes_on {
                    continue;
                }
            }
            self.input_of(state, i, out);
            self.settle(state, i);
        }
        let only = self.places.len() == 1;
        for i in 0..self.places.len() {
            let (scroll, zoom, turn) = (self.input.scroll(i), self.input.zoom(i), self.input.turn(i));
            let (finger, stick) = (self.input.player(i).touch.ringing(), self.input.wheel(i));
            let a = around!(self, state);
            let place = &mut self.places[i];
            place.turn_ring(a, finger, stick);
            place.glide(a, scroll, zoom, turn, dt, only);
            place.draw_on(a);
            place.settle_focus(a);
            place.end_frame(a);
            self.settle(state, i);
        }
    }

    fn input_of(&mut self, state: &State, i: usize, out: input::Out) {
        let touch = self.input.is_touch(i);
        let a = around!(self, state);
        let place = &mut self.places[i];
        (place.touch, place.ui.touch) = (touch, touch);
        // (whoever has a controller in the hand needs letters it can press)
        place.ui.system_keyboard = place.system_keyboard && (touch || !matches!(place.hints, Hints::Pad(_)));
        match out {
            input::Out::Act(act) => place.act(a, act),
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
                        if !self.shared.mode.network && !self.shared.mode.paused {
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
            let options = &self.shared.options;
            let bindings = self.shared.keys.bindings(options.pad, options.more_keys, alone);
            self.input.player_mut(i).bindings = bindings;
        }
    }

    /// Does what the interface of a seat asked for.
    fn settle(&mut self, state: &State, i: usize) {
        // Some actions lead to others.
        for _ in 0..20 {
            let todo = std::mem::take(&mut self.places[i].todo);
            if todo.is_empty() {
                break;
            }
            for action in todo {
                self.act(state, i, action);
            }
        }
    }

    /// The building that a seat has chosen, by the name of its kind in the rules, and where the panel
    /// tells of it in the window (x, y, width and height).
    pub fn house(&self, state: &State, seat: usize) -> Option<(String, [f32; 4])> {
        let place = self.places.get(seat)?;
        let house = state.buildings.get(place.me.selection.building()?)?;
        Some((house.kind.name().to_owned(), place.page_of_house()))
    }

    /// So many pixels at the left of a seat's view belong to its panel.
    pub fn panel_end(&self, seat: usize) -> u32 {
        self.places.get(seat).map_or(0, |p| p.ui.panel_width())
    }

    /// What the screen of a seat shows, in words.
    fn asked(&self, state: &State, i: usize) -> Asked {
        let place = &self.places[i];
        let game = place.me.answers(&self.shared, state);
        let area = [place.area.x, place.area.y, place.area.w, place.area.h];
        let (open, seen) = told::told(&place.ui, &game);
        let player = place.me.player(state);
        let mut asked = Asked { player: player.map(|p| p + 1), area, open, ..Asked::default() };
        for t in seen {
            asked.see([t.at.x, t.at.y, t.at.w, t.at.h].map(|v| v as f32), place.ui.scale() as f32, &t.name, "");
        }
        let house = place.me.selection.building().and_then(|id| state.buildings.get(id));
        asked.house = house.map(|b| b.kind.name().to_owned());
        let goal = game.goal();
        asked.goal = (!goal.is_empty()).then(|| (String::new(), goal.join("\n"))).into_iter().collect();
        asked.own_goal = !asked.goal.is_empty();
        asked.point(place.pointer);
        asked
    }

    fn act(&mut self, state: &State, i: usize, action: Action) {
        if action.is_command() {
            return self.order(state, i, action);
        }
        if let Action::Select { from, to, how } = action {
            self.aim(state, i);
            let of = |spot| match spot {
                Spot::View { x, y } => Some([x as f32 + 0.5, y as f32 + 0.5]),
                Spot::Map(_) => None,
            };
            if let (Some(from), Some(to)) = (of(from), of(to)) {
                let from = if from == to { from } else { self.places[i].first_corner(&self.shared) };
                self.places[i].select(around!(self, state), from, to, how);
            }
            return;
        }
        let a = around!(self, state);
        let place = &mut self.places[i];
        let me = place.me.player(state);
        match action {
            Action::SelectKind { kind, reach } => {
                let people = state.players.get(me.unwrap_or(0) as usize).map_or(People::Roman, |p| p.people);
                if let Some(kind) = names::own_settler(kind, people) {
                    place.choose_kind(a, kind, reach);
                }
            }
            Action::Deselect => place.me.selection.clear(),
            Action::SelectWounded => place.me.selection.choose_wounded(state),
            Action::SetGroup(n) => place.me.selection.set_group(n),
            Action::SelectGroup { number, center } => place.choose_group(a, number, center),
            Action::NextBuilding(id) => place.next_building(state, orders::building_id(id), false),
            Action::Scroll { dx, dy } => place.scroll(&self.shared, [dx as f32, dy as f32]),
            Action::GoTo(spot) => {
                // Holding the button on the small map is one jump, not many.
                let held = place.ui.page() != Some(Page::Message);
                match place.point(&self.shared, spot) {
                    Some(p) if held => place.me.eye.look_at(p),
                    Some(p) => place.me.eye.jump(p),
                    None => {}
                }
            }
            Action::GoBack => place.me.eye.back(),
            Action::Find(what) => place.find(a, what),
            Action::Say { text, to } => {
                let text = text.trim().to_string();
                if !text.is_empty() && self.shared.mode.chat {
                    self.out.push(Out::Say { seat: i, text, to });
                }
            }
            Action::SetHearers(to) => place.me.own.hears = to,
            Action::SetHears { player, on } => {
                if on {
                    place.me.own.marked.insert(player);
                } else {
                    place.me.own.marked.remove(player);
                }
                place.me.own.hears = Hearers::Marked;
            }
            Action::ReadMessage(id) => {
                if let Some(desk) = me.and_then(|p| self.shared.desks.get_mut(p as usize)) {
                    desk.letters.read(id);
                }
            }
            Action::Answer { question, choice } => self.out.extend(me.map(|player| Out::Answer { player, question, choice })),
            Action::SetEdgeScroll(on) => place.me.own.edge_scroll = on,
            Action::Count { what, shown } => {
                if let Some(chosen) = &mut self.shared.client.counters {
                    chosen.retain(|c| *c != what);
                    chosen.extend(shown.then_some(what));
                    self.out.push(Out::Counters(chosen.clone()));
                }
            }
            Action::CountAll(all) => {
                if let Some(chosen) = &mut self.shared.client.counters {
                    chosen.clone_from(&all);
                    self.out.push(Out::Counters(all));
                }
            }
            Action::KeepCounters => {
                self.out.extend(self.shared.client.counters.clone().map(Out::KeepCounters));
            }
            Action::Save(name) => self.out.push(Out::Save(name)),
            Action::Load(name) => self.out.push(Out::Load(name)),
            Action::Quit => self.out.push(Out::Leave),
            Action::Saves { load } => self.out.push(Out::Saves { load }),
            Action::AskToLeave => self.out.push(Out::AskToLeave),
            Action::SwitchLook => self.out.push(Out::SwitchLook),
            Action::Standing => self.out.push(Out::Standing),
            Action::AllSettings => self.out.push(Out::Settings),
            Action::TryThings => self.out.push(Out::TryThings),
            Action::Report => {
                let area = [place.area.x, place.area.y, place.area.w, place.area.h];
                self.out.push(Out::Report { player: me, area });
            }
            Action::Chains(house) => {
                let house = house.and_then(|id| state.buildings.get(orders::building_id(id)));
                let area = [place.area.x, place.area.y, place.area.w, place.area.h];
                let beside = place.page_of_house();
                self.out.push(Out::Chains { seat: i, player: me.unwrap_or(0), house: house.map(|b| b.kind.name().to_owned()), area, beside });
            }
            Action::Help => {
                let asked = self.asked(state, i);
                self.out.push(Out::Help(asked.into()));
            }
            Action::KeepWatching => self.out.push(Out::KeepWatching),
            Action::TogglePause => self.out.push(Out::Pause(!self.shared.mode.paused)),
            Action::Play(click) => {
                let notice = match click {
                    Click::Button => wusel_sound::Notice::Click,
                    Click::Message => wusel_sound::Notice::Message,
                };
                self.out.push(Out::Sound { seat: i, notice });
                if click == Click::Button && self.shared.options.rumble {
                    self.input.rumble(i, feel::TICK);
                }
            }
            Action::Set(setting, value) => {
                let value = value.min(100) as u8;
                let client = &mut self.shared.client;
                match setting {
                    Setting::Effects => client.effects = value,
                    Setting::Music => client.music = value,
                    Setting::Messages => return place.me.own.messages = value.min(9),
                    Setting::ScrollSpeed => return place.me.own.scroll_speed = value,
                    _ => return,
                }
                self.out.push(Out::Volumes { effects: client.effects, music: client.music });
            }
            _ => {}
        }
    }

    /// Something for the rules.
    fn order(&mut self, state: &State, i: usize, action: Action) {
        use Action::*;
        if action == SkipMinute {
            return self.out.push(Out::SkipMinute);
        }
        let Some(player) = self.places[i].me.player(state) else { return };
        let language = self.shared.options.language;
        let at = match &action {
            Build { at, .. } | SetWorkArea { at, .. } | Miracle { at, .. } | PlaceDock { at, .. } => Some(*at),
            SetTradePlace { at, .. } => Some(*at),
            Go { at, .. } => Some(*at),
            _ => None,
        };
        let pointed = match at {
            Some(spot) => match self.places[i].point(&self.shared, spot) {
                Some((x, y)) => Some(Pos::new(x as i32, y as i32)),
                None => return self.refuse(i, words::refused(CommandError::BadPlace, language)),
            },
            None => None,
        };
        let pointed = match (&action, at) {
            (Go { .. }, Some(Spot::View { x, y })) => {
                self.aim(state, i);
                self.target(state, i, [x as f32 + 0.5, y as f32 + 0.5]).or(pointed)
            }
            // What is known to be impossible need not travel to the others.
            (Build { house, .. }, _) => {
                let people = state.players[player as usize].people;
                let site = names::own_house(*house, people).zip(pointed).and_then(|(kind, p)| {
                    let p = names::point(p);
                    self.places[i].sites.nearest(state, player, kind, (p.x, p.y))
                });
                if site.is_none() {
                    return self.refuse(i, Word::NoRoomHere.get(language));
                }
                self.places[i].placed = Some(*house);
                site
            }
            (PlaceDock { building, .. }, _) => {
                let building = orders::building_id(*building);
                let fits = pointed.is_some_and(|p| state.read().is_some_and(|r| r.dock_site(building, p).is_some()));
                if !fits {
                    return self.refuse(i, words::refused(CommandError::BadPlace, language));
                }
                pointed
            }
            _ => pointed,
        };
        let me = &self.places[i].me;
        let (x, y) = me.eye.middle();
        let middle = Pos::new(x as i32, y as i32);
        let desk = orders::Desk { state, player, selection: &me.selection, home: me.home, middle };
        let commands = desk.commands(&action, pointed);
        if commands.is_empty() {
            let word = match action {
                Miracle { .. } => Word::NoPriest,
                CancelPromotion => Word::NotInRules,
                _ => return,
            };
            return self.refuse(i, word.get(language));
        }
        self.out.extend(commands.into_iter().map(|command| Out::Order { player, command }));
        if let (Go { .. }, Some(p)) = (&action, pointed) {
            let p = names::point(p);
            let clock = self.shared.clock;
            let sent = &mut self.places[i].sent;
            if !matches!(action, Go { how: How::Then, .. }) {
                sent.clear();
            }
            sent.push(((p.x, p.y), clock));
        }
        if self.shared.options.rumble {
            self.input.rumble(i, feel::DONE);
        }
    }

    /// Where a click on a building or a ship sends units: to the door of an
    /// enemy's tower, on board of an own ferry.
    fn target(&self, state: &State, i: usize, at: [f32; 2]) -> Option<Pos> {
        let place = &self.places[i];
        let player = place.me.player(state)?;
        if let Some(b) = place.house_at(&self.shared, at).and_then(|id| state.buildings.get(orders::building_id(id as u64))) {
            return (b.kind.is_military() && b.is_finished() && b.player != player).then(|| b.door());
        }
        if self.shared.among.is_some()
            && let Some(door) = place.guest_tower(&self.shared, state, player, at)
        {
            return Some(door);
        }
        match place.thing_at(&self.shared, at, |t| matches!(t, Thing::Ship(_)))? {
            Thing::Ship(id) => {
                let ship = state.movables.get(MovableId(id)).filter(|m| m.player == player)?;
                Some(ship.pos)
            }
            _ => None,
        }
    }

    /// Takes in what has changed on the land.
    fn look(&mut self, state: &State) {
        let shared = &mut self.shared;
        let view = |p: &Place| {
            let eyes = &shared.viewers[p.me.viewer].eyes;
            let close = match p.view(shared) {
                Some(view) => Scope::new(&view, &eyes.scene).frame.close,
                None => Frame::new(&p.me.eye.camera(), p.area.size(), eyes.highest(), shared.terrain.rows).close,
            };
            (p.me.viewer, close)
        };
        let views: Vec<(usize, Visible)> = self.places.iter().map(view).collect();
        shared.terrain.look(state, views.iter().map(|v| v.1));
        let count = shared.viewers.len() as u32;
        for (n, viewer) in shared.viewers.iter_mut().enumerate() {
            let own: Vec<Visible> = views.iter().filter(|v| v.0 == n).map(|v| v.1).collect();
            if !own.is_empty() {
                viewer.eyes.look(state, &shared.terrain, &own, (n as u32, count));
            }
        }
    }

    fn news<'n>(&mut self, state: &State, news: impl IntoIterator<Item = &'n Notice>) {
        let mut names: Vec<String> = Vec::new();
        let language = self.shared.options.language;
        // Several seats can play the same player.
        let mut players: Vec<u8> = self.places.iter().filter_map(|p| p.me.player(state)).collect();
        players.sort();
        players.dedup();
        for notice in news {
            if names.is_empty() {
                names = self.shared.who.iter().map(|w| w.name.clone()).collect();
            }
            if let Some((at, event)) = sounds::event(notice) {
                let hears = |p: &Place| p.sees(&self.shared, at);
                if let Some(place) = self.places.iter().find(|p| hears(p)) {
                    let (x, y) = at.xy();
                    let at = place.land(&self.shared).heights().place(x, y);
                    self.happened += 1;
                    self.events.push((self.happened, at, event));
                }
            }
            if let Notice::TeamWon { team } = notice {
                let winners = state.players.iter().zip(&names).filter(|(p, _)| p.takes_part() && p.team == *team);
                let winners: Vec<&str> = winners.map(|(_, n)| n.as_str()).collect();
                let text = format!("{} {}", Word::TeamWon.get(language), winners.join(", "));
                self.message(&text);
            }
            for &player in &players {
                let letters = &mut self.shared.desks[player as usize].letters;
                if letters.take(state, player, &names, notice) {
                    self.tell(player);
                }
            }
        }
        for player in players {
            self.shared.desks[player as usize].letters.watch(state, player);
        }
        // Nobody listens: do not keep everything.
        let many = self.events.len().saturating_sub(64);
        self.events.drain(..many);
    }

    /// An attack is told with a sound of its own.
    fn tell(&mut self, player: u8) {
        let last = self.shared.desks[player as usize].letters.list().last();
        let fight = |n: &News| matches!(n, News::Attacked | News::BuildingAttacked);
        if !last.is_some_and(|l| fight(&l.news)) {
            return;
        }
        for i in 0..self.places.len() {
            if self.places[i].me.seat.player == Some(player) {
                self.out.push(Out::Sound { seat: i, notice: wusel_sound::Notice::Attacked });
                if self.shared.options.rumble {
                    self.input.rumble(i, feel::REFUSED);
                }
            }
        }
    }

    /// What is to be heard on the map now, for `Speaker::update`. `world`: the
    /// number the client gave this match with `Speaker::world`. Ask once with
    /// every picture, after [`Self::render`]: what happens only once is told
    /// only once.
    pub fn heard(&mut self, world: u32) -> Listening {
        let events = std::mem::take(&mut self.events);
        if self.muted {
            return Listening::default();
        }
        let mut heard = sounds::together(self.places.iter().map(|p| &p.listened), events.into_iter());
        heard.iter_mut().for_each(|h| h.world = world);
        let wide = self.size.0 as f32;
        let view = |p: &Place| {
            let [left, top, right, bottom] = p.me.eye.area();
            ear::View {
                world,
                centre: [(left + right) / 2.0, (top + bottom) / 2.0],
                size: [right - left, bottom - top],
                volume: 1.0,
                screen: [p.area.x as f32 / wide, (p.area.x + p.area.w) as f32 / wide],
                nature: p.listened.nature,
            }
        };
        Listening { views: self.places.iter().map(view).collect(), heard }
    }

    // --- Drawing ---

    /// Draws everything. `target` is the whole window of the size given to
    /// [`Self::frame`]; it is cleared first.
    pub fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), state: &State) {
        self.render_with(gpu, target, size, state, &[]);
    }

    fn render_with(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), state: &State, others: &[&dyn Other]) {
        if size != self.size {
            self.size = (size.0.max(1), size.1.max(1));
            self.arrange();
        }
        self.take_looks(false);
        self.solid_goes_on(gpu, state, false);
        let all = self.worlds(gpu, target, state, others);
        if !self.shared.bare && !all {
            self.interfaces(gpu, state);
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            self.renderer.draw(&mut pass(&mut encoder, target, wgpu::LoadOp::Load));
            gpu.queue.submit([encoder.finish()]);
        }
        self.go_on_rehearsing(gpu, state);
    }

    /// Prepares the interfaces of all seats.
    fn interfaces(&mut self, gpu: &Gpu, state: &State) {
        self.renderer.begin();
        for i in 0..self.places.len() {
            self.interface(gpu, state, i);
        }
        self.renderer.prepare(&gpu.device, &gpu.queue, self.size.0, self.size.1);
    }

    /// The worlds of all seats' views. A view on the graphics card can hold one
    /// picture until it is sent, so people who play the same player wait for
    /// the next round; all others share one.
    ///
    /// Returns whether the interfaces are painted, too: on phones and tablets each pass over the
    /// whole screen takes milliseconds, so the last one of the worlds goes on with them.
    fn worlds(&mut self, gpu: &Gpu, target: &wgpu::TextureView, state: &State, others: &[&dyn Other]) -> bool {
        let mut waiting: Vec<usize> = (0..self.places.len()).collect();
        // (what is around the own part belongs to others)
        let mut load = if self.area.is_some() { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) };
        let first = load;
        // (that is for enlarged pictures, and there are none in 3D)
        let solids = self.places.iter().filter(|p| self.shared.solid(p.me.viewer).is_some()).count();
        let land = self.sharpen.land(gpu, target, if solids == 0 { self.shared.options.sharpen } else { 0 });
        while !waiting.is_empty() {
            let mut busy = vec![false; self.shared.viewers.len()];
            let (round, later): (Vec<_>, Vec<_>) =
                waiting.into_iter().partition(|&i| !std::mem::replace(&mut busy[self.places[i].me.viewer], true));
            let goes_on = later.is_empty() && !self.shared.bare && !self.sharpen.is_on();
            // (then the size of the land in 3D goes by all that is drawn, the interface as well)
            let alone = round.first().filter(|_| goes_on && round.len() == 1).map(|&i| self.places[i].me.viewer);
            for &i in &round {
                if let Some(solid) = &mut self.shared.viewers[self.places[i].me.viewer].solid {
                    solid.played.show.whole = alone.is_some();
                    // (they share the time)
                    solid.played.show.renderer.pace.aim(solid::GOAL / solids.max(1) as f32);
                }
                self.world(state, i);
            }
            if goes_on {
                self.interfaces(gpu, state);
            }
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            {
                let watch = alone.and_then(|v| self.shared.solid(v)?.show.renderer.last());
                let mut pass = watched(&mut encoder, &land, load, watch);
                for &i in round.iter().filter(|_| !self.shared.blind) {
                    let place = &self.places[i];
                    let (view, solid) = (&self.shared.viewers[place.me.viewer].view, self.shared.solid(place.me.viewer));
                    paint(&mut pass, view, solid, place.area, self.size, others.get(i).copied());
                }
                if goes_on {
                    whole(&mut pass, &land);
                    self.renderer.draw(&mut pass);
                }
            }
            if let Some(solid) = alone.and_then(|v| self.shared.viewers[v].solid.as_mut()) {
                solid.played.show.renderer.done(&mut encoder);
            }
            let orders = encoder.finish();
            for &i in &round {
                if let Some(solid) = &mut self.shared.viewers[self.places[i].me.viewer].solid {
                    solid.played.show.handed();
                }
            }
            gpu.queue.submit([orders]);
            if goes_on {
                return true;
            }
            load = wgpu::LoadOp::Load;
            waiting = later;
        }
        let parts = self.places.iter().map(|p| [p.area.x, p.area.y, p.area.w, p.area.h]);
        let zoom = self.places.iter().map(|p| p.me.eye.zoom).fold(1.0, f32::max);
        self.sharpen.put(gpu, target, first, parts, zoom);
        false
    }

    /// Makes sure that the view of a seat holds the seat's own picture.
    fn aim(&mut self, state: &State, i: usize) {
        if self.shared.viewers[self.places[i].me.viewer].shows != Some(i) {
            self.world(state, i);
        }
    }

    /// Prepares the world of a seat's view.
    fn world(&mut self, state: &State, i: usize) {
        if let Some(view) = self.places[i].view(&self.shared) {
            return self.solid_world(state, i, &view);
        }
        let now = Now::new(state, self.part);
        let place = &self.places[i];
        let (camera, size, n) = (place.me.eye.camera(), place.area.size(), place.me.viewer);
        let frame = Frame::new(&camera, size, self.shared.viewers[n].eyes.highest(), self.shared.terrain.rows);
        let marks = self.marks(state, i, &frame.near);
        let place = &mut self.places[i];
        let viewer = &mut self.shared.viewers[n];
        viewer.eyes.show(state, &self.shared.crowd, now, &frame, &place.me.selection);
        place.listened.listen(&self.shared, &self.shared.viewers[n].eyes.scene, &frame.close, state.now);
        let viewer = &mut self.shared.viewers[n];
        let scene = &mut viewer.eyes.scene;
        // The signs of building sites are the scene's own.
        let own = (std::mem::take(&mut scene.marks.site_posts), std::mem::take(&mut scene.marks.site_signs));
        scene.marks = Marks { site_posts: own.0, site_signs: own.1, ..marks };
        if !self.shared.blind {
            viewer.view.soft = self.shared.options.smooth;
            viewer.view.prepare(&self.gpu.device, &self.gpu.queue, scene, camera, size);
        }
        viewer.shows = Some(i);
    }

    /// The same in 3D.
    fn solid_world(&mut self, state: &State, i: usize, view: &wusel_gpu3d::View) {
        let now = Now::new(state, self.part);
        let place = &self.places[i];
        let (camera, size, n) = (place.me.eye.camera(), place.area.size(), place.me.viewer);
        let eyes = &self.shared.viewers[n].eyes;
        // (one hears what is around the place one looks at, as in the flat picture)
        let close = Frame::new(&camera, size, eyes.highest(), self.shared.terrain.rows).close;
        let scope = Scope::new(view, &eyes.scene);
        let mut marks = self.marks(state, i, &scope.marks);
        let Shared { viewers, crowd, .. } = &mut self.shared;
        let viewer = &mut viewers[n];
        let Some(scenery) = &mut viewer.solid else { return };
        scenery.show(&self.gpu, size, &scope, &mut viewer.eyes, (state, &*crowd, now), &self.places[i].me.selection, &marks);
        // (the scene keeps its own: it is not always looked through again)
        let own = &viewer.eyes.scene.marks;
        (marks.site_posts, marks.site_signs) = (own.site_posts.clone(), own.site_signs.clone());
        self.places[i].listened.listen(&self.shared, &self.shared.viewers[n].eyes.scene, &close, state.now);
        let pins = self.places[i].seen(&self.shared).pins(&self.shared.viewers[n].eyes.scene, &marks);
        let soft = self.shared.options.smooth;
        let viewer = &mut self.shared.viewers[n];
        viewer.view.soft = soft;
        viewer.view.prepare_marks(&self.gpu.device, &self.gpu.queue, &viewer.eyes.scene, camera, size, pins, marks.selection);
        viewer.shows = Some(i);
    }

    fn marks(&mut self, state: &State, i: usize, visible: &Visible) -> Marks {
        let clock = self.shared.clock;
        let (preview, houses) = (self.shared.options.placement_preview, self.shared.options.sites != Sites::Dots);
        let ranges = self.shared.options.ranges != Rings::None;
        self.places[i].planned = None;
        self.places[i].dots.clear();
        let place = &self.places[i];
        let age = |since: f64| ((clock - since) / SENT).clamp(0.0, 1.0) as f32;
        let mut marks = Marks {
            move_targets: place.sent.iter().map(|&((x, y), since)| (x, y, age(since))).collect(),
            ..Marks::default()
        };
        let Some(player) = place.me.player(state) else { return marks };
        let pointed = place.pointed(&self.shared);
        let radius = |people, kind| state.numbers().house_of(people, kind).radius as f32;
        if place.areas {
            // (of the kind that is selected, if there is one)
            let only = place.me.selection.building().and_then(|id| state.buildings.get(id)).map(|b| b.kind);
            let shown = state.buildings.iter().filter(|b| b.player == player && !b.kind.is_military() && only.is_none_or(|k| k == b.kind));
            let areas = shown.map(|b| (names::point(b.work_center), radius(b.people, b.kind)));
            marks.work_areas = areas.filter(|a| a.1 > 0.0).map(|(p, r)| (p.x, p.y, r)).collect();
        }
        match place.ui.mode() {
            Some(Aim::Build(house)) => {
                let people = state.players[player as usize].people;
                let Some(kind) = names::own_house(house, people) else { return marks };
                let radius = radius(people, kind);
                let mut dots = Vec::new();
                let sites = &mut self.places[i].sites;
                marks.construction = sites.update(state, player, kind, visible);
                let people = names::whose(kind, people);
                let house = |(x, y), fits| Placement { x, y, kind: names::building(kind), people, player, fits };
                if houses {
                    marks.suggested = sites.houses(&marks.construction).iter().map(|&at| house(at, true)).collect();
                }
                if self.shared.options.sites == Sites::Houses {
                    marks.construction.clear();
                }
                if self.shared.options.site_colors.is_some() {
                    dots = std::mem::take(&mut marks.construction);
                }
                if let Some(at) = pointed.filter(|_| preview || houses || ranges) {
                    let site = sites.nearest(state, player, kind, at);
                    let (x, y) = site.map(names::point).map_or(at, |p| (p.x, p.y));
                    marks.placement = Some(house((x, y), site.is_some())).filter(|p| preview || houses && p.fits);
                    // those around it would hide it
                    let around = |p: &Placement| crate::marks::distance((p.x, p.y), (x, y)) < crate::marks::APART;
                    marks.suggested.retain(|p| site.is_none() || !around(p));
                    if preview && site.is_some() && radius > 0.0 && !kind.is_military() {
                        marks.work_area = Some((x, y, radius));
                    }
                    self.places[i].planned = site.filter(|_| ranges && kind.is_military()).map(|p| (p, kind));
                }
                self.places[i].dots = dots;
            }
            Some(Aim::WorkArea(id)) => {
                let building = state.buildings.get(orders::building_id(id));
                marks.work_area = building.map(|b| {
                    let own = names::point(b.work_center);
                    let (x, y) = pointed.unwrap_or((own.x, own.y));
                    (x, y, radius(b.people, b.kind))
                });
            }
            _ => {}
        }
        marks
    }

    fn interface(&mut self, gpu: &Gpu, state: &State, i: usize) {
        let a = around!(self, state);
        let place = &mut self.places[i];
        let hidden = a.shared.options.hide_dragging && place.drags_map().is_some();
        place.ui.show_pointer = !place.touch && !place.waiting && !hidden;
        place.ui.below = overlay::free_from(place, self.below);
        let known = std::mem::take(&mut self.places[i].signs);
        self.places[i].signs = signs::look(&self.places[i], a, known);
        let place = &self.places[i];
        let mut below = Painter::new(&a.shared.look, Size::Small);
        rings::dots(place, a, &mut below);
        rings::draw(place, a, &mut below);
        signs::draw(place, a, &mut below);
        overlay::numbers(place, a, &mut below);
        overlay::routes(place, a, &mut below);
        let mut draws = below.out;
        draws.extend(place.ui.paint(&place.me.answers(a.shared, state)));
        let mut above = Painter::new(&a.shared.look, Size::Small);
        overlay::hints(place, a, &self.input, &mut above);
        overlay::ring(place, a, &mut above);
        overlay::texts(place, a, self.banner.as_deref(), self.sign.as_ref(), &mut above);
        if self.places.len() > 1 {
            overlay::frame(place, &mut above);
        }
        draws.extend(above.out);
        let (origin, scale) = ((place.area.x, place.area.y), place.ui.scale());
        self.renderer.add(&gpu.device, &gpu.queue, &draws, origin, scale);
        self.renderer.add(&gpu.device, &gpu.queue, &place.ui.paint_pointer(), origin, 1);
    }

    /// The table paints the pointers itself; the system's own is hidden.
    pub fn hides_pointer(&self) -> bool {
        true
    }

    /// Where the pointers of the people are in the window and what they say, for somebody who paints them
    /// (`pointer_size` of the interface is 0 then).
    pub fn pointers(&self, state: &State) -> Vec<(Sign, (f32, f32))> {
        let a = around!(self, state);
        self.places.iter().filter(|p| p.ui.has_pointer()).map(|p| (p.sign(a), p.drags_map().unwrap_or(p.pointer))).collect()
    }

    /// Where the hand with the window's mouse began to drag the map, if it does: the pointer
    /// has to stay there.
    pub fn holds_pointer(&self) -> Option<(f32, f32)> {
        self.places.iter().enumerate().find_map(|(i, p)| p.drags_map().filter(|_| self.input.has_mouse(i)))
    }

    /// Sprites in the last pictures of all views, and pictures on the graphics
    /// card.
    pub fn statistics(&self) -> (usize, usize) {
        let all = self.shared.viewers.iter().map(|v| v.view.statistics());
        all.fold((0, 0), |sum, one| (sum.0 + one.sprites, sum.1 + one.pictures))
    }

    // --- For tools and tests ---

    /// A seat, to look at or to open pages in.
    pub fn place(&self, seat: usize) -> &Place {
        &self.places[seat]
    }

    pub fn place_mut(&mut self, seat: usize) -> &mut Place {
        &mut self.places[seat]
    }

    pub fn shared(&self) -> &Shared {
        &self.shared
    }

    /// Does something a page could have asked for.
    pub fn ask(&mut self, state: &State, seat: usize, action: Action) {
        self.places[seat].todo.push(action);
        self.settle(state, seat);
    }

    /// The small map of a seat over the land, or its next size.
    pub fn enlarge_map(&mut self, state: &State, seat: usize) {
        let place = &mut self.places[seat];
        place.ui.enlarge_map(&place.me.answers(&self.shared, state));
    }

    /// Begins to place a building. `false`: the seat's player cannot.
    pub fn begin_building(&mut self, state: &State, seat: usize, kind: BuildingKind) -> bool {
        let done = self.places[seat].choose_house(around!(self, state), names::house(kind));
        self.settle(state, seat);
        done
    }

    /// Where a point of the map is in the window.
    pub fn screen(&self, seat: usize, p: Pos) -> (f32, f32) {
        let place = &self.places[seat];
        // (beside the view if it cannot be seen in 3D)
        let [x, y] = place.screen(&self.shared, p).unwrap_or([-1.0; 2]);
        (place.area.x as f32 + x, place.area.y as f32 + y)
    }
}

/// Begins the line of a player's memory that is not a message.
const TALLY: &str = "made ";

/// The next building of the same kind, in the order they were built.
/// After a part of the target: all of it again.
fn whole(pass: &mut wgpu::RenderPass, target: &wgpu::TextureView) {
    let (w, h) = (target.texture().width(), target.texture().height());
    pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
    pass.set_scissor_rect(0, 0, w, h);
}

fn pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    watched(encoder, target, load, None)
}

/// The same for a pass whose time is taken.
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

/// Draws what a view has prepared into a part of the target. `solid`: that is only the marks, and the land comes
/// from there.
fn paint(
    pass: &mut wgpu::RenderPass,
    view: &View,
    solid: Option<&solid::Show>,
    area: layout::Area,
    whole: (u32, u32),
    other: Option<&dyn Other>,
) {
    let layout::Area { x, y, w, h } = area;
    // A window can be partly outside while the screen changes its size.
    let (right, bottom) = ((x + w).min(whole.0), (y + h).min(whole.1));
    if x >= right || y >= bottom || w == 0 || h == 0 {
        return;
    }
    pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
    pass.set_scissor_rect(x, y, right - x, bottom - y);
    match (solid, other) {
        (Some(solid), _) => {
            solid.show.paint(pass);
            view.draw_top(pass);
        }
        (None, Some(other)) => view.draw_among(pass, other),
        (None, None) => view.draw(pass),
    }
}

/// The next speed, for keys of the client that do the same.
pub fn next_speed(now: f32, faster: bool) -> f32 {
    speed(now, faster)
}

/// Milliseconds of a tick of the match.
pub const FRAME_MS: u32 = TICK;
