//! The in-game interface, laid out by the original `GUISet*.DAT` files and
//! drawn with the tribe's GUI graphics.
//!
//! `mod.rs` is the small GUI engine (dialogs, control state, input,
//! drawing); `panels.rs` fills the panels from the game state and turns
//! clicks into game `Command`s; `tables.rs` maps the files' tooltip names to
//! game symbols.

mod ahead;
mod another;
pub(crate) mod army;
mod asked;
mod bars;
mod below;
mod crush;
mod dark;
mod edges;
mod explain;
pub mod fingers;
mod fifty;
pub(crate) mod finder;
#[cfg(test)]
mod fits;
mod flat;
pub mod glance;
pub(crate) mod goods;
pub mod guise;
mod history;
mod hospital;
mod in_land;
pub mod keys;
mod leaves;
pub(crate) mod lesson_window;
mod map_size;
mod match_page;
mod menu_names;
mod military;
mod modern;
pub mod news;
pub(crate) mod orders;
mod overview;
mod own_names;
mod panels;
pub mod people;
pub(crate) mod peace;
mod plate;
mod pulse;
mod reasons;
mod saves;
pub mod script;
mod settings_pages;
mod sidebars;
mod signs;
mod short;
mod stone;
mod sites;
pub(crate) mod tables;
mod targets;
mod told;
mod units;
mod vehicles;
mod wares;
pub mod zoom;

pub use dark::{titles as dark_titles, titles_of_numbers as dark_titles_of_numbers};
pub(crate) use dark::smaller;
pub use edges::WIDTH as PANEL_WIDTH;
pub use own_names::own_titles;
use crate::guise::SpellLook;
use plate::Look;
use crate::objects::{Sets, SpriteCache};
use crate::sprite::{Batch, SpriteRef};
use crate::text::{Align, TextRenderer};
use wusel_formats::guidat::{Container, Control, GuiDat};
use wusel_game::entity::Id;
use wusel_game::folk;
use wusel_game::game::Command;
use wusel_game::screen::News;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The slider for the zoom of the main view, above the small map (container 0).
const ZOOM_TRACK: u16 = 612;

/// Runtime state of one control (state bits and the values the dialog code
/// sets).
#[derive(Default, Clone)]
struct Ctl {
    pressed: bool,
    hidden: bool,
    disabled: bool,
    text: Option<String>,
    /// Replacement images (normal, pressed).
    image: Option<(u16, u16)>,
    /// Slider/bar value 0..100.
    value: Option<i32>,
    /// Draw this building type's picture instead of the image.
    pic: Option<u16>,
    /// The image shows this: whoever has a guise sees his own there.
    shown: Option<guise::Shown>,
    /// Tooltip text replacing the file's.
    tip: Option<String>,
    /// The explanation that goes with it.
    about: Option<String>,
    /// Font template replacing the file's (e.g. a selected list row).
    font: Option<u8>,
    /// Owner-drawn chart rows (label, value, fraction 0..1, colour).
    chart: Option<Vec<(String, String, f32, [u8; 3])>>,
    /// Owner-drawn curves over time (statistics).
    graph: Option<history::Graph>,
    /// Draw this vehicle (tribe, vehicle type, player) instead of the image.
    vehicle: Option<(u8, u8, u8)>,
    /// Of the image only as much from above as the control has room for.
    cut: bool,
}

/// An owner-drawn text line inside a panel (absolute pixels); clickable
/// when it carries commands or a map position.
#[derive(Clone)]
pub(super) struct Extra {
    pub rect: [f32; 4],
    pub text: String,
    pub font: u8,
    /// Commands sent when clicked.
    pub act: Vec<Command>,
    /// Centre the view here when clicked.
    pub goto: Option<wusel_game::grid::Pos>,
    /// Highlighted (a chosen option).
    pub on: bool,
    /// Interface-only action.
    pub local: Option<Local>,
    /// There, but nothing to press at present: as dark as the game's own buttons then.
    pub off: bool,
    /// Only a frame around what is there already.
    pub clear: bool,
    /// The text is in the middle even if nothing can be clicked.
    pub center: bool,
    /// In as many lines as it needs, in the middle.
    pub wrap: bool,
    pub look: Look,
    /// Its name at the pointer.
    pub tip: Option<String>,
    /// More about it, below the name.
    pub about: Option<String>,
    /// Who is in it: their pictures stand there, too.
    pub members: Vec<(sidebars::Member, usize)>,
    /// The text ends at the right.
    pub right: bool,
    /// The original's health bar instead of a text, so many percent of it green.
    pub bar: Option<i32>,
}

/// Interface actions of owner-drawn buttons.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Local {
    /// Choose / unchoose a shaman cast for the next map click.
    ShamanCast(u8),
    /// Pick the trade destination of this building on the map.
    TradePick(Id),
    /// The choice of graphics opens or closes.
    SwitchLook,
    /// All settings, over the match.
    Settings,
    /// Write to the makers of the program.
    Report,
    /// The finest pictures and ground, or the original's.
    Fine,
    /// The next of the choices how sharp the land is drawn.
    Sharper,
    /// The chains of goods, from this kind of building.
    Chains(u16),
    /// The panel for trying things in the match.
    TryThings,
    /// Everybody in the match compared, over it.
    Standing,
    /// Everything one can look up, over the match (`told.rs`).
    Help,
    /// So much of a good shall lie in stock (`targets.rs`).
    Target { good: u8, amount: u8 },
    /// The line that says it opens or closes.
    Targets,
    /// The page about a good (`wares.rs`).
    Ware(u8),
    /// What is free stands beside every number, or no more.
    Free,
    /// This good, among all of them (`modern.rs`).
    Good(u8),
    /// This page of the original, wherever it is now.
    Page(usize),
    /// The task instead of the players, or they instead of it.
    Fold,
    /// The name of a group below the panel is taken (`below.rs`).
    Below(below::Part),
    /// Only their names are there, to change what is there; or the groups again.
    Customise,
    /// The second view of the map is over the land, or not (`in_land.rs`).
    Corner { open: bool },
    /// It is closed there.
    CloseView,
    /// This box below the overview is folded, or opened again (`army.rs`).
    Unfold(army::Which),
    /// The list for the places in the overview is opened or closed.
    EditSlots,
    /// A line of the box with the soldiers: a group, or everybody ([`army::ALL`]).
    Squad(u8),
    /// This option gets that value.
    Turn { key: &'static str, to: i32 },
    /// Of the chosen specialists only those of this line (`units.rs`).
    Take(u8),
    /// The page "find a settler" looks for this (`finder.rs`).
    Find(u16),
    /// The player has had enough of the match.
    GiveUp,
    /// The chosen tool is made before the one ahead of it in the line (`false`: after the next).
    ToolSooner(bool),
    /// The match goes on.
    Stay,
    Leave,
    SaveAndLeave,
    /// The menu of the match, and what leads on from there (`match_page.rs`).
    Menu,
    SaveNow,
    Saves { load: bool },
    Options,
    HelpLine,
    AskToLeave,
    /// So many people more or fewer (`fifty.rs`).
    Many { page: usize, by: i32 },
}

/// For `Label::moved`: beyond all controls and numbers.
const EXTRAS: u64 = 1 << 48;
const NEWS: u64 = 1 << 49;

impl Extra {
    pub fn label(rect: [f32; 4], text: impl Into<String>) -> Self {
        Extra {
            rect,
            text: text.into(),
            font: 9,
            act: Vec::new(),
            goto: None,
            on: false,
            local: None,
            off: false,
            clear: false,
            center: false,
            wrap: false,
            look: Look::Plate,
            tip: None,
            about: None,
            members: Vec::new(),
            right: false,
            bar: None,
        }
    }

    pub fn local(rect: [f32; 4], text: impl Into<String>, local: Local) -> Self {
        Extra {
            font: 11,
            local: Some(local),
            ..Self::label(rect, text)
        }
    }

    pub fn button(rect: [f32; 4], text: impl Into<String>, act: Vec<Command>) -> Self {
        Extra {
            font: 11,
            act,
            ..Self::label(rect, text)
        }
    }

    fn clickable(&self) -> bool {
        !self.off && (!self.act.is_empty() || self.goto.is_some() || self.local.is_some())
    }

    fn contains(&self, x: f32, y: f32) -> bool {
        let r = self.rect;
        x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]
    }
}

/// What the rules call a building of Settlers IV, `BUILDING_…`.
pub fn rule_name(btype: u16) -> Option<String> {
    use wusel_formats::{defines, own};
    let plain = wusel_game::ids::building::plain(btype);
    own::name(defines::BUILDING_TYPES, own::BUILDING_TYPES, plain.into()).map(str::to_owned)
}

struct Dialog {
    container: usize,
    ctl: HashMap<u16, Ctl>,
}

pub enum UiEvent {
    /// The player chose a building to place (None = cancel).
    #[allow(dead_code)]
    PlaceBuilding(Option<u16>),
    /// A control reacted (play the click sound).
    Clicked,
    QuitToMenu,
    SaveAndQuit,
    /// Save it under the name that would be proposed; it goes on.
    SaveNow,
    /// The page with all savegames, over the match; `load`: to load one.
    Saves { load: bool },
    /// Centre the view on a map cell (message icon).
    GoTo(wusel_game::grid::Pos),
    /// Away from a lesson that is done.
    Lesson(lesson_window::Way),
    /// The press was for the interface, and that is all.
    Nothing,
    /// The same, and choose the building there.
    Visit(wusel_game::grid::Pos, Option<Id>),
    /// The same, and choose the vehicle there.
    Unit(Id, wusel_game::grid::Pos),
    /// A line for the others.
    Write,
    /// Whom it is for: the next ones.
    Hearers,
    /// Tutorial window: "next" (script event COMMAND 1712).
    TutorialNext,
    /// Tutorial window's main text: "reset" (script event COMMAND 1711).
    TutorialReset,
    /// An answer to the question in the window below.
    Answer { question: u64, choice: u8 },
    /// The win/loss banner was clicked: leave to the result screen.
    EndGame,
    SaveAs(String),
    LoadSave(std::path::PathBuf),
    DeleteSave(std::path::PathBuf),
    /// Select the units of this control group, or everybody ([`army::ALL`]).
    SelectGroup(u8),
    /// Find-settler page: settler type (0 = none chosen) and mode 0 one
    /// unit, 1 visible on screen, 2 sector.
    FindSettler(u16, u8),
    /// The choice of graphics opens or closes ([`crate::look_choice`]).
    SwitchLook,
    /// The next or the previous graphics at once, and all about the size of the interface.
    Display(wusel_input::action::Action),
    /// All settings, over the match.
    Settings,
    /// Write to the makers of the program, over the match.
    Report,
    /// The same pages, with the question whether he gives up.
    GiveUp,
    /// The chains of goods, from this kind of building.
    Chains(Option<u16>),
    /// Everybody in the match compared, over it.
    Standing,
    /// The panel for trying things in the match.
    TryThings,
    /// Everything one can look up ([`Ui::asked`]).
    Help,
}

/// What the context panel shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Context {
    None,
    /// A building (entity id) — site or finished.
    Building {
        id: Id,
    },
    /// Selected units (container 45).
    Units,
}

/// A savegame that is loaded if the player says yes.
struct Asked {
    path: std::path::PathBuf,
    words: [String; 3],
    /// What was open: the bar, and the pages of all bars.
    before: (usize, HashMap<usize, usize>),
}

enum Held {
    /// Push button: command on release (container, control id).
    Button(usize, u16),
    /// Auto-repeat button and the time of the next repeat.
    Repeat(usize, u16, Instant),
    /// Slider being dragged (container, track id).
    Slider(usize, u16),
    /// A button of ours, which has done its work already.
    Extra([f32; 4]),
}

