// SPDX-License-Identifier: GPL-3.0-or-later

//! The table: everybody at this screen, playing one match.

mod signals;

use crate::aid::{self, Military};
use crate::answers::ClientInfo;
use crate::doing::{Act, Now};
use crate::eyes::{self, Among};
use crate::keys::Keys;
use crate::layout;
use crate::lesson;
use crate::letters::{self, Words};
use crate::mission;
use crate::names;
use crate::options::{Language, Options};
use crate::orders;
use crate::out::{Heard, Out};
use crate::overlay;
use crate::seat::{Around, Place, Seat, World, speed};
use crate::shared::{Mode, Setup, Shared, Who};
use crate::solid::{self, Find, Seen, Solid};
use crate::sounds;
use crate::terrain::Terrain;
use crate::words::{self, Word};
use anyhow::Context as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use wusel_drawings::pointers::Sign;
use wusel_formats_s2::Image;
use wusel_formats_s2::content::sound;
use wusel_formats_s2::lbm::Lbm;
use wusel_gpu::fine::Maker;
use wusel_gpu::Gpu;
use wusel_input::cover::Cover;
use wusel_input::device::{KEYBOARD, MOUSE};
use wusel_input::devices::Devices;
use wusel_input::entry::Field;
use wusel_input::feel::{self, Rect};
use wusel_input::hints::Hints;
use wusel_input::input::{self, Input};
use wusel_input::lookup::Asked;
use wusel_input::mapper::Phase;
use wusel_input::seat::{KeyboardMouse, SeatEvent};
use wusel_looks::s1::S1Look;
use wusel_looks::wardrobe::{Fetched, Folders, Own, Wardrobe};
use wusel_s2::State;
use wusel_s2::campaign::{HUMAN, Page};
use wusel_s2::commands::{Command, Refused};
use wusel_s2::figures::Role;
use wusel_s2::data::Quality;
use wusel_s2::geometry::{Dir, Pt};
use wusel_s2::ground::Ground as _;
use wusel_s2::notes::Note;
use wusel_s2::object::Kind;
use wusel_ui_s2::art::Art;
use wusel_ui_s2::first::art::FirstArt;
use wusel_ui_s2::gpu::Pictures;
use wusel_ui_s2::look::FirstTexts;
use wusel_ui_s2::game::{self as ui, Action, Click, Game, Point, Road, Setting};
use wusel_ui_s2::gpu::Renderer;
use wusel_ui_s2::paint::Painter;
use wusel_ui_s2::told;
use wusel_view_3d::view::Played;
use wusel_view_s2::look::{Look, MarkInfo, Site};
use wusel_view_s2::s2look::S2Look;
use wusel_view_s2::scene::{Land, Mark, Player, RoadKind};
use wusel_view_s2::view;

/// The folders of the games.
#[derive(Clone, Debug)]
pub struct Files {
    pub s2: PathBuf,
    /// Other copies of Settlers II: what the texts in `s2` lack is read there.
    pub more: Vec<PathBuf>,
    /// For [`crate::options::Style::SettlersThree`], and for peoples of its among others.
    pub s3: Option<PathBuf>,
    /// For [`crate::options::Style::SettlersFour`].
    pub s4: Option<PathBuf>,
    /// For matches in the worlds of Settlers I.
    pub s1: Option<PathBuf>,
}

/// What of a match is not in its state.
#[derive(Clone, Debug)]
pub struct Beside {
    pub terrain: Terrain,
    /// All players of the match, in the state's order.
    pub who: Vec<Who>,
    /// In a match with another game: that one's land. See [`Table::set_among`].
    pub among: Option<Among>,
}

pub use wusel_gpu::among::WorldView;

/// An observation window of the last picture: whose place, its number and where it was.
type Observed = (usize, u32, [u32; 4]);

/// What the functions of a seat need. A macro because the borrow must not take
/// the whole table.
macro_rules! around {
    ($table:expr, $state:expr) => {
        Around { shared: &$table.shared, state: $state, can_warp: $table.input.can_warp }
    };
}

pub struct Table {
    pub(crate) shared: Shared,
    pub(crate) places: Vec<Place>,
    pub input: Input,
    renderer: Renderer,
    banner: Option<String>,
    /// [`Table::keep_below`].
    below: f32,
    /// How long the peace lasts, for example. `true`: a warning.
    sign: Option<(String, bool)>,
    size: (u32, u32),
    observed: Vec<Observed>,
    /// The part of the window that is theirs: [`Table::keep_to`].
    area: Option<[u32; 4]>,
    /// [`Table::set_before`].
    before: Vec<&'static [wusel_input::action::Context]>,
    /// [`Table::lay_over`], for each seat.
    covers: Vec<Cover>,
    entry: Option<Field>,
    /// Of the running game frame.
    part: f32,
    /// The game frame of the last picture.
    seen: u32,
    muted: bool,
    /// The match waits because somebody reads.
    held: bool,
    dice: u32,
    /// Seconds of the clock when the next bird sings.
    bird: f64,
    pub(crate) out: Vec<Out>,
    pub(crate) typed: crate::cheats::Typed,
    /// The folder of Settlers II, for its pictures between chapters.
    folder: PathBuf,
    /// The look of Settlers II.
    own_look: Option<Arc<S2Look>>,
    /// Those of other games, which a thread opens while the match goes on.
    coming: Option<Receiver<Fetched>>,
    /// Other pictures are being made ready.
    rehearses: bool,
    /// How often other pictures were put on.
    dressed: u32,
    /// A chapter is over: a picture and the words below it, until somebody presses something.
    closing: Option<(Arc<Image>, String)>,
    /// Gets the land in 3D ready.
    solid: solid::Builder,
}

/// What the first game brings along: how it looks, its interface and its words.
struct First {
    look: Arc<S1Look>,
    art: FirstArt,
    texts: FirstTexts,
}

impl First {
    fn open(files: &Files, language: Language) -> anyhow::Result<Self> {
        use wusel_formats_s1::{Game, Language as Tongue};
        let root = files.s1.as_ref().context("the files of Settlers I are missing")?;
        let game = Game::open(root).context("files of Settlers I")?;
        let tongue = match language {
            Language::English => Tongue::English,
            Language::German => Tongue::German,
            Language::French => Tongue::French,
        };
        let archive = Arc::new(game.archive(tongue).or_else(|_| game.archive(Tongue::English))?);
        let texts = game.texts(tongue).unwrap_or_default();
        Ok(Self {
            look: Arc::new(S1Look::new(archive.clone()).context("graphics of Settlers I")?),
            art: FirstArt::new(archive)?,
            texts: FirstTexts(texts.by_name),
        })
    }
}

/// What the windows of the second game are filled with; can be repeated in both directions.
pub fn ground_of_second(root: &Path) -> Option<Image> {
    use wusel_formats_s2::{archive::Archive, content, palette::Palette, resolve};
    let archive = Archive::open(&resolve(root, content::RESOURCE_ARCHIVE)).ok()?;
    let palette = Palette::open(&resolve(root, content::PALETTE)).ok()?;
    Some(archive.picture_named(content::resource::WINDOW_BACKGROUND)?.rgba(&palette))
}

/// What the windows of the first game are filled with; can be repeated in both directions.
pub fn ground_of_first(root: &Path) -> Option<Image> {
    use wusel_formats_s1::{Game, Language as Tongue};
    let game = Game::open(root).ok()?;
    let archive = [Tongue::English, Tongue::German, Tongue::French].into_iter().find_map(|t| game.archive(t).ok())?;
    let art = FirstArt::new(Arc::new(archive)).ok()?;
    art.image(wusel_ui_s2::first::windows::filling(), false)
}

