// SPDX-License-Identifier: GPL-3.0-or-later

//! What people see outside a match: the pages of `wusel-menu`, one interface
//! for all games, with whatever skin the player likes. The pages know what they
//! offer; here is what they show ([`gather`]) and what the client does when
//! somebody presses something ([`act`]).

mod act;
pub(crate) mod after;
mod along;
mod arena;
pub(crate) mod aside;
pub mod bench;
mod briefing;
pub mod beside;
pub(crate) mod chains;
pub(crate) mod cheating;
mod choosing;
pub mod controls;
pub(crate) mod drawings;
mod drawn;
mod first_day;
pub mod folders;
pub(crate) mod gather;
mod generator;
mod genuine;
mod go_online;
mod ground;
mod lands;
pub(crate) mod leave;
mod installing;
pub(crate) mod into_3d;
mod library;
mod limits;
pub(crate) mod look;
pub(crate) mod lookup;
mod matching;
pub(crate) mod over;
pub(crate) mod own;
mod patched;
mod pictures;
mod places;
mod platform;
mod previews;
pub mod playback;
pub mod strip;
mod hit;
mod hotkeys;
mod release;
pub(crate) mod reporting;
mod monkey;
mod newest;
pub mod opened;
mod noise;
mod older;
pub mod script;
mod seen;
pub mod minds;
mod settling;
mod shell;
pub(crate) mod saving;
pub mod sources;
pub mod window;
mod tidying;
pub(crate) mod tree;
mod waiting;
mod wrapping;

use crate::gpu::Gpu;
use crate::online::{self, Browser, HostMap};
use crate::rooms::{News, Room, Rooms};
use crate::session::Session;
use wusel_match::repeat::Repeat;
use crate::upscale::Upscale;
use crate::{audio, options, remembered, savegame, settings, table};
use noise::Noise;
use anyhow::Result;
use look::{Look, Under, Which};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, OnceLock};
use wgpu::TextureView;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use wusel_catalog::campaigns::Difficulty;
use wusel_catalog::{Description, MapList, Progress, Request};
use wusel_input::devices::Devices;
use wusel_input::draw::Image;
use wusel_input::input::Input;
use wusel_match::GameId;
use wusel_match::setup::{Device, Machine, Setup};
use wusel_menu::world::{Away, Door, Grounds, KeyHolder, KeyTeam, Land, Local, Memory, Net, Opening, Outcome, Picture, World};
use wusel_menu::{BESIDE, Menu, words::Say};
use wusel_net::{msg::Stand, secret::Waiting};
use wusel_ui::draw::{List, Pic};
use wusel_ui::geom::Rect;
use wusel_ui::node::{Id, LIVE, id};
use wusel_ui::render::Renderer;
use wusel_ui::screen::Screen;
use wusel_ui::text::{Faces, Fonts};
use wusel_ui::ui::Ui;

/// What the pages want from the client around them.
pub enum Act {
    /// The match begins: the pages go.
    Begin(Box<Begin>),
    Watch(PathBuf),
    /// The same from this second on.
    WatchFrom(PathBuf, u32),
    /// The same shortly before its end, where it stands still: they go back from there, and play on.
    Earlier(PathBuf),
    /// A savegame that somebody plays alone.
    Load(PathBuf),
    /// The settings changed the window.
    Display,
    /// What a button of the platform does.
    Platform(crate::menu::MenuAction),
    Fullscreen,
    /// Before the windows of other programs.
    Front,
    Screenshot,
    /// Somebody wants the help: keep a picture of what is there, then open it.
    Help,
    /// Somebody wants to tell the makers something: take the picture now, or (`before`) the one that was
    /// kept when the help was opened.
    Report { before: bool },
    /// Out of the match, back to the replay from which it goes on.
    ToReplay,
    /// The match below, which has ended, as a replay from this second on. A secret one that goes on without the people
    /// here: as it was 15 minutes ago ([`crate::later`]).
    Rewatch(u32),
    /// Show the system's window for folders or files.
    Choose(folders::Wanted),
    /// Put the system's pointer there.
    Pointer(f32, f32),
    /// The film this game begins with.
    Intro(GameId),
    /// This player has had enough of the match below.
    GiveUp(u8),
    /// The match below has ended, and they play it once more.
    Again,
    /// The match below has ended: away from it, or stay.
    Ended { leave: bool },
    /// The window with the statistics is small from now on (`world::Window::small`), or has to open at once.
    WindowSmall(bool),
    /// It goes back to its usual place.
    WindowBack,
    WindowAlways(bool),
    /// Whether they want to cheat in the match below.
    Cheats(bool),
    /// And whether they want its land in 3D.
    Solid(bool),
    /// What they say to cheats in the match below.
    Vote(bool),
    /// And about a secret one ([`crate::hosting`]).
    Secret(wusel_menu::SecretAct),
    /// This stands in the line of its chat then.
    Type(String),
    /// Save the match below under this name.
    SaveMatch(String),
    /// What somebody says who was about to leave it.
    Away(Away),
    /// Something for this player of the match below ([`cheating`]).
    Trick { player: u8, trick: String },
    Quit,
}

/// A match that begins, and who plays it here.
pub struct Begin {
    pub session: Session,
    /// Of Settlers IV.
    pub texture_set: u32,
    pub title: String,
    pub map: Option<PathBuf>,
    pub seats: Vec<table::Seat>,
    pub mission: Option<Mission>,
    /// Only to try a map: it leaves no replay and no autosaves.
    pub trial: bool,
}

/// The mission somebody plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Mission {
    pub campaign: String,
    pub id: String,
    pub difficulty: Option<Difficulty>,
}

/// What was read in the background.
enum Read {
    Described(PathBuf, Option<Description>),
    Economies(Vec<wusel_menu::world::Known>),
    /// The file here that is the map of the room, by its checksum.
    Same(u64, Option<PathBuf>),
}

/// A map, and the match it suggests. A mission of a campaign starts at once if
/// nobody else shall join.
struct Opened {
    map: HostMap,
    setup: Setup,
    mission: Option<Mission>,
    start: bool,
}

/// The match on a page that shows it in a frame: its picture, how large that is, and when the
/// next one is due.
struct Framed {
    view: TextureView,
    size: (u32, u32),
    next: f64,
}

/// Seconds between two pictures of the match in a frame. (The view glides slowly.)
const FRAMED: f64 = 1.0 / 30.0;
/// So long after the menu has opened no match is prepared for a frame: most people are on their
/// way to another page, and the pictures of the menu come first.
const SETTLED: f64 = 1.5;

/// What lies in the system's clipboard, for the page that offers it ([`Menu::wants_clipboard`]).
#[derive(Default)]
struct Clip {
    /// It was read since that page is open and the window in front.
    known: bool,
    /// Another program may take its time to hand it over: nobody waits for that.
    coming: Option<Receiver<String>>,
}