/// Selections inside panels (what the +/- buttons apply to).
#[derive(Default)]
struct Sel {
    /// Specialist settler type (page 30).
    spec: u16,
    /// Page 32: 0 carriers, 1 diggers, 2 builders.
    basic: u8,
    trp_good: u8,
    dist_good: u8,
    tool: u8,
    weapon: u8,
    stat_good: u8,
    land_mode: u8,
    war_mode: u8,
    /// Players hidden in the statistics charts, from 0.
    stat_hidden: wusel_players::Players,
    /// Which eight players the statistics and the chat page list, see `Ui::leaf`.
    leaf: usize,
    /// Statistics time range: 0 = 15 minutes, 1 = one hour, 2 = four hours.
    stat_range: u8,
    /// Statistics chart: y scale, cursor sample (15 = newest), rescale due.
    stat_max: f32,
    stat_cursor: u8,
    stat_rescale: bool,
    /// Recruitment slot 0..9 (bar 48).
    recruit: u8,
    /// Find-settler page: chosen settler type (0 = none).
    find: u16,
    /// Local/Global switch on "local": building counts of the economy
    /// sector at the screen centre instead of the whole realm.
    local: bool,
}

pub struct Ui {
    dat: GuiDat,
    set: u32,
    tribe: u8,
    open: Vec<Dialog>,
    /// Tooltip text ids → names (from the user's exe).
    tooltip_names: Vec<String>,
    texts: Option<wusel_formats::text::Texts>,
    /// Tooltip text id → good / settler types / specialist type.
    tip_good: HashMap<u16, u8>,
    tip_jobs: HashMap<u16, Vec<u16>>,
    tip_spec: HashMap<u16, u16>,
    /// Build button control id → building type.
    build_buttons: HashMap<u16, u16>,
    /// Buttons for buildings that the tribe does not have, though its kin does.
    gone_buttons: Vec<u16>,
    /// The buttons of spells that are not those of the kin, by control.
    spell_buttons: HashMap<u16, sidebars::Button>,
    /// Whose pictures of Settlers III the player has (`crate::guise`).
    pub(crate) guise: Option<wusel_formats_s3::contents::People>,
    /// The colours of the players.
    pub(crate) worn: crate::worn::Worn,
    /// Whose pages are those of the Dark Tribe (`dark.rs`).
    dark: bool,
    pub text: TextRenderer,
    pub selected_building: Option<u16>,
    pub context: Context,
    /// Set-working-area mode: the next map click moves this building's area.
    pub work_area: Option<Id>,
    /// Selected own units (kept in sync with the scene's selection).
    pub units: Vec<Id>,
    /// Minimap filter mask: 1 buildings, 2 military, 4 civilians, 8
    /// territory fill; 7 at game start.
    pub minimap_mask: u8,
    /// The slider for the zoom was let go here.
    zoom_wish: Option<i32>,
    /// Map cell at the screen centre (set by the scene every frame).
    pub view_center: Option<wusel_game::grid::Pos>,
    /// The state of the match that comes next ([`crate::session::Session::moment`]). `None`: nobody says.
    pub moment: Option<u64>,
    /// What was counted in it: for whom, in which part of the land, everything.
    counted: crate::kept::Kept<(u64, u8, u32, bool), std::sync::Arc<panels::Stats>>,
    /// The next click on the map sets a patrol point.
    patrol: bool,
    /// Building type → display name (from the build buttons' tooltips).
    pub building_names: HashMap<u16, String>,
    /// Good → (static icon, button pair), and button image → good.
    good_icon: HashMap<u8, u16>,
    /// What the chosen house brings where it is (`reasons.rs`).
    expected: Option<reasons::Known>,
    /// How much was worked in the player's houses lately (`reasons.rs`).
    worked: reasons::Worked,
    good_button: HashMap<u8, (u16, u16)>,
    button_good: HashMap<u16, u8>,
    static_good: HashMap<u16, u8>,
    /// Good → tooltip text id (for names).
    good_tip: HashMap<u8, u16>,
    /// Count labels: (container, label id, what).
    bindings: Vec<(usize, u16, panels::Bind)>,
    /// Transport-priority slots ordered by rank (resolved on first update).
    trp_slots: Option<Vec<u16>>,
    /// Open tab bar (3..8) and the page shown per tab bar.
    bar: usize,
    pages: HashMap<usize, usize>,
    /// The modern overview (option `overview`).
    overview: overview::Overview,
    army: army::Army,
    /// The stone of the panel, of which set of pictures and how high.
    stone: Option<((u32, usize), SpriteRef)>,
    /// The same with the green ground of the boxes in it.
    green: Option<((u32, usize), SpriteRef)>,
    /// Who is in what the pointer is on, for its hint.
    told_members: Vec<(sidebars::Member, usize)>,
    /// Fewer pages (option `modern_panel`).
    modern: modern::Modern,
    /// Whether to load a savegame, while that is asked.
    asked: Option<Asked>,
    bars: bars::Bars,
    sel: Sel,
    /// An economic contest: its goods have a page.
    economy: bool,
    snap: panels::Snap,
    hover: Option<(usize, u16)>,
    held: Option<Held>,
    hold: Option<fifty::Hold>,
    /// The numbers in the upper right corner (`crate::pulse`), and whether the player hides them.
    pub pulse: crate::pulse::Pulse,
    pub pulse_hidden: bool,
    /// Where they are, and whether somebody has tapped on them.
    pulse_at: Option<[f32; 4]>,
    pulse_open: bool,
    /// The bar at the upper edge has the time on it (`crate::home::playback`).
    pub bar_tells_time: bool,
    /// So far down it reaches in the middle.
    pub bar_below: f32,
    /// How large it is itself (option `panel_map`).
    map_size: map_size::MapSize,
    /// What the panel asks before it pulls a building down.
    question: Option<crush::Question>,
    /// Current tooltip: (text id, extended text id) or a replacement.
    tip: Option<(u16, u16, Option<String>)>,
    /// How hard the mission is that is played.
    mission_level: Option<u8>,
    /// The label with the name at the pointer, and the explanation in the
    /// corner with the time it was last asked for.
    pub label: crate::label::Label,
    explained: Option<(String, std::time::Instant)>,
    /// Explanation of what is under the pointer, where the files have none.
    about: Option<String>,
    commands: Vec<Command>,
    audio: Option<crate::audio::Settings>,
    audio_cur: crate::audio::Settings,
    /// Somebody plays with fingers.
    pub touch: bool,
    /// The keys held down with the button or the wheel that is used now.
    pub mods: crate::scene::hand::Mods,
    /// The buttons they have, and our own pictures on them in the sizes so far.
    pub fingers: Vec<crate::fingers::Button>,
    /// Where the "?" is for them.
    pub help_at: Option<crate::fingers::Area>,
    finger_pictures: Vec<(crate::fingers::Symbol, u32, SpriteRef)>,
    /// Whoever plays here plays alone and may try things in the match.
    pub tries: bool,
    /// Nobody plays here: a replay, or a match of others.
    pub watches: bool,
    /// The numbers of the others are no secret for him ([`wusel_match::Match::tells_all_numbers`]).
    pub numbers_open: bool,
    /// Somebody wants the large window with the statistics, see [`Self::take_standing`].
    standing: bool,
    /// What whoever leaves now has not saved.
    pub(crate) leaving: crate::home::saving::Question,
    /// What can be done with this match.
    pub(crate) ways: crate::home::saving::Ways,
    /// The key for the help, and at which state of the options that was looked up.
    help_key: Option<(u32, Option<String>)>,
    /// The tabs of the match stand in the middle of their row.
    centred: Option<(bool, bool)>,
    /// Where the tabs of that row stand in the game's files, in their order there.
    apart: Vec<u16>,
    /// Since when the page asks whether to leave.
    asked_since: Option<Instant>,
    /// Volumes before muting with the on/off toggles.
    audio_saved: (u8, u8),
    player: u8,
    /// How many there are in the match, once a page has listed them.
    players: usize,
    /// The places (from 0) where somebody plays, and what the match knows of each place.
    seated: Vec<usize>,
    pub seats: Vec<people::Seat>,
    signs: signs::Signs,
    /// Output size in pixels (for the tooltip box).
    pub screen: (u32, u32),
    /// Greyed building pictures (building set, image).
    grey_pics: HashMap<(u32, usize), SpriteRef>,
    /// The Dark Tribe's houses on its build page: set, image, grey, size.
    small_pics: HashMap<(u32, usize, bool, u32, u32), SpriteRef>,
    white: Option<SpriteRef>,
    boxes: crate::flat::Boxes,
    /// Pointer position (for slider drags).
    pointer: (f32, f32),
    /// Script messages, tutorial window, clock, banner, briefing.
    pub script: script::ScriptUi,
    /// What is counted below the panel or in the corner.
    glance: glance::Glance,
    news: news::News,
    pub lesson: lesson_window::LessonWindow,
    /// What is free of the goods.
    wares: wares::Wares,
    /// Load/save page.
    saves: saves::SavePage,
    /// Name of the map or mission, for a new save.
    pub map_title: String,
    /// Spell chosen in the magic side bar: clicks with the right button cast it.
    pub spell: Option<u8>,
    /// Statistics samples (one per game minute) and the next sample tick.
    history: history::History,
    /// Computer player names (`Config/AINames.cfg`, Player1..8).
    ai_names: Vec<String>,
    /// Owner-drawn lines of the open panels (rebuilt every update).
    extras: Vec<Extra>,
    /// A "?" as large as a finger, with its size; and the same with the pointer on it.
    mark: [Option<(u32, SpriteRef)>; 2],
    /// The small one, on the panel.
    relief: [Option<SpriteRef>; 2],
    /// Trade building waiting for a map click on its destination.
    pub trade_pick: Option<Id>,
    /// So many houses are chosen together, with the one whose window is open.
    pub houses: usize,
    /// The building clicked last cannot be that destination, and why.
    pub trade_refused: Option<wusel_game::trade::NoTrade>,
    /// Shaman cast chosen in the side bar: the next map click casts it.
    pub shaman_cast: Option<u8>,
    /// Columns beside the panel that the player has shut: they do not open by themselves.
    shut: Vec<usize>,
    /// The page of the selected units has just opened; they were selected by the number of their
    /// group in its column.
    units_opened: bool,
    by_group: bool,
    /// Where the game has what is in the column of the groups.
    group_places: Vec<(u16, [u16; 4])>,
    /// The small second view of the map, and how much of the interface lies below it.
    pub window: crate::scene::window::Window,
    visited: keys::Visited,
    pub(crate) finder: finder::Finder,
    pub(crate) above_window: usize,
    /// A ferry shows the general page of vehicles (40) and not its own (42).
    general_page: bool,
    /// Vehicle type chosen in the workshop bar (51); category and good
    /// chosen in the trade bar (53).
    veh_type: u8,
    trade_cat: u8,
    trade_good: u8,
}

impl Ui {
    /// The next click on the map sets a patrol point.
    pub fn patrol_pending(&self) -> bool {
        self.patrol
    }
}

