//! The platform the engine runs on: what a launcher or an online service
//! adds around the game. The engine on its own (`Standalone`) plays alone,
//! split screen and over the local network or a direct address; a build
//! for a platform installs its own `Platform` before `run_with` and gets
//! called at the points below. Everything here has a default that does
//! nothing, so a platform overrides only what it offers.

use crate::{Running, menu, session::Session, spmenu};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;

/// Display and sound values a launcher chose for all its games. `None`
/// leaves the engine's own setting.
#[derive(Clone, Debug, Default)]
pub struct Defaults {
    pub fullscreen: Option<bool>,
    pub size: Option<(u32, u32)>,
    pub vsync: Option<bool>,
    /// Master, effects and music as amplitudes 0..=100.
    pub volumes: Option<(u8, u8, u8)>,
    /// A language tag (`de`, `pt-BR`).
    pub language: Option<String>,
}

/// What the platform made of the command line at start.
#[derive(Default)]
pub struct Start {
    /// Join or host right away (menu `LaunchIntent`).
    pub intent: Option<menu::LaunchIntent>,
    /// Skip the menus: resume this savegame (`resume`), or start this game.
    pub load: Option<PathBuf>,
    pub resume: bool,
    pub launch: Option<spmenu::Launch>,
    /// Watch this replay, optionally playing on from a tick.
    pub replay: Option<PathBuf>,
    pub replay_tick: Option<u64>,
}

/// What the platform asks the engine to do (`Platform::frame`).
pub enum Action {
    /// Start this session in the window.
    Start(Session, u32),
    /// As if the menu had asked for it.
    Menu(menu::MenuAction),
}

/// A crash, already free of anything personal (crash.rs builds it).
#[derive(Clone, Debug)]
pub struct CrashReport {
    pub title: String,
    pub body: String,
    pub signature: String,
}