pub struct Home {
    pub menu: Menu,
    ui: Ui,
    look: Look,
    input: Input,
    paint: Renderer,
    pictures: pictures::Pictures,
    /// Those of the grounds of Settlers IV, and what draws them.
    lands: lands::Lands,
    card: Gpu,
    clip: Clip,
    /// Another look that is being drawn, and for how many pixels per unit.
    changing: Option<(Which, f32, Receiver<drawn::Drawn>)>,
    /// For which page, which game and whether with all maps the pictures of the next pages were asked for, see
    /// [`Self::look_ahead`].
    ahead: Option<(Id, Option<GameId>, bool)>,
    /// Those that are made, for the renderer.
    fresh: std::collections::VecDeque<(Pic, Image)>,
    /// Until its first picture is on the screen.
    opened: Option<std::time::Instant>,
    /// To be shown now, before what begins goes on.
    film: Option<Vec<PathBuf>>,
    /// Its music and clicks.
    noise: Option<Noise>,
    maps: MapList,
    pub rooms: Rooms,
    /// Rooms and friends, while somebody looks at them.
    browser: Option<Browser>,
    /// The map of the match being arranged.
    map: Option<HostMap>,
    mission: Option<Mission>,
    /// The map being read, and descriptions of others.
    workshop: generator::Workshop,
    shelf: library::Shelf,
    /// Texts of files somebody has dropped on the window.
    dropped: String,
    shell: shell::Shell,
    /// Where the first page leaves the most room for it, in a window of this size.
    roomy: Option<((u32, u32), (f32, f32))>,
    /// The match in a frame on the page.
    framed: Option<Framed>,
    minds: minds::Open,
    /// The map editor, if a map is open.
    bench: Option<Box<bench::Bench>>,
    drafting: Option<Receiver<Result<bench::Draft, String>>>,
    gpu: Gpu,
    format: wgpu::TextureFormat,
    keys: controls::Keys,
    opening: Option<Receiver<Result<Opened, String>>>,
    reading: Vec<Receiver<Read>>,
    /// The checksum of the room's map that was looked for here last; 0: none.
    sought: u64,
    kitchen: chains::Kitchen,
    /// Two armies that somebody wants to know about.
    arena: arena::Arena,
    /// The match begins in so many frames.
    starting: Option<(u8, Box<Setup>)>,
    /// As one in which somebody tries things.
    simulating: bool,
    /// And in which computer players play alone.
    testing: bool,
    /// First everybody chooses where he begins; that land being made, and that
    /// the match in `starting` is through with it.
    choosing: Option<Box<choosing::Choosing>>,
    preparing: Option<choosing::Preparing>,
    settled: bool,
    /// Who may come in as soon as a map is open.
    door_for: Option<Door>,
    /// The land of the open map, for the page on which places are set.
    surveying: Option<Receiver<Result<wusel_match::starts::Spots, String>>>,
    surveyed: u64,
    /// The page before "loading".
    before: &'static str,
    /// That page is there because the match of a room begins.
    begun: bool,
    acts: Vec<Act>,
    clock: f64,
    size: (u32, u32),
    /// What the platform asks, and the last answer.
    question: Option<crate::menu::Question>,
    answer: Option<(&'static str, u8)>,
    /// What is said about old matches before one begins.
    old: limits::Old,
    /// And about savegames of older versions.
    older: older::Older,
    /// The player's savegames elsewhere.
    remote_saves: Vec<crate::platform::RemoteSave>,
    /// So many savegames were written when they were read last, see [`Home::look_saves`].
    written: u32,
    saved: Option<Receiver<(Vec<wusel_menu::world::Save>, Vec<wusel_menu::world::Replay>)>>,
    /// Another account signs in.
    signing: Option<Receiver<Result<(), String>>>,
    /// A code for another machine comes, or is shown until then.
    code: platform::Code,
    /// Something of the account page is being done; what it says then.
    chore: Option<Receiver<Result<String, String>>>,
    /// The chat lines and the set-up of the room shown last.
    shown: Option<(Setup, usize)>,
    /// In a room of somebody else whose set-up has not come yet.
    arriving: bool,
    /// Another release that comes, or starts.
    release: release::Coming,
    reporting: reporting::Reporting,
    /// The system's window for folders is open.
    asked: Option<folders::Asked>,
    /// The games are searched for again.
    searching: Option<folders::Search>,
    looking: Option<sources::Looking>,
    asking: Option<sources::Asking>,
    taken: sources::Taken,
    /// A file that the player's browser loads.
    awaited: Option<waiting::Awaited>,
    /// Files that were no good.
    tried: Vec<std::path::PathBuf>,
    /// What was waited for the last time is known.
    recalled: bool,
    /// Everything is being copied beside the program.
    moving: Option<beside::Moving>,
    /// Where it was before, once somebody has been asked about it.
    old_place: Option<beside::Old>,
    /// The program is being installed or removed.
    working: Option<installing::Work>,
    /// The program that was installed, and where it keeps its things.
    installed: Option<PathBuf>,
    hands: Option<along::Hands>,
    along: Option<std::sync::mpsc::Receiver<along::Found>>,
    /// Copies of the games are being made or deleted.
    owning: Option<own::Work>,
    /// The game that is being set up, and why its finer pictures cannot be had.
    settling: Option<GameId>,
    finer_failed: Option<String>,
    /// When the pages were told how far that is.
    got: Option<std::time::Instant>,
    /// Everything is being put into one folder or file, or back.
    wrapping: Option<wrapping::Work>,
    tidying: Option<tidying::Work>,
    /// Whether the files of Settlers IV are as we know them is looked up.
    genuine: genuine::Looking,
    /// The window is there, with sound and devices.
    awake: bool,
    /// When (`clock`) the skin moves something the next time.
    lively: f64,
    /// When somebody touched something last.
    touched: f64,
    /// What the page about a newer version waits for.
    waits: newest::Waiting,
    /// The settings over a match ([`over`]), and the page under them: whoever goes back
    /// to it is done.
    below: Option<&'static str>,
    /// Files that were opened in the system.
    to_open: opened::Opened,
    /// That match.
    under: Under,
    /// A page with much on it is open, and whoever opened it sits near the screen.
    near: Option<bool>,
    places: Option<places::Places>,
    /// Then the memory that pictures needed on their way to the card is given back.
    untidy: f64,
    /// What the last picture of the pages covered.
    painted: Option<Rect>,
    /// What is behind the pages until there is a match, see [`Home::last_behind`].
    left: Option<Arc<Upscale>>,
    /// The last picture of the match that was left lies over everything, and so much of it is
    /// still to be seen (1: all).
    goes: Option<(Upscale, f32)>,
}

/// Whether a picture can be shown in a window of this size as it is: they have the same shape.
fn is_alike((w, h): (u32, u32), size: (u32, u32)) -> bool {
    let (a, b) = (u64::from(w) * u64::from(size.1), u64::from(h) * u64::from(size.0));
    a.abs_diff(b) * 50 <= a
}

/// The texts of the pages come from this client's catalogues, which have those
/// of `wusel-menu`, too.
fn say() -> Say {
    Rc::new(|key, with| {
        if let Some(who) = key.strip_prefix("opt-signals-of-") {
            let (n, text) = who.strip_suffix("-desc").map_or((who, "signals-of"), |n| (n, "signals-of-desc"));
            let who = crate::signals::person(&format!("{}{n}", crate::signals::SWITCH))?;
            return Some(crate::tr::format(text, &[("who", who.as_str().into())]));
        }
        // (some options speak of keys, which the player may have changed)
        let keys = if controls::speaks_of_keys(key) { controls::labels() } else { Vec::new() };
        let mut args: Vec<_> = with.iter().map(|(k, v)| (*k, crate::tr::Arg::from(*v))).collect();
        args.extend(keys.iter().map(|(k, v)| (*k, crate::tr::Arg::from(v))));
        let form = wusel_menu::words::numbered(&crate::tr::language(), key, with).filter(|k| crate::tr::has(k));
        let key = form.as_deref().unwrap_or(key);
        crate::tr::has(key).then(|| crate::tr::format(key, &args))
    })
}

/// Everything that is drawn like this has the same fonts.
fn fonts() -> Fonts {
    // (once: letters that some pages have read are there for the next ones)
    thread_local!(static ALL: Fonts = {
        let mut f = Fonts::default();
        f.add("regular", &include_bytes!("../../../../assets/fonts/LiberationSans-Regular.ttf")[..]);
        f.add("bold", &include_bytes!("../../../../assets/fonts/LiberationSans-Bold.ttf")[..]);
        f.add("chinese", &include_bytes!("../../../../assets/fonts/NotoSansSC-Subset.otf")[..]);
        f
    });
    ALL.with(Fonts::clone)
}

/// How much larger the values of `menu_size` make everything.
const SIZES: [f32; 4] = [0.8, 1.0, 1.25, 1.5];

/// As the player likes it on all pages.
fn screen((w, h): (u32, u32)) -> Screen {
    let size = SIZES.get(options::value("menu_size").max(0) as usize).copied().unwrap_or(1.0);
    let s = Screen::new(w as f32, h as f32).zoomed(size);
    match folders::scale() {
        _ if folders::phone() => s.touched(folders::density()),
        0.0 => s,
        scale if crate::setup::wanted() => {
            // (its window is as small on a large screen as on a small one, and its letters as the system wants them)
            let s = s.at_desk(scale);
            s.zoomed(size * (SETUP_UNIT * scale / s.unit()).max(1.0))
        }
        scale => s.at_desk(scale),
    }
}

/// Points of the system for a unit of the setup, at least.
const SETUP_UNIT: f32 = 0.62;

/// What [`remembered`] calls the memory of the pages.
const MENU: &str = "menu";

/// The match that was played last, for "once more".
fn last_setup() -> &'static Mutex<Option<Setup>> {
    static LAST: OnceLock<Mutex<Option<Setup>>> = OnceLock::new();
    LAST.get_or_init(Default::default)
}