impl Ui {
    pub fn new(
        game_dir: &std::path::Path,
        tribe: u8,
        names: &wusel_formats::gamedata::Names,
    ) -> anyhow::Result<Self> {
        // (a tribe with a table has the pages of its kin, with its own things in them)
        let pages = |tribe: u8| -> anyhow::Result<(u32, GuiDat)> {
            let (file, set) = match tribe {
                1 => ("GUISetVikings.DAT", 19),
                2 => ("GUISetMayas.DAT", 29),
                4 => ("GUISetTrojans.DAT", 39),
                _ => ("GUISetRomans.DAT", 9),
            };
            let path = wusel_formats::text::find_ci(&game_dir.join("Menu"), file)
                .ok_or_else(|| anyhow::anyhow!("{file} missing"))?;
            Ok((set, GuiDat::open(&path)?))
        };
        let (set, mut dat) = pages(folk::kin(tribe))?;
        leaves::add(&mut dat);
        hospital::add(&mut dat);
        sites::add(&mut dat);
        settings_pages::add(&mut dat);
        match_page::add(&mut dat);
        units::tidy(&mut dat);
        let (texts, tooltip_names) = crate::settings::load_texts(game_dir);
        let tname = |id: u16| -> &str {
            tooltip_names
                .get(id as usize)
                .map_or("", |name| tables::plain(name))
        };
        // build buttons
        let mut build_buttons = HashMap::new();
        let mut gone_buttons = Vec::new();
        for c in dat
            .containers
            .iter()
            .flatten()
            .filter(|c| (9..=13).contains(&c.index) || c.index == tables::ORNAMENTS)
        {
            for k in &c.controls {
                let Some(abbr) = tables::abbr(tname(k.tooltip), tables::BUILD_PREFIXES) else {
                    continue;
                };
                let listed = tables::BUILD_BUTTONS.iter().find(|(a, _)| *a == abbr).map_or(&[][..], |l| l.1);
                let building = |name: &str| Some(names.g(&format!("BUILDING_{name}"))).filter(|&v| v > 0);
                let ornament = || tables::ornament(abbr).and_then(|name| building(&name));
                if let Some(v) = listed.iter().find_map(|name| building(name)).or_else(ornament) {
                    match folk::own_building(tribe, v as u16) {
                        // (the shore turns ports and shipyards, not the player)
                        Some(own) => drop(build_buttons.insert(k.id, wusel_game::ids::building::plain(own))),
                        None => gone_buttons.push(k.id),
                    }
                }
            }
        }
        let mut building_names = HashMap::new();
        for c in dat.containers.iter().flatten() {
            for k in &c.controls {
                if let (Some(&b), Some(t)) = (build_buttons.get(&k.id), texts.as_ref()) {
                    let own = folk::get(tribe).and_then(|_| own_names::building(b));
                    // (all of them keep pigs, whatever their kin has)
                    let pigs = folk::get(tribe).filter(|_| b == wusel_game::ids::building::ANIMALRANCH);
                    let pigs = pigs.and_then(|_| tooltip_names.iter().position(|n| n == "GUI_BB_PIGF_TT"));
                    let name = own.unwrap_or_else(|| t.get(pigs.unwrap_or(k.tooltip as usize)).to_string());
                    building_names.insert(b, name);
                }
            }
        }
        // a tribe of our own does not have every good of its kin
        let theirs = |g: u8| folk::get(tribe).is_none_or(|f| f.transport_goods().contains(&g));
        let own_good = |tooltip: u16| tables::good_of_tooltip(tname(tooltip), names).map(|g| folk::own_good(tribe, g));
        for c in dat.containers.iter_mut().flatten().filter(|c| c.index == 27) {
            let gone = c.controls.iter().filter(|k| k.kind == 6 && own_good(k.tooltip).is_some_and(|g| !theirs(g)));
            let ids: Vec<u16> = gone.flat_map(|k| labels_below(c, k).into_iter().take(1).map(|l| l.id).chain([k.id])).collect();
            c.controls.retain(|k| !ids.contains(&k.id));
        }
        // good icons: static (type 6) and button pairs (types 2/3)
        let mut good_icon = HashMap::new();
        let mut good_button = HashMap::new();
        let mut good_tip = HashMap::new();
        for c in dat.containers.iter().flatten() {
            if c.index == 25 {
                continue; // mislabeled tooltips (resolved by image instead)
            }
            for k in &c.controls {
                if k.width != 32 || k.height != 32 || k.image == 0 {
                    continue;
                }
                let Some(g) = own_good(k.tooltip).filter(|&g| theirs(g)) else {
                    continue;
                };
                good_tip.entry(g).or_insert(k.tooltip);
                match k.kind {
                    6 => {
                        good_icon.entry(g).or_insert(k.image);
                    }
                    2 | 3 if k.pressed_image > 0 && k.pressed_image != k.image => {
                        good_button.entry(g).or_insert((k.image, k.pressed_image));
                    }
                    _ => {}
                }
            }
        }
        // tooltip id → good / jobs / specialist
        let mut tip_good = HashMap::new();
        let mut tip_jobs = HashMap::new();
        let mut tip_spec = HashMap::new();
        for c in dat.containers.iter().flatten() {
            for k in &c.controls {
                let n = tname(k.tooltip);
                if let Some(g) = tables::good_of_tooltip(n, names) {
                    tip_good.insert(k.tooltip, folk::own_good(tribe, g));
                }
                if let Some(j) = tables::jobs_of_tooltip(n, names) {
                    tip_jobs.insert(k.tooltip, j.into_iter().map(|t| folk::own_soldier(tribe, t)).collect());
                }
                if let Some(a) = tables::abbr(n, &["GUI_SPEC_"]) {
                    if let Some((_, s)) = tables::SPEC_ABBR.iter().find(|(x, _)| *x == a) {
                        let v = names.g(&format!("SETTLER_{s}"));
                        if v > 0 {
                            tip_spec.insert(k.tooltip, v as u16);
                        }
                    }
                }
            }
        }
        let spell_buttons = sidebars::buttons(tribe, &dat, &tname, |tribe| pages(tribe).ok());
        let button_good = good_button.iter().map(|(&g, &(i, _))| (i, g)).collect();
        let static_good = good_icon.iter().map(|(&g, &i)| (i, g)).collect();
        let mut ui = Ui {
            bindings: Vec::new(),
            trp_slots: None,
            context: Context::None,
            question: None,
            pulse: Default::default(),
            pulse_hidden: false,
            pulse_at: None,
            pulse_open: false,
            bar_tells_time: false,
            bar_below: 0.0,
            map_size: Default::default(),
            work_area: None,
            units: Vec::new(),
            patrol: false,
            building_names,
            tribe,
            tip_good,
            tip_jobs,
            tip_spec,
            good_icon,
            expected: None,
            worked: Default::default(),
            good_button,
            button_good,
            static_good,
            good_tip,
            bar: 3,
            pages: HashMap::new(),
            overview: Default::default(),
            army: Default::default(),
            stone: None,
            green: None,
            told_members: Vec::new(),
            modern: Default::default(),
            asked: None,
            bars: Default::default(),
            sel: Sel::default(),
            economy: false,
            watches: false,
            numbers_open: false,
            standing: false,
            leaving: Default::default(),
            ways: Default::default(),
            help_key: None,
            centred: None,
            apart: Vec::new(),
            asked_since: None,
            view_center: None,
            moment: None,
            counted: Default::default(),
            minimap_mask: panels::first_marks(),
            zoom_wish: None,
            snap: panels::Snap::default(),
            hover: None,
            held: None,
            hold: None,
            tip: None,
            map_title: String::new(),
            label: Default::default(),
            mission_level: None,
            explained: None,
            commands: Vec::new(),
            audio: None,
            audio_cur: crate::audio::Settings::default(),
            touch: false,
            fingers: Vec::new(),
            help_at: None,
            finger_pictures: Vec::new(),
            tries: false,
            audio_saved: (100, 100),
            player: 1,
            players: 0,
            seated: Vec::new(),
            seats: Vec::new(),
            signs: Default::default(),
            screen: (1600, 900),
            grey_pics: HashMap::new(),
            small_pics: HashMap::new(),
            white: None,
            boxes: Default::default(),
            pointer: (0.0, 0.0),
            script: Default::default(),
            glance: Default::default(),
            news: Default::default(),
            lesson: Default::default(),
            wares: Default::default(),
            saves: Default::default(),
            spell: None,
            history: Default::default(),
            ai_names: load_ai_names(),
            extras: Vec::new(),
            mark: [None; 2],
            relief: [None; 2],
            trade_pick: None,
            houses: 1,
            trade_refused: None,
            shaman_cast: None,
            shut: Vec::new(),
            units_opened: false,
            by_group: false,
            group_places: Vec::new(),
            window: Default::default(),
            visited: Default::default(),
            finder: Default::default(),
            mods: Default::default(),
            above_window: 0,
            general_page: false,
            veh_type: 0,
            trade_cat: 0,
            trade_good: 0,
            dat,
            set,
            open: Vec::new(),
            tooltip_names,
            texts,
            build_buttons,
            gone_buttons,
            spell_buttons,
            guise: None,
            worn: Default::default(),
            dark: false,
            about: None,
            text: TextRenderer::new()?,
            selected_building: None,
        };
        ui.bindings = ui.compute_bindings();
        ui.open_container(0);
        ui.open_bar(3, 9);
        ui.press_tooltip(0, "GUI_MAIN_BUILD_TT");
        Ok(ui)
    }

    // ---- lookup helpers ----

    fn container(&self, i: usize) -> Option<&Container> {
        self.dat.containers.get(i)?.as_ref()
    }

    fn tname(&self, id: u16) -> &str {
        self.tooltip_names
            .get(id as usize)
            .map_or("", |name| tables::plain(name))
    }

    /// The game texts (current language).
    pub fn texts_ref(&self) -> Option<&wusel_formats::text::Texts> {
        self.texts.as_ref()
    }

    fn text_by_name(&self, name: &str) -> String {
        self.texts
            .as_ref()
            .and_then(|t| t.by_name(name))
            .unwrap_or("")
            .to_string()
    }

    fn text_id(&self, id: u16) -> String {
        if id == 0xFFFF {
            return String::new();
        }
        self.texts
            .as_ref()
            .map(|t| t.get(id as usize).to_string())
            .unwrap_or_default()
    }

    fn good_name(&self, g: u8) -> String {
        if let Some(name) = own_names::good(g) {
            return name;
        }
        self.good_tip
            .get(&g)
            .map(|&t| self.text_id(t))
            .unwrap_or_else(|| format!("#{g}"))
    }

    pub fn name_of_good(&self, g: u8) -> String {
        self.good_name(g)
    }

    fn dialog(&self, c: usize) -> Option<&Dialog> {
        self.open.iter().find(|d| d.container == c)
    }

    fn is_open(&self, c: usize) -> bool {
        self.dialog(c).is_some()
    }

    fn ctl(&mut self, c: usize, id: u16) -> Option<&mut Ctl> {
        self.open
            .iter_mut()
            .find(|d| d.container == c)
            .map(|d| d.ctl.entry(id).or_default())
    }

    fn ctl_ref(&self, c: usize, id: u16) -> Option<&Ctl> {
        self.dialog(c)?.ctl.get(&id)
    }

    fn pressed(&self, c: usize, id: u16) -> bool {
        self.ctl_ref(c, id).is_some_and(|k| k.pressed)
    }

    fn set_pressed(&mut self, c: usize, id: u16, on: bool) {
        if let Some(k) = self.ctl(c, id) {
            k.pressed = on;
        }
    }

    fn set_hidden(&mut self, c: usize, id: u16, on: bool) {
        if let Some(k) = self.ctl(c, id) {
            k.hidden = on;
        }
    }

    /// A button that can do nothing now is grey and says why (option `explain_refusals`).
    fn refuse(&mut self, c: usize, id: u16, why: Option<String>) {
        let why = why.filter(|_| crate::options::on("explain_refusals"));
        if let Some(k) = self.ctl(c, id) {
            (k.disabled, k.tip) = (why.is_some(), why);
        }
    }

