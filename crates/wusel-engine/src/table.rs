//! Matches of the games that are not Settlers IV. Each of them has a crate
//! that draws it, reads the players' devices and gives their orders: a
//! [`Table`]. The client keeps the window, the match, the network and the
//! files, in a [`Play`]. (Settlers IV has its own, older [`crate::scene`].)

pub(crate) mod s2;
pub(crate) mod s3;
mod wl;
pub(crate) use s2::{guise, styles};
pub(crate) use wl::{KEPT, kept};

use crate::ahead::{self, Ahead};
use crate::among::Backdrop;
use crate::fingers::{Area, Button, Finger, Fingers, Key, Stroke, There};
use crate::gpu::Gpu;
use crate::home::playback::Playback;
use crate::options::{on, value};
use crate::pace;
use crate::pencil::Lines;
use crate::pulse::Pulse;
use crate::replay::matches::Whole;
use crate::replay::{Header, Recorder, SeatInfo};
use crate::savegame::{self, Desk};
use crate::scene::Scene;
use crate::lab::{Aim, Aimed};
use crate::session::{Hearers, Session};
use crate::signals::{self, Eye, Paint, Signals};
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;
use wusel_drawings::pointers::Sign;
use wusel_input::action::Context;
use wusel_input::input::MenuSigns;
use wusel_input::mapper::Act;
use wusel_input::speed::{Pace, RANGE};
use wusel_match::ai::Thought;
use wusel_match::cheats::Trick;
use wusel_match::signals::Signal;
use wusel_match::{GameId, Match, Order};
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use wusel_gpu::{Camera, Other, WorldView};
use wusel_gpu3d::Drawn;
use wusel_players::color::By;
use wusel_players::marks::Mark;

/// When a player's number is to be seen beside the colour.
pub(crate) fn numbers() -> wusel_players::Show {
    use wusel_players::Show;
    match value("player_numbers") {
        0 => Show::Never,
        1 => Show::Alike,
        _ => Show::Always,
    }
}

/// What the colours of the players on the land say.
pub(crate) fn colors_by() -> By {
    match value("relation_colours") {
        0 => By::Player,
        1 => By::Relation,
        _ => By::Side,
    }
}

/// Which signs are over the player's own houses.
pub(crate) fn house_signs() -> wusel_players::signs::Which {
    use wusel_players::signs::Which;
    match value("house_signs") {
        0 => Which::None,
        1 => Which::Important,
        _ => Which::All,
    }
}

/// Damaged houses show it: smoke over all of them, their health in their window.
pub(crate) fn house_damage() -> bool {
    value("house_damage") != 0
}

/// Rings around what the player has chosen.
pub(crate) fn ranges() -> wusel_players::ranges::Show {
    use wusel_players::ranges::Show;
    match value("ranges") {
        0 => Show::None,
        1 => Show::Towers,
        _ => Show::Soldiers,
    }
}

/// HD graphics for a table that `seats` people look at, where its things look like Settlers IV's.
pub(crate) fn finer(m: &Match, seats: usize) -> Option<wusel_gpu::fine::Maker> {
    // (in a mixed match others need room for theirs)
    crate::hd::for_looks(seats.max(1) + usize::from(m.mixed().is_some()))
}

/// In which colours places to build are marked; nothing: with the pictures of the game.
pub(crate) fn site_colors() -> Option<wusel_players::sites::Palette> {
    use wusel_players::sites::Palette;
    match value("place_colours") {
        0 => None,
        1 => Some(Palette::Clear),
        _ => Some(Palette::Blind),
    }
}

/// How the match runs, for what the screen shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mode {
    pub paused: bool,
    pub speed: f32,
    /// What the machine reaches of that, if it is less.
    pub reached: Option<f32>,
    /// So many minutes it still goes ahead.
    pub ahead: Option<u32>,
    /// Others play along: no saving over it, no speed.
    pub network: bool,
    /// Nobody else plays along, see [`Match::may_compare`].
    pub alone: bool,
    /// Free text is allowed in this game, and somebody can read it.
    pub chat: bool,
    /// Nobody plays here: a replay, a match of others, or somebody looks at another player.
    pub watches: bool,
    /// Whoever plays here plays alone and may try things in the match.
    pub tries: bool,
}

/// What the people at this screen want from the client.
#[derive(Debug, Clone)]
pub enum Out {
    /// An order of a player (counted from 1).
    Order(u8, Order),
    /// Somebody shows the others a place, as the rules of their game count.
    Point(usize, Signal, [u16; 2]),
    /// Somebody draws on the land and has come there; `None`: the line ends.
    Draw(usize, Option<[u16; 2]>),
    /// Somebody uses the bar of a replay with a controller ([`Table::before`]).
    Bar(usize, Act),
    /// … or the choice of graphics or sizes, while it is open ([`Play::chooses`]).
    Choose(Act),
    Say(String),
    /// … that is for some only, from this player (counted from 1).
    Tell(u8, Hearers, String),
    Pause(bool),
    /// Times normal.
    Speed(f32),
    /// So many milliseconds of the match as fast as possible.
    Skip(f32),
    Save(String),
    Load(PathBuf),
    /// The page with all savegames; `load`: to load one, not to save this match.
    Saves { load: bool },
    /// The same with one key: [`Table::ask_to_load`] first if that would lose something.
    QuickLoad(PathBuf),
    /// The client's own settings screen.
    Settings,
    /// The panel for trying things in the match ([`crate::lab`]).
    TryThings,
    /// The chains of goods, for this player (counted from 1) and from this kind of building.
    /// `area`: of the window (x, y, width and height), theirs who asked.
    /// `beside`: where the panel is that tells of this building, if it is open.
    Chains { seat: usize, player: u8, house: Option<String>, area: [u32; 4], beside: [f32; 4] },
    /// Everybody in the match compared, over it.
    Standing,
    /// What somebody did on what lies over their view ([`Table::lay_over`]).
    Covered(usize, wusel_input::cover::Done),
    /// Everything one can look up.
    Help(Box<wusel_input::lookup::Asked>),
    /// The choice of graphics opens or closes ([`crate::look_choice`]).
    SwitchLook,
    /// The next or the previous graphics at once, and all about the size of the interface.
    Display(wusel_input::action::Action),
    /// Everybody in the colours of friends and enemies, or in their own.
    RelationColours,
    /// The player changed them in the game's own window.
    Volumes(Volumes),
    Fullscreen,
    Screenshot,
    /// Something for the makers of the program, from this player (counted from 1).
    /// `area`: as above.
    Report { player: Option<u8>, area: [u32; 4] },
    /// Put the system's pointer here, in pixels of the window.
    Pointer { x: f32, y: f32 },
    /// All tasks of a lesson are done ([`Table::lesson`]).
    Learnt,
    /// From there to the next one, to the same again or to the menu.
    Onward(crate::ui::lesson_window::Way),
    Leave,
    /// The same, but the client asks first ([`crate::home::saving::ask`]).
    AskToLeave,
}

/// 0 (off) to 100.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Volumes {
    pub effects: u8,
    pub music: u8,
}

/// Somebody at this screen.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seat {
    /// Counted from 1; `None`: watches.
    pub player: Option<u8>,
    pub name: String,
    /// What they play with: `wusel_input::devices::Devices::launcher_name`;
    /// empty if that is not known.
    pub device: String,
}