/// Something else is played now that did not begin on the pages (a savegame, a replay, a map to try): "once more" would
/// begin the match before it.
pub(crate) fn forget_last() {
    *last_setup().lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The map of that match, if there is one.
fn last_ground() -> Option<PathBuf> {
    let known = last_setup().lock().unwrap_or_else(|e| e.into_inner()).is_some();
    settings::get().last_map.filter(|_| known)
}

/// What the pages show, read from the disk, and the pictures of the skin: what takes
/// longest before they can open.
pub struct Prepared {
    world: World,
    look: (Which, f32),
    under: Under,
    pictures: drawn::Drawn,
    /// Made there, too.
    paint: Option<Renderer>,
    /// The letters of the skin.
    letters: Option<Faces>,
    /// Only for a small window: no first page, and no maps.
    small: bool,
    /// The program has just begun: a newer version of it comes before everything else.
    newest: bool,
    /// So many savegames were written ([`savegame::written`]), and the options were these
    /// ([`options::version`]), when it was read.
    of: (u32, u32),
    /// The question about the ground may come soon.
    lands: lands::Lands,
}

impl Prepared {
    /// For a window that opens while a match goes on: nothing of this is left for its frames.
    fn small(self) -> Self {
        let (which, _) = self.look;
        Self { small: true, letters: Some(Faces::read(which.skin().fonts())), ..self }
    }

    /// For the start of the program: what is known about a newer version by now.
    fn with_newest(mut self) -> Self {
        crate::updater::wait();
        self.newest = true;
        self.world.update = gather::update();
        self.world.news = gather::news(&self.world.update);
        self
    }

    /// With what draws the pages, for whoever has no time for that later.
    fn with_paint(self, gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        Self { paint: Some(Renderer::new(&gpu.device, format)), ..self }
    }
}

/// The hour of the day: the village of the setup shows it.
fn hour() -> f32 {
    let now = jiff::ZonedDateTime::now();
    f32::from(now.hour()) + f32::from(now.minute()) / 60.0
}

impl Home {
    /// In any thread.
    pub fn prepare(size: (u32, u32)) -> Prepared {
        Self::prepare_with(size, Under::default(), Self::world, drawn::begin)
    }

    /// For the start of the program: with one game its own menu is the first that is seen, and with it
    /// come the pictures of its first question.
    fn prepare_first(gpu: &Gpu, size: (u32, u32)) -> Prepared {
        // (which game it is follows from the folders)
        #[cfg(target_os = "android")]
        crate::android::read_later();
        gather::settle_widelands();
        let one = Self::settle_the_only_game();
        let kept = settings::get();
        let s4 = Some(wusel_menu::world::tag(GameId::S4));
        let may = !kept.first_launch_done || kept.original.as_deref() == s4;
        let next = if kept.first_launch_done { may } else { one == Some(GameId::S4) };
        let strict = !options::own().custom && options::own().base == options::VANILLA;
        let offered = options::ground_is_open() && options::find("ground_set").is_some_and(options::offered);
        let mut lands = lands::Lands::default();
        if may && offered && !strict && wusel_match::files::folder(GameId::S4).is_some() {
            lands.begin(gpu);
        }
        let ready = Self::prepare(size);
        if next {
            lands.wait(lands::PATIENCE);
        }
        Prepared { lands, ..ready }
    }

    /// Nobody is asked which game they want when there is only one. As if they had chosen it, but the
    /// first start is not over with that (see `Menu::first_step`).
    fn settle_the_only_game() -> Option<GameId> {
        if settings::first_launch_done() || crate::setup::wanted() {
            return None;
        }
        let one = World { games: gather::games(), originals: gather::originals(), options: gather::options(), ..World::default() }.only_one()?;
        let tag = wusel_menu::world::tag(one);
        if settings::get().original.as_deref() != Some(tag) {
            settings::update(|s| s.original = Some(tag.into()));
        }
        Some(one)
    }

    /// For the settings over a match ([`Home::over_match`]): whoever waits for them does
    /// not wait for campaigns and savegames, too.
    /// In the menu of the original games they are those of this one.
    fn prepare_settings(size: (u32, u32), under: Under) -> Prepared {
        let world = || {
            // (what is set in the match is told in the words of the game: they are read here, where nobody waits)
            crate::my_start::titles();
            Self::settings()
        };
        Self::prepare_with(size, under, world, drawn::over_match)
    }

    /// The same for the savegames of a match.
    fn prepare_saves(size: (u32, u32), under: Under) -> Prepared {
        // (the campaigns: a savegame shows the picture of its mission)
        let world = || {
            let (campaigns, saves, world) = std::thread::scope(|s| {
                let campaigns = s.spawn(|| gather::campaigns(gather::language()));
                let saves = s.spawn(|| gather::saves(&[]));
                let world = Self::settings();
                (campaigns.join().unwrap_or_default(), saves.join().unwrap_or_default(), world)
            });
            let mut world = World { campaigns, saves, ..world };
            gather::previews(&mut world);
            world
        };
        Self::prepare_with(size, under, world, drawn::over_match)
    }

    fn prepare_with(size: (u32, u32), under: Under, world: fn() -> World, draw: fn(Which, Screen) -> drawn::Drawn) -> Prepared {
        #[cfg(target_os = "android")]
        crate::android::read_later();
        let unit = screen(size).unit();
        let begun = std::time::Instant::now();
        let of = (savegame::written(), options::version());
        let look = (Which::now(under), unit);
        let (mut world, pictures) = std::thread::scope(|s| {
            let pictures = s.spawn(|| {
                // (nobody has to draw what is made of the panels of a game)
                let all = match under.game.filter(|_| under.dressed) {
                    Some(game) => {
                        matching::prepare(game);
                        Default::default()
                    }
                    None => draw(look.0, screen(size)),
                };
                (all, begun.elapsed())
            });
            (world(), pictures.join())
        });
        let (pictures, drawn) = pictures.unwrap_or_default();
        log::info!("the menu is prepared after {:?}, its pictures after {drawn:?}", begun.elapsed());
        world.only = look.0.only(under);
        world.last = gather::last(&world.saves, world.only);
        Prepared { world, look, under, pictures, paint: None, letters: None, small: false, newest: false, of, lands: Default::default() }
    }

    /// What the pages with the options need. (The numbers of buildings and units belong to
    /// a match from its beginning.)
    fn settings() -> World {
        let mut world = World {
            version: online::VERSION.into(),
            rules: gather::rules(),
            language: gather::language(),
            can: gather::can(),
            games: gather::games(),
            originals: gather::originals(),
            no_access: folders::no_access(),
            campaign_preset: settings::get().campaign_preset.min(2) as usize,
            options: gather::options(),
            groups: gather::groups(),
            together: gather::together(wusel_options::TOGETHER),
            topics: gather::together(wusel_options::TOPICS),
            update: gather::update(),
            update_came: crate::updater::is_told(),
            update_waits: false,
            news_opens: newest::news_open(),
            home: settings::get().original.and_then(|t| gather::game_of(&t)),
            keeping: beside::keeping(false),
            installing: crate::setup::wanted().then(crate::setup::state),
            own_copies: own::offered(),
            edition: wrapping::offered(),
            places: tidying::offered(),
            report: reporting::world(),
            // (also over a match: what is remembered there is remembered with all the rest)
            memory: Memory::read(&remembered::get(MENU)),
            starts: crate::my_start::all(),
            ..World::default()
        };
        gather::presets(&mut world);
        world
    }

    fn world() -> World {
        let language = gather::language();
        // (somebody may have thousands of presets: nothing else waits for them)
        let mut world = std::thread::scope(|s| {
            let settings = s.spawn(Self::settings);
            World {
                power: gather::power(),
                first: !settings::first_launch_done(),
                one: tidying::one_now(),
                starts_over: crate::fresh::is_due(),
                ground_is_open: options::ground_is_open(),
                unsettled: settling::unsettled(),
                to_confirm: own::to_confirm(),
                put_off: own::is_put_off(),
                first_day: first_day::offered(),
                campaigns: gather::campaigns(language),
                progress: progress(),
                numbers: gather::numbers(language),
                generator: generator::world(Default::default()),
                last: None,
                saves: gather::saves(&[]),
                replays: gather::replays(),
                minds: minds::all(),
                modes: gather::modes(),
                modes_folder: Some(gather::modes_folder()),
                recent: bench::recent(),
                extra: crate::platform::get().main_button(),
                plans: remembered::plans(),
                ..settings.join().unwrap_or_else(|e| std::panic::resume_unwind(e))
            }
        });
        world.last = gather::last(&world.saves, None);
        gather::previews(&mut world);
        (world.online.service, world.online.account) = (gather::service(), gather::account());
        let name = crate::platform::own_name();
        world.people = vec![Local { seat: 0, name, device: Device::Mouse }];
        world.news = gather::news(&world.update);
        world.welcome = ["auto_updates", "desktop_entry", "show_changelog", "crash_reports"].map(String::from).into();
        let kept = settings::get();
        world.last_map = kept.last_map;
        world.maps_folder = gather::own_maps().into_iter().next();
        world.last_tribe = kept.last_tribe.unwrap_or_default();
        world
    }

    /// `window`: there is one, with devices and sound. Else it is a test or a
    /// picture.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32), window: bool) -> Result<Self> {
        Self::with(gpu, format, size, window, Self::prepare_first(gpu, size))
    }

    pub fn with(gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32), window: bool, ready: Prepared) -> Result<Self> {
        let mut world = ready.world;
        if ready.of.1 != options::version() {
            // (read during a match, which had the rules of its mission or its host)
            world.options = gather::options();
        }
        let keys = controls::Keys::new();
        let bindings = controls::of_pages(&keys.changes);
        let newest = ready.newest && crate::updater::comes_first() && world.installing.is_none();
        let under = Under { before: newest, ..ready.under };
        let look = Look::new(screen(size).unit(), under);
        // (they belong together: a menu that looks like one game and lists the matches of another helps nobody)
        if !look.is_fixed() {
            let only = look.which.only(under);
            if world.only != only && !newest {
                log::warn!("the menu was prepared for {:?} and is {:?} now", ready.look.0, look.which);
            }
            world.only = only;
            world.last = gather::last(&world.saves, only);
        }
        let mut fonts = fonts();
        let pictures = match ready.look == (look.which, look.unit) && !ready.under.dressed {
            _ if look.is_fixed() => drawn::Drawn { now: look.skin.packed(), ..Default::default() },
            true => {
                ready.letters.into_iter().for_each(|l| fonts.take(l));
                ready.pictures
            }
            // (the window has another size now)
            false => drawn::begin(look.which, screen(size)),
        };
        let mut ui = Ui::with_pictures(look.skin.clone(), pictures.now, fonts, screen(size));
        for (name, large) in pictures.first {
            ui.give(&name, large);
        }
        ui.language = crate::tr::language();
        ui.done_word = tr!("page-ok");
        let mut home = Self {
            menu: Menu::new(world, say()),
            ui,
            look,
            input: Input::new(Devices::simulated(), bindings, folders::phone()),
            paint: ready.paint.unwrap_or_else(|| Renderer::new(&gpu.device, format)),
            pictures: Default::default(),
            lands: ready.lands,
            card: gpu.clone(),
            clip: Clip::default(),
            changing: None,
            fresh: Default::default(),
            opened: Some(std::time::Instant::now()),
            film: None,
            noise: None,
            maps: if ready.small { MapList::none() } else { MapList::start(maps_to_read()) },
            rooms: Rooms::default(),
            browser: None,
            map: None,
            mission: None,
            workshop: Default::default(),
            shelf: library::Shelf::open(),
            dropped: String::new(),
            shell: shell::Shell::new(gpu.clone(), format),
            roomy: None,
            framed: None,
            minds: None,
            bench: None,
            drafting: None,
            gpu: gpu.clone(),
            format,
            keys,
            opening: None,
            reading: Vec::new(),
            sought: 0,
            kitchen: Default::default(),
            starting: None,
            simulating: false,
            testing: false,
            arena: Default::default(),
            choosing: None,
            preparing: None,
            settled: false,
            door_for: None,
            surveying: None,
            surveyed: 0,
            before: "start",
            begun: false,
            acts: Vec::new(),
            clock: 0.0,
            size,
            question: None,
            answer: None,
            old: Default::default(),
            older: Default::default(),
            remote_saves: Vec::new(),
            written: ready.of.0,
            saved: None,
            signing: None,
            code: Default::default(),
            chore: None,
            shown: None,
            arriving: false,
            release: Default::default(),
            reporting: Default::default(),
            asked: folders::left_open(),
            searching: None,
            looking: None,
            asking: None,
            taken: Default::default(),
            awaited: None,
            tried: Vec::new(),
            recalled: false,
            moving: None,
            working: None,
            installed: None,
            hands: None,
            along: None,
            owning: None,
            settling: None,
            finer_failed: None,
            got: None,
            old_place: None,
            wrapping: None,
            tidying: None,
            genuine: genuine::Looking::default(),
            awake: false,
            lively: 0.0,
            touched: 0.0,
            waits: Default::default(),
            below: None,
            to_open: opened::Opened::default(),
            under,
            near: None,
            places: places::Places::wanted(),
            untidy: f64::INFINITY,
            painted: None,
            left: None,
            goes: None,
            ahead: None,
        };
        // (the place that was free for the match before)
        let there = home.last_behind(size);
        home.roomy = there.and_then(|(_, at)| Some((size, at?)));
        for (pic, i) in home.menu.take_pictures() {
            home.ui.picture(pic, i.w as f32, i.h as f32);
            home.paint.set(&gpu.device, &gpu.queue, pic, i.w, i.h, &i.rgba);
        }
        if ready.small {
            home.menu.begin_unseen();
            home.fit();
        } else {
            home.menu.world.dresses = true;
            home.menu.world.getting = home.getting();
            home.look_lands();
            match newest {
                true => home.menu.open(&mut home.ui, "update"),
                false => home.open_first(),
            }
            home.fit();
            home.release_came_back();
        }
        home.look_along();
        if window {
            home.wake();
            home.complete_copies();
            home.resume_settling();
            seen::names_ahead();
        }
        Ok(home)
    }

    fn open_first(&mut self) {
        let w = &self.menu.world;
        let page = match () {
            _ if w.installing.is_some() => "setup",
            // nothing else makes sense without them, and whoever comes for the first
            // time hears why one of them cannot be played
            _ if w.own_copies.is_some() && (w.have().is_empty() || w.first && !w.put_off) => "bought",
            _ if w.have().is_empty() || w.first && w.games.iter().any(|g| g.problem.is_some()) => "files",
            _ if w.first => return self.menu.first_step(&mut self.ui),
            _ => self.menu.opening(),
        };
        self.menu.open(&mut self.ui, page);
    }

    /// The pictures of the question about the ground: there at once when they are, for the page comes
    /// with them or not at all.
    fn look_lands(&mut self) {
        if self.menu.wants_grounds() {
            self.lands.begin(&self.card);
        }
        if self.lands.is_coming() && self.menu.world.grounds == Grounds::Away {
            self.menu.world.grounds = Grounds::Coming;
        }
        let Some(made) = self.lands.take() else { return };
        let now = if made.is_some() { Grounds::There } else { Grounds::Never };
        for (n, i) in (0u8..).zip(made.into_iter().flatten()) {
            let pic = Picture::Ground(n).id();
            lands::hand_over(&mut self.ui, pic, &i);
            self.paint.set(&self.gpu.device, &self.gpu.queue, pic, i.w, i.h, &i.rgba);
        }
        self.menu.grounds(&mut self.ui, now);
    }

    /// The window is to be seen: with sound and controllers from now on.
    pub fn wake(&mut self) {
        if !std::mem::replace(&mut self.awake, true) {
            // (before the next match somebody may be asked about the old ones)
            crate::replay::space::look_ahead();
        }
        self.input.devices.set_pads(settings::get().controller);
        self.sound_like_the_look();
    }

    /// Another look may be that of another game.
    pub(super) fn sound_like_the_look(&mut self) {
        if self.awake && !self.noise.as_ref().is_some_and(|n| n.fits(self.look.which)) {
            // (the old one ends first: there is one device)
            self.noise = None;
            self.noise = Noise::of(self.look.which, self.menu.is_quiet());
        }
    }

    /// Pages over a match of this game that runs. (It has the music, so no [`Home::wake`].)
    pub fn over_match(&mut self, what: over::Goal, game: Option<GameId>) {
        self.input.devices.set_pads(settings::get().controller);
        self.menu.world.over = game;
        self.under = what.under(game);
        self.below = Some(self.menu.page());
        match what {
            over::Goal::Settings => {
                self.in_match();
                self.open("options");
            }
            over::Goal::Help(help) => {
                self.in_match();
                self.keep_picture(help.window);
                self.menu.world.chains = help.all;
                let all = (0..).zip(help.pictures).filter_map(|(n, i)| Some((n, i?)));
                for (n, i) in all {
                    let Some(sight) = self.menu.world.lookup.as_mut().and_then(|l| l.seen.get_mut(n)) else { break };
                    sight.pictured = true;
                    let pic = Picture::Seen(n).id();
                    self.ui.picture(pic, i.w as f32, i.h as f32);
                    self.fresh.push_back((pic, i));
                }
                self.menu.open_help(&mut self.ui);
            }
            over::Goal::Statistics => {
                self.menu.refresh(&mut self.ui);
                self.open("result");
            }
            over::Goal::Cheats => {
                self.menu.world.bare = true;
                self.menu.refresh(&mut self.ui);
                self.menu.ask_cheats(&mut self.ui);
            }
            over::Goal::Commands(all) => {
                self.menu.world.commands = all;
                self.menu.refresh(&mut self.ui);
                self.open("commands");
            }
            over::Goal::Vote(vote) => {
                self.menu.world.vote = Some(vote);
                self.menu.refresh(&mut self.ui);
                self.open("vote");
            }
            over::Goal::Secret(ask) => {
                self.menu.world.bare = true;
                self.menu.refresh(&mut self.ui);
                self.menu.ask_secret(&mut self.ui, &ask);
            }
            over::Goal::Falls { all } => {
                self.menu.world.bare = true;
                self.menu.refresh(&mut self.ui);
                self.menu.ask_fall(&mut self.ui, all);
            }
            over::Goal::PlayOn => {
                self.menu.world.bare = true;
                self.menu.refresh(&mut self.ui);
                self.menu.ask_play_on(&mut self.ui);
            }
            over::Goal::Solid(needs) => {
                self.menu.world.bare = true;
                self.menu.refresh(&mut self.ui);
                self.menu.ask_solid(&mut self.ui, needs.told());
            }
            over::Goal::Saves { load } => self.menu.open_saving(&mut self.ui, load),
            over::Goal::Leave { note, save, .. } => {
                self.menu.world.bare = true;
                self.menu.refresh(&mut self.ui);
                self.menu.ask_leaving(&mut self.ui, &note, save);
            }
            over::Goal::Chains { all, house, beside: [x, y, w, h], .. } => {
                let tribe = all.tribes.first().copied();
                self.menu.world.chains = *all;
                match house.as_deref().filter(|_| w > 0.0) {
                    Some(house) => self.menu.open_house(&mut self.ui, house, Rect::new(x, y, w, h)),
                    None => self.menu.open_chains(&mut self.ui, tribe, house.as_deref()),
                }
            }
            over::Goal::Report { coming, .. } => self.open_report(coming),
        }
    }

    /// What the options have to know of the match.
    fn in_match(&mut self) {
        self.menu.world.keeping = beside::keeping(true);
    }

    pub fn ask_give_up(&mut self, player: u8) {
        self.menu.ask_give_up(&mut self.ui, player);
    }

    /// Whoever came for them has left them.
    pub fn is_done(&self) -> bool {
        // (only an answer ends a question)
        !self.menu.world.bare && self.menu.world.ended.is_none() && self.below.is_some_and(|page| page == self.menu.page() || self.menu.page() == "start")
    }

    /// The first page, and nothing going on.
    pub fn at_beginning(&self) -> bool {
        self.menu.page() == "start" && self.bench.is_none() && self.question.is_none() && self.opening.is_none() && self.rooms.room.is_none() && !self.rooms.busy()
    }

    /// Straight to a page.
    pub fn open(&mut self, page: &str) {
        self.menu.open(&mut self.ui, page);
    }

    /// A match has ended.
    pub fn result(&mut self, outcome: Outcome, mission: Option<Mission>) {
        self.menu.world.progress = progress();
        self.mission = mission;
        let next = outcome.won == Some(true) && self.mission_after().is_some();
        self.menu.show_result(&mut self.ui, Outcome { next, ..outcome });
    }

    /// Something did not work.
    pub fn error(&mut self, text: &str) {
        if let Some(desk) = self.desk() {
            return desk.message(text);
        }
        self.loaded();
        self.menu.error(&mut self.ui, text);
    }

    /// What a launcher or an invitation asked for.
    pub fn launch(&mut self, intent: &crate::menu::LaunchIntent) {
        use crate::menu::LaunchIntent as I;
        self.leave_bench();
        match intent {
            I::Join(t) => self.join(t.clone()),
            I::Watch(t) => self.watch_room(t.clone()),
            I::Open(file) => self.open_file(file.clone()),
            I::Host => match self.rooms.host_again(crate::platform::get().host_visibility()) {
                Ok(true) => self.connecting(Ok(())),
                Ok(false) => self.open("free"),
                Err(e) => self.error(&format!("{e:#}")),
            },
        }
    }

    /// The host of a match has gone back to a replay that is not here yet.
    pub fn wait_for(&mut self, room: Room) {
        self.rooms.room = Some(room);
        self.news(News::Opened);
    }

    /// For the videos of Settlers IV, if it is that game that is heard.
    pub fn audio_mut(&mut self) -> Option<&mut audio::Audio> {
        self.noise.as_mut()?.four()
    }

    /// Others may be waiting for this device.
    pub fn in_room(&self) -> bool {
        self.rooms.room.is_some() || self.rooms.busy()
    }

    /// Whether somebody reads a briefing aloud now, and whether anybody can.
    fn hear_reader(&mut self) {
        let speaking = self.noise.as_ref().is_some_and(|n| n.is_speaking());
        let w = &mut self.menu.world;
        let now = (speaking, noise::speaks(self.look.which));
        if now != (w.speaking, w.can.speak) {
            (w.speaking, w.can.speak) = now;
            self.menu.refresh(&mut self.ui);
        }
    }

    fn click(&mut self) {
        if let Some(n) = &mut self.noise {
            n.click();
        }
    }

    /// The game whose pointer the pages have.
    pub fn pointer(&self) -> Option<GameId> {
        match self.look.which {
            Which::Glass(g, _) => Some(g),
            Which::Village | Which::Plain => None,
        }
    }

    pub fn mute(&mut self, on: bool) {
        if let Some(n) = &mut self.noise {
            n.mute(on);
        }
    }

    /// The field that somebody types in without our own keys on the screen.
    pub fn entry(&self) -> Option<wusel_input::entry::Field> {
        if self.at_bench() {
            return self.bench.as_ref()?.desk.wanted_entry();
        }
        if self.is_choosing() {
            return self.choosing.as_ref()?.entry();
        }
        self.ui.wanted_entry()
    }

    /// So many pixels at the lower edge of the window are under that keyboard.
    pub fn covered(&mut self, pixels: u32) {
        self.ui.covered(pixels as f32);
        if let Some(b) = &mut self.bench {
            b.desk.covered(pixels as f32);
        }
        if let Some(c) = &mut self.choosing {
            c.covered(pixels, self.size.1);
        }
    }

    pub fn window_event(&mut self, event: &WindowEvent) {
        if let (WindowEvent::CursorLeft { .. }, Some(c)) = (event, &mut self.choosing) {
            c.left_window();
        }
        if matches!(event, WindowEvent::KeyboardInput { .. } | WindowEvent::CursorMoved { .. } | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } | WindowEvent::Touch(_)) {
            self.touched = self.clock;
        }
        match self.desk() {
            Some(desk) => desk.window_event(event),
            None => self.input.devices.window_event(event),
        }
    }

    /// The same while a film is shown, which takes everything for itself: whether this ends it.
    pub fn is_pressed(&mut self, event: &WindowEvent) -> bool {
        self.input.devices.window_event(event);
        self.input.devices.poll().iter().any(|e| crate::video::ends_it(&e.kind))
    }

    pub fn device_event(&mut self, id: DeviceId, event: &DeviceEvent) {
        match self.desk() {
            Some(desk) => desk.device_event(id, event),
            None => self.input.devices.device_event(id, event),
        }
    }

    /// One frame: what people did, what has come from elsewhere, what to do
    /// about both.
    pub fn frame(&mut self, dt: f32, size: (u32, u32)) -> Vec<Act> {
        self.clock += f64::from(dt);
        options::use_cores();
        self.size = size;
        // (the picture before this one was seen)
        if self.menu.world.first && self.awake && self.menu.tells_own_doings() {
            crate::crash::told();
        }
        if let Some((_, part)) = &mut self.goes {
            // (however long the first picture of the pages took: nobody has seen that)
            *part -= dt.min(FRAME_AT_MOST) / GOES;
        }
        if let Some(n) = &mut self.noise {
            if !self.menu.is_quiet() {
                n.begin_music();
            }
            n.keep_up();
        }
        self.hear_reader();
        self.ui.hour = hour();
        self.fit();
        let changed = self.changing.is_some();
        self.change_look(screen(size));
        if changed && self.changing.is_none() {
            // (somebody may have chosen another one meanwhile)
            self.change_look(screen(size));
        }
        self.menu.look_comes(&mut self.ui, self.changing.is_some());
        if self.at_bench() {
            self.look();
            self.work(dt);
            return std::mem::take(&mut self.acts);
        }
        self.look_choosing();
        if self.is_choosing() {
            self.look();
            self.choose(dt);
            return std::mem::take(&mut self.acts);
        }
        for e in self.ui.run(&mut self.input, self.clock) {
            // (whoever has a controller is known by what it does)
            self.touched = self.clock;
            self.menu.event(&mut self.ui, &e);
        }
        self.menu.follow_hand(&mut self.ui);
        for (seat, heard) in self.ui.take_heard() {
            self.heard(seat, heard);
        }
        self.look_bench();
        self.look_opened();
        self.look();
        // answers may ask for more
        for _ in 0..8 {
            let all = self.menu.take();
            if all.is_empty() {
                break;
            }
            for out in all {
                self.serve(out);
            }
        }
        self.go_on();
        // (another page may be open now)
        self.fit();
        self.look_ahead();
        match self.shows_match() {
            // (its last picture is there; to read the match again would take the time of the first frames)
            Some(_) if self.is_coming() => {}
            Some(view) => {
                // (looked at until the match is there: what comes and goes on the page later moves nothing)
                let known = self.shell.is_there() && self.roomy.is_some_and(|r| r.0 == view.size);
                if !known && !view.framed && self.menu.page() == "start" && self.menu.top() == wusel_ui::node::id("start") {
                    let (all, taken) = (self.ui.screen(), self.ui.places());
                    let at = shell::roomiest(taken.into_iter().map(|p| p.1), (all.w, all.h));
                    self.roomy = at.map(|at| (view.size, at)).or(self.roomy);
                }
                self.shell.window = self.look.skin.window().or(self.roomy.map(|r| r.1));
                let ready = self.maps.done && (!view.framed || self.clock > SETTLED && !self.is_drawing());
                // (guests or not: the menu of one game shows that game)
                self.shell.go_on(dt, &self.menu.world.maps, ready, view, self.menu.world.only);
            }
            // (what is needed for a match that begins is given back at once, see `window::begin`)
            None => self.shell.rest(dt, self.starting.is_some()),
        }
        if !self.shell.is_there() && self.framed.take().is_some() {
            self.ui.set_live(None, 0.0);
            self.paint.remove(LIVE);
        }
        if self.clock > self.untidy {
            self.untidy = f64::INFINITY;
            crate::memory::give_back();
        }
        for pic in self.ui.take_wanted() {
            match self.menu.picture(pic) {
                Some(Picture::Generated(n)) => self.generated_picture(pic, n),
                Some(Picture::Symmetry(game, choice)) => self.symmetry_picture(pic, &game, &choice),
                Some(Picture::Offer(id)) => self.offered_picture(pic, &id),
                Some(Picture::Report) => self.report_picture(pic),
                // (they are there before anybody can see them, and stay: see `lands::hand_over`)
                Some(Picture::Ground(_)) => {}
                Some(Picture::Land(_)) => {
                    if let Some(map) = &self.map {
                        let repeat = self.menu.world.setup.as_ref().map(|s| s.repeat.clone()).unwrap_or_default();
                        self.pictures.want_land(pic, map.clone(), repeat);
                    }
                }
                Some(Picture::Repeated { path, across, down, mirrored, .. }) => {
                    let repeat = self.menu.world.setup.as_ref().map(|s| s.repeat.clone()).unwrap_or_default();
                    let repeat = Repeat { across, down, mirrored, ..repeat };
                    match (path, &self.map) {
                        (Some(path), _) => self.pictures.want_repeated(pic, path, repeat),
                        (None, Some(map)) => self.pictures.want_land(pic, map.clone(), repeat),
                        _ => {}
                    }
                }
                Some(what) => self.pictures.want(&self.gpu, pic, &what, &self.menu.world.campaigns),
                None => {}
            }
        }
        if !self.ui.take_sounds().is_empty() {
            self.click();
        }
        std::mem::take(&mut self.acts)
    }

    /// Asks for the pictures of the pages that somebody may open next, once for every page and game, and when the maps are
    /// known.
    fn look_ahead(&mut self) {
        // (a small memory has no room for what may never be seen)
        if self.changing.is_some() || !crate::memory::is_plenty() {
            return;
        }
        let now = (self.menu.top(), self.menu.world.only, self.menu.world.maps_done);
        if self.ahead != Some(now) {
            self.ahead = Some(now);
            let pics = self.menu.pictures_ahead();
            self.ui.ahead(pics);
        }
    }

    /// Seconds until the picture has to be drawn again; 0: now.
    pub fn due(&self) -> f64 {
        let view = self.shows_match();
        let behind = view.is_some_and(|v| !v.framed);
        let always = self.at_bench() || self.is_choosing() || behind || self.starting.is_some() || !self.fresh.is_empty();
        if always {
            return 0.0;
        }
        let framed = match view {
            Some(_) if self.shell.is_there() => self.framed.as_ref().map_or(self.clock, |f| f.next),
            _ => f64::INFINITY,
        };
        self.ui.due().min(self.lively.min(framed).min(self.arena.due()) - self.clock).max(0.0)
    }

    /// Seconds that may pass before somebody looks at the controllers again, and what has come from
    /// elsewhere. (Mouse, keys and fingers wake the program themselves.)
    pub fn rest(&self) -> f64 {
        if self.input.devices.pads().next().is_some() { 1.0 / 60.0 } else { 0.05 }
    }

    /// The menu begins: with the look it has, not with that of the page before it ([`Under::before`]). True: that is still
    /// being drawn.
    pub(super) fn look_of_the_menu(&mut self) -> bool {
        if !std::mem::take(&mut self.under.before) {
            return false;
        }
        self.change_look(self.ui.screen());
        self.changing.is_some()
    }

    /// Another look, or this one for another size of the screen. It is drawn beside the pages,
    /// for seconds on a phone, and until then they stay as they are.
    fn change_look(&mut self, s: Screen) {
        let Some((which, for_unit, drawing)) = &self.changing else {
            if let Some(which) = self.look.next(s.unit(), self.under) {
                let (to, from) = std::sync::mpsc::channel();
                std::thread::spawn(move || to.send(drawn::begin(which, s)));
                self.changing = Some((which, s.unit(), from));
            }
            return;
        };
        let drawn = match drawing.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            drawn => drawn.unwrap_or_default(),
        };
        self.look = Look::of(*which, *for_unit, self.under);
        let only = self.look.which.only(self.under);
        if std::mem::replace(&mut self.menu.world.only, only) != only {
            self.menu.world.last = gather::last(&self.menu.world.saves, only);
            // (another game has another picture)
            self.left = None;
            self.paint.remove(LEFT);
        }
        self.sound_like_the_look();
        self.changing = None;
        self.ui.put_on(self.look.skin.clone(), drawn.now);
        for (name, large) in drawn.first {
            self.ui.give(&name, large);
        }
        if let Some(b) = &mut self.bench {
            b.desk.wear(self.look.skin.clone());
        }
        // (some options are for some looks only)
        self.menu.world.options = gather::options();
        self.menu.refresh(&mut self.ui);
    }

    /// Another look is still to come.
    fn is_drawing(&self) -> bool {
        self.changing.is_some()
    }

    /// The page in the size it needs on this screen.
    fn fit(&mut self) {
        let s = wusel_menu::first::screen(self.menu.page(), screen(self.size));
        // (as long as it is open it keeps its size)
        // (in a menu whose pages all have the same frame the help is as large as the others)
        let four = self.menu.world.only == Some(GameId::S4) && ["help", "book"].contains(&self.menu.page());
        let one_of_many = self.menu.world.lookup.is_none() && (four || self.menu.page() == "help" && self.look.skin.theme().same_frame);
        let much = ["chains", "help", "book", BESIDE].contains(&self.menu.page()) && !one_of_many;
        self.near = much.then(|| self.near.unwrap_or_else(wusel_input::devices::is_near));
        self.ui.set_screen(if self.near == Some(true) { s.nearby() } else { s });
    }

    /// The picture of the match that was left still fades: nothing else is begun meanwhile.
    pub(super) fn is_coming(&self) -> bool {
        self.goes.as_ref().is_some_and(|g| g.1 > 0.0)
    }

    /// The look leaves room for a match behind the pages or in a frame on this one, and the
    /// player wants one: how large it is. (Not while another one begins: that needs all there is.)
    fn shows_match(&self) -> Option<shell::View> {
        // (one that has just been made opens after this frame)
        let begins = self.starting.is_some() || self.acts.iter().any(|a| matches!(a, Act::Begin(_)));
        let wanted = self.below.is_none() && options::on("menu_match") && crate::memory::is_plenty() && !begins;
        match () {
            _ if !wanted => None,
            _ if self.ui.live() => Some(shell::View { size: self.size, framed: false }),
            _ => self.ui.live_at().map(|at| shell::View { size: (at.w.round().max(1.0) as u32, at.h.round().max(1.0) as u32), framed: true }),
        }
    }

    /// The next picture of the match in its frame, if it is due.
    fn draw_framed(&mut self, gpu: &Gpu, view: shell::View) {
        let Some(size) = self.shell.size(view) else { return };
        let same = self.framed.take().filter(|f| f.size == size);
        let mut framed = same.unwrap_or_else(|| {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("match in a frame"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let picture = texture.create_view(&Default::default());
            self.paint.set_view(&gpu.device, LIVE, &picture, size.0, size.1);
            Framed { view: picture, size, next: self.clock }
        });
        if self.clock >= framed.next && self.shell.render(&framed.view, view) {
            // (not faster after a pause)
            framed.next = (framed.next + FRAMED).max(self.clock + FRAMED / 2.0);
            self.ui.set_live(Some(size), self.shell.light());
        }
        self.framed = Some(framed);
    }

    fn look_clipboard(&mut self) {
        self.menu.done_long_enough(&mut self.ui);
        let wanted = self.menu.wants_clipboard();
        if !wanted {
            self.clip.known = false;
        } else if !self.clip.known && self.clip.coming.is_none() {
            let (send, coming) = std::sync::mpsc::channel();
            let read = move || _ = send.send(crate::outside::paste());
            self.clip = Clip { known: true, coming: std::thread::Builder::new().name("clipboard".into()).spawn(read).ok().map(|_| coming) };
        }
        match self.clip.coming.as_ref().map(|c| c.try_recv()) {
            None | Some(Err(std::sync::mpsc::TryRecvError::Empty)) => return,
            Some(Ok(text)) if wanted => self.menu.clipboard(&mut self.ui, &text, generator::of_text),
            Some(_) => {}
        }
        self.clip.coming = None;
    }

    /// What has come from the threads and the network.
    fn look(&mut self) {
        let mut changed = false;
        self.look_lands();
        self.look_clipboard();
        for (pic, i) in self.pictures.take() {
            if i.w == 0 {
                self.menu.no_picture(&mut self.ui, pic);
                continue;
            }
            self.ui.lend(pic, i.w as f32, i.h as f32);
            self.ui.land(pic, &i);
            self.fresh.push_back((pic, i));
        }
        if self.maps.poll() {
            let w = &mut self.menu.world;
            // (when they are read again, the old list stays until the new one is
            // complete)
            if self.maps.done || self.maps.listed && !w.maps_listed || w.maps.len() < self.maps.maps.len() {
                w.maps.clone_from(&self.maps.maps);
                gather::lacking(&mut w.maps, &w.campaigns);
                (w.maps_done, w.maps_listed) = (self.maps.done, self.maps.listed);
                gather::previews(w);
                w.origins = sources::origins(&self.shelf.library, &w.maps);
                changed = true;
            }
            self.compare_maps();
            if self.maps.done && self.sought != 0 && self.menu.world.same_map.is_none() {
                // it was looked for before all maps were read
                self.menu.world.setup.as_ref().map(|s| s.map.clone()).into_iter().for_each(|m| self.seek_map(m));
            }
        }
        changed |= self.look_saves();
        self.look_older();
        if let Some(m) = self.opening.as_ref().and_then(|r| r.try_recv().ok()) {
            self.opening = None;
            self.map_read(m);
        }
        let mut read = Vec::new();
        self.reading.retain(|r| match r.try_recv() {
            Ok(x) => {
                read.push(x);
                false
            }
            Err(e) => e == std::sync::mpsc::TryRecvError::Empty,
        });
        for r in read {
            match r {
                Read::Described(path, d) => self.menu.described(&mut self.ui, &path, d),
                Read::Same(sum, path) => {
                    self.menu.world.same_map = path.map(|p| (sum, p));
                    changed = true;
                }
                Read::Economies(all) => {
                    all.into_iter().for_each(|k| self.menu.world.chains.learn(k));
                    changed = true;
                }
            }
        }
        if let Some(land) = self.surveying.as_ref().and_then(|r| r.try_recv().ok()) {
            self.surveying = None;
            self.surveyed += 1;
            let picture = self.surveyed;
            let land = land.map(|spots| Land { spots: Arc::new(spots), picture });
            self.menu.land(&mut self.ui, land);
        }
        changed |= self.look_arena();
        self.look_drafts();
        self.look_dropped();
        self.look_release();
        changed |= self.look_generator();
        changed |= self.look_library();
        changed |= self.look_sources();
        changed |= self.look_beside();
        changed |= self.look_setup();
        changed |= self.look_own();
        changed |= self.look_settling();
        changed |= self.look_edition();
        changed |= self.look_places();
        changed |= self.look_report();
        changed |= self.look_keys();
        let stand = match () {
            // (while a match comes nobody loads it yet, and they still have all their time for that)
            _ if self.menu.page() == "loading" && !self.begun => Stand::Loading,
            _ if self.clock - self.touched > AWAY => Stand::Away,
            _ => Stand::There,
        };
        let chooses = self.menu.is_choosing();
        if let Some(room) = &mut self.rooms.room {
            room.stand(stand, chooses);
        }
        while let Some(news) = self.rooms.poll() {
            self.news(news);
            changed = true;
        }
        if self.show_room() {
            changed = true;
            self.arrived();
        }
        changed |= self.look_show();
        changed |= self.look_begun();
        self.ask_again();
        self.look_folder();
        self.look_games();
        self.look_account();
        self.look_code();
        self.look_chore();
        self.look_editor();
        if let Some(b) = &mut self.browser {
            b.update();
            if let Some(note) = b.note.take() {
                self.ui.notify(&note, 5.0);
            }
            let mut online = self.menu.world.online.clone();
            gather::rooms(b, &mut online);
            if online != self.menu.world.online {
                self.menu.world.online = online;
                changed = true;
                if matches!(self.menu.world.online.state, Net::Failed(_)) {
                    self.asks_name_again();
                }
            }
        }
        changed |= self.look_update();
        if changed {
            self.menu.refresh(&mut self.ui);
        }
    }

    /// The set-up and the chat of the room, if they are not on the page yet.
    fn show_room(&mut self) -> bool {
        let Some(room) = &self.rooms.room else { return false };
        let Some(setup) = room.setup() else { return false };
        let code = room.code().map(str::to_owned);
        let w = &mut self.menu.world;
        if let Some(closed) = room.closed() {
            // (nothing is arranged there: who plays where stands in the savegame)
            let opening = Some(opening(closed, setup, room.machine() == 0));
            let address = code.as_deref().is_some_and(crate::lan::is_address);
            let door = if address { (code, None) } else { (None, code) };
            let known = w.opening == opening && (&w.lobby.address, &w.lobby.code) == (&door.0, &door.1);
            w.machine = room.machine();
            (w.opening, (w.lobby.address, w.lobby.code)) = (opening, door);
            return !known;
        }
        if w.opening.is_some() && setup.places.is_empty() {
            // (it is open, and the match comes)
            return false;
        }
        let known = self.shown.as_ref().is_some_and(|(s, n)| s == setup && *n == room.chat().len());
        let w = &mut self.menu.world;
        let (stands, chooses) = room.stands();
        let stands: Vec<_> = stands.into_iter().map(|(n, s)| (n, shown_as(s))).collect();
        let known = known && w.lobby.stands == stands && w.lobby.chooses == chooses;
        (w.lobby.stands, w.lobby.chooses) = (stands, chooses);
        if known && (w.lobby.code == code || w.lobby.address == code) {
            return false;
        }
        self.shown = Some((setup.clone(), room.chat().len()));
        if w.setup.as_ref().is_some_and(|s| s.repeat != setup.repeat || s.rules() != setup.rules()) {
            // (more people have come, and the land has grown; or other tribes are to play)
            self.menu.forget_land();
        }
        let w = &mut self.menu.world;
        (w.setup, w.machine) = (Some(setup.clone()), room.machine());
        let other = (w.machine > 0 && self.sought != setup.map.checksum).then(|| setup.map.clone());
        (w.lobby.chat, w.lobby.may_chat) = (room.said(), room.may_chat());
        w.lobby.needs = room.host_release().map(|v| crate::releases::needs(v, false));
        let since = setup.machines.iter().map(|m| (m.number, crate::dates::month(room.since(m))));
        w.lobby.since = since.filter(|s| !s.1.is_empty()).collect();
        let address = code.as_deref().is_some_and(crate::lan::is_address);
        (w.lobby.address, w.lobby.code) = if address { (code, None) } else { (None, code) };
        if let Some(map) = other {
            self.seek_map(map);
        }
        true
    }

    /// Whether the host's map is here, too: for a picture of it.
    fn seek_map(&mut self, map: wusel_match::setup::Map) {
        self.sought = map.checksum;
        self.menu.world.same_map = None;
        if map.checksum == 0 {
            return;
        }
        // most likely it has the same name, but that alone says nothing
        let mut maps: Vec<_> = self.maps.maps.iter().filter(|m| m.game == map.game && m.path().is_some()).collect();
        maps.sort_by_key(|m| m.name.show(gather::language()) != map.name);
        let maps: Vec<PathBuf> = maps.into_iter().filter_map(|m| m.path().map(PathBuf::from)).collect();
        let (tx, rx) = std::sync::mpsc::channel();
        self.reading.push(rx);
        let work = move || _ = tx.send(Read::Same(map.checksum, gather::library_folders().find_map(&maps, map.checksum)));
        if let Err(e) = std::thread::Builder::new().name("same map".into()).spawn(work) {
            log::warn!("no thread for the map of the room: {e}");
        }
    }

    /// The set-up of the room is there: go to its page.
    fn arrived(&mut self) {
        if !std::mem::take(&mut self.arriving) {
            return;
        }
        if self.menu.world.opening.is_some() {
            return self.open("locked");
        }
        let show = self.rooms.room.as_ref().and_then(Room::setup).filter(|s| s.show.is_some()).map(|s| s.map.name.clone());
        match show {
            // (nothing is to be arranged there: the replay comes, and everybody watches)
            Some(name) => {
                let people = self.joining();
                self.rooms.room.iter_mut().for_each(|r| people.iter().for_each(|p| r.wish(p.clone())));
                self.loading(tr!("show-loading", name = name.as_str()), None, true);
            }
            None if self.menu.page() != "free" => self.open("free"),
            None => {}
        }
    }

    /// How much of a replay has come from the host.
    fn look_show(&mut self) -> bool {
        let Some(percent) = self.rooms.room.as_ref().and_then(Room::loading) else { return false };
        let part = Some(f32::from(percent) / 100.0);
        std::mem::replace(&mut self.menu.world.loading.part, part) != part
    }

    /// A guest: the match has begun at the host's, but it can take a while until it is here. They see
    /// at once that it begins and whom everybody waits for.
    fn look_begun(&mut self) -> bool {
        let Some(room) = &self.rooms.room else {
            // (it is here, or they have left)
            self.begun = false;
            return false;
        };
        let Some((part, host)) = room.match_comes() else {
            // (without the host it does not come: the page of the room shows how that is)
            let was = std::mem::take(&mut self.begun);
            if was {
                self.loaded();
            }
            return was;
        };
        // (a map that is being drawn, or the land with everybody's place, stays until the match is here)
        if self.at_bench() || self.choosing.is_some() || self.preparing.is_some() {
            return false;
        }
        if !self.begun || self.menu.page() != "loading" {
            let opening = self.menu.world.opening.as_ref().map(|o| o.map.clone());
            let setup = self.menu.world.setup.as_ref().filter(|_| opening.is_none());
            let title = opening.or(setup.map(|s| s.title())).unwrap_or_default();
            // (the one the card of the match had)
            let picture = setup.and_then(|s| self.menu.match_picture(s)).map(|p| if let Picture::Map(path) = p { Picture::MapLarge(path) } else { p });
            self.loading(title, picture, true);
            self.begun = true;
        }
        let tip = match host.as_deref().map(str::trim) {
            Some("") => tr!("net-loading-host"),
            Some(name) => tr!("net-begins-host", name = name),
            None => tr!("net-begins"),
        };
        // (whole percents are enough)
        let part = Some((part * 100.0).floor() / 100.0);
        let l = &mut self.menu.world.loading;
        let changed = !l.begins || l.part != part || l.tip != tip;
        (l.begins, l.part, l.tip) = (true, part, tip);
        changed
    }

    fn news(&mut self, news: News) {
        let machine = self.menu.world.machine;
        let lobby = &mut self.menu.world.lobby;
        match news {
            News::Opened => {
                lobby.state = Net::Ready;
                self.shown = None;
                // (the page would open a map of our own if there was no set-up)
                self.arriving = true;
                if self.show_room() {
                    self.arrived();
                }
            }
            News::Started(Session::Replay(v), texture_set) if v.room.is_some() => self.begin_show(v, texture_set),
            News::Started(session, texture_set) => self.begin(session, texture_set),
            News::Seeking(status) => {
                use crate::online::RankedStatus;
                let n = match status {
                    RankedStatus::Waiting(n) => n,
                    RankedStatus::Found => 2,
                };
                if let Some(s) = &mut self.menu.world.online.seeking {
                    s.1 = n;
                }
            }
            News::Failed(why) => {
                self.arriving = false;
                (lobby.state, lobby.door) = (Net::Failed(why.clone()), Door::Here);
                self.menu.world.online.seeking = None;
                if self.menu.world.opening.take().is_some() {
                    // (its page is nothing without the room)
                    self.close_room();
                    self.menu.home(&mut self.ui);
                }
                if !self.asks_name_again() {
                    self.error(&why);
                }
            }
            News::Kicked(why) => {
                self.arriving = false;
                *lobby = Default::default();
                (self.menu.world.setup, self.menu.world.machine) = (None, 0);
                self.menu.world.opening = None;
                self.shown = None;
                self.menu.home(&mut self.ui);
                self.error(&if why.contains("is full") { tr!("mp-full") } else { tr!("mp-kicked", reason = why.as_str()) });
            }
            News::Other(other) => {
                self.arriving = false;
                if machine > 0 {
                    // (let in, and then the host chose something else)
                    (self.menu.world.setup, self.menu.world.machine) = (None, 0);
                    self.menu.home(&mut self.ui);
                }
                self.menu.world.lobby = Default::default();
                self.menu.world.opening = None;
                self.shown = None;
                self.loaded();
                self.other_release(&other);
            }
        }
    }

    /// Give a replay that is watched together to the client.
    fn begin_show(&mut self, v: Box<crate::replay::Viewer>, texture_set: u32) {
        let (title, seats) = (v.map.clone(), self.watchers());
        (self.menu.world.setup, self.menu.world.machine) = (None, 0);
        self.acts.push(Act::Begin(Box::new(Begin { session: Session::Replay(v), texture_set, title, map: None, seats, mission: None, trial: false })));
    }

    /// Give the match to the client.
    fn begin(&mut self, mut session: Session, texture_set: u32) {
        if std::mem::take(&mut self.simulating) {
            session.try_things(true);
        }
        let testing = std::mem::take(&mut self.testing);
        let machine = self.menu.world.machine;
        let opening = self.menu.world.opening.take();
        // (what has been arranged here is another match)
        let setup = self.menu.world.setup.clone().filter(|_| opening.is_none());
        if testing {
            session.see_all();
            crate::debug_view::begin_folded();
        }
        // (a guest may still have a map of their own from before; it stays here for another try,
        // should the match not begin)
        let own = self.map.clone().filter(|_| machine == 0);
        let (title, map) = match (own, &setup) {
            _ if opening.is_some() => (opening.map(|o| o.map).unwrap_or_default(), None),
            // (what the map says of itself is about the one map)
            (Some(_), Some(s)) if !s.repeat.is_once() => (s.title(), None),
            (Some(m), _) => (m.title, Some(m.path)),
            (None, Some(s)) => (s.title(), None),
            _ => Default::default(),
        };
        // (a tribe by chance leaves no trace)
        let own = setup.as_ref().and_then(|s| s.place(s.person(machine, 0)?.place?)?.tribe);
        if let Some(t) = own.filter(|_| !testing).map(wusel_menu::world::tribe_tag) {
            settings::update(|s| s.last_tribe = Some(t));
        }
        // those with a place first, in the order they sat down
        let people = setup.iter().flat_map(|s| &s.people).filter(|p| p.machine == machine);
        let device = |local: u8| self.input.seats.device_name(local.into(), &self.input.devices);
        let seats = people.map(|p| table::Seat { player: p.place, name: p.name.clone(), device: device(p.local) }).collect();
        let mission = self.mission.take();
        (self.choosing, self.preparing) = (None, None);
        // (next time everybody chooses anew; the match of somebody else is theirs to begin again)
        let kept = setup.filter(|s| machine == 0 && !s.campaign && !testing).map(|mut s| {
            if s.starts.choose {
                s.places.iter_mut().for_each(|p| p.at = None);
            }
            s
        });
        *last_setup().lock().unwrap_or_else(|e| e.into_inner()) = kept;
        self.acts.push(Act::Begin(Box::new(Begin { session, texture_set, title, map, seats, mission, trial: false })));
    }

    fn take_fresh(&mut self, gpu: &Gpu, time: std::time::Duration) {
        let begun = std::time::Instant::now();
        while begun.elapsed() < time {
            if let Some((pic, i)) = self.fresh.pop_front() {
                self.paint.set(&gpu.device, &gpu.queue, pic, i.w, i.h, &i.rgba);
            } else {
                return;
            }
        }
    }

    pub fn render(&mut self, gpu: &Gpu, target: &TextureView, size: (u32, u32)) {
        self.render_in(gpu, target, [0, 0, size.0, size.1]);
    }

    /// The pages open out of a match, of which this was the last picture: it fades from them.
    pub(super) fn come_from(&mut self, picture: Upscale) {
        self.goes = Some((picture, 1.0));
    }

    /// See [`shell::last_picture`]; for a window of another shape there is none.
    fn last_behind(&self, size: (u32, u32)) -> Option<(Arc<Upscale>, Option<(f32, f32)>)> {
        let (picture, at) = options::on("menu_match").then(|| shell::last_picture(self.menu.world.only))??;
        let (_, own) = picture.picture()?;
        is_alike(own, size).then_some((picture, at))
    }

    /// The same in a part of the picture (x, y, width and height).
    pub fn render_in(&mut self, gpu: &Gpu, target: &TextureView, [x, y, w, h]: [u32; 4]) {
        let size = (w, h);
        if let Some(desk) = self.desk() {
            return desk.render(gpu, target, size);
        }
        if self.render_choosing(gpu, target, size) {
            return;
        }
        // the others appear one after the other: a page with many of them
        // shall not stop the picture
        self.take_fresh(gpu, UPLOAD);
        let mut list = List::default();
        let own = match self.shows_match() {
            Some(view) if view.framed => {
                self.draw_framed(gpu, view);
                false
            }
            Some(view) => self.shell.render(target, shell::View { size, ..view }),
            None => false,
        };
        // (that of the player is drawn already)
        let behind = own || self.below.is_some();
        let light = if own { self.shell.light() } else { 0.0 };
        if self.left.is_some() && (light >= 1.0 || !self.ui.live() || self.below.is_some()) {
            // (this look has a picture of its own, or the next match is there)
            self.left = None;
            self.paint.remove(LEFT);
        }
        if self.left.is_none() && light < 1.0 && self.ui.live() && self.below.is_none() {
            // (whoever comes back from a match finds what was there before)
            self.left = self.last_behind(size).map(|(picture, _)| picture);
        }
        if !own && behind {
            let [r, g, b] = self.look.skin.dark();
            // (whoever reads does not need the match behind it)
            let dark = match self.menu.page() {
                BESIDE => 0,
                // (a window beside the panel, with the match around it)
                "saving" | "help" if self.under.part => 0,
                // (but a question about a match that has ended lets it be seen)
                "result" if self.under.part => 0,
                page if self.under.part && page != "start" => 255,
                _ => 120,
            };
            list.fill(Rect::new(0.0, 0.0, size.0 as f32, size.1 as f32), 0.0, [r, g, b, dark]);
        }
        if own {
            // it comes out of the dark and goes back there
            let [r, g, b] = self.look.skin.dark();
            let dark = if self.left.is_some() { 0 } else { ((1.0 - light) * 255.0) as u8 };
            list.fill(Rect::new(0.0, 0.0, size.0 as f32, size.1 as f32), 0.0, [r, g, b, dark]);
        }
        let all = Rect::new(0.0, 0.0, size.0 as f32, size.1 as f32);
        if let Some((view, (w, h))) = self.left.as_ref().and_then(|l| l.picture()) {
            // it goes as the next one comes
            if !self.paint.knows(LEFT) {
                self.paint.set_view(&gpu.device, LEFT, view, w, h);
            }
            list.picture(LEFT, all, 0.0, [255, 255, 255, ((1.0 - light) * 255.0) as u8]);
        }
        self.ui.calm = crate::simple::on();
        let mut page = self.ui.paint(self.clock).list.clone();
        if self.paint.take_from(&gpu.device, &gpu.queue, &mut self.ui) {
            self.untidy = self.clock + 2.0;
        }
        let calm = self.ui.calm;
        self.look.skin.behind(match () {
            // (for the look it is there already)
            _ if self.left.is_some() => 1.0,
            _ if own => light,
            _ => behind as u8 as f32,
        });
        self.lively = self.clock + self.look.skin.alive(&mut page, self.clock, calm);
        if !calm && page.is_windy() {
            self.lively = self.clock;
        }
        list.append(&page);
        if self.goes.as_ref().is_some_and(|g| g.1 <= 0.0 || calm) {
            self.goes = None;
            self.paint.remove(GOING);
        }
        if let Some((picture, part)) = &self.goes
            && let Some((view, (w, h))) = picture.picture()
        {
            if !self.paint.knows(GOING) {
                self.paint.set_view(&gpu.device, GOING, view, w, h);
            }
            // (slowly at both ends)
            let seen = part * part * (3.0 - 2.0 * part);
            list.picture(GOING, all, 0.0, [255, 255, 255, (seen * 255.0) as u8]);
            self.lively = self.clock;
        }
        self.painted = list.bounds();
        self.paint.time = if self.ui.calm { 0.0 } else { self.clock as f32 };
        self.paint.prepare(&gpu.device, &gpu.queue, size, &list, self.ui.fonts());
        // (the card wants it as light, not as it is on the screen)
        let [r, g, b] = self.look.skin.dark().map(|v| (f64::from(v) / 255.0).powf(2.2));
        let load = if behind { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a: 1.0 }) };
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("pages"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
        self.paint.draw(&mut pass);
        drop(pass);
        gpu.queue.submit([enc.finish()]);
        if let Some(p) = &mut self.places {
            p.tell(&self.menu, &self.ui);
        }
    }
}