    fn set_disabled(&mut self, c: usize, id: u16, on: bool) {
        if let Some(k) = self.ctl(c, id) {
            k.disabled = on;
        }
    }

    pub fn set_text(&mut self, c: usize, id: u16, s: String) {
        if let Some(k) = self.ctl(c, id) {
            k.text = Some(s);
        }
    }

    /// Set a slider/bar value unless the player is dragging that slider.
    fn set_value(&mut self, c: usize, id: u16, v: i32) {
        if matches!(self.held, Some(Held::Slider(hc, hid)) if hc == c && hid == id) {
            return;
        }
        if let Some(k) = self.ctl(c, id) {
            k.value = Some(v.clamp(0, 100));
        }
    }

    /// The slider above the small map and the zoom of the main view follow each other. The
    /// new zoom, if the player moves the slider.
    pub fn share_zoom(&mut self, zoom: f32) -> Option<f32> {
        let held = matches!(self.held, Some(Held::Slider(0, ZOOM_TRACK))).then(|| self.value(0, ZOOM_TRACK));
        let reach = zoom::Reach::now();
        match self.zoom_wish.take().or(held).filter(|v| *v != reach.to_slider(zoom)) {
            Some(v) => Some(reach.of_slider(v)),
            None => {
                self.set_value(0, ZOOM_TRACK, reach.to_slider(zoom));
                None
            }
        }
    }

    fn value(&self, c: usize, id: u16) -> i32 {
        self.ctl_ref(c, id).and_then(|k| k.value).unwrap_or(0)
    }

    /// First control of a container with this tooltip name.
    fn by_tip(&self, c: usize, name: &str) -> Option<Control> {
        self.container(c)?
            .controls
            .iter()
            .find(|k| self.tname(k.tooltip) == name)
            .cloned()
    }

    /// Press a radio button and release the others of its group.
    fn press_radio(&mut self, c: usize, id: u16) {
        let Some(cont) = self.container(c) else {
            return;
        };
        let group = cont
            .controls
            .iter()
            .find(|k| k.id == id)
            .map_or(0, |k| k.group);
        let ids: Vec<u16> = cont
            .controls
            .iter()
            .filter(|k| group != 0 && k.group == group && k.id != id)
            .map(|k| k.id)
            .collect();
        for i in ids {
            self.set_pressed(c, i, false);
        }
        self.set_pressed(c, id, true);
    }

    fn press_tooltip(&mut self, c: usize, name: &str) {
        if let Some(k) = self.by_tip(c, name) {
            self.press_radio(c, k.id);
        }
    }

    // ---- dialogs ----

    /// Somebody has asked for the large window with the statistics since the last time.
    pub(crate) fn take_standing(&mut self) -> bool {
        std::mem::take(&mut self.standing)
    }

    /// The tab with the statistics leads to the large window alone, and the panel stays as it is: always in the
    /// modern interface, else for whoever wants it so. (A lesson speaks of the pages of the original.)
    pub(super) fn has_only_large_statistics(&self) -> bool {
        crate::options::may_compare() && !self.script.tutorial_game && (army::is_modern() || crate::settings::get().statistics_large)
    }

    /// Open a container, replacing whatever uses its surface slot.
    pub fn open_container(&mut self, i: usize) {
        let Some(slot) = self.container(i).map(|c| c.slot) else {
            return;
        };
        if self.is_open(i) {
            return;
        }
        self.close_slot(slot);
        for part in self.parts(i) {
            self.open_part(part);
        }
        self.open.sort_by_key(|d| {
            self.dat.containers[d.container]
                .as_ref()
                .map_or(0, |c| c.slot)
        });
        if self.is_modern() {
            self.modern_opened(i);
        }
    }

    fn open_part(&mut self, i: usize) {
        self.bars.forget(i);
        self.script.news.extend(wusel_game::screen::page(i).map(News::Page));
        self.open.push(Dialog {
            container: i,
            ctl: HashMap::new(),
        });
        if matches!(i, 28 | 75 | 76) {
            self.open_statistics(i);
        }
        if i == 58 {
            self.first_leaf();
        }
        if i == 29 {
            // type reset; button 1240 only looks selected
            self.sel.find = 0;
            self.set_pressed(29, 1240, true);
        }
        if i == 30 {
            // the specialists page opens with the first button shown
            // selected but no type chosen (+/- do nothing until a click)
            self.sel.spec = 0;
        }
    }

    /// Below the side panel, high windows have an overview of the realm, and higher
    /// ones a second view of the map, unless the options leave them out.
    pub fn fit_window(&mut self) {
        self.fit_map();
        self.settle_below();
        self.open_below();
    }

    /// Where the second view of the map is (x, y, width, height), if there is one.
    pub fn window_rect(&self) -> Option<[u32; 4]> {
        let k = self.page(tables::WINDOW).filter(|_| self.is_open(tables::WINDOW))?;
        let [x, mut y, w, h] = tables::WINDOW_RECT;
        // (with a line for its name it is lower)
        let head = if self.view_has_head() && self.is_laid(tables::WINDOW) { army::HEAD as u32 } else { 0 };
        y += head;
        // (as large as its box is)
        let laid = [f32::from(k.width) - in_land::AROUND[0], f32::from(k.height) - in_land::AROUND[1] - head as f32].map(|v| v as u32);
        let [w, h] = if self.is_laid(tables::WINDOW) { laid } else { [w, h] };
        Some([k.x as u32 + x, k.y as u32 + y, w, h])
    }

    fn close_slot(&mut self, slot: u16) {
        let dat = &self.dat;
        self.open.retain(|d| {
            dat.containers[d.container]
                .as_ref()
                .is_some_and(|c| c.slot != slot)
        });
    }

    /// Open a tab bar and its page, pressing the matching sub tab.
    fn open_bar(&mut self, bar: usize, default_page: usize) {
        self.bar = bar;
        self.open_container(bar);
        let page = *self.pages.get(&bar).unwrap_or(&default_page);
        self.open_page(page);
    }

    fn open_page(&mut self, page: usize) {
        self.asked = None;
        self.close_slot(3);
        self.turn_to(page);
        let page = self.lead(page);
        self.open_container(page);
        if page == tables::TOWN {
            self.offer_column(tables::ORNAMENTS);
        }
        self.pages.insert(self.bar, page);
        if let Some(&(name, _)) = tables::SUB_TABS.iter().find(|t| t.1 == if page == 77 { 35 } else { page }) {
            let bar = self.bar;
            self.press_tooltip(bar, name);
        } else if page == settings_pages::OWN {
            self.press_settings_tab();
        } else if page == match_page::PAGE {
            self.press_tooltip(self.bar, match_page::TAB);
        }
    }

    pub fn close_context(&mut self) {
        if self.context != Context::None {
            self.context = Context::None;
            self.work_area = None;
            self.show_main_tab(tables::MAIN_TABS[0]);
        }
    }

    /// The first page of a main tab: the game's panel does not keep which one was open last.
    fn show_main_tab(&mut self, (name, bar, page): (&str, usize, usize)) {
        self.press_tooltip(0, name);
        self.close_slot(3);
        // an economic contest shows its goods there
        self.pages.insert(bar, if bar == 8 && self.economy && page != match_page::PAGE { 77 } else { page });
        self.open_bar(bar, page);
    }

    /// Nothing was clicked but the land: whatever the panel showed gives way to the pages for
    /// building.
    pub fn land_clicked(&mut self) {
        let builds = (9..=13).chain([tables::ORNAMENTS]).any(|c| self.is_open(c));
        if self.context == Context::None && !builds {
            self.show_main_tab(tables::MAIN_TABS[0]);
        }
    }

    /// Show the context panel of a building (filled by `update`).
    pub fn show_building(&mut self, id: Id) {
        self.bars = Default::default();
        self.context = Context::Building { id };
        self.work_area = None;
        self.close_slot(3);
        // the panel itself is opened by the next update (it depends on the
        // building kind)
        self.open.retain(|d| {
            let s = self.dat.containers[d.container]
                .as_ref()
                .map_or(0, |c| c.slot);
            s != 2 && s != 6
        });
    }

    pub fn cancel_selection(&mut self) {
        self.work_area = None;
        if self.is_open(tables::ORNAMENTS) && !self.keeps_ornaments() {
            self.close_slot(3);
        }
        self.unchoose();
    }

    /// No house is chosen, and none looks chosen: a page that stays open keeps its buttons.
    fn unchoose(&mut self) {
        self.selected_building = None;
        for c in (9..=13).chain([tables::ORNAMENTS]) {
            self.release_buttons(c);
        }
    }

    /// No button of a page is pressed.
    fn release_buttons(&mut self, c: usize) {
        for k in self.open.iter_mut().filter(|d| d.container == c).flat_map(|d| d.ctl.values_mut()) {
            k.pressed = false;
        }
    }