pub trait Table {
    /// There is a window: sound and controllers are wanted. (Not for pictures
    /// and tests.) `others`: people at this screen play another game, so the
    /// client hands out the devices ([`Table::hand_out`]).
    fn attach(&mut self, _music: bool, _others: bool) {}
    /// The keys as they were changed; [`Self::attach`] does it, too.
    fn read_keys(&mut self) {}
    /// For tests that press buttons.
    fn devices(&mut self) -> Option<&mut wusel_input::devices::Devices> {
        None
    }
    /// For the same tests: a key that goes down, before the devices hear of it. True: it was for the
    /// cheats of the original.
    fn cheat_key(&mut self, _key: wusel_input::key::Key, _ch: Option<char>) -> bool {
        false
    }
    /// From now on this device belongs to a seat.
    fn hand_out(&mut self, _seat: usize, _device: &str) {}
    /// Only this part of the window (x, y, width and height) is the table's;
    /// events still come in pixels of the window.
    fn keep_to(&mut self, _area: [u32; 4]) {}
    fn window_event(&mut self, event: &WindowEvent);
    /// Raw events, for several mice.
    fn device_event(&mut self, _id: DeviceId, _event: &DeviceEvent) {}
    /// Once per frame, after the match has moved on. `dt`: seconds since the
    /// last one; `part`: how much of the next tick has passed, 0 to 1.
    fn frame(&mut self, m: &Match, dt: f32, part: f32, size: (u32, u32)) -> Vec<Out>;
    fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), m: &Match);
    /// Options or keys may have changed ([`crate::options::version`]): they
    /// apply from the next picture on, and nothing of the match is lost.
    fn refresh(&mut self, _gpu: &Gpu, _m: &Match) {}
    /// Waits for pictures that are still being read: for screenshots without a
    /// window, and tests.
    fn finish(&mut self, _gpu: &Gpu, _m: &Match) {}
    /// How the last picture of the land in 3D was drawn, and what it took.
    fn solid_drawn(&self) -> Option<Drawn> {
        None
    }
    /// Finer pictures of what was drawn last are still being read.
    fn is_loading(&self) -> bool {
        false
    }
    /// What takes so long to be read that somebody waits for it: a sign until it is there.
    fn waits_for(&self) -> Option<String> {
        None
    }
    /// How large the interface would be with so many percent: another number wherever it looks different.
    fn size_at(&self, percent: u32) -> u32;
    /// How often its graphics have changed, and whether they are not yet those that the options say.
    fn looks(&self) -> (u32, bool);
    /// The views of the world in this picture, if another game's part of the match is to be
    /// drawn in them.
    fn views(&self) -> Vec<WorldView> {
        Vec::new()
    }
    /// There, everybody sees by the fog of Settlers IV: this is what a player (counted from 0) sees
    /// now. `None`: everything.
    fn set_sight(&mut self, _m: &Match, _player: u8, _fog: Option<&wusel_game::fog::Fog>) {}
    /// [`Table::render`] with these parts, one for each of the [`Table::views`].
    fn render_among(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), m: &Match, _others: &[&dyn Other]) {
        self.render(gpu, target, size, m);
    }
    /// The match was replaced: a savegame, or news from the host.
    fn reset(&mut self, m: &Match);
    fn mode(&mut self, mode: Mode);
    /// The numbers at the small map, before each frame.
    fn pulse(&mut self, pulse: Pulse);
    /// The bar of the time reaches so far down in the middle of the window, in its pixels (0: there is
    /// none): signs and messages stand below it.
    fn keep_below(&mut self, _y: f32) {}
    /// A line from the client: chat, somebody has left.
    fn message(&mut self, text: &str);
    /// Asks whether to load this savegame: the question, what it is about, and the keys for the
    /// answer. Yes is [`Out::Load`]. `kept`: the match that runs writes itself down. False: it does
    /// not ask.
    fn ask_to_load(&mut self, _words: [String; 3], _kept: bool) -> bool {
        false
    }
    /// It is no longer true.
    fn take_back(&mut self, text: &str);
    /// A line that stays until it is taken away: waiting for a player.
    fn banner(&mut self, text: Option<&str>);
    /// A small sign at the top as long as there is something to say, `true`: as a warning.
    fn sign(&mut self, _text: Option<(String, bool)>) {}
    /// There is such a sign.
    fn has_sign(&self) -> bool {
        true
    }

    /// Its view shows the speed itself.
    fn tells_speed(&self) -> bool {
        false
    }

    /// Without the world: only the interface is drawn.
    fn blind(&mut self, on: bool);
    fn mute(&mut self, on: bool);
    /// It draws the pointers of the people itself.
    fn hides_pointer(&self) -> bool {
        false
    }
    /// What the pointers of the people say and where they are in the window, if it leaves them to
    /// [`crate::cursor`].
    fn pointers(&self, _m: &Match) -> Vec<(Sign, (f32, f32))> {
        Vec::new()
    }

    /// Where the hand with the window's mouse began to drag the map, if it does: the pointer has
    /// to stay there ([`crate::hold`]).
    fn holds_pointer(&self) -> Option<(f32, f32)> {
        None
    }
    // --- What allies show each other ([`crate::signals`]); places as the game's rules count ---

    /// Where a place is for a seat, in pixels of the land.
    fn spot(&self, _seat: usize, _at: (u16, u16)) -> Option<[f32; 2]> {
        None
    }
    /// The place at a point of a seat's view, in pixels of the window; none under its windows.
    fn node_at(&self, _m: &Match, _seat: usize, _x: f32, _y: f32) -> Option<(u16, u16)> {
        None
    }
    /// Where somebody points, in pixels of the window.
    fn pointer(&self, _seat: usize) -> Option<(f32, f32)> {
        None
    }
    /// The building whose window or panel a seat has open: its kind, by its name in the rules, and
    /// where that is in the window (x, y, width and height).
    fn house(&self, m: &Match, seat: usize) -> Option<(String, [f32; 4])>;
    /// Something of the client lies there over the view of a seat, while the match goes on: what
    /// they do on it is [`Out::Covered`]. (Fingers go by it: the client asks the window itself.)
    fn lay_over(&mut self, seat: usize, at: Option<[f32; 4]>);
    /// So many pixels at the left of a seat's view belong to a panel that is always there.
    fn panel_end(&self, _seat: usize) -> u32 {
        0
    }
    /// Somebody plays there with their fingers.
    fn touched(&self, _seat: usize) -> bool {
        false
    }
    /// So many pixels at the left of a seat's view are always covered.
    fn covered(&self, _seat: usize) -> u32 {
        0
    }
    /// So many pixels at the left and right, and at the top of a seat's view, are under a frame.
    fn margin(&self, _seat: usize) -> [u32; 2] {
        [0; 2]
    }
    /// A window or something else of the interface is at a point of a seat's view.
    fn is_covered(&self, m: &Match, seat: usize, x: f32, y: f32) -> bool {
        self.node_at(m, seat, x, y).is_none()
    }
    /// So wide are the buttons for fingers at least that fit a seat's interface.
    fn least_finger(&self, seat: usize) -> f32;
    /// The buttons for a seat's fingers in the next picture ([`crate::fingers`]), in pixels of the
    /// window: the interface draws them as its own.
    fn set_fingers(&mut self, seat: usize, all: Vec<Button>);
    /// So wide is a button for fingers there, in pixels of the window (0: none are used), for an
    /// interface whose own ones are smaller.
    fn set_finger(&mut self, _seat: usize, _side: f32) {}
    /// Whether somebody writes to the others there. `None`: the interface has a button of its own for
    /// that (Settlers III: "ABC"), so that fingers need no other one.
    fn writes(&self, _seat: usize) -> Option<bool> {
        None
    }
    /// The button for fingers begins a line for the others, or puts it aside.
    fn write(&mut self, _seat: usize) {}
    /// Where the "?" goes that is as large as a finger. (Widelands has its own in the bar.)
    fn set_question(&mut self, _seat: usize, _at: Option<Area>) {}
    /// On the small maps of a seat.
    fn mark(&mut self, _seat: usize, _marks: Vec<Mark>) {}
    /// A line for a seat that leads there.
    fn signal(&mut self, _seat: usize, _text: &str, _at: (u16, u16)) {}
    fn signal_sound(&mut self, _kind: wusel_sound::signal::Kind) {}
    /// Shows the first person a place, in the coordinates of the game's own rules.
    fn show_place(&mut self, _x: u16, _y: u16) {}
    /// For a picture without a window: it waits for everything that is read beside the match.
    fn patient(&mut self) {}
    /// Each person watches this player from now on, or everybody. `open`: they see the whole land
    /// without fog, whoever's windows they have.
    fn watch(&mut self, _gpu: &Gpu, _m: &Match, _players: &[Option<u8>], _open: bool) {}
    /// For each person: what the buttons of a controller mean before anything else ([`Out::Bar`]).
    fn before(&mut self, _all: Vec<&'static [Context]>) {}
    /// What confirms and goes back in menus, for a person who uses a controller now.
    fn menu_signs(&self, _seat: usize) -> Option<MenuSigns> {
        None
    }
    /// Moves the view of a seat; the camera as in [`Table::views`].
    fn look_at(&mut self, _seat: usize, _camera: Camera) {}
    /// Somebody writes.
    fn is_typing(&self) -> bool {
        false
    }
    /// The field they write in, for the keyboard of a phone.
    fn entry(&self) -> Option<wusel_input::entry::Field> {
        None
    }
    /// Before each frame: the campaign and the mission that is played here now, for lessons with tasks.
    fn lesson(&mut self, _mission: Option<&(String, String)>) {}
    /// A name for a new savegame, for a window that asks for one.
    fn save_name(&mut self, _name: String) {}
    /// What it remembers of the people here and is worth keeping in a savegame,
    /// by player; text that later versions can still read.
    fn memory(&mut self) -> Vec<(u8, String)> {
        Vec::new()
    }
    fn remember(&mut self, _m: &Match, _memory: &[(u8, String)]) {}
    /// What the computer players have on their minds, by player (option `computer_thoughts`).
    fn thoughts(&mut self, _all: &[(u8, Vec<Thought>)]) {}
}

/// The game that these people play.
fn game_at(m: &Match, seats: &[Seat]) -> Option<GameId> {
    seats.iter().find_map(|s| s.player).map(|p| m.game_of(p)).or(m.games().first().copied())
}

/// The tables this version has.
fn open(
    gpu: &Gpu,
    format: wgpu::TextureFormat,
    m: &Match,
    seats: &[Seat],
    names: &BTreeMap<u8, String>,
) -> Result<Box<dyn Table>> {
    match game_at(m, seats) {
        Some(GameId::S1 | GameId::S2) => Ok(Box::new(s2::Screen::new(gpu, format, m, seats, names)?)),
        Some(GameId::S3) => Ok(Box::new(s3::Screen::new(gpu, format, m, seats, names)?)),
        Some(GameId::Wl) => Ok(Box::new(wl::Screen::new(gpu, format, m, seats, names)?)),
        game => anyhow::bail!("{} has no screen yet", game.unwrap_or_default().title()),
    }
}

/// The land of a match that nobody plays here, without interface and sound. It
/// is made in a thread: that takes a while.
pub trait Land: Send {
    /// The places where buildings stand, in pixels of the land.
    fn sights(&self, m: &Match) -> Vec<[f32; 2]>;
    /// Before every picture, for each view: what is in the middle of it, and
    /// pixels of the screen for one of the land. `dt` and `part` as for
    /// [`Table::frame`].
    fn look(&mut self, m: &Match, eyes: &[([f32; 2], f32)], dt: f32, part: f32, size: (u32, u32));
    fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), m: &Match);
}

/// Turns the page of what the colours on the land say, with a key: what it is now, for a line on the
/// screen. `None`: the match looks as the original does.
pub(crate) fn turn_colors() -> Option<String> {
    let by = crate::options::turn("relation_colours")?;
    Some(match by {
        0 => tr!("colours-now-own"),
        1 => tr!("colours-now-relation"),
        _ => tr!("colours-now-sides"),
    })
}

/// The colour a player has in the game that is played.
pub fn color(m: &Match, player: u8) -> [u8; 3] {
    match m.game_of(player) {
        GameId::S1 | GameId::S2 => s2::color(m, player),
        GameId::S3 => s3::color(m, player),
        _ => wusel_formats::gfx::player_color(m.color(player).into()),
    }
}