/// Seconds without a touch after which people count as gone for a while.
const AWAY: f64 = 180.0;

/// How a machine is doing, for the pages.
fn shown_as(s: Stand) -> wusel_menu::world::Stand {
    use wusel_menu::world::Stand as To;
    match s {
        Stand::There => To::There,
        Stand::Loading => To::Loading,
        Stand::Away => To::Away,
        Stand::Lost => To::Lost,
    }
}

/// The closed savegame of this room, for its page: whose key is there, and who is.
fn opening(closed: &Waiting, setup: &Setup, host: bool) -> Opening {
    let names = |m: &Machine| -> Vec<String> {
        let all: Vec<String> = setup.people.iter().filter(|p| p.machine == m.number).map(|p| p.name.clone()).collect();
        if all.is_empty() { vec![m.name.clone()] } else { all }
    };
    let there: Vec<(String, bool)> = setup.machines.iter().flat_map(|m| names(m).into_iter().map(|n| (n, m.number == 0))).collect();
    let holder = |name: &String| {
        let found = there.iter().find(|t| t.0 == *name);
        KeyHolder { name: name.clone(), there: found.is_some(), host: found.is_some_and(|t| t.1) }
    };
    let teams = closed.lock.teams.iter().enumerate();
    let teams: Vec<KeyTeam> = teams.map(|(n, t)| KeyTeam { number: t.number, here: closed.has.contains(&n), people: t.people.iter().map(|p| holder(&p.1)).collect() }).collect();
    let others = there.iter().filter(|t| !teams.iter().any(|k| k.people.iter().any(|p| p.name == t.0))).map(|t| t.0.clone()).collect();
    Opening { map: closed.map.clone(), seconds: closed.seconds, host, teams, others }
}