    /// Commands produced by the interface since the last call.
    pub fn take_commands(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.commands)
    }

    /// New audio settings chosen in the options, if any.
    pub fn take_audio(&mut self) -> Option<crate::audio::Settings> {
        self.audio.take()
    }

    // ---- input ----

    /// Top-most visible control under the pixel (container, control index).
    fn hit(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        // (pages that are open together lie over each other)
        let mut ground = None;
        for d in self.open.iter().rev() {
            let laid = self.is_laid(d.container);
            if ground.is_some() && !laid {
                break;
            }
            let Some(c) = self.page(d.container) else {
                continue;
            };
            let (cx, cy) = (c.x as f32, c.y as f32);
            if x < cx || y < cy || x >= cx + c.width as f32 || y >= cy + c.height as f32 {
                continue;
            }
            for (k, ctl) in c.controls.iter().enumerate().rev() {
                if d.ctl.get(&ctl.id).is_some_and(|s| s.hidden) || ctl.state & 0x08 != 0 {
                    continue;
                }
                let (kx, ky) = (cx + ctl.x as f32, cy + ctl.y as f32);
                if x >= kx && y >= ky && x < kx + ctl.width as f32 && y < ky + ctl.height as f32 {
                    return Some((d.container, k));
                }
            }
            if !laid {
                return Some((d.container, usize::MAX));
            }
            ground.get_or_insert((d.container, usize::MAX));
        }
        ground
    }

    /// Whether the pixel belongs to the interface (not the game view).
    pub fn covers(&self, x: f32, y: f32) -> bool {
        let extra = || self.extras.iter().any(|e| (e.clickable() || e.look == plate::Look::Box) && e.contains(x, y));
        let rest = || [self.ground(), self.gap()].into_iter().flatten().any(|[l, t, w, h]| x >= l && y >= t && x < l + w && y < t + h);
        self.overlay_hit(x, y) || self.touch && self.on_pulse(x, y) || self.glance.covers(x, y) || self.news.covers(x, y) || self.hit(x, y).is_some() || extra() || rest() || self.on_ware(x, y)
    }

    fn control_at(&self, x: f32, y: f32) -> Option<(usize, Control)> {
        let (c, k) = self.hit(x, y)?;
        let there = self.page(c)?.controls.get(k);
        // (a finger is not that exact)
        if self.touch && self.is_laid(c) && there.is_none_or(|k| !can_be_pointed_at(k.kind)) {
            if let Some(near) = self.button_near(x, y) {
                return Some(near);
            }
        }
        Some((c, there?.clone()))
    }

    pub fn mouse_move(&mut self, x: f32, y: f32) {
        self.pointer = (x, y);
        self.label.rests = explain::at_pointer(self.touch);
        self.told_members.clear();
        self.glance.pulled(x, y);
        self.pull_below((x, y));
        self.lesson_pulled(x, y);
        if self.news_pulled(x, y) {
            (self.hover, self.about, self.tip) = (None, None, None);
            return self.label.moved(None, (x, y));
        }
        if let Some(Held::Slider(c, id)) = self.held {
            let v = self.slider_pos(c, id, x);
            if let Some(k) = self.ctl(c, id) {
                k.value = Some(v);
            }
        }
        if self.on_pulse(x, y) && !self.touch {
            (self.hover, self.about, self.tip) = (None, None, None);
            return self.label.moved(Some(pulse::LABEL), (x, y));
        }
        if let Some((n, name)) = self.glance_tip(x, y) {
            (self.hover, self.about, self.tip) = (None, None, Some((0xFFFF, 0xFFFF, Some(name))));
            return self.label.moved(Some(n), (x, y));
        }
        if let Some((n, name)) = self.news.tip(x, y) {
            (self.hover, self.about, self.tip) = (None, None, name.map(|name| (0xFFFF, 0xFFFF, Some(name))));
            let on = self.tip.is_some().then_some(NEWS + n);
            return self.label.moved(on, (x, y));
        }
        if let Some((n, e)) = self.extras.iter().enumerate().find(|(_, e)| e.tip.is_some() && e.contains(x, y)) {
            (self.hover, self.about, self.tip) = (None, e.about.clone(), Some((0xFFFF, 0xFFFF, e.tip.clone())));
            self.told_members.clone_from(&e.members);
            return self.label.moved(Some(EXTRAS + n as u64), (x, y));
        }
        let hit = self.control_at(x, y);
        self.hover = hit
            .as_ref()
            .filter(|(_, k)| can_be_pointed_at(k.kind))
            .map(|(c, k)| (*c, k.id));
        self.label.moved(hit.as_ref().map(|(c, k)| (*c as u64) << 16 | u64::from(k.id)), (x, y));
        self.about = hit.as_ref().and_then(|(c, k)| self.ctl_ref(*c, k.id)?.about.clone());
        self.tip = hit.and_then(|(c, k)| {
            let custom = self.ctl_ref(c, k.id).and_then(|s| s.tip.clone()).or_else(|| self.own_tip(c, &k));
            (custom.is_some() || k.tooltip != 0xFFFF).then_some((
                k.tooltip,
                if custom.is_some() {
                    0xFFFF
                } else {
                    k.tooltip_extra
                },
                custom,
            ))
        });
    }

    /// Slider value for a pointer x over the track `id`.
    fn slider_pos(&self, c: usize, id: u16, x: f32) -> i32 {
        let Some(cont) = self.page(c) else {
            return 0;
        };
        let Some(i) = cont.controls.iter().position(|k| k.id == id) else {
            return 0;
        };
        let t = &cont.controls[i];
        let kw = cont.controls.get(i + 1).map_or(10, |k| k.width) as f32;
        let x0 = cont.x as f32 + t.x as f32 + kw / 2.0;
        let span = (t.width as f32 - kw).max(1.0);
        (((x - x0) / span) * 100.0).round().clamp(0.0, 100.0) as i32
    }

    /// Mouse button pressed (left).
    pub fn click(&mut self, x: f32, y: f32) -> Option<UiEvent> {
        self.pointer = (x, y);
        self.label.clicked();
        if let Some(ev) = self.overlay_click(x, y) {
            return Some(ev);
        }
        // (a mouse only has to be there, and what it clicks on is the land)
        self.pulse_open = self.touch && self.on_pulse(x, y) && !self.pulse_open;
        if self.touch && self.on_pulse(x, y) {
            return Some(UiEvent::Clicked);
        }
        if let Some(group) = self.glance.group_at(x, y) {
            return Some(UiEvent::SelectGroup(group));
        }
        let view = crate::glance::view();
        if self.glance.click(x, y) {
            if crate::glance::view() != view {
                self.follow_stocks();
            }
            return Some(UiEvent::Clicked);
        }
        if let Some(event) = self.news_click(x, y) {
            return Some(event);
        }
        if !on_name_field(self, x, y) {
            self.saves.editing = false;
        }
        if let Some(e) = self
            .extras
            .iter()
            .find(|e| e.clickable() && e.contains(x, y))
            .cloned()
        {
            self.held = Some(Held::Extra(e.rect));
            self.commands.extend(e.act);
            match e.local {
                Some(Local::ShamanCast(s)) => {
                    let on = self.shaman_cast != Some(s);
                    self.leave_modes();
                    self.shaman_cast = on.then_some(s);
                }
                Some(Local::TradePick(id)) => {
                    let on = self.trade_pick != Some(id);
                    self.leave_modes();
                    self.trade_pick = on.then_some(id);
                }
                Some(Local::Target { good, amount }) => self.set_target(good, amount),
                Some(Local::Targets) => self.wares.target = !self.wares.target,
                Some(Local::Ware(good)) => self.open_ware(good),
                Some(Local::Free) => self.turn_free(),
                Some(Local::Good(good)) => self.choose_good(good),
                Some(Local::Page(page)) => self.open_page(page),
                Some(Local::Fold) => self.fold_task(),
                Some(Local::Below(part)) => self.hold_name(part),
                Some(Local::Corner { open }) => self.keep_view(open),
                Some(Local::CloseView) => self.keep_view(false),
                Some(Local::Unfold(which)) => self.unfold(which),
                Some(Local::EditSlots) => self.glance.edit_slots(),
                Some(Local::Squad(n)) => return Some(UiEvent::SelectGroup(n)),
                Some(Local::Customise) => self.customise(),
                Some(Local::Turn { key: "stock_view", .. }) => self.turn_bar(),
                Some(Local::Turn { key, to }) => crate::options::choose([(key, to)]),
                Some(Local::Take(line)) => self.take_line(line),
                Some(Local::Find(what)) => self.look_for(what),
                Some(Local::SwitchLook) => return Some(UiEvent::SwitchLook),
                Some(Local::Settings) => return Some(UiEvent::Settings),
                Some(Local::Report) => return Some(UiEvent::Report),
                Some(Local::Leave | Local::SaveAndLeave | Local::GiveUp) if self.just_asked() => {}
                Some(Local::GiveUp) => return Some(UiEvent::GiveUp),
                Some(Local::Stay) => self.show_main_tab(tables::MAIN_TABS[0]),
                Some(Local::Leave) => return Some(UiEvent::QuitToMenu),
                Some(Local::SaveAndLeave) => return Some(UiEvent::SaveAndQuit),
                Some(Local::Menu) => self.open_menu(),
                Some(Local::SaveNow) => return Some(self.save_match()),
                Some(Local::Saves { load }) => return Some(UiEvent::Saves { load }),
                Some(Local::Options) => self.show_main_tab(tables::MAIN_TABS[4]),
                Some(Local::AskToLeave) => self.ask_to_leave(),
                Some(Local::Many { page, by }) => {
                    self.hold(Some((page, by)));
                    self.many(page, by);
                }
                Some(Local::Fine) => {
                    let on = crate::options::on("hd_graphics");
                    crate::options::choose(["hd_graphics", "hd_ground"].map(|key| (key, if on { 0 } else { crate::options::best(key) })));
                }
                Some(Local::Sharper) => {
                    let next = crate::options::sharper(crate::options::value("sharpen"), crate::hd::on());
                    crate::options::choose([("sharpen", next)]);
                }
                Some(Local::Chains(house)) => return Some(UiEvent::Chains(Some(house))),
                Some(Local::ToolSooner(sooner)) => self.move_tool(sooner),
                Some(Local::TryThings) => return Some(UiEvent::TryThings),
                Some(Local::Standing) => {
                    // (the page of the panel stays: without it there would be a hole)
                    return Some(UiEvent::Standing);
                }
                Some(Local::Help | Local::HelpLine) => return Some(UiEvent::Help),
                None => {}
            }
            return Some(match e.goto {
                Some(p) => UiEvent::GoTo(p),
                None => UiEvent::Clicked,
            });
        }
        if self.view_click(x, y) || self.choose_pictured((x, y)) {
            return Some(UiEvent::Clicked);
        }
        let (c, k) = self.control_at(x, y)?;
        let st = self.ctl_ref(c, k.id).cloned().unwrap_or_default();
        if st.disabled || !self.control_allowed(c, k.kind, k.id) {
            return None;
        }
        match k.kind {
            0 | 13 | 19 => {
                self.held = Some(Held::Button(c, k.id));
                self.set_pressed(c, k.id, true);
                if matches!(Self::step_of(self.tname(k.tooltip)), Some((_, None))) {
                    self.hold(None);
                }
                Some(UiEvent::Clicked)
            }
            17 | 18 => {
                self.held = Some(Held::Repeat(
                    c,
                    k.id,
                    Instant::now() + Duration::from_millis(300),
                ));
                self.set_pressed(c, k.id, true);
                self.action(c, &k).or(Some(UiEvent::Clicked))
            }
            16 | 7 | 8 => {
                // the track is the knob's predecessor
                let track = if k.kind == 16 {
                    k.id
                } else {
                    let cont = self.container(c)?;
                    let i = cont.controls.iter().position(|q| q.id == k.id)?;
                    cont.controls.get(i.checked_sub(1)?)?.id
                };
                self.held = Some(Held::Slider(c, track));
                let v = self.slider_pos(c, track, x);
                if let Some(s) = self.ctl(c, track) {
                    s.value = Some(v);
                }
                Some(UiEvent::Clicked)
            }
            // (20: a field to write in)
            1 | 2 | 3 | 20 => self.action(c, &k).or(Some(UiEvent::Clicked)),
            _ => None,
        }
    }

    /// Mouse button released.
    pub fn mouse_up(&mut self, x: f32, y: f32) -> Option<UiEvent> {
        self.lesson_let_go();
        self.news_dropped();
        let went = self.let_go();
        self.drop_below();
        match self.glance.let_go(x, y) {
            Some(glance::What::Good(good)) if crate::options::on("ware_pages") => self.open_ware(good),
            Some(_) => self.glance.turn_list(),
            None => {}
        }
        match self.held.take()? {
            Held::Button(c, id) => {
                self.set_pressed(c, id, false);
                let (hc, k) = self.control_at(x, y)?;
                (hc == c && k.id == id && !went)
                    .then(|| self.action(c, &k))
                    .flatten()
            }
            Held::Repeat(c, id, _) => {
                self.set_pressed(c, id, false);
                None
            }
            Held::Extra(_) => None,
            Held::Slider(c, id) => {
                let v = self.value(c, id);
                self.slider_released(c, id, v);
                None
            }
        }
    }

    /// Auto-repeat of held type 17/18 buttons.
    fn repeat(&mut self) {
        if let Some(Held::Repeat(c, id, next)) = self.held {
            if Instant::now() >= next {
                self.held = Some(Held::Repeat(
                    c,
                    id,
                    Instant::now() + Duration::from_millis(100),
                ));
                let k = self
                    .container(c)
                    .and_then(|cont| cont.controls.iter().find(|k| k.id == id).cloned());
                if let Some(k) = k {
                    self.action(c, &k);
                }
            }
        }
    }

    // ---- drawing ----

    fn white(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache: &mut SpriteCache,
    ) -> SpriteRef {
        if self.white.is_none() {
            let mut s = cache.atlas.add(device, queue, 3, 3, &[255; 36], [0.0, 0.0]);
            let (cu, cv) = ((s.uv[0] + s.uv[2]) / 2.0, (s.uv[1] + s.uv[3]) / 2.0);
            s.uv = [cu, cv, cu, cv];
            self.white = Some(s);
        }
        self.white.unwrap()
    }

    /// A GUI image, optionally brightened (1, hover) or greyed (2, disabled).
    #[allow(clippy::too_many_arguments)]
    fn image(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache: &mut SpriteCache,
        gfx: &wusel_formats::gfx::GfxFile,
        img: u16,
        variant: u8,
    ) -> Option<SpriteRef> {
        match variant {
            0 => cache.get(device, queue, gfx, img as usize, 0),
            v => cache.get_shaded(device, queue, gfx, img as usize, v == 1),
        }
    }

    /// Draw text with the original's formats, wrapping for 6/7 and at
    /// explicit line breaks.
    #[allow(clippy::too_many_arguments)]
    fn draw_text(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache: &mut SpriteCache,
        batch: &mut Batch,
        s: &str,
        font: u8,
        rect: [f32; 4],
        fmt: u8,
        disabled: bool,
    ) {
        let clip = fmt & 0x80 != 0;
        let fmt = fmt & 0x7f;
        let (align, vc) = match fmt {
            1 | 7 => (Align::Center, false),
            2 => (Align::Right, false),
            3 => (Align::Left, true),
            4 => (Align::Center, true),
            5 => (Align::Right, true),
            _ => (Align::Left, false),
        };
        let lh = TextRenderer::line_height(font);
        let mut lines: Vec<String> = Vec::new();
        for para in s.split('\n') {
            if clip {
                // one line: cut what does not fit ("…"); a field being typed
                // in (caret "_" at the end) keeps its end visible instead
                let mut t = para.to_string();
                let mut fits = |me: &mut Self, t: &str| {
                    me.text.width(device, queue, &mut cache.atlas, t, font) <= rect[2]
                };
                if !fits(self, &t) {
                    let typing = t.ends_with('_');
                    let mut chars: Vec<char> = t.chars().collect();
                    while chars.len() > 1 {
                        if typing {
                            chars.remove(0);
                        } else {
                            chars.pop();
                        }
                        let c: String = chars.iter().collect();
                        t = if typing { format!("…{c}") } else { format!("{}…", c.trim_end()) };
                        if fits(self, &t) {
                            break;
                        }
                    }
                }
                lines.push(t);
                continue;
            }
            if matches!(fmt, 3..=5) {
                lines.push(para.to_string());
                continue;
            }
            lines.extend(crate::painter::wrap(para, rect[2], |s| self.text.line_width(s, font)));
        }
        if vc && lines.len() == 1 {
            self.text.draw(
                device,
                queue,
                &mut cache.atlas,
                batch,
                &lines[0],
                font,
                rect,
                align,
                true,
                disabled,
            );
            return;
        }
        for (i, l) in lines.iter().enumerate() {
            let r = [rect[0], rect[1] + i as f32 * lh, rect[2], lh];
            self.text.draw(
                device,
                queue,
                &mut cache.atlas,
                batch,
                l,
                font,
                r,
                align,
                false,
                disabled,
            );
        }
    }

    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache: &mut SpriteCache,
        sets: &mut Sets,
        batch: &mut Batch,
    ) {
        if sets.get(self.set).is_none() {
            return;
        }
        let white = self.white(device, queue, cache);
        // building pictures need the tribe's building set
        let mut pics: Vec<(u16, [f32; 4], bool)> = Vec::new();
        let mut names: Vec<(String, [f32; 4], bool)> = Vec::new();
        let with_names = crate::options::on("menu_names");
        let mut texts: Vec<(String, u8, [f32; 4], u8, bool)> = Vec::new();
        let open: Vec<usize> = self.open.iter().map(|d| d.container).collect();
        for ci in open {
            let Some(c) = self.page(ci).cloned() else {
                continue;
            };
            let state: HashMap<u16, Ctl> =
                self.dialog(ci).map(|d| d.ctl.clone()).unwrap_or_default();
            let (cx, cy) = (c.x as f32, c.y as f32);
            let times = if ci == 0 { self.map_times() } else { 1.0 };
            if ci == tables::OVERVIEW && self.is_laid(ci) && c.controls.is_empty() {
                self.draw_overview((device, queue), cache, sets, batch, [cx, cy, c.width.into(), c.height.into()]);
            } else if ci == tables::WINDOW && !self.has_boxes() && self.is_laid(ci) {
                self.draw_lower_view((device, queue), cache, sets, batch, &white, [cx, cy, c.width.into(), c.height.into()]);
            } else if ci == tables::WINDOW && self.has_boxes() && self.container(ci).is_some_and(|own| [own.width, own.height] != [c.width, c.height]) {
                self.draw_panel_box((device, queue), cache, sets, batch, [cx, cy, c.width.into(), c.height.into()]);
                if let Some(picture) = self.window_rect() {
                    let [x, y, w, h] = picture.map(|v| v as f32);
                    glance::outline(batch, &white, [x - 1.0, y - 1.0, w + 2.0, h + 2.0], glance::UNDER);
                }
            } else if c.background > 0 {
                let gfx = sets.get(self.set).unwrap();
                // (the page about graphics has a house of its own behind what we have in its place)
                let plain = if ci == 36 && crate::options::may_change_pictures() { self.container(38) } else { None };
                let ground = plain.map_or(c.background, |p| p.background);
                if let Some(s) = cache.get(device, queue, gfx, ground as usize, 0) {
                    batch.push_scaled(&s, [cx, cy], times, [255; 4]);
                }
                if times > 1.0 {
                    self.draw_map_foot((device, queue), cache, sets, batch);
                }
            }
            let mut track_value = 0;
            let spells = (ci == 56).then(|| self.spell_buttons.clone());
            let spells = spells.as_ref();
            for k in &c.controls {
                let mut st = state.get(&k.id).cloned().unwrap_or_default();
                // a tutorial's control mask greys what it locks
                st.disabled |= !self.control_allowed(ci, k.kind, k.id);
                if k.kind == 16 {
                    track_value = st.value.unwrap_or(k.param2.max(0) as i32);
                }
                if st.hidden || k.state & 0x08 != 0 {
                    continue;
                }
                let (kx, ky) = (cx + k.x as f32, cy + k.y as f32);
                // (what it shows is told by its size in the file)
                let [width, height] = self.file_size(ci, k);
                let in_file = Control { width, height, ..k.clone() };
                let times = if width == k.width || width == 0 { times } else { f32::from(k.width) / f32::from(width) };
                let hover = self.hover == Some((ci, k.id));
                if let Some(name) = with_names.then(|| self.menu_name(ci, k)).flatten() {
                    names.push((name, [kx, ky, k.width as f32, k.height as f32], st.disabled));
                }
                // whoever has a guise sees his own buildings, settlers and goods
                let own = self.guise.zip(self.shown(ci, &in_file, &st)).map_or_else(Vec::new, |(people, what)| {
                    cache.icon((device, queue), what, people, self.player.saturating_sub(1), st.disabled)
                });
                if !own.is_empty() {
                    let r = [kx, ky, k.width as f32, k.height as f32];
                    // (the tribes' own images have these states drawn)
                    match (st.pressed, hover && !matches!(k.kind, 6 | 16)) {
                        (true, _) => batch.push_rect(&white, r, [200, 160, 60, 150]),
                        (false, true) => batch.push_rect(&white, r, [255, 240, 190, 50]),
                        _ => {}
                    }
                    crate::guise::into_frame(batch, &own, r);
                } else if let Some(&sidebars::Button::Drawn(spell)) = spells.and_then(|s| s.get(&k.id)) {
                    let r = [kx, ky, k.width as f32, k.height as f32];
                    if st.pressed {
                        batch.push_rect(&white, r, [200, 160, 60, 150]);
                    }
                    let look = if st.disabled { SpellLook::Grey } else if hover || st.pressed { SpellLook::Chosen } else { SpellLook::Plain };
                    if let Some(s) = cache.spell((device, queue), spell, look) {
                        batch.push(&s, [kx + ((r[2] - 48.0) / 2.0).round(), ky + ((r[3] - 34.0) / 2.0).round()], [255; 4]);
                    }
                } else if let Some(b) = st.pic {
                    let r = [kx, ky, k.width as f32, k.height as f32];
                    if st.pressed || hover {
                        batch.push_rect(&white, r, [200, 160, 60, if st.pressed { 150 } else { 60 }]);
                    }
                    pics.push((b, r, st.disabled));
                } else if let Some((tribe, vtype, player)) = st.vehicle {
                    let r = [kx, ky, k.width as f32, k.height as f32];
                    if st.pressed {
                        batch.push_rect(&white, r, [200, 160, 60, 150]);
                    }
                    // (whoever has a guise sees his own in it)
                    let guise = self.guise.filter(|_| tribe == self.tribe);
                    let parts = guise.map(|people| cache.machine((device, queue), vtype, people, player)).unwrap_or_default();
                    crate::guise::into_frame(batch, &parts, r);
                    let set = crate::scene::vehicle_set(tribe);
                    let job = crate::scene::vehicle_job(vtype);
                    let img = sets.get(set).filter(|_| parts.is_empty()).and_then(|g| {
                        let i = g.frame(job, 1, 0).or_else(|| g.frame(job, 2, 0))?;
                        cache.get(device, queue, g, i, player)
                    });
                    if let Some(sp) = img {
                        let f = (r[2] / sp.size[0]).min(r[3] / sp.size[1]).min(1.0);
                        let (w, h) = (sp.size[0] * f, sp.size[1] * f);
                        batch.push_rect(
                            &sp,
                            [r[0] + (r[2] - w) / 2.0, r[1] + (r[3] - h) / 2.0, w, h],
                            [255; 4],
                        );
                    }
                } else if let Some((image, _)) = st.image.filter(|_| st.cut) {
                    let gfx = sets.get(self.set).unwrap();
                    if let Some(s) = self.image(device, queue, cache, gfx, image, 0) {
                        batch.push_top(&s, [kx + ((k.width as f32 - s.size[0]) / 2.0).round(), ky], k.height as f32, [255; 4]);
                    }
                } else if k.kind == 10 {
                    let value = st.value.unwrap_or(k.param2.max(0) as i32).clamp(0, 100) as f32;
                    let fine = crate::options::on("fine_bars");
                    let value = if fine { self.bars.shown((ci, k.id), value, Instant::now()) } else { value };
                    health_bar(batch, &white, [kx, ky, k.width as f32, k.height as f32], value, fine);
                } else if k.kind == 9 {
                    if let Some(graph) = &st.graph {
                        Self::draw_graph(
                            graph,
                            [kx, ky, k.width as f32, k.height as f32],
                            &white,
                            batch,
                        );
                    } else if let Some(rows) = &st.chart {
                        self.draw_chart(
                            rows,
                            [kx, ky, k.width as f32, k.height as f32],
                            &white,
                            batch,
                            &mut texts,
                        );
                    }
                } else if !matches!(k.kind, 4 | 14 | 15 | 19 | 20 | 21) {
                    let (img, pimg) = st.image.unwrap_or((k.image, k.pressed_image));
                    let (set, img, pimg) = match spells.and_then(|s| s.get(&k.id)) {
                        Some(&sidebars::Button::Of(set, img, pimg)) if sets.get(set).is_some() => (set, img, pimg),
                        _ => (self.set, img, pimg),
                    };
                    // pressed image 0 is real for the minimap filter toggles
                    // (their images are gfx 0..7)
                    let zero_ok = ci == 0 && k.kind == 1;
                    let img = if st.pressed && (pimg > 0 || zero_ok) { pimg } else { img };
                    let variant = if st.disabled {
                        2
                    } else if hover && !matches!(k.kind, 6 | 16) {
                        1
                    } else {
                        0
                    };
                    let at = if matches!(k.kind, 7 | 8) {
                        // knob inside the preceding track
                        let tw = c
                            .controls
                            .iter()
                            .position(|q| q.id == k.id)
                            .and_then(|i| i.checked_sub(1))
                            .map_or(k.width, |i| c.controls[i].width);
                        let off = (tw.saturating_sub(k.width)) as f32 * track_value as f32 / 100.0;
                        [kx + off.round(), ky]
                    } else {
                        [kx, ky]
                    };
                    if img > 0 || (zero_ok && st.pressed) {
                        let gfx = sets.get(set).unwrap();
                        if let Some(s) = self.image(device, queue, cache, gfx, img, variant) {
                            batch.push_scaled(&s, at, times, [255; 4]);
                        }
                    }
                }
                if let Some(t) = st.text.as_ref().filter(|t| !t.is_empty()) {
                    let p = if st.pressed { 1.0 } else { 0.0 };
                    texts.push((
                        t.clone(),
                        st.font.unwrap_or(k.font),
                        [
                            kx + 2.0 + p,
                            ky + k.param2.min(0) as f32 + p,
                            k.width as f32 - 4.0,
                            k.height as f32,
                        ],
                        // the save page cuts names that do not fit (0x80)
                        k.text_format | if ci == 33 { 0x80 } else { 0 },
                        st.disabled,
                    ));
                }
            }
        }
        self.draw_rest((device, queue), cache, sets, batch);
        // (what is in it comes later)
        if let Some(p) = self.below_at(below::Part::Groups) {
            self.draw_panel_box((device, queue), cache, sets, batch, [0.0, p.y as f32, edges::WIDTH, p.high as f32]);
        }
        if let Some(beside) = self.wares.beside {
            self.draw_box((device, queue), cache, sets, batch, beside);
            pics.extend(self.wares.houses.iter().map(|&(house, at)| (house, at, false)));
        }
        // building pictures, scaled into their frames
        if !pics.is_empty() {
            for (b, r, grey) in pics {
                // (some tribes borrow houses)
                let look = wusel_game::dark::set::look(self.tribe, b);
                let set = 10 + u32::from(look.tribe);
                if let Some(gfx) = sets.get(set) {
                    let Some(layers) = gfx.building_layers(look.btype as usize) else {
                        continue;
                    };
                    let Some((i, _)) = gfx.layer_frames(layers.start + 1) else {
                        continue;
                    };
                    let s = if self.dark {
                        // (nobody has drawn small pictures of its big houses)
                        self.small_pic(device, queue, cache, gfx, (set, i, grey), [r[2], r[3]])
                    } else if grey {
                        match self.grey_pics.get(&(set, i)) {
                            Some(s) => Some(*s),
                            None => gfx.image_for(i, 0).ok().map(|im| {
                                let mut rgba = im.rgba.clone();
                                for p in rgba.chunks_mut(4) {
                                    let l = ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as u8;
                                    p[..3].fill(l);
                                }
                                let s = cache.atlas.add(device, queue, im.width, im.height, &rgba, [-im.left as f32, -im.top as f32]);
                                self.grey_pics.insert((set, i), s);
                                s
                            }),
                        }
                    } else {
                        cache.get(device, queue, gfx, i, 0)
                    };
                    let Some(s) = s else {
                        continue;
                    };
                    let k = (r[2] / s.size[0]).min(r[3] / s.size[1]).min(1.0);
                    let (w, h) = (s.size[0] * k, s.size[1] * k);
                    batch.push_rect(
                        &s,
                        [r[0] + (r[2] - w) / 2.0, r[1] + (r[3] - h) / 2.0, w, h],
                        [look.tint[0], look.tint[1], look.tint[2], 255],
                    );
                }
            }
        }
        for (name, [x, y, w, h], dim) in names {
            use menu_names::{FONT, LINE, SCALE};
            let (lines, small) = menu_names::lines(&name, w - 2.0, |s| self.text.line_width(s, FONT) * SCALE);
            let top = y + h - LINE * lines.len() as f32 - 1.0;
            for (i, line) in lines.iter().enumerate() {
                let r = [x, top + LINE * i as f32, w, LINE];
                self.text.draw_styled(device, queue, &mut cache.atlas, batch, line, FONT, r, Align::Center, false, SCALE * small, false, dim);
            }
        }
        for (s, font, rect, fmt, dis) in texts {
            self.draw_text(device, queue, cache, batch, &s, font, rect, fmt, dis);
        }
        self.draw_extras(device, queue, cache, sets, batch, &white);
        self.above_window = batch.len();
        self.draw_pulse(device, queue, cache, batch);
        self.draw_news((device, queue), cache, batch);
        self.draw_glance(device, queue, cache, sets, batch, &white);
        self.draw_script(device, queue, cache, sets, batch, &white);
        self.draw_tooltip(device, queue, cache, sets, batch);
        self.draw_pulse_told(device, queue, cache, batch);
    }

    /// Horizontal bars in an owner-drawn area (statistics).
    fn draw_chart(
        &self,
        rows: &[(String, String, f32, [u8; 3])],
        r: [f32; 4],
        white: &SpriteRef,
        batch: &mut Batch,
        texts: &mut Vec<(String, u8, [f32; 4], u8, bool)>,
    ) {
        batch.push_rect(white, r, [0, 0, 0, 120]);
        if rows.is_empty() {
            return;
        }
        let rh = ((r[3] - 8.0) / rows.len() as f32).min(22.0);
        let label_w = 110.0;
        let bar_w = r[2] - label_w - 50.0;
        for (i, (label, value, f, col)) in rows.iter().enumerate() {
            let y = r[1] + 4.0 + i as f32 * rh;
            let w = (bar_w * f.clamp(0.0, 1.0)).max(1.0);
            batch.push_rect(
                white,
                [r[0] + label_w, y + 3.0, w, rh - 6.0],
                [col[0], col[1], col[2], 255],
            );
            texts.push((
                label.clone(),
                12,
                [r[0] + 4.0, y, label_w - 6.0, rh],
                3,
                false,
            ));
            texts.push((
                value.clone(),
                12,
                [r[0] + label_w + w + 4.0, y, 50.0, rh],
                3,
                false,
            ));
        }
    }

    /// The explanation of what is under the pointer in the bottom-right
    /// corner (the size of container 73, taller for long translations), above
    /// the messages if they reach that far, and the label with its name at the
    /// pointer; or both in one box. Where they are is as in the original, not how they look ([`flat`]).
    fn draw_tooltip(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch) {
        if crate::options::on("explain_beside") {
            self.explained = None;
            return self.draw_explanation((device, queue), cache, sets, batch);
        }
        if let Some((_, ext, _)) = self.tip {
            let text = self.about.clone().unwrap_or_else(|| self.text_id(ext));
            self.explained = Some((text, std::time::Instant::now()));
        }
        let (tip, screen) = (self.tip.clone(), self.screen);
        if let Some((text, since)) = self.explained.clone()
            && since.elapsed() < crate::label::STAYS
        {
            if !text.trim().is_empty() {
                let w = HINT.min(screen.0 as f32);
                let lines = flat::lines(&mut self.text, text.trim(), w - 2.0 * flat::PAD[0], flat::TEXT);
                let h = lines.len() as f32 * flat::LINE + 2.0 * flat::PAD[1];
                // (above the messages, where they take the whole edge)
                let x = (screen.0 as f32 - w - EDGE).max(0.0);
                let below = self.messages_top_at(x + 1.0).unwrap_or(screen.1 as f32);
                // (nor on the second view)
                let y = self.view_in_land().map_or(below, |view| below.min(view[1])) - h - EDGE;
                self.draw_label((device, queue), cache, batch, [x, y, w, h]);
                for (i, l) in lines.iter().enumerate() {
                    self.say((device, queue), cache, batch, l, flat::TEXT, flat::INK, [x + flat::PAD[0], y + flat::PAD[1] + i as f32 * flat::LINE, flat::LINE]);
                }
            }
        }
        let Some((n, _, custom)) = tip else { return };
        let name = custom.unwrap_or_else(|| self.text_id(n));
        if let Some(at) = self.label.spot()
            && !name.is_empty()
        {
            let size = self.name_size(&name);
            let at = self.beside_statistics(explain::under(at, size, [screen.0 as f32, screen.1 as f32]), size);
            self.draw_name((device, queue), cache, batch, &name, at);
        }
    }
}