impl Table {
    pub fn new(
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        files: &Files,
        state: &State,
        world: Beside,
        seats: Vec<Seat>,
        options: Options,
    ) -> anyhow::Result<Self> {
        let Beside { terrain, mut who, among } = world;
        let mut options = options;
        let size = state.world.size();
        anyhow::ensure!(terrain.triangles.len() == size.count(), "the terrain is that of another map");
        // Every player has a name, also one nobody told about.
        for i in who.len()..state.players.len() {
            who.push(Who { name: format!("{}", i + 1), color: [200; 3], ping: None });
        }
        let landscape = terrain.landscape;
        let nations: Vec<_> = state.players.iter().map(|p| names::nation(p.nation)).collect();
        let first = state.world.land.steep().then(|| First::open(files, options.language)).transpose()?;
        let mut colors: Vec<Player> =
            who.iter().zip(&nations).map(|(w, &nation)| Player::new(nation, w.color)).collect();
        if let Some(first) = &first {
            let own: Vec<_> = (0..4).map(|i| first.look.player_shades(i)).collect();
            for player in &mut colors {
                if let Some(shades) = own.iter().find(|s| s.contains(&player.color)) {
                    player.shades = *shades;
                }
            }
        }
        let of_first = first.iter().flat_map(|f| (0..4).map(|i| f.look.player_shades(i)));
        let mut own_shades: Vec<_> = of_first.flat_map(|s| s.map(|color| (color, s))).collect();
        let mut own_look = None;
        match S2Look::open(&files.s2, landscape).context("graphics of Settlers II") {
            Ok(s2look) => {
                s2look.national_catapults(options.national_catapults);
                if first.is_none() {
                    let own = who.iter().zip(&nations).map(|(w, &nation)| shades(&s2look, nation, w.color));
                    colors = own.collect();
                    let nation = nations.first().copied().unwrap_or(wusel_formats_s2::content::Nation::Romans);
                    own_shades = (0..8).map(|i| s2look.player(nation, i)).map(|p| (p.color, p.shades)).collect();
                }
                own_look = Some(Arc::new(s2look));
            }
            // The first game has everything its matches need.
            Err(error) if first.is_some() => log::info!("without Settlers II: {error:#}"),
            Err(error) => return Err(error),
        }
        // (Settlers II is open already)
        let folders = Folders { two: None, three: files.s3.clone(), four: files.s4.clone() };
        let second = own_look.clone().map(|l| l as Arc<dyn Look>);
        let own = match (&first, second) {
            (Some(first), second) => Own::First(first.look.clone(), second),
            (None, Some(second)) => Own::Second(second),
            (None, None) => anyhow::bail!("no graphics of Settlers II"),
        };
        let peoples = nations.iter().map(|&n| (n.into(), n)).collect();
        let mut wardrobe = Wardrobe::new(folders, landscape, peoples, own);
        wardrobe.open(&options.looks(first.is_some()));
        let asked = options.language;
        let (art, mut look): (Box<dyn Pictures>, _) = match first {
            Some(first) => {
                let mut names = wusel_ui_s2::art::texts(&files.s2, options.language);
                files.more.iter().for_each(|f| wusel_ui_s2::art::fill(&mut names, f));
                let look = first.art.look(first.texts, names, options.language);
                (Box::new(first.art), look)
            }
            None => {
                let art = Art::open(&files.s2, landscape, &nations).context("interface of Settlers II")?;
                let look_in = |language| {
                    let mut look = art.look(&files.s2, language);
                    files.more.iter().for_each(|f| wusel_ui_s2::art::fill(&mut look.texts, f));
                    look
                };
                let mut look = look_in(options.language);
                // An edition with other languages only: its own are better than none.
                for language in [Language::English, Language::German, Language::French] {
                    if look.texts.game.is_empty() {
                        options.language = language;
                        look = look_in(language);
                    }
                }
                (Box::new(art), look)
            }
        };
        // Before none at all: those of an edition in another language than all of ours.
        if look.texts.game.is_empty()
            && let Some(own) = wusel_ui_s2::art::own_texts(&files.s2, asked)
        {
            options.language = asked;
            (look.language, look.texts) = (asked, own);
        }
        let look = Arc::new(look);
        let texts = mission::texts_in(files.s2.clone(), options.language);
        let keys = Keys::new(options.keys, Default::default());
        let extras = options.quick_orders;
        let mut input = Input::new(Devices::simulated(), keys.bindings(options.pad, extras, false), false);
        input.actions = keys.actions.clone();
        let setup = Setup { who, wardrobe, colors, shades: own_shades, terrain, format, options, keys, look, texts, among };
        let shared = Shared::new(state, setup);
        let mut table = Self {
            shared,
            places: Vec::new(),
            input,
            renderer: Renderer::new(&gpu.device, format, art),
            banner: None,
            below: 0.0,
            sign: None,
            size: (640, 480),
            observed: Vec::new(),
            area: None,
            before: Vec::new(),
            covers: Vec::new(),
            entry: None,
            part: 0.0,
            seen: state.now(),
            muted: false,
            held: false,
            dice: 1,
            bird: 0.0,
            out: Vec::new(),
            typed: Default::default(),
            folder: files.s2.clone(),
            own_look,
            coming: None,
            rehearses: false,
            dressed: 0,
            closing: None,
            solid: Default::default(),
        };
        table.set_seats(gpu, state, seats)?;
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
            let bindings = self.shared.keys.bindings(options.pad, options.quick_orders, place.alone);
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
        let shown = self.places.iter().find_map(|p| self.shared.solid(p.viewer))?;
        let pace = &shown.show.renderer.pace;
        Some((pace.part(), pace.last))
    }

    /// Where something grows or lies that is missing in 3D because nobody has a model of it.
    pub fn solid_gaps(&self) -> Vec<(u16, u16)> {
        self.places.iter().filter_map(|p| self.shared.solid(p.viewer)).flat_map(|played| played.realm.gaps()).collect()
    }

    /// Waits until it can be shown in 3D, if it shall be: for pictures and tests.
    pub fn finish_solid(&mut self, gpu: &Gpu, state: &State) {
        self.solid_goes_on(gpu, state, true);
    }

    fn solid_goes_on(&mut self, gpu: &Gpu, state: &State, wait: bool) {
        let used: Vec<usize> = self.places.iter().map(|p| p.viewer).collect();
        self.solid.go_on(gpu, &mut self.shared, state, Now::new(state, self.part), &used, wait);
        let turns = matches!(self.solid(), Solid::Coming | Solid::On);
        if std::mem::replace(&mut self.shared.keys.solid, turns) != turns {
            self.bind();
        }
    }

    /// Other options while the match goes on: windows, views and what people are doing stay as
    /// they are. So does the language; the interface was made with it. The pictures of
    /// other games are opened in a thread the first time they are wanted. The others stay until
    /// those for the next picture are ready (or [`Self::finish_looks`]).
    pub fn set_options(&mut self, gpu: &Gpu, options: Options) {
        let options = Options { language: self.shared.options.language, ..options };
        let solid = self.solid() == Solid::On;
        let old = std::mem::replace(&mut self.shared.options, options);
        let new = &self.shared.options;
        if old == *new {
            return;
        }
        self.shared.keys.layout = new.keys;
        for (i, place) in self.places.iter_mut().enumerate() {
            if (old.pad, old.quick_orders, old.keys) != (new.pad, new.quick_orders, new.keys) {
                let bindings = self.shared.keys.bindings(new.pad, new.quick_orders, place.alone);
                self.input.player_mut(i).bindings = bindings;
            }
            place.ui.options = new.ui;
            place.ui.key_help = new.key_help.clone();
            place.ui.border = new.border;
            if old.free_zoom && !new.free_zoom {
                let land = &self.shared.viewers[place.viewer].eyes.scene.land;
                place.eye.settle_zoom(land, place.near);
            }
        }
        if let Some(look) = &self.own_look {
            look.national_catapults(new.national_catapults);
        }
        self.shared.viewers.iter_mut().for_each(|v| v.view.soft_fog = new.soft_fog);
        // (or the flat pictures from before would be seen until the others are there)
        self.shared.solid_stays = solid && !new.solid;
        self.fetch_looks();
        self.rehearse(gpu);
    }

    /// The other pictures are made ready behind those that are shown.
    fn rehearse(&mut self, gpu: &Gpu) {
        // (until their files are there everything stays as it is)
        self.rehearses = self.coming.is_none() && self.shared.rehearse(gpu);
        self.shared.solid_stays &= self.is_changing_looks();
    }

    /// After every picture, until they can be shown.
    fn go_on_rehearsing(&mut self, gpu: &Gpu) {
        if !self.rehearses {
            return;
        }
        let mut ready = true;
        for (i, viewer) in self.shared.viewers.iter_mut().enumerate() {
            // (nobody looks at those of people who have left)
            if self.places.iter().any(|p| p.viewer == i) {
                ready &= viewer.view.is_rehearsed();
            }
        }
        if ready {
            self.dress(gpu);
        }
    }

    fn dress(&mut self, gpu: &Gpu) {
        self.rehearses = false;
        self.shared.solid_stays = false;
        self.dressed += 1;
        if let Err(error) = self.shared.dress(gpu) {
            log::warn!("other pictures: {error:#}");
        }
    }

    /// Looks that nobody has seen in this match, in a thread.
    fn fetch_looks(&mut self) {
        // (one after the other: what is missing then is asked for again)
        let fetch = self.shared.wardrobe.fetch(&self.shared.choice()).filter(|_| self.coming.is_none());
        let Some(fetch) = fetch else { return };
        let (send, coming) = channel();
        // (nobody waits any more if the match is over)
        let open = move || _ = send.send(fetch());
        match std::thread::Builder::new().name("looks".into()).spawn(open) {
            Ok(_) => self.coming = Some(coming),
            Err(error) => log::warn!("no other graphics: {error}"),
        }
    }

    /// What a thread has opened since the last picture.
    fn take_looks(&mut self, gpu: &Gpu, wait: bool) {
        while let Some(coming) = &self.coming {
            let fetched = match coming.try_recv() {
                Err(TryRecvError::Empty) if wait => coming.recv().ok(),
                Err(TryRecvError::Empty) => return,
                other => other.ok(),
            };
            self.coming = None;
            if let Some(fetched) = fetched {
                self.shared.wardrobe.add(fetched);
                self.fetch_looks();
            }
            self.rehearse(gpu);
        }
    }

    /// The colours in which everybody is drawn on the land and on the small maps, in the order of the
    /// players, for each pair of eyes (counted from 0; `None`: somebody who only looks on). Lists and
    /// windows keep those of [`Who`].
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