pub trait Platform: Send + Sync {
    /// Early at start, before the settings are read (moving old folders, …).
    fn init(&self) {}
    /// Whether `arg` belongs to the platform; `Some(true)` when it takes the
    /// next argument as its value.
    fn own_arg(&self, _arg: &str) -> Option<bool> {
        None
    }
    /// What to do at start, from the whole command line.
    fn start(&self, _args: &[String]) -> Start {
        Start::default()
    }
    /// The game `Start::load` named could not be resumed: start this instead.
    fn resume_failed(&self) -> Option<spmenu::Launch> {
        None
    }
    /// The game the command line asked for could not start.
    fn start_failed(&self, _error: &str) {}
    /// Android: before the game starts (the app's folders are set); the
    /// arguments to start with (a launcher's extras).
    fn android_start(&self) -> Vec<String> {
        Vec::new()
    }
    /// More folders where the game data may be (Android).
    fn data_folders(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    /// The launcher's display and sound choices.
    fn defaults(&self) -> Defaults {
        Defaults::default()
    }
    /// UI text catalogs of the platform's own screens: (language, Fluent).
    fn catalogs(&self) -> Vec<(&'static str, &'static str)> {
        Vec::new()
    }
    /// The platform installs updates itself: the engine's updater stays off.
    fn manages_updates(&self) -> bool {
        false
    }
    /// Where one opens or joins a match, a small button tells of the Warpzone build, which finds
    /// players over the internet (until the player refuses it). Not in a program that another
    /// one looks after; whoever has online play of their own says `false`.
    fn offers_warpzone(&self) -> bool {
        !self.manages_updates()
    }
    /// The player may have everything copied into a folder beside the program (the options offer
    /// it). Not where the platform keeps more than we know of, such as accounts.
    fn can_keep_beside(&self) -> bool {
        true
    }
    /// How this machine gets to another release of the game, for matches and replays with other
    /// rules than ours: `Fetch` or `Here` if the platform can start it (`start_release`),
    /// `Instead` with words for the player if not. `None`: the engine's own way (`releases.rs`),
    /// which says in words what to do where `manages_updates`.
    fn release_way(&self, _version: &str) -> Option<wusel_menu::world::Way> {
        None
    }
    /// Where `manages_updates`: what to do to join a match that a host with that release plays,
    /// in words for the player. `None`: the engine's (update, or ask the host to).
    fn release_advice(&self, _version: &str) -> Option<String> {
        None
    }
    /// Start that release for `errand`, and install it before if need be. `true`: it is coming,
    /// and this program closes; `false`: the engine does it itself.
    fn start_release(&self, _version: &str, _errand: &crate::releases::Errand) -> anyhow::Result<bool> {
        Ok(false)
    }
    /// Send a crash report; `false` = not handled (the engine's own then).
    fn report_crash(&self, _report: &CrashReport) -> bool {
        false
    }
    /// Where the player's savegames, progress and options live.
    fn save_dir(&self) -> PathBuf {
        crate::paths::user_dir()
    }
    /// The launcher asks for the original game only (no additions in the
    /// menus, the Vanilla rules).
    fn vanilla(&self) -> bool {
        false
    }
    /// Players a launcher seated on this machine: the input device of each
    /// (`pad:<guid>#<n>`, `keyboard`, or empty), in seat order.
    fn party(&self) -> Vec<String> {
        Vec::new()
    }
    /// The accounts on this machine, if the platform has some: the pages show
    /// who is signed in and change it with `use_account`. (The original main
    /// menu has the `account_row` instead.)
    fn accounts(&self) -> Option<Accounts> {
        None
    }
    /// Sign in with another account: the player's folder (`save_dir`), name and
    /// settings are those of that one afterwards. This may ask a server; it is
    /// called on a thread of its own.
    fn use_account(&self, _to: ToAccount) -> anyhow::Result<()> {
        Ok(())
    }
    /// The account row of the set-up screens (`at`: a compact row there,
    /// the label above it), if the platform has accounts.
    fn account_row(&self, _at: Option<[f32; 4]>) -> Option<Box<dyn AccountRow>> {
        None
    }
    /// The local player's name (seat lists, network games).
    fn player_name(&self) -> String {
        crate::settings::player_name()
    }
    /// This platform's own screens (accounts, questions about savegames) work
    /// with the menu for all games. Without it there is the one of Settlers IV.
    fn menu_for_all_games(&self) -> bool {
        true
    }
    /// A button of the platform's on the main screen: (label, tooltip).
    fn main_button(&self) -> Option<(String, String)> {
        None
    }
    /// The main-screen button was clicked; `None` hides it.
    fn main_button_clicked(&self) -> Option<menu::MenuAction> {
        None
    }
    /// The network game to host again with its last settings, when a
    /// launcher asks to host.
    fn host_again(&self) -> Option<crate::rooms::HostAgain> {
        None
    }
    /// A hosted network game starts: map, seats (team, computer level),
    /// start resources, the host's tribe and the number of humans.
    fn network_game(&self, _map: &std::path::Path, _seats: &[(u8, Option<wusel_match::ai::Computer>)], _resources: u8, _tribe: u8, _humans: usize) {}
    /// Who may join a game hosted from the menu, by default.
    fn host_visibility(&self) -> crate::online::HostVis {
        crate::online::HostVis::default()
    }
    /// Where replays are kept (and how a game streams to spectators).
    fn replays(&self) -> Option<Arc<dyn crate::replay::Store>> {
        None
    }
    /// Host: serve the game's spectators from the recording (every frame).
    fn serve_spectators(&self, _link: &mut wusel_net::transport::DynLink, _rec: &mut crate::replay::Recorder) {}
    /// Multiplayer beyond the local network.
    fn online(&self) -> Option<Arc<dyn crate::online::Online>> {
        None
    }

    // ---- while the window is open ----

    /// The platform's state for this window (`Running::ext`).
    fn open(&self, _r: &mut Running) {}
    /// Once per frame loop turn; may ask the engine to do something.
    fn frame(&self, _r: &mut Running, _el: &ActiveEventLoop) -> Option<Action> {
        None
    }
    /// A window event before the engine sees it; `true` = consumed.
    fn window_event(&self, _r: &mut Running, _el: &ActiveEventLoop, _e: &WindowEvent) -> bool {
        false
    }
    /// The platform shows a menu over the game that takes controller
    /// buttons itself (`pad`).
    fn overlay_open(&self, _r: &Running) -> bool {
        false
    }
    /// A controller button or d-pad step while `overlay_open`.
    fn pad(&self, _r: &mut Running, _el: &ActiveEventLoop, _input: crate::input::PadNav) {}
    /// Escape in a game; `true` = the platform opened something.
    fn escape(&self, _r: &mut Running, _el: &ActiveEventLoop) -> bool {
        false
    }
    /// The player asked to quit; `true` = not yet (the platform finishes
    /// something first and calls `crate::exit_now` itself).
    fn exit(&self, _r: &mut Running, _el: &ActiveEventLoop) -> bool {
        false
    }
    /// Open the window hidden (`hidden` says when it shows).
    fn start_hidden(&self) -> bool {
        false
    }
    /// The window should stay hidden and ignore input (the game waits to
    /// take over from another one).
    fn hidden(&self, _r: &Running) -> bool {
        false
    }
    /// Before a game frame is drawn (the scene's `overlay` is drawn with it).
    fn before_draw(&self, _r: &mut Running, _el: &ActiveEventLoop) {}
    /// Between ticks of the scene's game: news for the player (toasts).
    fn progress(&self, _sc: &mut crate::scene::Scene) -> Vec<String> {
        Vec::new()
    }
    /// The local player won: news for the player (toasts).
    fn won(&self, _w: &Win) -> Vec<String> {
        Vec::new()
    }
    /// A savegame was written (quick save, autosave, save page).
    fn saved(&self, _path: &std::path::Path) {}
    /// A game started from the menus or the command line.
    fn game_started(&self, _launch: Option<&spmenu::Launch>) {}
    /// The scene's game came to its end (`network`: a network game).
    fn game_finished(&self, _network: bool) {}
    /// Fetch the player's savegame `name` from elsewhere (the menu lists
    /// them, `MenuAction::Download`); the menu's status line.
    fn download_save(&self, _r: &mut Running, _name: &str) -> String {
        String::new()
    }
    /// The game in `r.scene` is left for the menu (`finished`: it ended).
    fn leave_game(&self, _r: &mut Running, _finished: bool) {}
    /// The main menu was opened again after a game.
    fn menu_opened(&self, _r: &mut Running) {}
    /// The window closes.
    fn shutdown(&self) {}
}

/// The accounts on this machine.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Accounts {
    pub names: Vec<String>,
    /// The one that is signed in.
    pub at: usize,
    /// Savegames and progress are the same on all machines.
    pub sync: bool,
}