/// The lands this version has, with so many views (arranged as those of so
/// many people); Settlers IV has its own scene.
pub fn open_land(gpu: &Gpu, format: wgpu::TextureFormat, m: &Match, views: usize) -> Result<Box<dyn Land>> {
    let nobody = vec![NOBODY; views.max(1)];
    match m.games().first() {
        Some(GameId::S1 | GameId::S2) => Ok(Box::new(s2::open(gpu, format, m, &nobody, &BTreeMap::new())?)),
        Some(GameId::S3) => Ok(Box::new(s3::open(gpu, format, m, &nobody, &BTreeMap::new())?)),
        Some(GameId::Wl) => Ok(Box::new(wl::open(gpu, format, m, &nobody, &BTreeMap::new(), false)?)),
        game => anyhow::bail!("{} has no land yet", game.copied().unwrap_or_default().title()),
    }
}

const NOBODY: Seat = Seat { player: None, name: String::new(), device: String::new() };

/// A match with the people at this screen.
pub struct Play {
    pub session: Session,
    pub seats: Vec<Seat>,
    game: GameId,
    table: Box<dyn Table>,
    /// Settlers IV, if it is played on its land.
    backdrop: Option<Backdrop>,
    /// And the pictures of its ground.
    pub(crate) texture_set: u32,
    /// Milliseconds since the last tick.
    acc: f32,
    speed: f32,
    pace: Pace,
    /// The moment the match runs to as fast as it can.
    ahead: Option<Ahead>,
    /// Somebody pressed a key meanwhile.
    pressed: bool,
    paused: bool,
    /// Chat lines shown so far.
    said: usize,
    /// Who has left, and who comes back.
    absent: crate::absent::Absent,
    /// The keys of a secret match, as far as they are with the player's own ([`Session::keep_keys`]).
    keys: Option<wusel_net::keys::Secret>,
    /// When the match was last saved or loaded, in its own seconds.
    saved_at: u64,
    by_itself: savegame::ByItself,
    resyncs: u32,
    /// The tick when the computer players were asked what they think.
    listened: Option<u32>,
    banner: Option<String>,
    /// How far something is that is being loaded for the match while it goes on.
    pub(crate) loads: Option<String>,
    /// Name of the map, for the replay and savegames.
    pub(crate) title: String,
    /// What that says of itself, for the help and for savegames; nothing in campaigns.
    pub(crate) words: String,
    /// The minute, and the number of savegames, for which the table has a name for a new one.
    named: Option<(u64, u32)>,
    /// Campaign and mission, for savegames.
    pub mission: Option<(String, String)>,
    replay: Option<Recorder>,
    /// (else it is from the next tick on, when all there is to say of it is known)
    recorded: bool,
    /// How often the host had sent the match anew when its file heard of it last.
    written: u32,
    /// The tick of the next autosave.
    autosave: Option<u32>,
    /// What the table was told last.
    mode: Option<Mode>,
    /// The options it knows, see [`crate::options::version`].
    options: u32,
    /// The bar of somebody who watches a replay or somebody else's match, or who goes back in
    /// their own.
    pub(crate) playback: Option<Playback>,
    /// What the bar has the controllers mean, for each person.
    of_bar: Vec<&'static [Context]>,
    /// The choice of graphics or sizes is open ([`crate::look_choice`]): controllers are for that.
    pub(crate) chooses: bool,
    /// Who uses one meanwhile.
    choosers: Vec<bool>,
    /// Pages lie over the match.
    pub(crate) covered: bool,
    /// What the table shows: a player instead of the own ones, or those that the people here follow
    /// in a replay, and whether without fog ([`crate::look`]).
    view: (Vec<u8>, bool),
    /// The first person looks at this player instead of their own.
    looked: Option<u8>,
    /// Whose panels somebody has who watches: this player's, also with the whole map (0: nobody's yet).
    panels: u8,
    /// What they come back to.
    kept: Option<Kept>,
    /// The match has ended for the people here, and they see the whole land.
    all: bool,
    /// ... by a cheat.
    cheats: bool,
    format: wgpu::TextureFormat,
    signals: Signals,
    lines: Lines,
    ear: crate::told::Ear,
    /// Made when somebody gives the first one.
    signs: Option<Paint>,
    /// The buttons for them of every seat.
    fingers: Vec<Fingers>,
    /// Mouse and fingers of whoever has something in hand for the land ([`crate::lab`]).
    aim: Aim,
    tap: Fingers,
    /// There are some on the small maps.
    marked: bool,
}

/// What the first person comes back to who looks at another player.
struct Kept {
    memory: Vec<(u8, String)>,
    /// What was in the middle.
    at: Option<(u16, u16)>,
}

/// What a table beside the scene of Settlers IV needs of it for a frame.
pub struct Lead {
    pub paused: bool,
    pub speed: f32,
    pub pace: Pace,
    /// Milliseconds since the last tick.
    pub acc: f32,
    /// The part of the window that is the table's.
    pub area: [u32; 4],
}

/// The match needs a table instead of the Settlers IV scene. `seats`: the
/// people here, as far as they are known.
pub fn wanted(session: &Session, seats: &[Seat]) -> bool {
    let m = session.running();
    let mut players = seats.iter().filter_map(|s| s.player).peekable();
    match players.peek() {
        // (with somebody of Settlers IV its scene leads: `split::Beside`)
        _ if session.is_replay() => m.s4().is_none(),
        Some(_) => players.all(|p| m.game_of(p) != GameId::S4),
        None => m.game_of(session.player()) != GameId::S4,
    }
}