/// How wide the box with a long explanation is, and how far from the edges of the screen.
const HINT: f32 = 330.0;
const EDGE: f32 = 10.0;

/// Kinds of controls that say what they are when the pointer is over them.
fn can_be_pointed_at(kind: u8) -> bool {
    matches!(kind, 0..=3 | 5 | 7 | 8 | 13 | 17..=20)
}

/// The original's health bar: the lower part green, the rest red, each inner column shaded
/// by its ramp entry, in a sunken frame. `fine`: also parts of a pixel.
fn health_bar(batch: &mut Batch, white: &SpriteRef, [x0, y, w, h]: [f32; 4], percent: f32, fine: bool) {
    let ih = (h - 2.0).max(0.0);
    let n = percent.clamp(0.0, 100.0) * (ih * 0.01);
    // (a part of a pixel is a paler one)
    let (n, part) = if fine { (n.floor(), n.fract()) } else { ((n + 0.5).trunc().min(ih), 0.0) };
    let iw = (w - 2.0).max(1.0) as usize;
    let ramp = |base: [f32; 3], e: usize| -> [u8; 4] {
        let f = if e == 0 { 1.0 } else { 1.0 + (e as f32 - 1.0) * 0.08 };
        let c = base.map(|b| (b * f).trunc().min(255.0) as u8);
        [c[0], c[1], c[2], 255]
    };
    for col in 0..iw {
        let e = col * 16 / iw;
        let x = x0 + 1.0 + col as f32;
        if n > 0.0 {
            batch.push_rect(white, [x, y + h - 1.0 - n, 1.0, n], ramp([10.0, 150.0, 3.0], e));
        }
        if n < ih {
            batch.push_rect(white, [x, y + 1.0, 1.0, ih - n], ramp([150.0, 4.0, 12.0], e));
        }
        if part > 0.0 {
            let [r, g, b, _] = ramp([10.0, 150.0, 3.0], e);
            batch.push_rect(white, [x, y + h - 2.0 - n, 1.0, 1.0], [r, g, b, (part * 255.0) as u8]);
        }
    }
    let (dark, light) = ([50, 41, 45, 255], [199, 178, 111, 255]);
    batch.push_rect(white, [x0, y, 1.0, h], dark);
    batch.push_rect(white, [x0 + w - 1.0, y, 1.0, h], light);
    batch.push_rect(white, [x0, y, w, 1.0], dark);
    batch.push_rect(white, [x0, y + h - 1.0, w, 1.0], light);
}