    /// Finer pictures of what was seen last are on their way.
    pub fn is_loading(&self) -> bool {
        let solid = self.solid() == Solid::On;
        self.shared.viewers.iter().any(|v| v.view.is_loading() || solid && v.solid.as_ref().is_some_and(|played| !played.show.settled()))
    }

    /// The pictures of [`Self::set_options`] are not to be seen yet.
    pub fn is_changing_looks(&self) -> bool {
        self.coming.is_some() || self.rehearses
    }

    /// How large the interface of the first view would be with so many percent: another number wherever it looks different.
    pub fn size_at(&self, percent: u32) -> u32 {
        self.places.first().map_or(0, |p| wusel_ui_s2::Ui::sized(p.near, percent, p.area.w, p.area.h))
    }

    /// Another number whenever other pictures were put on.
    pub fn looks_put_on(&self) -> u32 {
        self.dressed
    }

    /// Waits until the pictures of [`Self::set_options`] are there: for pictures and tests.
    pub fn finish_looks(&mut self, gpu: &Gpu) {
        self.take_looks(gpu, true);
        if self.rehearses {
            self.dress(gpu);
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

    /// Who sits here, up to 12. Those who stay keep their windows and views.
    pub fn set_seats(&mut self, gpu: &Gpu, state: &State, seats: Vec<Seat>) -> anyhow::Result<()> {
        let count = seats.len().clamp(1, wusel_input::seat::MAX_SEATS);
        let before: Vec<usize> = self.places.iter().map(|place| place.viewer).collect();
        let mut old: Vec<Option<Place>> = std::mem::take(&mut self.places).into_iter().map(Some).collect();
        for (i, seat) in seats.into_iter().take(count).enumerate() {
            let sees = seat.player.filter(|_| !self.shared.cheats_of(seat.player).sight);
            let viewer = self.shared.viewer(gpu, state, sees)?;
            let same = old.get_mut(i).and_then(Option::take).filter(|p| p.seat.player == seat.player);
            let mut place = match same {
                Some(place) => place,
                None => Place::new(&self.shared, state, seat.clone(), viewer, i),
            };
            (place.seat, place.viewer) = (seat, viewer);
            self.places.push(place);
        }
        solid::hand_on(&mut self.shared, &before, &self.places);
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
        // (the same story, only put right or further on: what nobody has read yet is still to be read)
        let goes_on = state.now() >= self.seen && self.shared.book.is_of(state);
        self.seen = state.now();
        for desk in &mut self.shared.desks {
            desk.letters.reset(state);
            desk.wishes = Default::default();
        }
        self.shared.desks.resize_with(state.players.len(), Default::default);
        if !goes_on {
            self.shared.book.read(state);
        }
        for viewer in &mut self.shared.viewers {
            viewer.eyes.look_everywhere(state);
            viewer.minis.forget();
        }
        for place in &mut self.places {
            place.sent = None;
            if !goes_on {
                place.pages.clear();
                place.reading = false;
            }
            place.worlds.values_mut().for_each(|w| w.follow = None);
        }
    }

    /// Where the texts of a mission come from, if not from the folder of
    /// [`Files`]: another edition may have them in the player's language.
    pub fn mission_texts(&mut self, state: &State, texts: mission::Texts) {
        self.shared.book.replace_texts(texts);
        self.shared.book.read(state);
    }

    pub fn mode(&mut self, mode: Mode) {
        self.shared.mode = mode;
    }

    /// The speed stands at the small map, not in the sign.
    pub fn tells_speed(&self) -> bool {
        !self.shared.client.numbers.is_empty()
    }

    /// Saved games, volumes, pieces of music, the text of a map.
    pub fn client(&mut self) -> &mut ClientInfo {
        &mut self.shared.client
    }

    /// The names on its buttons and in its windows are there.
    pub fn has_texts(&self) -> bool {
        !self.shared.look.texts.game.is_empty()
    }

    /// Something to read for everybody here, such as chat.
    pub fn message(&mut self, text: &str) {
        let clock = self.shared.clock;
        self.places.iter_mut().for_each(|p| p.say(clock, text));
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

    /// A small sign at the top that stays until it is taken away; `true`: a warning.
    pub fn sign(&mut self, text: Option<(String, bool)>) {
        self.sign = text;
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
    pub fn refused(&mut self, player: u8, command: &Command, why: Refused) {
        let clock = self.shared.clock;
        for (i, place) in self.places.iter_mut().enumerate() {
            if place.seat.player != Some(player) {
                continue;
            }
            if matches!(command, Command::BuildRoad { .. }) {
                place.sent = None;
            }
            if self.shared.options.explain_refusals {
                place.say(clock, words::refused(why, self.shared.options.language));
            }
            if self.shared.options.rumble {
                self.input.rumble(i, feel::REFUSED);
            }
        }
    }

    /// The letters of a player, for savegames: [`crate::letters::Letters::list`].
    pub fn letters(&mut self, player: u8) -> Option<&mut crate::letters::Letters> {
        self.shared.desks.get_mut(player as usize).map(|d| &mut d.letters)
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
        if let E::KeyboardInput { event, is_synthetic: false, .. } = event
            && let Some((key, ch)) = wusel_input::window::pressed(event)
            && self.cheat_key(key, ch)
        {
            return;
        }
        self.input.devices.window_event(event);
    }

    pub fn device_event(&mut self, id: winit::event::DeviceId, event: &winit::event::DeviceEvent) {
        self.input.devices.device_event(id, event);
    }

    /// Text goes to a seat: the client's own keys have to wait.
    pub fn is_typing(&self) -> bool {
        self.places.iter().any(|p| p.contexts(&self.shared).contains(&input_context::TEXT))
    }

    /// Whether the system has a keyboard on the screen, for tests.
    pub fn uses_system_keyboard(&mut self, on: bool) {
        self.places.iter_mut().for_each(|p| p.system_keyboard = on);
    }

    // --- A match that nobody plays here ---

    /// The places where buildings stand, in pixels of the land.
    pub fn sights(&self, state: &State) -> Vec<[f32; 2]> {
        let Some(place) = self.places.first() else { return Vec::new() };
        let land = place.land(&self.shared);
        let of = |p: &wusel_s2::player::Player| [&p.warehouses, &p.military].into_iter().chain(p.usual.iter()).flatten().copied().collect::<Vec<_>>();
        let all = state.players.iter().flat_map(of);
        all.map(|id| state.pos(id)).map(|p| land.home(p.x, p.y)).map(|(x, y)| land.place(x, y)).collect()
    }

    /// Shows the first seat a place of the land.
    pub fn show_place(&mut self, x: u16, y: u16) {
        let Some(place) = self.places.first_mut() else { return };
        let land = place.land(&self.shared);
        place.eye.look_at(land, (x, y));
    }

    /// Somebody else moves a seat's view: as in [`Self::views`].
    pub fn look_at(&mut self, seat: usize, camera: wusel_gpu::Camera) {
        let alone = self.shared.among.is_none();
        let Some(place) = self.places.get_mut(seat) else { return };
        place.eye.center = if alone { place.land(&self.shared).keep(camera.center) } else { camera.center };
        place.eye.zoom = camera.zoom / place.near as f32;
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
        // (another game around it has its own ideas of where the land ends)
        let alone = self.shared.among.is_none();
        for (place, &(center, zoom)) in self.places.iter_mut().zip(eyes) {
            place.eye.center = if alone { place.land(&self.shared).keep(center) } else { center };
            place.eye.zoom = zoom / place.near as f32;
        }
    }

    // --- A match with another game, on its land ---

    /// What there is to know of the other game's land has changed.
    pub fn set_among(&mut self, state: &State, among: Among) {
        for viewer in &mut self.shared.viewers {
            viewer.eyes.set_among(state, among.clone());
        }
        self.shared.among = Some(among);
    }

    /// What a player sees by the other game's fog; `None`: what the state says.
    pub fn set_sight(&mut self, state: &State, player: u8, sight: Option<Vec<bool>>) {
        for viewer in self.shared.viewers.iter_mut().filter(|v| v.player == Some(player)) {
            viewer.eyes.set_sight(state, sight.clone());
        }
    }

    /// Where the seats' views are in the window, and what they show; after them the observation
    /// windows that were open in the last picture: for [`Self::render_among`].
    pub fn views(&self) -> Vec<WorldView> {
        let one = |p: &Place| WorldView {
            area: [p.area.x, p.area.y, p.area.w, p.area.h],
            camera: p.camera(),
            player: self.shared.viewers[p.viewer].player,
        };
        let window = |&(i, window, area): &Observed| {
            let place = self.places.get(i)?;
            let world = place.worlds.get(&window)?;
            Some(WorldView { area, camera: world.eye.camera(place.ui.scale()), ..one(place) })
        };
        self.places.iter().map(one).chain(self.observed.iter().filter_map(window)).collect()
    }

    /// Like [`Self::render`]; `others`: for each view the other game's part of the picture.
    pub fn render_among(
        &mut self,
        gpu: &Gpu,
        target: &wgpu::TextureView,
        size: (u32, u32),
        state: &State,
        others: &[&dyn view::Other],
    ) {
        self.render_with(gpu, target, size, state, others);
    }

    /// The first half of a picture of [`Self::show_land`], for a render pass of the other game.
    pub fn prepare_land(&mut self, gpu: &Gpu, size: (u32, u32), state: &State) {
        if size != self.size {
            self.size = (size.0.max(1), size.1.max(1));
            self.arrange();
        }
        let now = Now::new(state, self.part);
        self.world(gpu, state, now, 0);
    }

    /// The second half: what is to be painted into the pass's viewport.
    pub fn land_view(&self) -> &view::View {
        &self.shared.viewers[self.places[0].viewer].view
    }

    // --- Every picture ---

    fn arrange(&mut self) {
        let [x, y, w, h] = self.area.unwrap_or([0, 0, self.size.0, self.size.1]);
        // (somebody else at the screen makes it one that is looked at from afar)
        let people = self.places.len() + usize::from(self.area.is_some());
        let areas = layout::views(self.places.len(), (w, h));
        for (i, (place, area)) in self.places.iter_mut().zip(areas).enumerate() {
            place.touch = self.input.is_touch(i);
            place.ui.touch = place.touch;
            let area = layout::Area { x: area.x + x, y: area.y + y, ..area };
            let before = place.near;
            place.place(&self.shared, area, people);
            if self.shared.bare {
                // (`show_lands` said it for the screen, whatever the interface's size)
                place.eye.zoom *= before as f32 / place.near as f32;
            }
        }
    }

    /// Takes in what happened since the last picture: `notes`, each once.
    /// `part`: how much of the running game frame is over, 0 to 1. `size`: of the
    /// window, in pixels.
    pub fn frame<'n>(
        &mut self,
        state: &State,
        notes: impl IntoIterator<Item = &'n Note>,
        dt: f32,
        part: f32,
        size: (u32, u32),
    ) -> Vec<Out> {
        self.shared.clock += dt as f64;
        self.part = part;
        self.size = (size.0.max(1), size.1.max(1));
        if state.now() < self.seen {
            self.reset(state);
        }
        self.arrange();
        self.take_input(state, dt);
        let before = self.seen;
        if state.now() != before {
            self.seen = state.now();
            self.look(state);
            self.listen(state, before);
            self.mission_goes_on(state);
        }
        self.news(state, notes);
        for i in 0..self.places.len() {
            self.places[i].tick(around!(self, state));
            self.places[i].update_worlds(&self.shared);
            self.settle(state, i);
            self.follow(state, i);
            self.places[i].turn_pages(around!(self, state));
        }
        self.hold();
        let paused = self.shared.mode.paused;
        let mut out = std::mem::take(&mut self.out);
        for (i, place) in self.places.iter_mut().enumerate() {
            place.ui.paused = paused;
            out.append(&mut place.out);
            if let Some((x, y)) = place.warp.take() {
                self.input.player_mut(i).pointer.place(x, y);
                self.input.devices.warped(x, y);
                out.push(Out::Pointer { x, y });
            }
        }
        if self.muted {
            out.retain(|o| !matches!(o, Out::Sound(_)));
        }
        self.entry = self.places.iter().find_map(|p| p.entry(around!(self, state)));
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

    /// The field that the keyboard of the system is for, as of the last frame.
    pub fn entry(&self) -> Option<Field> {
        self.entry.clone()
    }

    /// What confirms and goes back in the menus of the client, for a seat that uses a controller now.
    pub fn menu_signs(&self, seat: usize) -> Option<input::MenuSigns> {
        self.input.menu_signs(seat)
    }

    /// Something of the client goes before what the devices of each seat do here, such as the bar
    /// of a replay: [`Out::Before`]. (Not while somebody writes.)
    pub fn set_before(&mut self, all: Vec<&'static [wusel_input::action::Context]>) {
        self.before = all;
    }

    fn contexts(&self, place: &Place) -> Vec<wusel_input::action::Context> {
        let own = place.contexts(&self.shared);
        match self.before.get(place.number).filter(|_| !own.contains(&input_context::TEXT)) {
            Some(before) => before.iter().copied().chain(own).collect(),
            None => own,
        }
    }

    fn take_input(&mut self, state: &State, dt: f32) {
        let mut views = Vec::new();
        for place in &self.places {
            let area = place.area;
            views.push(input::View {
                rect: Rect::new(area.x as f32, area.y as f32, area.w as f32, area.h as f32),
                contexts: self.contexts(place),
                targets: Vec::new(),
            });
        }
        let left = |a| match a {
            wusel_input::action::Action::Select | wusel_input::action::Action::Click => Some(true),
            wusel_input::action::Action::Order | wusel_input::action::Action::RightClick => Some(false),
            _ => None,
        };
        for (i, place) in self.places.iter().enumerate() {
            self.input.player_mut(i).touch.turns = self.shared.solid(place.viewer).is_some();
        }
        let clock = self.shared.clock;
        for (i, out) in self.input.update(clock, &views) {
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
            self.settle(state, i);
        }
        let only = self.places.len() == 1 && self.area.is_none();
        for i in 0..self.places.len() {
            let (scroll, zoom, turn) = (self.input.scroll(i), self.input.zoom(i), self.input.turn(i));
            let a = around!(self, state);
            let place = &mut self.places[i];
            place.glide(a, scroll, zoom, turn, dt, only);
            place.draw_on(a);
            place.settle_focus(a);
            place.end_frame(a);
            self.settle(state, i);
            let place = &mut self.places[i];
            place.ui.aid = (place.touch && place.seat.player.is_some()).then(|| place.shows_places(&self.shared));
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
            input::Out::Act(act) if self.closing.is_some() => {
                if act.phase == Phase::Down {
                    self.closing = None;
                    self.out.push(Out::Leave);
                }
            }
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
            let bindings = self.shared.keys.bindings(options.pad, options.quick_orders, alone);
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
        self.places[i].update_worlds(&self.shared);
    }

    /// What the screen of a seat shows, in words.
    fn asked(&self, state: &State, i: usize) -> Asked {
        let place = &self.places[i];
        let game = self.shared.answers(state, place.viewpoint(&self.shared));
        let area = [place.area.x, place.area.y, place.area.w, place.area.h];
        let (open, seen) = told::told(&place.ui, &game);
        let mut asked = Asked { player: place.seat.player.map(|p| p + 1), area, open, ..Asked::default() };
        for t in seen {
            asked.see([t.at.x, t.at.y, t.at.w, t.at.h].map(|v| v as f32), place.ui.scale() as f32, &t.name, &t.note);
        }
        asked.house = place.open_house().and_then(|at| game.house(at)).map(|h| format!("{:?}", h.kind));
        asked.goal = game.mission().map(|m| (String::new(), m.whole())).into_iter().collect();
        asked.own_goal = !asked.goal.is_empty();
        asked.point(place.pointer);
        asked
    }

    /// Where the window in front of theirs lies, in pixels of the whole window.
    fn front(&self, state: &State, i: usize) -> [f32; 4] {
        let place = &self.places[i];
        place.on_screen(told::front(&place.ui, &self.shared.answers(state, place.viewpoint(&self.shared))))
    }

    /// The building whose window a seat has open, by the name of its kind in the rules, and where
    /// that window is in the whole one (x, y, width and height).
    pub fn house(&self, state: &State, seat: usize) -> Option<(String, [f32; 4])> {
        let place = self.places.get(seat)?;
        let at = place.open_house()?;
        let game = self.shared.answers(state, place.viewpoint(&self.shared));
        let kind = game.house(at)?.kind;
        let window = place.ui.shown(&game).into_iter().find(|w| w.window == wusel_ui_s2::window::Window::House(at))?.at;
        Some((format!("{kind:?}"), place.on_screen(window)))
    }

    fn act(&mut self, state: &State, i: usize, action: Action) {
        if action.is_command() {
            return self.order(state, i, action);
        }
        let place = &mut self.places[i];
        let land = &self.shared.viewers[place.viewer].eyes.scene.land;
        let scale = place.ui.scale();
        let client = &mut self.shared.client;
        let sound = client.sound;
        match action {
            Action::GoTo(p) => place.eye.jump(land, (p.x, p.y)),
            Action::GoBack => place.eye.back(),
            Action::DeleteMessage(id) => {
                if let Some(player) = place.seat.player {
                    self.shared.desks[player as usize].letters.remove(id);
                }
            }
            Action::ToggleAid => place.aid = Some(!place.shows_places(&self.shared)),
            Action::ToggleNames => place.names = !place.names,
            Action::ToggleProductivity => place.productivity = !place.productivity,
            Action::ToggleZoom => place.eye.toggle_zoom(land, place.near),
            Action::SwitchLook => self.out.push(Out::SwitchLook),
            Action::Standing => self.out.push(Out::Standing),
            Action::Settings => self.out.push(Out::Settings),
            Action::TryThings => self.out.push(Out::TryThings),
            Action::Report => {
                let area = [place.area.x, place.area.y, place.area.w, place.area.h];
                self.out.push(Out::Report { player: place.seat.player, area });
            }
            Action::Chains(house) => {
                let (player, area) = (place.seat.player.unwrap_or(0), place.area);
                let area = [area.x, area.y, area.w, area.h];
                let beside = self.front(state, i);
                self.out.push(Out::Chains { seat: i, player, house: house.map(|b| format!("{b:?}")), area, beside });
            }
            Action::Help => {
                let asked = self.asked(state, i);
                self.out.push(Out::Help(asked.into()));
            }
            Action::TogglePause => self.out.push(Out::Pause(!self.shared.mode.paused)),
            Action::ToggleSpeed => {
                let now = self.shared.mode.speed;
                let to = if now > 1.0 { 1.0 } else { speed(speed(now.max(1.0), true), true) };
                self.out.push(Out::Speed(to));
            }
            Action::ToggleEffects => client.sound.effects = !client.sound.effects,
            Action::ToggleMusic => client.sound.music = !client.sound.music,
            Action::Set(Setting::EffectVolume, v) => client.sound.effect_volume = v,
            Action::Set(Setting::MusicVolume, v) => client.sound.music_volume = v,
            Action::PlayTrack(n) => {
                client.track = Some(n);
                self.out.push(Out::Track(Some(n)));
            }
            Action::StopTrack => {
                client.track = None;
                self.out.push(Out::Track(None));
            }
            Action::Save(name) => self.out.push(Out::Save(name)),
            Action::Load(name) => self.out.push(Out::Load(name)),
            Action::Quit => self.out.push(Out::Leave),
            Action::Answer { question, choice } => {
                self.out.extend(place.seat.player.map(|player| Out::Answer { player, question, choice }));
            }
            Action::Lesson(way) => self.out.push(Out::Lesson(way)),
            Action::Saves { load } => self.out.push(Out::Saves { load }),
            Action::AskToLeave => self.out.push(Out::AskToLeave),
            Action::Headquarters(at) => {
                if let Some(player) = place.seat.player {
                    self.out.push(Out::Cheat { player, cheat: crate::cheats::Cheat::Headquarters(at) });
                }
            }
            Action::EnterGate => {
                self.closing = self.behind_the_gate();
                if self.closing.is_none() {
                    self.out.push(Out::Leave);
                }
            }
            Action::Play(click) => {
                let heard = Heard { sound: click.sound(), at: None, seat: i, volume: 1.0, pan: 0.0 };
                self.out.push(Out::Sound(heard));
                if click == Click::Button && self.shared.options.rumble {
                    self.input.rumble(i, feel::TICK);
                }
            }
            Action::PressWorld { window, x, y } => self.press_world(state, i, window, [x as f32, y as f32]),
            Action::MoveWorld { window, dx, dy } => {
                if let Some(world) = place.worlds.get_mut(&window) {
                    world.follow = None;
                    world.eye.scroll(land, scale, [dx as f32, dy as f32]);
                }
            }
            Action::ZoomWorld { window } => {
                if let Some(world) = place.worlds.get_mut(&window) {
                    world.eye.toggle_zoom(land, scale);
                }
            }
            Action::GoToWorld { window } => {
                if let Some(world) = place.worlds.get(&window) {
                    let ((x, y), _) = world.eye.frame(land, scale, (1, 1));
                    place.eye.jump(land, (x, y));
                    place.eye.center = world.eye.center;
                }
            }
            Action::FollowInWorld { window } => {
                if let Some(world) = place.worlds.get_mut(&window) {
                    world.follow = match world.follow {
                        Some(_) => None,
                        None => nearest_person(state, land, world),
                    };
                }
            }
            _ => {}
        }
        if self.shared.client.sound != sound {
            self.out.push(Out::SoundSettings(self.shared.client.sound));
        }
    }

    fn press_world(&mut self, state: &State, i: usize, window: u32, at: [f32; 2]) {
        let a = around!(self, state);
        let place = &self.places[i];
        let Some(world) = place.worlds.get(&window) else { return };
        let scale = place.ui.scale();
        let game = a.shared.answers(state, place.viewpoint(a.shared));
        let area = place.ui.shown(&game).into_iter().find_map(|w| {
            let mut items = w.placed.items.iter();
            let is = |k: &wusel_ui_s2::item::Kind| {
                matches!(k, wusel_ui_s2::item::Kind::World { window: n } if *n == window)
            };
            items.find(|item| is(&item.kind)).map(|item| item.at)
        });
        let Some(area) = area else { return };
        let size = (area.w as u32 * scale, area.h as u32 * scale);
        let (x, y) = view::pick_node(place.land(a.shared), &world.eye.camera(scale), size, at);
        self.places[i].press_point(a, wusel_ui_s2::game::Point { x, y });
    }

    /// Something for the rules.
    fn order(&mut self, state: &State, i: usize, action: Action) {
        let Some(player) = self.places[i].seat.player else { return };
        let desk = &mut self.shared.desks[player as usize];
        let commands = orders::Desk { state, player, letters: &desk.letters, wishes: &mut desk.wishes }
            .commands(&action);
        for command in commands {
            // What is known to be impossible need not travel to the others.
            if let Command::Build { building, at } = command
                && let Err(why) = state.may_build(player, building, at)
            {
                self.refused(player, &command, why);
                continue;
            }
            self.out.push(Out::Order { player, command });
        }
        if let Action::Build(_, kind) = action {
            self.places[i].placed = Some(kind);
        }
        if let Action::BuildRoad(road) = action {
            let clock = self.shared.clock;
            self.places[i].road_sent(road, clock);
        }
        if self.shared.options.rumble {
            self.input.rumble(i, feel::DONE);
        }
    }

    /// Observation windows go after the people they follow.
    fn follow(&mut self, state: &State, i: usize) {
        let place = &mut self.places[i];
        let land = &self.shared.viewers[place.viewer].eyes.scene.land;
        let now = Now::new(state, self.part);
        for world in place.worlds.values_mut() {
            let Some(id) = world.follow else { continue };
            match eyes::whereabouts(state, land, now, id) {
                Some(at) => world.eye.center = at,
                None => world.follow = None,
            }
        }
    }

    /// Takes in what has changed on the land.
    fn look(&mut self, state: &State) {
        for n in 0..self.shared.viewers.len() {
            let land = &self.shared.viewers[n].eyes.scene.land;
            let mut windows = Vec::new();
            for place in self.places.iter().filter(|p| p.viewer == n) {
                let scale = place.ui.scale();
                // (the picture in 3D looks for itself, but takes some to see everything: a new road would be
                // gone for a moment)
                if place.parts.is_empty() || place.sent.is_some() {
                    windows.push(Seen::new(place, &self.shared).window);
                }
                // At most a quarter of the view.
                let size = (place.area.w / 2, place.area.h / 2);
                windows.extend(place.worlds.values().map(|w| view::window(land, &w.eye.camera(scale), size)));
            }
            if self.places.iter().any(|p| p.viewer == n) {
                self.shared.viewers[n].eyes.look(state, &windows);
            }
        }
    }

    /// What the end of a chapter shows.
    fn behind_the_gate(&self) -> Option<(Arc<Image>, String)> {
        let (file, words, chapter) = self.shared.book.behind_the_gate()?;
        let picture = Lbm::open(&wusel_formats_s2::resolve(&self.folder, file)).ok()?;
        let words = words.map_or(String::new(), |n| self.shared.look.texts.game(n).replace("%d", &chapter.to_string()));
        Some((Arc::new(picture.picture.rgba(&picture.palette)), words))
    }

    /// Nobody should lose time by reading what a mission has to tell.
    fn hold(&mut self) {
        let mode = self.shared.mode;
        let reading = self.places.iter().any(|p| p.reading);
        if reading && !self.held && !mode.network && !mode.paused && self.shared.options.pause_to_read {
            self.held = true;
            self.out.push(Out::Pause(true));
        }
        if !reading && std::mem::take(&mut self.held) && mode.paused {
            self.out.push(Out::Pause(false));
        }
    }

    /// What has happened in the mission since the last picture. The match keeps its notes only for a
    /// moment, and longer than that passes where somebody goes a minute ahead or nobody sees the
    /// window: the mission itself forgets nothing.
    fn mission_goes_on(&mut self, state: &State) {
        for page in state.diary() {
            self.write_page(state, &page);
        }
    }

    /// A new page opens for whoever plays the mission, and there are letters about what it allows.
    fn write_page(&mut self, state: &State, page: &Page) {
        if self.shared.book.number(page).is_some() {
            return;
        }
        let n = self.shared.book.add(page);
        let mine = |p: &&mut Place| p.seat.player == Some(HUMAN);
        self.places.iter_mut().filter(mine).for_each(|p| p.pages.push_back(n));
        let letters = &mut self.shared.desks[HUMAN as usize].letters;
        for &typ in page.allows {
            let news = ui::News::NewBuilding(names::building_shown(typ).into());
            letters.write(letters::seconds(state), ui::MessageKind::Economy, news, None);
        }
    }

    fn news<'n>(&mut self, state: &State, notes: impl IntoIterator<Item = &'n Note>) {
        let mut notes = notes.into_iter().peekable();
        if notes.peek().is_none() {
            return;
        }
        let clock = self.shared.clock;
        let language = self.shared.options.language;
        let names: Vec<String> = self.shared.who.iter().map(|w| w.name.clone()).collect();
        let name = |p: usize| names.get(p).map_or("?", String::as_str);
        for note in notes {
            match note {
                Note::Message { player, message, at } => {
                    let words = Words { names: &names, german: language == crate::options::Language::German };
                    if let Some(desk) = self.shared.desks.get_mut(*player as usize) {
                        desk.letters.take(state, &words, message, *at);
                    }
                }
                Note::RoadBuilt { player, at, .. } | Note::RoadFailed { player, at, .. } => {
                    let failed = matches!(note, Note::RoadFailed { .. });
                    let explain = self.shared.options.explain_refusals;
                    for (i, place) in self.places.iter_mut().enumerate() {
                        let ours = |r: &Road| {
                            let ends = [r.points.first(), r.points.last()];
                            ends.contains(&Some(&names::point(*at)))
                        };
                        let sent = place.sent.as_ref().is_some_and(|s| ours(&s.0));
                        if place.seat.player != Some(*player) || !sent {
                            continue;
                        }
                        place.sent = None;
                        if failed {
                            let heard =
                                Heard { sound: sound::PIGEON, at: None, seat: i, volume: 1.0, pan: 0.0 };
                            self.out.push(Out::Sound(heard));
                            if explain {
                                place.say(clock, Word::RoadFailed.get(language));
                            }
                        }
                    }
                }
                // (the page of a lost mission is only here)
                Note::Mission(page) => self.write_page(state, page),
                Note::Defeated { player } => {
                    let text = format!("{} {}", name(*player as usize), Word::Defeated.get(language));
                    self.places.iter_mut().for_each(|p| p.say(clock, text.clone()));
                }
                // A page of the diary tells it.
                Note::Won { .. } if state.mission.is_some() => {}
                Note::Won { players } => {
                    let won = (0..names.len()).filter(|&p| players.contains(p)).map(name);
                    let text = format!("{} {}", Word::Won.get(language), won.collect::<Vec<_>>().join(", "));
                    self.places.iter_mut().for_each(|p| p.say(clock, text.clone()));
                }
                _ => {}
            }
        }
    }

    fn roll(&mut self, below: u32) -> u32 {
        self.dice = self.dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.dice >> 16) % below.max(1)
    }

    /// What was to be heard in the game frames since `before`, in all views.
    fn listen(&mut self, state: &State, before: u32) {
        let now = state.now();
        // Not everything at once after a jump.
        let before = before.max(now.saturating_sub(10));
        let ms = |frame: u32| frame.wrapping_mul(crate::doing::FRAME);
        let mut heard: Vec<(u32, Heard)> = Vec::new();
        let mut trees = 0;
        for place in &self.places {
            let eyes = &self.shared.viewers[place.viewer].eyes;
            let land = &eyes.scene.land;
            let seen = Seen::new(place, &self.shared);
            let whole = self.size.0 as f32;
            for p in eyes::nodes(land, &seen.window) {
                if land.fog[land.index(p.x, p.y)] != wusel_view_s2::scene::Fog::Visible {
                    continue;
                }
                let mut hear = |who: u32, sound: usize| {
                    let known = heard.iter().any(|(w, h)| *w == who && h.sound == sound);
                    // The original plays no more of the same at once either.
                    if known || heard.iter().filter(|(_, h)| h.sound == sound).count() >= 3 {
                        return;
                    }
                    let x = place.area.x as f32 + seen.screen((p.x, p.y))[0];
                    let volume = place.eye.zoom.clamp(0.3, 1.0);
                    let pan = (x / whole * 2.0 - 1.0).clamp(-1.0, 1.0) * 0.7;
                    let at = Some((p.x, p.y));
                    heard.push((who, Heard { sound, at, seat: place.number, volume, pan }));
                };
                if let Some(id) = state.object_at(p) {
                    match state.obj(id).map(|o| &o.kind) {
                        Some(Kind::Tree(_)) => trees += 1,
                        Some(Kind::Fire(_)) if sounds::fire(eyes::id_number(id), ms(before), ms(now)) => {
                            hear(id.number, sound::FIRE);
                        }
                        Some(Kind::Building(b)) => {
                            let work = state.building_look(id).and_then(|l| l.work);
                            if let Some(doing) = work
                                && let wusel_s2::buildings::What::Usual(_) = &b.what
                                && let Some(job) = b.typ.info().job
                            {
                                sounds::of_work(job, doing, 0, before, now).for_each(|s| hear(id.number, s));
                            }
                        }
                        _ => {}
                    }
                }
                for &id in state.world.figures(p) {
                    let Some(Kind::Figure(f)) = state.obj(id).map(|o| &o.kind) else { continue };
                    let Some(look) = state.figure_look(id).filter(|l| !l.inside || l.job == wusel_s2::data::Job::Builder)
                    else {
                        continue;
                    };
                    let Some(doing) = look.doing.filter(|d| d.act != Act::Craft) else { continue };
                    let side = match &f.role {
                        Role::Builder(b) => eyes::side(b),
                        _ => 0,
                    };
                    sounds::of_work(look.job, doing, side, before, now).for_each(|s| hear(id.number, s));
                }
            }
        }
        self.out.extend(heard.into_iter().map(|(_, h)| Out::Sound(h)));
        // (on another game's land the birds are that one's)
        if self.shared.among.is_none() {
            self.birds(trees / self.places.len().max(1) as u32);
        }
    }

    /// Birds sing where trees are, the more the more often.
    fn birds(&mut self, trees: u32) {
        let pause = 1.0 - (trees as f64 * 0.01).min(1.0);
        if self.shared.clock < self.bird + pause {
            return;
        }
        if trees > 0 {
            let sound = sound::BIRDS + self.roll(5) as usize;
            let volume = 0.2 + self.roll(8) as f32 / 100.0;
            let pan = self.roll(100) as f32 / 100.0 - 0.5;
            self.out.push(Out::Sound(Heard { sound, at: None, seat: 0, volume, pan }));
        }
        self.bird = self.shared.clock + 0.15 + self.roll(850) as f64 / 1000.0;
    }

    /// Percent of the views that is water, for the noise of the sea. The
    /// original plays it from 10 percent on, entries 98 to 100, without end.
    pub fn water(&self, state: &State) -> u32 {
        let (mut water, mut all) = (0, 0);
        for place in &self.places {
            let window = Seen::new(place, &self.shared).window;
            for p in eyes::nodes(place.land(&self.shared), &window) {
                all += 1;
                let around = state.world.around(p);
                water += around.iter().all(|s| s.kind == wusel_s2::ground::SurfaceKind::Water) as u32;
            }
        }
        water * 100 / all.max(1)
    }

    // --- Drawing ---

    /// Draws everything. `target` is the whole window of the size given to
    /// [`Self::frame`]; it is cleared first.
    pub fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), state: &State) {
        self.render_with(gpu, target, size, state, &[]);
    }

    fn render_with(
        &mut self,
        gpu: &Gpu,
        target: &wgpu::TextureView,
        size: (u32, u32),
        state: &State,
        others: &[&dyn view::Other],
    ) {
        if size != self.size {
            self.size = (size.0.max(1), size.1.max(1));
            self.arrange();
        }
        self.take_looks(gpu, false);
        self.solid_goes_on(gpu, state, false);
        let now = Now::new(state, self.part);
        let begun = self.worlds(gpu, target, state, now, others);
        if self.shared.bare {
            return self.go_on_rehearsing(gpu);
        }
        if !begun {
            self.interfaces(gpu, state);
        }
        // (those closed since had no view)
        let mut before = std::mem::take(&mut self.observed);
        before.retain(|(i, window, _)| self.places.get(*i).is_some_and(|p| p.worlds.contains_key(window)));
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        for layer in 0..self.renderer.layers() {
            if layer > 0 || !begun {
                let mut pass = pass(&mut encoder, target, wgpu::LoadOp::Load);
                self.renderer.draw(&mut pass, layer);
            }
            if let Some(world) = self.renderer.world(layer) {
                gpu.queue.submit([encoder.finish()]);
                self.observed.push((world.player, world.window, world.area));
                let same = |(i, window, area): &Observed| {
                    (*i, *window, area[2], area[3]) == (world.player, world.window, world.area[2], world.area[3])
                };
                let view = before.iter().position(same).map(|n| self.places.len() + n);
                let other = view.and_then(|n| others.get(n)).copied();
                // (a window that has just opened gets the other game's land with the next picture)
                if others.is_empty() || other.is_some() {
                    self.observe(gpu, target, state, now, world, other);
                }
                encoder = gpu.device.create_command_encoder(&Default::default());
            }
        }
        gpu.queue.submit([encoder.finish()]);
        self.go_on_rehearsing(gpu);
    }

    /// The worlds of all seats' views. A view on the graphics card can hold one
    /// picture until it is sent, so people who play the same player wait for
    /// the next round; all others share one.
    ///
    /// Returns whether the first layer of the interfaces is painted, too: on phones and tablets
    /// each pass over the whole screen takes milliseconds, so the last one of the worlds goes on
    /// with it.
    fn worlds(&mut self, gpu: &Gpu, target: &wgpu::TextureView, state: &State, now: Now, others: &[&dyn view::Other]) -> bool {
        let mut waiting: Vec<usize> = (0..self.places.len()).collect();
        let mut load = match self.area {
            Some(_) => wgpu::LoadOp::Load,
            None => wgpu::LoadOp::Clear(wgpu::Color::BLACK),
        };
        let solids = self.places.iter().filter(|p| self.shared.solid(p.viewer).is_some()).count();
        loop {
            let mut busy = vec![false; self.shared.viewers.len()];
            let (round, later): (Vec<_>, Vec<_>) =
                waiting.into_iter().partition(|&i| !std::mem::replace(&mut busy[self.places[i].viewer], true));
            let goes_on = later.is_empty() && !self.shared.bare;
            // (then the size of the land in 3D goes by all that is drawn, the interface as well)
            let alone = round.first().filter(|_| goes_on && round.len() == 1).map(|&i| self.places[i].viewer);
            for &i in &round {
                if let Some(solid) = &mut self.shared.viewers[self.places[i].viewer].solid {
                    (solid.show.whole, solid.show.days) = (alone.is_some(), self.shared.options.days);
                    // (they share the time)
                    solid.show.renderer.pace.aim(solid::GOAL / solids.max(1) as f32);
                }
                self.world(gpu, state, now, i);
            }
            if goes_on {
                self.interfaces(gpu, state);
            }
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            {
                let watch = alone.and_then(|v| self.shared.solid(v)?.show.renderer.last());
                let mut pass = watched(&mut encoder, target, load, watch);
                for &i in round.iter().filter(|_| !self.shared.blind) {
                    let place = &self.places[i];
                    let crate::layout::Area { x, y, w, h } = place.area;
                    let other = others.get(i).copied();
                    let viewer = &self.shared.viewers[place.viewer];
                    let solid = self.shared.solid(place.viewer);
                    paint(&mut pass, viewer, solid, [x, y, w, h], self.size, other);
                }
                if goes_on {
                    whole(&mut pass, target);
                    self.renderer.draw(&mut pass, 0);
                }
            }
            if let Some(solid) = alone.and_then(|v| self.shared.viewers[v].solid.as_mut()) {
                solid.show.renderer.done(&mut encoder);
            }
            let orders = encoder.finish();
            for &i in &round {
                if let Some(solid) = &mut self.shared.viewers[self.places[i].viewer].solid {
                    solid.show.handed();
                }
            }
            gpu.queue.submit([orders]);
            if goes_on {
                return true;
            }
            load = wgpu::LoadOp::Load;
            waiting = later;
            if waiting.is_empty() {
                break;
            }
        }
        false
    }

    /// Prepares the interfaces of all seats.
    fn interfaces(&mut self, gpu: &Gpu, state: &State) {
        self.renderer.begin();
        for i in 0..self.places.len() {
            self.interface(gpu, state, i);
        }
        self.renderer.prepare(&gpu.device, &gpu.queue, self.size.0, self.size.1);
    }

    /// Prepares the world of a seat's view.
    fn world(&mut self, gpu: &Gpu, state: &State, now: Now, i: usize) {
        let place = &self.places[i];
        let (camera, size, view) = (place.camera(), place.area.size(), place.view(&self.shared));
        let seen = Seen::new(place, &self.shared);
        let window = seen.window;
        let mut marks = self.marks(state, i, &seen);
        let mut placed = Vec::new();
        if view.is_some() {
            placed = seen.marks(std::mem::take(&mut marks));
        }
        let clicks = |mark: &Mark| matches!(mark.what, MarkInfo::Site(_) | MarkInfo::Military | MarkInfo::Target);
        let marked = placed.iter().filter(|(mark, ..)| clicks(mark)).map(|(mark, ..)| (mark.x, mark.y)).collect();
        let mut roads: Vec<&Road> = place.sent.iter().map(|s| &s.0).collect();
        roads.extend(place.ui.road());
        let preview = self.preview(state, i);
        roads.extend(&preview);
        let smooth = self.shared.options.smooth;
        let parts = seen.parts();
        let viewer = &mut self.shared.viewers[place.viewer];
        let mut rows = 0..0;
        if view.is_some() {
            // (one sees to the horizon)
            rows = viewer.eyes.show_on(state, now, &parts);
        } else {
            viewer.eyes.forget();
            viewer.eyes.show(state, now, &window);
        }
        viewer.eyes.scene.marks = marks;
        let hidden: Vec<_> = roads.iter().flat_map(|r| lay(&mut viewer.eyes.scene.land, r)).collect();
        viewer.view.smooth = smooth;
        if let (Some(view), Some(solid)) = (&view, &mut viewer.solid) {
            solid.seen_from(view, [1.0; 2]);
            solid.tell_on(&viewer.eyes.scene, rows);
            solid.prepare(gpu, size, view);
            let marks = placed.iter().map(|(mark, at, zoom)| (mark, *at, *zoom));
            viewer.view.prepare_marks(gpu, size, &viewer.eyes.scene, &camera, marks);
        } else if !self.shared.blind {
            viewer.view.prepare(gpu, size, &viewer.eyes.scene, &camera);
        }
        for (node, old) in hidden.into_iter().rev() {
            viewer.eyes.scene.land.roads[node] = old;
        }
        viewer.eyes.scene.marks.clear();
        (self.places[i].marked, self.places[i].parts) = (marked, parts);
    }

    /// An observation window's part of the world.
    fn observe(
        &mut self,
        gpu: &Gpu,
        target: &wgpu::TextureView,
        state: &State,
        now: Now,
        at: wusel_ui_s2::gpu::WorldView,
        other: Option<&dyn view::Other>,
    ) {
        let Some(place) = self.places.get(at.player).filter(|_| !self.shared.blind) else { return };
        let Some(world) = place.worlds.get(&at.window) else { return };
        let camera = world.eye.camera(place.ui.scale());
        let viewer = &mut self.shared.viewers[place.viewer];
        let [_, _, w, h] = at.area;
        let window = view::window(&viewer.eyes.scene.land, &camera, (w, h));
        viewer.eyes.show(state, now, &window);
        viewer.view.smooth = self.shared.options.smooth;
        viewer.view.prepare(gpu, (w, h), &viewer.eyes.scene, &camera);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        paint(&mut pass(&mut encoder, target, wgpu::LoadOp::Load), viewer, None, at.area, self.size, other);
        gpu.queue.submit([encoder.finish()]);
    }

    /// The way from the road's end to the pointer.
    fn preview(&self, state: &State, i: usize) -> Option<Road> {
        let place = &self.places[i];
        let road = place.ui.road().filter(|_| self.shared.options.road_preview && !place.touch)?;
        let to = place.aims(&self.shared)?;
        let game = self.shared.answers(state, place.viewpoint(&self.shared));
        let way = game.road(road, to)?;
        let mut more = Road { start: *road.points.last()?, points: Vec::new(), route: Vec::new(), ..road.clone() };
        more.points.push(more.start);
        for (direction, p) in way {
            more.route.push(direction);
            more.points.push(p);
        }
        Some(more)
    }

    /// The first game's pointer, which stays where the player has put it: what fits there, dots
    /// around it, and where the house's flag would be.
    fn chosen(&self, state: &State, place: &Place, at: Point) -> Vec<Mark> {
        let p = names::rules_point(at);
        let quality = |p| place.seat.player.map_or(Quality::Nothing, |player| state.quality(p, player));
        let site = names::site_mark(quality(p)).filter(|_| state.flag_at(p).is_none());
        let flag = state.world.next(p, Dir::SE);
        let has_flag = site.is_some_and(|s| s != Site::Flag) && state.flag_at(flag).is_none();
        let around = Dir::ALL.map(|d| {
            let q = names::point(state.world.next(p, d));
            let what = if d == Dir::SE && has_flag { MarkInfo::Site(Site::Flag) } else { MarkInfo::Beside };
            Mark::new(q.x, q.y, what)
        });
        std::iter::once(Mark::new(at.x, at.y, MarkInfo::Cursor(site))).chain(around).collect()
    }

    fn marks(&self, state: &State, i: usize, seen: &Seen) -> Vec<Mark> {
        let place = &self.places[i];
        let land = place.land(&self.shared);
        let options = &self.shared.options;
        let mut marks = Vec::new();
        if self.shared.bare {
            return marks;
        }
        let is_first = self.shared.look.first.is_some();
        // (a setting of the second game; the first one has no pictures for it)
        let military = if is_first { Military::Off } else { options.military_aid };
        if let Some(player) = place.seat.player.filter(|_| place.shows_places(&self.shared)) {
            for p in seen.nodes() {
                if let Some(site) = names::site_mark(state.quality(p, player)) {
                    marks.push(Mark::new(p.x, p.y, MarkInfo::Site(site)));
                    if military != Military::Off && aid::military_site(state, p, player) {
                        marks.push(Mark::new(p.x, p.y, MarkInfo::Military));
                    }
                }
            }
        }
        if let Some(player) = place.seat.player.filter(|_| military == Military::Attack) {
            let (finder, eyes) = (&mut *self.shared.finder.borrow_mut(), &self.shared.viewers[place.viewer].eyes);
            for p in seen.nodes() {
                if eyes.sees(state, p) && place.targets.attackable(state, finder, player, p) {
                    marks.push(Mark::new(p.x, p.y, MarkInfo::Target));
                }
            }
        }
        if let Some(road) = place.ui.road()
            && let Some(end) = road.points.last()
        {
            let next = place.next_steps(around!(self, state), road);
            let back = road.route.last().map(|&d| {
                let at = wusel_view_s2::look::Direction::ALL.iter().position(|&o| o == d).unwrap_or(0);
                wusel_view_s2::look::Direction::ALL[(at + 3) % 6]
            });
            let road = if is_first { Mark::road_of_first } else { Mark::road };
            marks.extend(road(land, (end.x, end.y), &next, back));
        } else if let Some(p) = place.ui.chosen_point() {
            if is_first {
                marks.extend(self.chosen(state, place, p));
            } else {
                marks.push(Mark::new(p.x, p.y, MarkInfo::Selected));
            }
        }
        // Nothing hovers over the map while a finger or a window is used.
        let steps = place.contexts(&self.shared).contains(&input_context::MENU);
        let hovers = !place.touch && !steps && !place.waiting;
        let q = place.aims(&self.shared).map(names::rules_point);
        if options.ui.ranges {
            // Of the building in a menu, else of the one below the pointer.
            let game = self.shared.answers(state, place.viewpoint(&self.shared));
            let menu = place.ui.range(&game).map(|(at, reach)| (names::rules_point(at), u32::from(reach)));
            let here = || {
                let shows = hovers && !place.over_window(around!(self, state));
                let q = q.filter(|_| shows)?;
                aid::reach(state, &self.shared.viewers[place.viewer].eyes, q).map(|reach| (q, reach))
            };
            if let Some((center, reach)) = menu.or_else(here) {
                let ring = aid::ring(state, center, reach);
                marks.extend(ring.into_iter().map(|p| Mark::new(p.x, p.y, MarkInfo::Range)));
            }
        }
        if let Some(q) = q.filter(|_| hovers && (!is_first || self.shared.options.ui.direct_windows)) {
            let p = names::point(q);
            let site = place.seat.player.and_then(|player| names::site_mark(state.quality(q, player)));
            marks.push(Mark::new(p.x, p.y, MarkInfo::Cursor(site)));
        }
        marks
    }

    fn interface(&mut self, gpu: &Gpu, state: &State, i: usize) {
        let a = around!(self, state);
        let place = &mut self.places[i];
        let drags = place.drags_map().is_some();
        place.ui.show_pointer = !place.touch && !place.waiting && !(drags && a.shared.options.hide_dragging);
        place.ui.scrolls = drags;
        place.ui.corner = overlay::corner(place, a).map_or(0, |(at, _)| at.bottom());
        let place = &self.places[i];
        let mut below = Painter::new(&a.shared.look);
        let seen = Seen::new(place, a.shared);
        overlay::numbers(place, a, &seen, &mut below);
        overlay::buildings(place, a, &seen, &mut below);
        lesson::sign(place, a, &seen, &mut below);
        let mut draws = below.out;
        let game = a.shared.answers(state, place.viewpoint(a.shared));
        draws.extend(place.ui.paint(&game));
        let mut above = Painter::new(&a.shared.look);
        overlay::hints(place, a, &self.input, &mut above);
        overlay::texts(place, a, self.banner.as_deref(), self.sign.as_ref(), self.below, &mut above);
        if self.places.len() > 1 || self.area.is_some() {
            overlay::frame(place, &mut above);
        }
        if let Some((picture, words)) = &self.closing {
            overlay::closing(place, picture, words, &mut above);
        }
        draws.extend(above.out);
        let (origin, scale) = ((place.area.x, place.area.y), place.ui.scale());
        self.renderer.add(&gpu.device, &gpu.queue, &draws, origin, scale);
    }

    /// The table paints the pointers itself; the system's own is hidden.
    pub fn hides_pointer(&self) -> bool {
        true
    }

    /// Where the pointers of the people are in the window and what they say, for somebody who paints them
    /// (`pointer_size` of the interface is 0 then).
    pub fn pointers(&self) -> Vec<(Sign, (f32, f32))> {
        self.places.iter().filter(|p| p.ui.has_pointer()).map(|p| (p.sign(), p.drags_map().unwrap_or(p.pointer))).collect()
    }

    /// Where the hand with the window's mouse began to drag the map, if it does: the pointer
    /// has to stay there.
    pub fn holds_pointer(&self) -> Option<(f32, f32)> {
        self.places.iter().enumerate().find_map(|(i, p)| p.drags_map().filter(|_| self.input.has_mouse(i)))
    }

    /// Pictures and bytes on the graphics card, for all views.
    pub fn statistics(&self) -> (usize, u64) {
        let all = self.shared.viewers.iter().map(|v| v.view.statistics());
        all.fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1))
    }

    // --- For tools and tests ---

    /// A seat, to look at or to open windows in.
    pub fn place(&self, seat: usize) -> &Place {
        &self.places[seat]
    }

    pub(crate) fn places(&self) -> &[Place] {
        &self.places
    }

    pub fn place_mut(&mut self, seat: usize) -> &mut Place {
        &mut self.places[seat]
    }

    pub fn shared(&self) -> &Shared {
        &self.shared
    }

    /// Opens a window as its button would.
    pub fn open(&mut self, state: &State, seat: usize, window: wusel_ui_s2::window::Window) {
        let place = &mut self.places[seat];
        let game = self.shared.answers(state, place.viewpoint(&self.shared));
        place.ui.open(&game, window);
        self.settle(state, seat);
    }

    /// Begins a road at a flag of the seat's player.
    pub fn start_road(&mut self, state: &State, seat: usize, flag: Pt) {
        let a = around!(self, state);
        self.places[seat].start_road(a, names::point(flag));
        self.settle(state, seat);
    }

    /// Moves a view by pixels of the screen.
    pub fn scroll(&mut self, seat: usize, by: [f32; 2]) {
        self.places[seat].scroll(&self.shared, by);
    }

    /// Where a node is in the window.
    pub fn screen(&self, seat: usize, node: Pt) -> (f32, f32) {
        let place = &self.places[seat];
        let [x, y] = Seen::new(place, &self.shared).screen((node.x, node.y));
        (place.area.x as f32 + x, place.area.y as f32 + y)
    }
}