impl Play {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, session: Session, texture_set: u32, title: &str, seats: Vec<Seat>) -> Result<Self> {
        let seats = if seats.is_empty() { local_seats(&session) } else { seats };
        let mut play = Self::beside(gpu, format, &session, texture_set, title, seats)?;
        play.session = session;
        if let Session::Replay(v) = &mut play.session {
            v.sit(play.seats.iter().map(|s| s.name.clone()).collect());
            // (the seats begin with it, `seen_as`)
            play.view = (vec![v.view(); play.seats.len()], v.open);
        }
        crate::options::plays_four(false);
        play.session.keep_past();
        play.playback = play.session.timeline(&mut play.paused).is_some().then(|| Playback::new(gpu, format));
        play.tell_mode();
        play.remember();
        play.recorded = false;
        Ok(play)
    }

    /// The table of `seats` in a match that somebody else runs, records and
    /// saves: it only has the session while it is lent to it.
    pub fn beside(gpu: &Gpu, format: wgpu::TextureFormat, session: &Session, texture_set: u32, title: &str, seats: Vec<Seat>) -> Result<Self> {
        let names = names(session, &seats);
        let options = crate::options::version();
        let table = open(gpu, format, session.running(), &seats, &names)?;
        let game = game_at(session.running(), &seats).unwrap_or_default();
        let backdrop = Backdrop::of(format, session.running(), texture_set, game);
        let (title, replay, autosave) = (title.to_owned(), None, None);
        Ok(Self {
            session: crate::among::placeholder()?,
            seats, table, backdrop, texture_set, game: match game { GameId::S1 => GameId::S2, game => game }, acc: 0.0, speed: 1.0, pace: Pace::default(), ahead: None, pressed: false, paused: false,
            said: session.chat().len(),
            absent: Default::default(),
            keys: None,
            saved_at: session.running().seconds(),
            by_itself: Default::default(),
            listened: None,
            resyncs: session.resyncs(),
            banner: None, loads: None, title, words: String::new(), named: None, mission: None, replay, recorded: true, written: session.resyncs(), autosave,
            mode: None,
            options,
            playback: None,
            of_bar: Vec::new(),
            chooses: false,
            choosers: Vec::new(),
            covered: false,
            view: (vec![0], false),
            looked: None,
            panels: 0,
            kept: None,
            all: false,
            cheats: false,
            format,
            signals: Signals::default(),
            lines: Default::default(),
            ear: Default::default(),
            signs: None,
            fingers: Vec::new(),
            aim: Aim::default(),
            tap: Fingers::default(),
            marked: false,
        })
    }

    /// There is a window: sound and controllers.
    pub fn attach(&mut self) {
        self.table.attach(true, false);
        if let Some(backdrop) = &mut self.backdrop {
            backdrop.attach();
        }
    }

    /// The same beside others. `music`: they have none.
    pub fn attach_beside(&mut self, music: bool) {
        self.table.attach(music, true);
    }

    pub fn hand_out(&mut self, seat: usize, device: &str) {
        self.table.hand_out(seat, device);
    }

    /// For pictures without a window.
    pub fn read_keys(&mut self) {
        self.table.read_keys();
    }

    /// The match, its bar, and whether it stands still: for scripts.
    pub fn bar(&mut self) -> (&mut Session, Option<&mut Playback>, &mut bool) {
        (&mut self.session, self.playback.as_mut(), &mut self.paused)
    }

    /// Shows the allies what is below the pointer of this player.
    pub fn ping(&mut self, player: u8) {
        let Some(seat) = self.seats.iter().position(|s| s.player == Some(player)) else { return };
        let at = self.table.pointer(seat).and_then(|(x, y)| self.node_at(seat, x, y));
        if let Some((x, y)) = at {
            self.point(seat, Signal::Look, [x, y]);
        }
    }

    pub fn devices(&mut self) -> Option<&mut wusel_input::devices::Devices> {
        self.table.devices()
    }

    pub fn cheat_key(&mut self, key: wusel_input::key::Key, ch: Option<char>) -> bool {
        self.table.cheat_key(key, ch)
    }

    /// What the savegame remembered of the people here.
    pub fn recall(&mut self, memory: &[(u8, String)]) {
        self.table.remember(self.session.running(), memory);
    }

    /// What a savegame is to remember of them.
    pub fn memory(&mut self) -> Vec<(u8, String)> {
        match &self.kept {
            Some(kept) => kept.memory.clone(),
            None => self.table.memory(),
        }
    }

    /// Those of Settlers IV who follow the match tick by tick.
    pub fn followers(&mut self) -> impl Iterator<Item = (u8, &mut crate::mil_view::MilView)> {
        self.backdrop.iter_mut().flat_map(Backdrop::followers)
    }

    /// Pixels of the screen for one of Settlers IV, in the nearest view.
    pub fn nearest(&self) -> f32 {
        self.backdrop.as_ref().map_or(0.0, |b| b.nearest(&self.table.views()))
    }

    /// If the match comes from a savegame: what that remembered.
    fn remember(&mut self) {
        let desk = self.session.take_desk();
        if !desk.map.is_empty() {
            (self.title, self.words, self.named) = (desk.map.clone(), desk.words.clone(), None);
        }
        if let Some(kept) = &mut self.kept {
            *kept = Kept { memory: desk.memory.clone(), at: None };
        }
        self.table.remember(self.session.running(), &desk.memory);
    }

    fn desk(&mut self) -> Desk {
        let m = self.session.running();
        let people = self.seats.iter().filter_map(|s| Some((s.player?, m.known_as(s.player?, &s.name)))).collect();
        Desk { map: self.title.clone(), words: crate::map_words::kept(&self.words), people, memory: self.memory(), mission: self.mission.clone(), again: self.session.is_again(), curves: Vec::new() }
    }

    /// Write a savegame. That of a network game can be hosted again by
    /// everybody in it.
    pub fn save(&mut self, name: &str) -> Result<PathBuf> {
        // (Settlers III and Widelands do not ask for a name)
        let name = if name.is_empty() { savegame::suggest(&self.title) } else { name.into() };
        if self.session.roster().is_none() {
            let (desk, crew) = (self.desk(), self.session.crew_memory());
            let m = self.session.running();
            let path = savegame::path_of(&name, m);
            savegame::save_with(&path, &self.session.to_save(), &crew, self.texture_set, &desk)?;
            self.saved_at = m.seconds();
            crate::platform::get().saved(&path);
            return Ok(path);
        }
        let whole = self.whole();
        let path = savegame::network_path_of(&name, &whole.kept.game);
        savegame::save_whole(&path, &whole)?;
        self.saved_at = whole.kept.game.seconds();
        Ok(path)
    }

    /// All of it as it is now, for a savegame that nobody has asked for.
    pub(crate) fn kept(&mut self) -> (crate::session::Kept, u32, Desk) {
        (self.session.kept(), self.texture_set, self.desk())
    }

    /// It is over for whoever sits here.
    pub(crate) fn take_down(self) {
        self.session.take_down();
    }

    /// Up to which second there is a savegame of it.
    pub(crate) fn saved(&self) -> crate::home::saving::Saved {
        crate::home::saving::Saved { by_hand: self.saved_at, by_itself: self.by_itself.at(), written: self.file().is_some() }
    }

    /// The match as it is now, for its file.
    fn whole(&mut self) -> Whole {
        let (kept, texture_set, desk) = self.kept();
        Whole { kept, texture_set, desk, roster: self.session.roster() }
    }

    /// Somebody has gone back in the match and then on from there: its file follows.
    fn turned(&mut self) {
        let Some((tick, film)) = self.session.take_turned(&mut self.saved_at) else { return };
        self.by_itself.back_to(self.session.running().seconds());
        self.replay.iter_mut().for_each(|r| _ = r.turn(tick, &film));
    }

    /// Its file gets all of it as it is now.
    pub(crate) fn write_down(&mut self) {
        self.turned();
        let Some(mut rec) = self.replay.take() else { return };
        let (whole, sent) = (self.whole(), self.session.resyncs());
        // (the host may have sent another state than the one that the file comes to)
        match std::mem::replace(&mut self.written, sent) == sent {
            true => rec.whole(whole),
            false => rec.replaced(whole),
        }
        self.replay = Some(rec);
    }

    /// From now on this match is written down.
    fn record(&mut self) {
        (self.recorded, self.written) = (true, self.session.resyncs());
        if self.session.is_replay() || !crate::replay::recording() {
            return;
        }
        let names = names(&self.session, &self.seats);
        let seat = |player: u8| (player, names.get(&player).cloned(), !names.contains_key(&player));
        let seats: Vec<SeatInfo> = (1..=self.session.running().players()).map(seat).collect();
        let network = self.session.is_multiplayer();
        let header = Header::of(self.session.running(), network, self.texture_set, &self.title, &seats);
        let whole = self.whole();
        // (spectators get what the host writes)
        match Recorder::of_match(header, whole, self.session.is_host()) {
            Ok(r) => self.replay = Some(r.of(self.session.token())),
            Err(e) => log::warn!("the match is not written down: {e:#}"),
        }
    }

    /// The file that has all of the match.
    pub(crate) fn file(&self) -> Option<&Path> {
        self.replay.as_ref()?.file()
    }

    /// Where the match is being recorded.
    pub(crate) fn recording(&self) -> Option<PathBuf> {
        self.replay.as_ref().map(|r| r.path.clone())
    }

    pub(crate) fn recorder(&mut self) -> Option<&mut Recorder> {
        self.replay.as_mut()
    }

    /// The match is over for the people here, and they want to see it again.
    pub(crate) fn take_recorder(&mut self) -> Option<Recorder> {
        self.replay.take()
    }

    /// Every few minutes when playing alone.
    fn autosave(&mut self) {
        if !self.is_kept() {
            self.autosave = None;
            return;
        }
        if self.session.is_back() {
            return;
        }
        let m = self.session.running();
        let period = m.beat().minutes(crate::settings::AUTOSAVE_MINUTES);
        let due = (*self.autosave.get_or_insert(m.tick() + period)).min(m.tick() + period);
        if m.tick() < due {
            return;
        }
        self.autosave = Some(m.tick() + period);
        self.autosave_now(false);
    }

    /// A match of one's own, not a replay or a map that is only tried.
    fn is_kept(&self) -> bool {
        !crate::replay::is_trial() && matches!(self.session, Session::Local { .. })
    }

    /// Also when a phone shows another app: the system may end this one at any time then, so
    /// that one has to `wait` until it is written.
    pub fn autosave_now(&mut self, wait: bool) {
        if !self.is_kept() {
            return;
        }
        let kept = self.session.kept();
        let desk = self.desk();
        let ground = self.texture_set;
        let path = savegame::path_of(&savegame::slot("autosave"), &kept.game);
        let by_itself = self.by_itself.clone();
        let write = move || {
            // (whoever looks at another app now and then does not lose the older ones by it)
            if !wait {
                savegame::keep_older(&path);
            }
            let done = kept.crew().and_then(|crew| savegame::save_with(&path, &kept.game, &crew, ground, &desk));
            savegame::autosaved(&path, &done);
            if done.is_ok() {
                by_itself.done(kept.game.seconds());
                crate::platform::get().saved(&path);
            }
        };
        if wait {
            write();
        } else {
            std::thread::spawn(write);
        }
    }

    pub fn show_place(&mut self, x: u16, y: u16) {
        self.table.show_place(x, y);
    }

    /// See [`Table::patient`].
    pub fn patient(&mut self) {
        self.table.patient();
    }

    pub fn window_event(&mut self, event: &WindowEvent) {
        if let (Some(p), Some(mut time)) = (&mut self.playback, self.session.timeline(&mut self.paused))
            && p.window_event(&mut *time, event, self.table.is_typing())
        {
            return;
        }
        if self.ahead.is_some() && self.stops(event) {
            return;
        }
        if self.aims(event) {
            return;
        }
        if let WindowEvent::Touch(t) = event {
            for t in self.finger(t) {
                self.table.window_event(&WindowEvent::Touch(t));
            }
            return;
        }
        self.table.window_event(event);
    }

    /// The place at a point of the window as orders have it; none under a window of the game.
    fn place_at(&self, x: f32, y: f32) -> Option<[u16; 2]> {
        let here = |v: &WorldView| {
            let [left, top, w, h] = v.area.map(|v| v as f32);
            x >= left && x < left + w && y >= top && y < top + h
        };
        let seat = self.table.views().iter().position(here)?;
        let at = self.node_at(seat, x, y)?.into();
        let player = self.seats.get(seat).and_then(|s| s.player);
        Some(player.map_or(at, |p| self.session.running().place_for_all(p, at)))
    }

    /// What somebody has in hand goes there. False: there is no land.
    fn put(&mut self, x: f32, y: f32) -> bool {
        let at = self.place_at(x, y);
        if let (Some(at), Some(mut time)) = (at, self.session.timeline(&mut self.paused)) {
            time.put(at);
        }
        at.is_some()
    }

    fn put_away(&mut self) {
        if let Some(mut time) = self.session.timeline(&mut self.paused) {
            time.put_away();
        }
    }

    /// Whether the mouse was for something somebody has in hand.
    fn aims(&mut self, event: &WindowEvent) -> bool {
        let armed = self.session.is_armed();
        let mut aim = std::mem::take(&mut self.aim);
        let did = aim.event(event, armed, |x, y| self.place_at(x, y).is_some());
        self.aim = aim;
        match did {
            Aimed::Pass => return false,
            Aimed::Taken => {}
            Aimed::Put(x, y) => _ = self.put(x, y),
            Aimed::Away => self.put_away(),
        }
        true
    }

    /// While the match goes ahead a click only stops it; of a key, [`Play::frame`] sees whether it
    /// wants still more.
    fn stops(&mut self, event: &WindowEvent) -> bool {
        use winit::event::{ElementState::Pressed, TouchPhase};
        use winit::keyboard::{Key, NamedKey as N};
        match event {
            WindowEvent::MouseInput { state: Pressed, .. } => self.ahead = None,
            WindowEvent::Touch(t) if t.phase == TouchPhase::Started => self.ahead = None,
            WindowEvent::KeyboardInput { event: e, .. } => {
                let held = matches!(e.logical_key, Key::Named(N::Shift | N::Control | N::Alt | N::AltGraph | N::Super));
                self.pressed |= e.state == Pressed && !held;
            }
            _ => {}
        }
        self.ahead.is_none()
    }

    /// The buttons over the land take some of what fingers do; the rest is for the table.
    fn finger(&mut self, t: &winit::event::Touch) -> Vec<winit::event::Touch> {
        const SLOP: f32 = 14.0;
        if self.session.is_armed() {
            self.tap.arm(Signal::Look);
            let high = self.table.views().first().map_or(0, |v| v.area[3]);
            let slop = SLOP * signals::scale(high as f32);
            return match self.tap.finger(t, slop) {
                Finger::Taken | Finger::Press(_) => Vec::new(),
                Finger::Pass(all) => all,
                Finger::Show(_, [x, y], all) => if self.put(x, y) { Vec::new() } else { all },
            };
        }
        self.lay_fingers();
        let (x, y) = (t.location.x as f32, t.location.y as f32);
        let begins = t.phase == winit::event::TouchPhase::Started;
        for (i, view) in self.table.views().iter().take(self.seats.len()).enumerate() {
            let [left, top, w, h] = view.area.map(|v| v as f32);
            let within = x >= left && x < left + w && y >= top && y < top + h;
            // (windows lie over the buttons)
            if begins && (!within || self.table.is_covered(self.session.running(), i, x, y)) {
                continue;
            }
            match self.fingers[i].finger(t, SLOP * signals::scale(h)) {
                Finger::Taken => return Vec::new(),
                Finger::Pass(all) if all.len() > 1 => return all,
                Finger::Pass(_) => {}
                Finger::Press(key) => {
                    if key == Key::Chat {
                        self.table.write(i);
                    }
                    return Vec::new();
                }
                Finger::Show(signal, [x, y], all) => {
                    let Some(at) = self.node_at(i, x, y) else { return all };
                    self.fingers[i].disarm();
                    self.point(i, signal, at.into());
                    return Vec::new();
                }
            }
        }
        vec![*t]
    }

    /// Which buttons everybody's fingers have now, and where.
    fn lay_fingers(&mut self) {
        self.fingers.resize_with(self.seats.len(), Default::default);
        let density = crate::home::folders::density();
        for (i, view) in self.table.views().iter().take(self.seats.len()).enumerate() {
            let chats = self.table.touched(i) && self.session.chat_allowed() && crate::options::has_touch_buttons();
            let chat = if chats { self.table.writes(i) } else { None };
            let there = There { signals: self.has_button(i, "signals"), pencil: self.has_button(i, "map_drawing"), question: self.table.touched(i), chat, ..There::default() };
            let [x, y, w, h] = self.open_land(i, view.area.map(|v| v as f32));
            let [side, top] = self.table.margin(i).map(|v| v as f32);
            let land = [x + side, y + top, w - 2.0 * side, h - top];
            let least = self.table.least_finger(i);
            let side = if self.table.touched(i) { wusel_players::fingers::side(density, (w, h), 0.0) } else { 0 };
            self.table.set_finger(i, side as f32);
            let all = self.fingers[i].lay(there, land, density, least).to_vec();
            self.table.set_fingers(i, all);
            self.table.set_question(i, self.fingers[i].question());
        }
    }

    pub fn views(&self) -> Vec<WorldView> {
        self.table.views()
    }

    /// What lies at a point of a seat's view.
    pub fn node_at(&self, seat: usize, x: f32, y: f32) -> Option<(u16, u16)> {
        self.table.node_at(self.session.running(), seat, x, y)
    }

    /// The allies whose signals can be switched off.
    pub fn mates(&self) -> Vec<String> {
        let here: Vec<u8> = self.seats.iter().filter_map(|s| s.player).collect();
        signals::mates(self.session.running(), self.session.player_names(), &here)
    }

    /// A player with fingers, and somebody who could see the signal, or the line.
    fn has_button(&self, seat: usize, option: &str) -> bool {
        if !crate::options::on(option) || !self.table.touched(seat) {
            return false;
        }
        if let Session::Replay(v) = &self.session {
            return option == "signals" && !v.company().is_empty();
        }
        let Some(player) = self.seats.get(seat).and_then(|s| s.player) else { return false };
        let m = self.session.running();
        names(&self.session, &self.seats).keys().any(|&p| p != player && m.are_allies(player, p))
    }

    /// The part of a seat's view that no panel covers.
    fn open_land(&self, seat: usize, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        let covered = self.table.covered(seat) as f32;
        [x + covered, y, w - covered, h]
    }

    pub fn device_event(&mut self, id: DeviceId, event: &DeviceEvent) {
        self.table.device_event(id, event);
    }

    /// The part of the window that is a seat's, and the building they have open: [`Table::house`].
    pub fn open_house(&self, seat: usize) -> Option<([u32; 4], Option<(String, [f32; 4])>)> {
        let view = self.table.views().into_iter().take(self.seats.len()).nth(seat)?;
        Some((view.area, self.table.house(self.session.running(), seat)))
    }

    /// See [`Table::panel_end`].
    pub fn panel_end(&self, seat: usize) -> u32 {
        self.table.panel_end(seat)
    }

    /// See [`Table::lay_over`].
    pub fn lay_over(&mut self, seat: usize, at: Option<[f32; 4]>) {
        self.table.lay_over(seat, at);
    }

    /// The bar of who watches, or goes back in time: before the frame.
    fn watch(&mut self, dt: f32, size: (u32, u32)) {
        self.session.keep_past();
        let may = self.may_look();
        self.session.tell_looks(may, self.looked);
        let Some(p) = &mut self.playback else { return };
        p.covered = self.covered;
        let panel = self.table.panel_end(0).max(self.table.covered(0)) as f32;
        // (the small map of Settlers III reaches so much further than the panel below it)
        p.land = [panel, if self.game == GameId::S3 { panel * 1.54 } else { panel }];
        let Some(mut time) = self.session.timeline(&mut self.paused) else {
            // (the option is off again)
            self.playback = None;
            self.of_bar.clear();
            return self.table.before(Vec::new());
        };
        p.frame(&mut *time, dt, size);
        self.of_bar = (0..self.seats.len()).map(|i| p.contexts(&*time, i)).collect();
        self.table.before(self.of_bar.clone());
        let puts = p.take_puts();
        drop(time);
        for seat in puts {
            // (over a window of the game: whoever has something in hand cannot do anything there)
            if !self.table.pointer(seat).is_some_and(|(x, y)| self.put(x, y)) {
                self.put_away();
            }
        }
        self.tell_mode();
        self.look_along(dt);
    }

    /// While the choice of graphics is open the controllers of the people here are for that.
    fn lend_controllers(&mut self) {
        let choosers: Vec<bool> = (0..self.seats.len()).map(|i| self.chooses && self.table.menu_signs(i).is_some()).collect();
        if choosers.contains(&true) || self.choosers.contains(&true) {
            let menu: &'static [Context] = &[Context::Menu];
            let of_bar = |i: usize| self.of_bar.get(i).copied().unwrap_or_default();
            let all = choosers.iter().enumerate().map(|(i, chooses)| if *chooses { menu } else { of_bar(i) }).collect();
            self.table.before(all);
        }
        self.choosers = choosers;
    }

    /// What confirms and goes back for whoever uses a controller here.
    pub(crate) fn menu_signs(&self) -> Option<MenuSigns> {
        (0..self.seats.len()).find_map(|i| self.table.menu_signs(i))
    }

    /// Everybody's view goes to the others who watch, and some see what one of those sees.
    fn look_along(&mut self, dt: f32) {
        let Session::Replay(v) = &mut self.session else { return };
        if !v.is_shared() {
            return;
        }
        let covered = |t: &dyn Table, i: usize, zoom: f32| t.covered(i) as f32 / 2.0 / zoom.max(0.001);
        for (i, now) in self.table.views().into_iter().take(self.seats.len()).enumerate() {
            let player = self.seats[i].player;
            if let Some(eye) = v.goal(i) {
                let at = player.map_or(eye.at, |p| v.game().place_for(p, eye.at));
                let Some([x, y]) = self.table.spot(i, at.into()) else { continue };
                // (in the middle of what no panel covers)
                let at = [x - covered(&*self.table, i, now.camera.zoom), y];
                if let Some(to) = v.glide(i, now.camera, at, eye, now.area, dt) {
                    self.table.look_at(i, to);
                    if let Some(there) = self.table.views().get(i) {
                        v.put(i, there.camera);
                    }
                }
            }
            let [x, y, w, h] = now.area.map(|n| n as f32);
            let middle = x + (w + self.table.covered(i) as f32) / 2.0;
            let at = self.table.node_at(v.game(), i, middle, y + h / 2.0);
            let at = at.map(|at| player.map_or(at.into(), |p| v.game().place_for_all(p, at.into())));
            v.show_eye(i, at, now.area, now.camera.zoom);
        }
    }

    /// The match is somewhere else in time.
    pub(crate) fn jumped(&mut self) {
        self.acc = 0.0;
        self.jump();
    }

    /// The match alone, while nothing is drawn.
    pub fn advance(&mut self, ms: f32) {
        self.session.share_speed(&mut self.speed);
        let until = Instant::now() + if self.ahead.is_some() { ahead::SLICE } else { ahead::slice(ms) };
        if self.ahead.is_some() {
            while self.step_ahead() && Instant::now() < until {}
        } else {
            let tick = self.session.running().beat().length();
            let speed = self.speed();
            let mut left = if self.paused { 0.0 } else { ms * speed };
            loop {
                let part = if speed > 1.0 { left.min(tick) } else { left };
                self.pass(part);
                left -= part;
                // (what the machine cannot do in time is left out)
                if left <= 0.0 || Instant::now() >= until {
                    break;
                }
            }
        }
        let m = self.session.running();
        let speed = if self.paused || self.ahead.is_some() { 0.0 } else { self.speed() };
        self.pace.look(Instant::now(), m.tick(), m.beat().length(), speed);
        self.tell_mode();
        self.autosave();
        self.look_up();
    }

    /// Times the usual speed; with others, as the host wants it.
    fn speed(&self) -> f32 {
        if self.session.is_multiplayer() { crate::options::match_speed() } else { self.speed.min(pace::most()) }
    }

    /// One tick on the way to the moment it was sent to.
    fn step_ahead(&mut self) -> bool {
        let m = self.session.running();
        let (now, beat) = (m.tick(), m.beat());
        if self.paused || self.ahead.is_none_or(|a| now >= a.to(beat)) {
            self.ahead = None;
            return false;
        }
        self.pass(beat.length());
        if self.session.running().tick() == now {
            self.ahead = None;
        }
        self.ahead.is_some()
    }

    /// It is on the way to a later moment: there are few pictures then.
    pub fn goes_ahead(&self) -> bool {
        self.ahead.is_some()
    }

    /// The host has sent the match anew, or it is somewhere else in time.
    fn look_up(&mut self) {
        let jumped = self.session.take_jumped();
        if jumped || self.session.resyncs() != self.resyncs {
            self.resyncs = self.session.resyncs();
            self.jump();
        }
    }

    /// What is shown is not what comes after what was shown before.
    pub(crate) fn jump(&mut self) {
        self.listened = None;
        self.table.reset(self.session.running());
        if let Some(b) = &mut self.backdrop {
            b.jump(self.session.running());
        }
    }

    fn pass(&mut self, ms: f32) {
        self.turned();
        if !self.recorded {
            self.record();
        }
        if self.replay.is_some() && self.session.resyncs() != self.written {
            self.write_down();
        }
        // (what was is in the recording already)
        let back = self.session.is_back();
        let (mut rec, backdrop) = (self.replay.as_mut().filter(|_| !back), &mut self.backdrop);
        self.session.advance_with(ms, &mut self.acc, move |m, orders| {
            if let Some(b) = backdrop {
                b.on_tick(m);
            }
            if let Some(r) = &mut rec {
                r.tick(orders, m);
            }
        });
        self.session.keep_keys(&mut self.keys, self.replay.as_mut());
        if let Some(r) = &mut self.replay {
            self.session.serve_spectators(r);
        }
        let now = self.session.running().tick();
        if !back && self.session.resyncs() == self.written && self.replay.as_ref().is_some_and(|r| r.wants(now)) {
            self.write_down();
        }
    }

    /// Without drawing, for tests.
    pub fn run_ticks(&mut self, ticks: u32) {
        let ms = self.session.running().beat().length();
        for _ in 0..ticks {
            self.session.advance(ms, &mut self.acc);
        }
    }

    /// [`Table::solid_drawn`]
    pub fn solid_drawn(&self) -> Option<Drawn> {
        self.table.solid_drawn()
    }

    /// One frame. What is left over in the answer is for the client.
    pub fn frame(&mut self, dt: f32, size: (u32, u32)) -> Vec<Out> {
        self.watch(dt, size);
        self.advance(dt * 1000.0);
        // (somebody else may have paused it, or it has begun by itself)
        self.tell_mode();
        for text in self.absent.news(&self.session) {
            self.table.message(&text);
        }
        let (mut left, mut more) = (Vec::new(), false);
        if self.session.take_compares() {
            left.push(Out::Standing);
        }
        for out in self.show(dt, size) {
            match out {
                Out::Pause(on) => self.pause(on),
                Out::Speed(speed) if self.session.is_replay() => {
                    if let Session::Replay(v) = &mut self.session {
                        v.set_speed(speed);
                    }
                    self.tell_mode();
                }
                Out::Skip(ms) if self.session.is_replay() => {
                    if let Session::Replay(v) = &mut self.session {
                        v.jump((ms / 1000.0) as i64);
                    }
                }
                Out::Speed(speed) if !self.session.is_multiplayer() => {
                    self.speed = pace::step(self.speed, speed, pace::beyond()).clamp(RANGE.0, pace::most());
                    self.tell_mode();
                }
                Out::Skip(ms) if !self.session.is_multiplayer() => {
                    self.pause(false);
                    self.ahead = Some(Ahead::more(self.ahead, self.session.running().tick(), ms as u64));
                    more = true;
                }
                Out::Speed(_) | Out::Skip(_) => {}
                Out::QuickLoad(path) => {
                    let saved = self.saved();
                    let kept = saved.written;
                    let words = match self.session.is_multiplayer() {
                        true => None,
                        false => savegame::question(&path, self.session.live(), saved),
                    };
                    if !words.is_some_and(|w| self.table.ask_to_load(w, kept)) {
                        left.push(Out::Load(path));
                    }
                }
                other => left.push(other),
            }
        }
        // (any key that does not want still more of it stops it)
        if std::mem::take(&mut self.pressed) && !more {
            self.ahead = None;
        }
        left
    }

    /// One frame of a match that the scene runs, with its session lent. It has
    /// to pause and the like as well.
    pub fn frame_beside(&mut self, dt: f32, size: (u32, u32), lead: Lead) -> Vec<Out> {
        self.look_up();
        (self.paused, self.speed, self.pace, self.acc) = (lead.paused, lead.speed, lead.pace, lead.acc);
        self.tell_mode();
        self.table.keep_to(lead.area);
        self.show(dt, size)
    }

    fn show(&mut self, dt: f32, size: (u32, u32)) -> Vec<Out> {
        for line in &self.session.chat()[self.said.min(self.session.chat().len())..] {
            self.table.message(&format!("{}: {}", self.session.sender(line), line.text));
        }
        self.said = self.session.chat().len();
        // (who is too slow stands at the top; where no sign is, it is a line like that somebody is waited for)
        let (slow, line) = match self.session.slow().map(|s| s.text) {
            slow if self.table.has_sign() => (slow, None),
            slow => (None, slow),
        };
        let banner = self.session.banner().or(line);
        if banner != self.banner {
            self.table.banner(banner.as_deref());
            self.banner = banner;
        }
        let peace = self.session.running().peace();
        let mut signs: Vec<String> = peace.map(crate::ui::peace::text).into_iter().collect();
        if let Some(Mode { ahead: Some(n), .. }) = self.mode {
            signs.push(tr!("minutes-ahead", n = n));
        } else if let Some(m) = self.mode.filter(|m| m.speed != 1.0 && !m.watches && !self.table.tells_speed()) {
            signs.push(tr!("game-speed", speed = pace::said(m.speed, m.reached).as_str()));
        }
        signs.extend(self.loads.clone().or_else(|| self.table.waits_for()));
        signs.extend(slow);
        self.table.sign((!signs.is_empty()).then(|| (signs.join("   "), peace.is_some_and(|p| p.warns()))));
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let now = Some((now.as_secs() / 60, savegame::written()));
        if self.named != now {
            self.named = now;
            self.table.save_name(savegame::suggest(&self.title));
        }
        const LISTEN_TICKS: u32 = 20;
        let tick = self.session.running().tick();
        if on("computer_thoughts") && self.listened.is_none_or(|t| tick.abs_diff(t) >= LISTEN_TICKS) {
            self.listened = Some(tick);
            self.table.thoughts(&self.session.thoughts());
        }
        self.lay_fingers();
        let m = self.session.running();
        let part = (self.acc / m.beat().length()).clamp(0.0, 1.0);
        let mut left = Vec::new();
        let speed = self.mode.map_or((1.0, None), |m| (m.speed, m.reached));
        let mut pulse = Pulse::now(i64::try_from(m.seconds()).unwrap_or(i64::MAX), self.session.delay(), speed);
        // (the bar of the time may have it already)
        pulse.time = pulse.time.filter(|_| !self.playback.as_ref().is_some_and(Playback::tells_time));
        self.table.pulse(pulse);
        self.table.keep_below(self.playback.as_ref().map_or(0.0, Playback::lower));
        self.lend_controllers();
        let learns = !self.session.is_replay() && !self.session.is_back() && self.looked.is_none();
        self.table.lesson(self.mission.as_ref().filter(|_| learns));
        let m = self.session.running();
        let wishes = self.table.frame(m, dt, part, size);
        self.draw_with_fingers();
        self.look_for_signals(dt);
        self.listen_to_scripts();
        for out in wishes {
            match out {
                Out::Point(seat, signal, at) => self.point(seat, signal, at),
                Out::Draw(seat, Some(at)) => self.draw_to(seat, at),
                Out::Draw(seat, None) => self.lift_pencil(seat, true),
                Out::Bar(seat, act) if self.choosers.get(seat) == Some(&true) => left.push(Out::Choose(act)),
                Out::Bar(seat, act) => {
                    if let (Some(p), Some(mut time)) = (&mut self.playback, self.session.timeline(&mut self.paused)) {
                        p.pad(&mut *time, seat, &act);
                    }
                }
                // (whoever looks at another player plays for nobody)
                Out::Order(..) if self.looked.is_some() => {}
                Out::Order(player, order) => {
                    if self.seats.iter().any(|s| s.player == Some(player)) {
                        self.session.command(player, order);
                    }
                }
                Out::Say(text) => self.session.say(&text),
                Out::Tell(player, to, text) => {
                    if let Err(why) = self.session.say_to(player, to, &text) {
                        self.table.message(&why);
                    }
                }
                other => left.push(other),
            }
        }
        left
    }

    pub fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32)) {
        self.render_with(gpu, target, size, None);
    }

    /// `owner`: the scene in the same window, which has begun the picture.
    pub fn render_with(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), owner: Option<&mut Scene>) {
        let options = crate::options::version();
        if std::mem::replace(&mut self.options, options) != options {
            self.table.refresh(gpu, self.session.running());
        }
        self.follow_view(gpu);
        let cheats = self.sees_by_cheat();
        if std::mem::replace(&mut self.cheats, cheats) != cheats {
            self.show_all(gpu, None, cheats);
        }
        let alone = owner.is_none();
        self.render_table(gpu, target, size, owner);
        self.draw_signals(gpu, target, size);
        // (made here, where there is what draws it: `watch` takes it away again)
        if alone && self.playback.is_none() && self.session.timeline(&mut self.paused).is_some() {
            self.playback = Some(Playback::new(gpu, self.format));
        }
        if let Some(p) = &mut self.playback {
            p.render(gpu, target, size);
        }
    }

    /// The table shows whom it is to show, if that is somebody else now.
    pub fn follow_view(&mut self, gpu: &Gpu) {
        let view = match &self.session {
            Session::Replay(v) => {
                let mut all: Vec<u8> = (0..self.seats.len()).map(|i| v.views.get(i).copied().unwrap_or(0)).collect();
                let mut open = v.open;
                // (whoever sees the whole map has the panels of whom they looked at last)
                if let [one] = &mut all[..] {
                    open |= *one == 0 && self.panels > 0;
                    if *one > 0 { self.panels = *one } else { *one = self.panels }
                }
                (all, open)
            }
            _ => (vec![self.looked.unwrap_or(0)], self.looked.is_some()),
        };
        if view == self.view {
            return;
        }
        let before = std::mem::replace(&mut self.view, view);
        // (it is told anew, `show_all`)
        self.all = false;
        self.tell_mode();
        let (players, open): (Vec<Option<u8>>, bool) = (self.view.0.iter().map(|v| (*v > 0).then_some(*v)).collect(), self.view.1);
        if let Session::Replay(v) = &mut self.session {
            let cameras: Vec<Camera> = self.table.views().into_iter().map(|v| v.camera).collect();
            self.table.watch(gpu, v.game(), &players, open);
            for (i, camera) in cameras.into_iter().enumerate().filter(|(i, _)| before.0.get(*i) != self.view.0.get(*i)) {
                v.forget(i);
                // (whoever looks along with somebody is on the way there)
                if v.with(i).is_some() {
                    self.table.look_at(i, camera);
                }
            }
            self.seats.iter_mut().zip(players).for_each(|(s, p)| s.player = p);
            return;
        }
        let player = players[0];
        if open && self.kept.is_none() {
            let middle = self.table.views().first().map(|v| v.area.map(|n| n as f32)).map(|[x, y, w, h]| (x + w / 2.0, y + h / 2.0));
            let at = middle.and_then(|(x, y)| self.node_at(0, x, y));
            self.kept = Some(Kept { memory: self.table.memory(), at });
        }
        let m = self.session.running();
        if open {
            // (this table has no windows for the people of another one: it shows the land)
            let table = |game: GameId| if game == GameId::S1 { GameId::S2 } else { game };
            let same = |p: &u8| Some(table(m.game_of(*p))) == game_at(m, &self.seats).map(table);
            self.table.watch(gpu, m, &[player.filter(same)], true);
        } else if let Some(kept) = self.kept.take() {
            self.table.watch(gpu, m, &[self.seats.first().and_then(|s| s.player)], false);
            self.table.remember(m, &kept.memory);
            if let Some((x, y)) = kept.at {
                self.table.show_place(x, y);
            }
        }
    }

    /// The game whose table this is; that of Settlers II is the one of Settlers I, too.
    pub fn game(&self) -> GameId {
        self.game
    }

    /// It has the match of a replay again, and shows it as if somebody chose the view just now.
    pub(crate) fn look_anew(&mut self) {
        (self.view, self.panels) = ((Vec::new(), false), 0);
        (self.mode, self.said, self.resyncs) = (None, self.session.chat().len(), self.session.resyncs());
        self.jumped();
    }

    /// Somebody here has the cheat that shows the whole map. (The scene of Settlers IV follows it itself.)
    pub fn sees_by_cheat(&self) -> bool {
        self.seats.iter().filter_map(|s| s.player).any(|p| self.session.sees_all(p))
    }

    /// The people here see the whole land, or not any more. `m`: the match, if somebody else runs it.
    pub fn show_all(&mut self, gpu: &Gpu, m: Option<&Match>, on: bool) {
        if on == self.all || self.looked.is_some() || self.kept.is_some() || self.session.is_replay() {
            return;
        }
        self.all = on;
        let players: Vec<Option<u8>> = self.seats.iter().map(|s| s.player).collect();
        self.table.watch(gpu, m.unwrap_or_else(|| self.session.running()), &players, on);
    }

    /// Whoever plays alone goes on as this player, with the cheats on: at a table of their game.
    pub fn play_as(&mut self, gpu: &Gpu, player: u8) -> Result<()> {
        let m = self.session.running();
        let [seat] = &self.seats[..] else { anyhow::bail!("several people play here") };
        if !matches!(self.session, Session::Local { .. }) || !m.plays(player) || seat.player == Some(player) {
            return Ok(());
        }
        // (a name for the player is not that of whoever plays it now)
        let seats = vec![Seat { player: Some(player), ..seat.clone() }];
        let table = open(gpu, self.format, m, &seats, &names(&self.session, &seats))?;
        let game = game_at(m, &seats).unwrap_or_default();
        self.backdrop = Backdrop::of(self.format, m, self.texture_set, game);
        self.session.play_as(player);
        self.session.command(player, Order::Cheat(Trick::Switch(true)));
        (self.table, self.seats, self.options) = (table, seats, crate::options::version());
        (self.looked, self.kept, self.all, self.mode, self.listened, self.named) = (None, None, false, None, None, None);
        self.view = (vec![0], false);
        self.attach();
        self.tell_mode();
        Ok(())
    }

    /// The first person looks at this player with the debug view; `None`: at their own again.
    pub fn look_at(&mut self, player: Option<u8>) {
        if let Session::Replay(v) = &mut self.session {
            return v.look_at(player);
        }
        let plays = |p: &u8| self.session.running().plays(*p);
        self.looked = player.filter(|p| plays(p) && self.seats.iter().all(|s| s.player != Some(*p)));
        if self.looked.is_some() {
            crate::look::note(&mut self.session);
        }
    }

    /// The player somebody looks at now.
    pub fn looks_at(&self) -> Option<u8> {
        match &self.session {
            Session::Replay(v) => Some(v.view()).filter(|p| v.open && *p > 0),
            _ => self.looked,
        }
    }

    /// Several people at one screen have no room for this, and each other's secrets.
    pub fn may_look(&self) -> bool {
        self.seats.len() < 2 && crate::look::may(&self.session)
    }

    fn render_table(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), mut owner: Option<&mut Scene>) {
        let blind = crate::options::hides_world();
        self.table.blind(blind);
        if let Some(backdrop) = self.backdrop.as_mut().filter(|_| !blind) {
            let views = self.table.views();
            match backdrop.prepare(gpu, &mut self.session, &views, self.acc, owner.as_deref_mut()) {
                Ok(()) => {
                    for (player, fog) in backdrop.sights() {
                        self.table.set_sight(self.session.running(), player, fog);
                    }
                    let worlds: Vec<_> = backdrop.worlds(gpu, owner.as_deref()).collect();
                    let others: Vec<&dyn Other> = worlds.iter().map(|w| &**w).collect();
                    return self.table.render_among(gpu, target, size, self.session.running(), &others);
                }
                Err(e) => {
                    log::warn!("no land of Settlers IV: {e:#}");
                    self.backdrop = None;
                }
            }
        }
        self.table.render(gpu, target, size, self.session.running());
    }

    /// Somebody shows the others a place; `at`: as the game of the player counts whom they play or
    /// watch.
    fn point(&mut self, seat: usize, signal: Signal, at: [u16; 2]) {
        let Some(player) = self.seats.get(seat).map(|s| s.player) else { return };
        let at = player.map_or(at, |p| self.session.running().place_for_all(p, at));
        if let Session::Replay(v) = &mut self.session {
            if on("signals") {
                v.point(seat, signal, at);
            }
            return;
        }
        let Some(player) = player.filter(|_| self.looked.is_none()) else { return };
        if let Some(orders) = self.signals.give(player, signal, at) {
            self.session.signal(player, orders);
        }
    }

    /// Somebody draws, and is at `at` now, as the game of the player counts.
    fn draw_to(&mut self, seat: usize, at: [u16; 2]) {
        let Some(player) = self.draws_as(seat) else { return };
        let m = self.session.running();
        // (Settlers III and IV have smaller places)
        let step = if matches!(m.game_of(player), GameId::S3 | GameId::S4) { 2 } else { 1 };
        let (at, color) = (m.place_for_all(player, at), color(m, player));
        for order in self.lines.draw(player, color, at, step) {
            self.session.command(player, order);
        }
    }

    fn lift_pencil(&mut self, seat: usize, may_clear: bool) {
        let Some(player) = self.draws_as(seat) else { return };
        for order in self.lines.lift(player, may_clear) {
            self.session.command(player, order);
        }
    }

    /// Nobody draws for a player they only watch.
    fn draws_as(&self, seat: usize) -> Option<u8> {
        let own = self.looked.is_none() && !matches!(self.session, Session::Replay(_));
        self.seats.get(seat)?.player.filter(|_| own)
    }

    /// What the fingers with the pencil have done since the last frame.
    fn draw_with_fingers(&mut self) {
        for seat in 0..self.fingers.len() {
            for stroke in self.fingers[seat].strokes() {
                match stroke {
                    Stroke::To([x, y]) => {
                        if let Some(at) = self.node_at(seat, x, y) {
                            self.draw_to(seat, at.into());
                        }
                    }
                    Stroke::Up => self.lift_pencil(seat, true),
                    Stroke::Away => self.lift_pencil(seat, false),
                }
            }
        }
    }

    fn look_for_signals(&mut self, dt: f32) {
        if let Session::Replay(v) = &mut self.session {
            // (one table for all views here)
            for p in v.points(0) {
                let own = v.is_here(p.who);
                self.signals.show(p.signal, p.at, crate::along::color(p.who));
                if signals::may_sound() {
                    self.table.signal_sound(signals::sound_of(p.signal));
                }
                for (seat, s) in self.seats.iter().enumerate().filter(|_| !own) {
                    let at = s.player.map_or(p.at, |n| v.game().place_for(n, p.at));
                    self.table.signal(seat, &signals::line(p.signal, v.name_of(p.who)), at.into());
                }
            }
        }
        let m = self.session.running();
        self.lines.look(m, dt, || names(&self.session, &self.seats));
        for new in self.signals.look(m, dt, || names(&self.session, &self.seats)) {
            let s = new.shown;
            let to: Vec<usize> = (0..self.seats.len()).filter(|&i| self.seats[i].player.is_none_or(|p| m.is_shown(s.player, p))).collect();
            if to.is_empty() {
                continue;
            }
            if signals::may_sound() {
                self.table.signal_sound(signals::sound_of(s.signal));
            }
            let who = names(&self.session, &self.seats).remove(&s.player).unwrap_or_else(|| tr!("player-number", n = s.player.to_string().as_str()));
            for seat in to.into_iter().filter(|_| !new.own) {
                let at = self.seats[seat].player.map_or(s.at, |p| m.place_for(p, s.at));
                self.table.signal(seat, &signals::line(s.signal, &who), at.into());
            }
        }
        // (once more when the last one is gone)
        let any = !self.signals.is_empty() || !self.lines.is_empty();
        if any || std::mem::replace(&mut self.marked, any) {
            for (i, s) in self.seats.iter().enumerate() {
                // (the signals above the lines)
                let mut marks = self.lines.marks(m, s.player);
                marks.extend(self.signals.marks(m, s.player));
                self.table.mark(i, marks);
            }
            self.marked = any;
        }
    }

    /// What the scripts of the map and of modes have said.
    fn listen_to_scripts(&mut self) {
        for text in crate::told::faults(&mut self.session) {
            self.table.message(&text);
        }
        let viewers: Vec<Option<u8>> = self.seats.iter().map(|s| s.player).collect();
        let m = self.session.running();
        let mut said = Vec::new();
        for (seat, told) in self.ear.listen(m, &viewers, || names(&self.session, &self.seats)) {
            let place = |at| viewers[seat].map_or(at, |p| m.place_for(p, at));
            match told {
                crate::told::Told::Line { text, at: Some(at), .. } => self.table.signal(seat, &text, place(at).into()),
                // (all at one screen see these)
                crate::told::Told::Line { text, at: None, .. } if !said.contains(&text) => {
                    self.table.message(&text);
                    said.push(text);
                }
                crate::told::Told::Point(at) => {
                    self.signals.point(viewers[seat], at, signals::STAY);
                    if signals::may_sound() {
                        self.table.signal_sound(signals::sound_of(Signal::Look));
                    }
                }
                crate::told::Told::Look(at) if seat == 0 => {
                    let [x, y] = place(at);
                    self.table.show_place(x, y);
                }
                _ => {}
            }
        }
    }

    fn draw_signals(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32)) {
        if self.signals.is_empty() && self.lines.is_empty() {
            return;
        }
        let m = self.session.running();
        let eye = |(i, (view, seat)): (usize, (WorldView, &Seat))| {
            let area = view.area.map(|v| v as f32);
            let spot = |at: [u16; 2]| {
                let at = seat.player.map_or(at, |p| m.place_for(p, at));
                Some(signals::in_window(&view.camera, area, self.table.spot(i, at.into())?))
            };
            Eye {
                viewer: seat.player,
                open: self.open_land(i, area),
                height: area[3],
                spots: self.signals.of(m, seat.player).map(|s| spot(s.shown.at)).collect(),
                lines: self.lines.of(m, seat.player).flat_map(|l| l.ink(view.camera.zoom, spot)).collect(),
            }
        };
        let eyes: Vec<Eye> = self.table.views().into_iter().zip(&self.seats).enumerate().map(eye).collect();
        let paint = self.signs.get_or_insert_with(|| Paint::new(gpu, self.format));
        paint.draw(gpu, target, size, &self.signals, m, &eyes);
    }

    /// The next picture has everything the options say, however long it takes.
    pub fn finish(&mut self, gpu: &Gpu) {
        self.options = crate::options::version();
        self.table.refresh(gpu, self.session.running());
        self.table.finish(gpu, self.session.running());
    }

    /// HD graphics for the picture just drawn are still being loaded.
    pub fn is_loading(&self) -> bool {
        self.table.is_loading()
    }

    /// See [`crate::panel_size::Sizes`].
    pub fn size_at(&self, percent: u32) -> u32 {
        self.table.size_at(percent)
    }

    /// How often its graphics have changed, and whether they are not yet those that the options say: those are being read.
    pub fn looks(&self) -> (u32, bool) {
        let (count, changing) = self.table.looks();
        (count, changing || self.options != crate::options::version())
    }

    /// The name of the map or mission.
    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn paused(&self) -> bool {
        match &self.session {
            Session::Replay(v) => v.paused() || v.ended(),
            _ => self.paused || self.session.paused_by() != 0,
        }
    }

    /// In a network game for everybody.
    pub fn pause(&mut self, on: bool) {
        if self.session.is_multiplayer() {
            if on != (self.session.paused_by() != 0) {
                self.session.toggle_pause();
            }
        } else if let Session::Replay(v) = &mut self.session {
            v.set_paused(on);
        } else {
            self.paused = on;
            self.ahead = self.ahead.filter(|_| !on);
        }
        self.tell_mode();
    }

    /// For the debug view: how fast it is to go.
    pub fn speed_now(&self) -> Option<f32> {
        match &self.session {
            Session::Replay(v) if v.is_live() => None,
            Session::Replay(v) => Some(v.speed()),
            s if s.is_multiplayer() => None,
            _ => Some(self.speed),
        }
    }

    fn tell_mode(&mut self) {
        let mode = Mode {
            paused: self.paused(),
            speed: match &self.session {
                Session::Replay(v) => v.speed(),
                _ => self.speed(),
            },
            reached: self.pace.short(),
            ahead: self.ahead.map(|a| a.left(self.session.running().tick(), self.session.running().beat()).0),
            network: self.session.is_shared(),
            alone: !self.session.is_multiplayer(),
            chat: self.session.may_type(),
            watches: self.session.is_replay() || self.looked.is_some(),
            tries: self.session.offers_things(),
        };
        if self.mode.replace(mode) != Some(mode) {
            self.table.mode(mode);
        }
    }

    pub fn mute(&mut self, on: bool) {
        self.table.mute(on);
        if let Some(backdrop) = &mut self.backdrop {
            backdrop.mute(on);
        }
    }

    pub fn pointers(&self) -> Vec<(Sign, (f32, f32))> {
        if self.hides_pointer() { self.table.pointers(self.session.running()) } else { Vec::new() }
    }

    pub fn holds_pointer(&self) -> Option<(f32, f32)> {
        self.table.holds_pointer()
    }

    pub fn hides_pointer(&self) -> bool {
        self.table.hides_pointer() && !self.playback.as_ref().is_some_and(Playback::has_pointer)
    }

    pub fn is_typing(&self) -> bool {
        self.table.is_typing()
    }

    pub fn entry(&self) -> Option<wusel_input::entry::Field> {
        self.table.entry()
    }

    pub fn message(&mut self, text: &str) {
        self.table.message(text);
    }

    pub fn take_back(&mut self, text: &str) {
        self.table.take_back(text);
    }

    /// Another match in place of the running one (a savegame).
    pub fn replace(&mut self, saved: savegame::Loaded) -> bool {
        // (the one before can be gone on with from here)
        self.session.leave_past();
        self.write_down();
        if !self.session.replace(saved) {
            return false;
        }
        self.acc = 0.0;
        self.saved_at = self.session.running().seconds();
        self.by_itself = Default::default();
        self.ahead = None;
        self.autosave = None;
        self.looked = None;
        self.table.reset(self.session.running());
        self.remember();
        self.replay.take().into_iter().for_each(Recorder::let_go);
        self.recorded = false;
        true
    }
}