/// Labels (type 4) directly below a control, left to right.
fn labels_below(c: &Container, k: &Control) -> Vec<Control> {
    let bottom = k.y as i32 + k.height as i32;
    let mut v: Vec<Control> = c
        .controls
        .iter()
        .filter(|l| l.kind == 4)
        .filter(|l| {
            let ly = l.y as i32;
            ly >= bottom - 6
                && ly <= bottom + 12
                && (l.x as i32) < k.x as i32 + k.width as i32
                && (l.x as i32 + l.width as i32) > k.x as i32
        })
        .cloned()
        .collect();
    v.sort_by_key(|l| l.x);
    v
}

/// Label right of a control on the same row (within 60 px).
fn label_right(c: &Container, k: &Control) -> Option<Control> {
    let right = k.x as i32 + k.width as i32;
    c.controls
        .iter()
        .filter(|l| l.kind == 4)
        .filter(|l| {
            let lx = l.x as i32;
            let ly = l.y as i32;
            lx >= right - 4
                && lx <= right + 60
                && ly + l.height as i32 > k.y as i32
                && ly < k.y as i32 + k.height as i32
        })
        .min_by_key(|l| l.x)
        .cloned()
}

/// Label beside a control (left or right, same row, within 25 px).
fn label_beside(c: &Container, k: &Control) -> Option<Control> {
    c.controls
        .iter()
        .filter(|l| l.kind == 4 && (l.y as i32 - k.y as i32).abs() <= 4)
        .filter(|l| {
            let gap_r = l.x as i32 - (k.x as i32 + k.width as i32);
            let gap_l = k.x as i32 - (l.x as i32 + l.width as i32);
            (-4..=25).contains(&gap_r) || (-4..=25).contains(&gap_l)
        })
        .min_by_key(|l| (l.x as i32 - k.x as i32).abs())
        .cloned()
}