/// Names for what the input calls the same as others here.
mod input_context {
    use wusel_input::action::Context;
    pub const TEXT: Context = Context::Text;
    pub const MENU: Context = Context::Menu;
}

/// The original's own shades where the colour is one of its own.
fn shades(look: &S2Look, nation: wusel_formats_s2::content::Nation, color: [u8; 3]) -> Player {
    let own = (0..8).map(|i| look.player(nation, i));
    own.into_iter().find(|p| p.color == color).unwrap_or_else(|| Player::new(nation, color))
}

/// Puts a road on the land for a picture. Returns what was there.
fn lay(land: &mut Land, road: &Road) -> Vec<(usize, [Option<RoadKind>; 3])> {
    let kind = if road.water { RoadKind::Boat } else { RoadKind::Normal };
    let mut old = Vec::new();
    for ((from, to), &direction) in road.points.iter().zip(&road.points[1..]).zip(&road.route) {
        for p in [from, to] {
            let i = land.index(p.x, p.y);
            old.push((i, land.roads[i]));
        }
        land.set_road(from.x, from.y, direction, Some(kind));
    }
    old
}

/// Who walks nearest to the middle of an observation window.
fn nearest_person(state: &State, land: &Land, world: &World) -> Option<wusel_s2::ObjId> {
    let ((x, y), _) = world.eye.frame(land, 1, (1, 1));
    let middle = Pt::new(x, y);
    let size = state.world.size();
    let mut best = None;
    for p in size.around(middle, 8).chain([middle]) {
        for &id in state.world.figures(p) {
            let seen = state.figure_look(id).is_some_and(|l| !l.inside);
            let far = size.distance(middle, p);
            if seen && best.is_none_or(|(b, _)| far < b) {
                best = Some((far, id));
            }
        }
    }
    best.map(|b| b.1)
}

fn pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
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

/// After a part of the target: all of it again.
fn whole(pass: &mut wgpu::RenderPass, target: &wgpu::TextureView) {
    let (w, h) = (target.texture().width(), target.texture().height());
    pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
    pass.set_scissor_rect(0, 0, w, h);
}

/// Draws what a viewer's view has prepared into a part of the target. `solid`: that is only the marks,
/// and the land comes from there.
fn paint(
    pass: &mut wgpu::RenderPass,
    viewer: &crate::shared::Viewer,
    solid: Option<&Played>,
    [x, y, w, h]: [u32; 4],
    whole: (u32, u32),
    other: Option<&dyn view::Other>,
) {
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
            viewer.view.paint_things(pass);
        }
        (None, Some(other)) => viewer.view.paint_among(pass, other),
        (None, None) => viewer.view.paint(pass),
    }
}