pub enum ToAccount {
    /// In `Accounts::names`.
    Number(usize),
    /// A new one with this name.
    New(String),
    /// The one behind a code that another machine shows.
    Link(String),
}

/// The player's account on a platform with accounts: a row in the game
/// set-up (and the multiplayer screen) that switches between them.
pub trait AccountRow {
    /// The account's name (or the entry being chosen) to show.
    fn label(&self) -> String;
    /// The player's name in the seat list.
    fn seat_name(&self) -> String;
    /// A name or code is being typed (the row takes the keys).
    fn typing(&self) -> bool;
    /// Left / right on the row.
    fn step(&mut self, forward: bool) -> Option<AccountApplied>;
    fn input(&mut self, i: crate::input::TextInput) -> Option<AccountApplied>;
    /// A click (design pixels): `Some` when the row took it.
    fn click(&mut self, x: f32, y: f32) -> Option<Option<AccountApplied>>;
    /// The player chose a tribe: remembered with the account.
    fn save_tribe(&mut self, _tribe: u8) {}
    /// The game starts with this account.
    fn commit(&mut self) {}
    fn draw(&self, p: &mut crate::painter::Painter);
}

/// What the game applies after another account was chosen.
pub struct AccountApplied {
    pub tribe: Option<u8>,
}

/// A savegame of the player's that is elsewhere (another machine): the
/// load screen lists it after the local ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteSave {
    /// Its id for `Platform::download_save`.
    pub name: String,
    pub title: String,
    /// Unix seconds.
    pub updated_at: i64,
}

/// A won game, for the platform's records.
pub struct Win {
    /// A campaign mission: whether it was the campaign's last.
    pub campaign: Option<bool>,
    pub tutorial: bool,
    pub multiplayer: bool,
    pub ai_opponents: bool,
    pub hard_ai: bool,
}

/// The engine on its own.
pub struct Standalone;

impl Platform for Standalone {}

static PLATFORM: OnceLock<Box<dyn Platform>> = OnceLock::new();

/// Install the platform (once, before `run_with`).
pub fn install(p: Box<dyn Platform>) {
    if PLATFORM.set(p).is_err() {
        log::warn!("platform installed twice: keeping the first");
    }
}

/// The platform the engine runs on.
pub fn get() -> &'static dyn Platform {
    PLATFORM.get_or_init(|| Box::new(Standalone)).as_ref()
}