/// What is behind the pages until the match is there.
const LEFT: Pic = id("instead of the match behind");

/// The last picture of the match that was left, for so many seconds; no frame counts for more than
/// this.
const GOING: Pic = id("the match that was left");
const GOES: f32 = 0.25;
const FRAME_AT_MOST: f32 = 0.05;

/// The part of a frame in which pictures go to the card.
const UPLOAD: std::time::Duration = std::time::Duration::from_millis(4);

/// Where a skin draws nothing.
const BEHIND: [f64; 4] = [0.01, 0.02, 0.03, 1.0];

fn maps_to_read() -> Request {
    let mut own_folders = gather::own_maps();
    let (more, without) = wusel_library::kept::map_places(&gather::library_folders());
    own_folders.extend(more);
    Request { own_folders, without, cache: Some(wusel_formats::home::cache()), ..Request::new(gather::language()) }
}

/// The missions won so far, also those the older menu of Settlers IV knows.
pub fn progress() -> Progress {
    let (progress, damage) = Progress::open(&crate::platform::get().save_dir());
    if let Some(d) = damage {
        log::warn!("campaign progress: {d:?}");
    }
    progress
}

/// The player won a mission. `seconds`: only if the time counts, that is without cheats.
pub fn won(mission: &Mission, seconds: Option<u32>) {
    let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs());
    keep_progress(|all| {
        all.won(&mission.campaign, &mission.id, wusel_catalog::Win::new(mission.difficulty, Some(now), seconds));
    });
}

/// Change what is stored of the campaigns.
fn keep_progress(change: impl FnOnce(&mut Progress)) {
    let mut all = progress();
    change(&mut all);
    if let Err(e) = all.save(&crate::platform::get().save_dir()) {
        log::warn!("campaign progress: {e}");
    }
}