/// The player of somebody at the screen, counted from 1; 0: watches.
fn player_at(people: &[Seat], seat: usize) -> u8 {
    people.get(seat).and_then(|s| s.player).unwrap_or(0)
}

/// The people of the match by player, as far as they are known.
pub fn names(session: &Session, seats: &[Seat]) -> BTreeMap<u8, String> {
    let mut names: BTreeMap<u8, String> = session.player_names().into_iter().collect();
    let m = session.running();
    names.extend(seats.iter().filter_map(|s| Some((s.player?, m.known_as(s.player?, &s.name)))));
    names
}

/// The people a savegame goes on with.
pub fn seats_of(saved: &savegame::Loaded) -> Vec<Seat> {
    let own = || crate::platform::own_name();
    let seat = |(player, name): (u8, String)| Seat { player: Some(player), name: if name.is_empty() { own() } else { name }, device: String::new() };
    saved.people().into_iter().map(seat).collect()
}

/// The people of this machine: those of the savegame, else as the session
/// knows them.
pub fn people(session: &Session) -> Vec<Seat> {
    let own = || crate::platform::own_name();
    let seat = |(player, name): &(u8, String)| Seat { player: Some(*player), name: if name.is_empty() { own() } else { name.clone() }, device: String::new() };
    match session {
        Session::Local { desk, .. } if !desk.people.is_empty() => desk.people.iter().map(seat).collect(),
        _ => local_seats(session),
    }
}

/// The people of this machine, as the session knows them.
fn local_seats(session: &Session) -> Vec<Seat> {
    let names = session.player_names();
    let own = crate::platform::own_name();
    let seat = |player: u8| Seat {
        player: (player > 0).then_some(player),
        name: names.get(&player).cloned().unwrap_or_else(|| own.clone()),
        device: String::new(),
    };
    session.local_players().into_iter().map(seat).collect()
}