/// The pixel is on the save page's name field.
fn on_name_field(ui: &Ui, x: f32, y: f32) -> bool {
    ui.control_at(x, y)
        .is_some_and(|(c, k)| c == 33 && k.kind == 20)
}

/// The game's text that names a good.
pub fn good_text(g: u8) -> Option<String> {
    let known = &wusel_formats::defines::GOODS;
    let name = known.iter().find(|(n, _)| *n == i32::from(g))?.1.strip_prefix("GOOD_")?;
    let short = tables::GOOD_ABBR.iter().find(|(_, long)| *long == name)?.0;
    Some(format!("GUI_GOODS_{short}_TT"))
}

/// `Config/AINames.cfg` `[AINAMES]` Player1..Player8.
fn load_ai_names() -> Vec<String> {
    let Some(dir) = wusel_formats::install::find() else {
        return Vec::new();
    };
    let path = wusel_formats::install::resolve(&dir.join("Config").join("AINames.cfg"));
    let Ok(b) = std::fs::read(path) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&b);
    (1..=8)
        .map(|i| {
            let key = format!("Player{i}");
            text.lines()
                .map(str::trim)
                .find(|l| l.split('=').next().map(str::trim) == Some(key.as_str()))
                .and_then(|l| l.split_once('='))
                .map(|(_, v)| v.trim().trim_matches('"').to_string())
                .unwrap_or_default()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The letters open each page of the first three tabs (with the installed game only).
    #[test]
    fn letters_reach_all_pages() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for tribe in [0, 1, 2, 4] {
            let mut ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            for (main, count) in [(0, 5), (1, 4), (2, 3)] {
                let mut seen = Vec::new();
                for nth in 0..count {
                    assert!(ui.open_tab(main, nth).is_some(), "tribe {tribe}: tab {main}, {nth}");
                    let page = ui.pages[&ui.bar];
                    assert!(!seen.contains(&page), "tribe {tribe}: tab {main}, {nth} opens {page} again");
                    seen.push(page);
                }
                assert!(ui.open_tab(main, count).is_none(), "tribe {tribe}: more tabs in {main}");
            }
            assert!(ui.ask_to_quit().is_some() && ui.is_open(34), "tribe {tribe}");
            assert!(ui.show_players().is_some() && ui.is_open(58), "tribe {tribe}");
        }
    }

    /// The page of what is made of what shows the houses that can be built, no more and no less,
    /// also those of our own tribes (with the installed game only).
    #[test]
    fn the_chains_have_the_houses_of_the_build_menu() {
        use wusel_game::ids::building;
        use wusel_match::{GameId, Rulebook, setup::Tribe};
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let book = Rulebook { s4: Some(rules.clone().into()), ..Rulebook::default() };
        for number in GameId::S4.all_tribes() {
            let word = |b: u16| {
                // (the menu says "port" and "shipyard", whichever way they will face)
                let b = i32::from(match b {
                    31 => building::SHIPYARDA,
                    32 => building::PORTA,
                    b => building::canonical(b),
                });
                wusel_formats::own::name(wusel_formats::defines::BUILDING_TYPES, wusel_formats::own::BUILDING_TYPES, b).unwrap_or("?").to_owned()
            };
            let menu: std::collections::BTreeSet<String> = Ui::new(&dir, number, rules.names()).unwrap().build_buttons.values().map(|b| word(*b)).collect();
            let page = wusel_chains::usual(&book, Tribe { game: GameId::S4, number }).unwrap();
            let page: std::collections::BTreeSet<String> = page.houses.iter().map(|h| h.name.clone()).collect();
            let (more, less): (Vec<_>, Vec<_>) = (page.difference(&menu).collect(), menu.difference(&page).collect());
            assert!(more.is_empty() && less.is_empty(), "tribe {number}: only on the page {more:?}, only in the menu {less:?}");
        }
    }

    /// The way to the chains covers nothing of the original in the panel of any building
    /// (with the installed game only).
    #[test]
    fn the_way_to_the_chains_has_room() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for tribe in [0, 1, 2, 4] {
            let ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            for n in 14..=24 {
                let c = ui.container(n).unwrap();
                let [x, y, w, h] = panels::chains_place(c).map(|v| v as i32);
                // (the name of the building makes room for it: `name_house`)
                let name = c.controls.iter().find(|k| k.kind == 4 && k.font == 4 && k.width >= 150 && k.y < 20).unwrap();
                for k in c.controls.iter().filter(|k| k.id != name.id) {
                    let (kx, ky) = (i32::from(c.x) + i32::from(k.x), i32::from(c.y) + i32::from(k.y));
                    let apart = kx >= x + w || kx + i32::from(k.width) <= x || ky >= y + h || ky + i32::from(k.height) <= y;
                    assert!(apart, "tribe {tribe}, panel {n}: {} at {kx},{ky} lies under {x},{y}", ui.tname(k.tooltip));
                }
                // (in the line of the name)
                let line = i32::from(c.y) + i32::from(name.y);
                assert!(y <= line && y + h >= line + i32::from(name.height), "tribe {tribe}, panel {n}: {x},{y}");
                assert!(x + w <= i32::from(c.x) + i32::from(c.width), "tribe {tribe}, panel {n}: {x},{y}");
            }
        }
    }

    /// The "?" covers nothing of the original in anything that stands at the panel (with the
    /// installed game only).
    #[test]
    fn the_way_to_the_help_has_room() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for tribe in [0, 1, 2, 4] {
            let mut ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            let [x, y, w, h] = told::PLACE.map(|v| v as i32);
            // (beside the computer, and no higher or lower than that)
            let computer = ui.container(0).unwrap().controls.iter().find(|k| k.id == 610).unwrap();
            assert!(x >= i32::from(computer.x + computer.width) && y >= i32::from(computer.y) && y + h <= i32::from(computer.y + computer.height), "tribe {tribe}");
            for main in 0..3 {
                for nth in 0..5 {
                    ui.open_tab(main, nth);
                    for c in ui.open.iter().filter_map(|d| ui.container(d.container)) {
                        for k in c.controls.iter().filter(|k| can_be_pointed_at(k.kind)) {
                            let (kx, ky) = (i32::from(c.x) + i32::from(k.x), i32::from(c.y) + i32::from(k.y));
                            let apart = kx >= x + w || kx + i32::from(k.width) <= x || ky >= y + h || ky + i32::from(k.height) <= y;
                            assert!(apart, "tribe {tribe}, tab {main}, {nth}: {} at {kx},{ky} ({}x{}) lies under {x},{y}", ui.tname(k.tooltip), k.width, k.height);
                        }
                    }
                }
            }
        }
    }

    /// The ways out of the page for leaving a match lie below everything of the original (with the
    /// installed game only).
    #[test]
    fn the_page_for_leaving_has_room() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for tribe in [0, 1, 2, 4] {
            let ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            let c = ui.container(34).unwrap();
            // giving up, below it the simulation and a report
            for top in [216, 246, 276] {
                let under = c.controls.iter().find(|k| i32::from(k.y) + i32::from(k.height) > top && i32::from(k.y) < top + 26);
                assert!(under.is_none(), "tribe {tribe}: {:?} lies under {top}", under.map(|k| (k.kind, k.y, k.height)));
            }
            assert!(c.height == 0 || c.height >= 302, "tribe {tribe}: {}", c.height);
        }
    }

    /// Every button of every tribe's build menu, of its soldiers and spells stands for something
    /// that the tribe has (with the installed game only).
    #[test]
    fn buttons_of_all_tribes_do_something() {
        use wusel_game::ids::building;
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for tribe in [0, 1, 2, 4] {
            let ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            let names = |c: usize| {
                let all = ui.container(c).unwrap().controls.iter().filter(|k| k.kind == 2 || k.kind == 3);
                all.map(|k| (k.id, ui.tname(k.tooltip).to_owned())).collect::<Vec<_>>()
            };
            for page in (9..=13).chain([tables::ORNAMENTS]) {
                for (id, name) in names(page) {
                    if ["GUI_BB_LOCGLO_TT", "GUI_BB_EYECATCHERGENERAL_TT"].contains(&name.as_str()) {
                        continue;
                    }
                    let b = ui.build_buttons.get(&id).copied();
                    // (a port and a shipyard are there once for every direction, not as themselves)
                    let kind = b.map(|b| match b {
                        31 => building::SHIPYARDA,
                        32 => building::PORTA,
                        b => b,
                    });
                    let known = kind.is_some_and(|b| rules.data.buildings[usize::from(tribe)].contains_key(&i32::from(b)));
                    assert!(known, "tribe {tribe}, page {page}: {name} builds {b:?}");
                }
            }
            for level in ["L1_TT", "L2_TT", "L3_TT"] {
                let kinds = names(48).into_iter().filter(|(_, name)| name.ends_with(level) && military::soldier_of(tribe, name).is_some()).count();
                assert_eq!(kinds, 3, "tribe {tribe}: soldiers of {level}");
            }
            assert_eq!(names(56).iter().filter(|(_, name)| sidebars::spell_of(name).is_some()).count(), 8, "tribe {tribe}: spells");
        }
    }

    /// A spell that the kin of a tribe of ours does not have never shows what the kin has there:
    /// it has a drawing of ours or the button of the tribe it comes from (with the installed game only).
    #[test]
    fn spells_of_our_tribes_have_buttons_of_their_own() {
        use folk::Effect;
        use wusel_game::magic::spell;
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for f in folk::all() {
            let ui = Ui::new(&dir, f.tribe, rules.names()).unwrap();
            for k in &ui.container(56).unwrap().controls {
                let Some(n) = sidebars::spell_of(ui.tname(k.tooltip)) else { continue };
                let effect = folk::effect(f.tribe, n);
                let button = ui.spell_buttons.get(&k.id);
                let fits = match effect {
                    Effect::Of(_, spell::GIFT) => button.is_none(),
                    Effect::Of(_, spell::CONVERT_GOODS | spell::TERRAIN) => matches!(button, Some(sidebars::Button::Drawn(_))),
                    Effect::Of(tribe, m) if (tribe, m) == (f.kin, n) => button.is_none(),
                    Effect::Of(..) => matches!(button, Some(sidebars::Button::Of(set, image, _)) if *set != ui.set && *image > 0),
                    _ => matches!(button, Some(sidebars::Button::Drawn(_))),
                };
                assert!(fits, "{} {n}: {effect:?} shows {button:?}", f.name);
            }
        }
    }
}
