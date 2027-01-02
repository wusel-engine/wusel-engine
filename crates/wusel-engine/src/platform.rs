//! The platform the engine runs on: what a launcher or an online service
//! adds around the game. The engine on its own (`Standalone`) plays alone,
//! split screen and over the local network or a direct address; a build
//! for a platform installs its own `Platform` before `run_with` and gets
//! called at the points below. Everything here has a default that does
//! nothing, so a platform overrides only what it offers.

use crate::{Running, launch, menu, session::Session};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
pub use wusel_menu::world::{OneNow, Second};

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
    pub launch: Option<launch::Launch>,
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
#[derive(Clone, Debug, Default)]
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
    fn resume_failed(&self) -> Option<launch::Launch> {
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
    /// Where one opens or joins a match, a small button tells of the packages of this engine that
    /// find players over the internet (until the player refuses it). Not in a program that another
    /// one looks after, nor where there is online play already.
    fn offers_warpzone(&self) -> bool {
        !self.manages_updates() && self.online().is_none()
    }
    /// The player may have everything copied into a folder beside the program (the options offer
    /// it). Not where the platform keeps more than we know of, such as accounts.
    fn can_keep_beside(&self) -> bool {
        true
    }
    /// Everything is copied beside the program (`can_keep_beside`), into this folder: what the
    /// platform keeps elsewhere comes along.
    fn copy_along(&self, _to: &std::path::Path) -> std::io::Result<()> {
        Ok(())
    }
    /// The file in the engine's own folder in which the platform notes who plays here: another
    /// release beside this one gets it, too.
    fn note(&self) -> Option<&'static str> {
        None
    }
    /// What else of the platform's may lie in the engine's own folder, such as the key of an account.
    /// As with the note, it is one person's and never part of what is given away (`edition.rs`).
    fn private(&self) -> &'static [&'static str] {
        &[]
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
    /// Builds that people had side by side are one program now, and this platform's was one of them:
    /// whoever comes from an older one is told so once, on the start page. `None`: there is nothing to
    /// tell. (The engine finds an installed copy beside a launcher's by itself.)
    fn one_now(&self) -> Option<OneNow> {
        None
    }
    /// How the packages begin that hold older releases with this platform in them, if they were not
    /// those for everybody: a match of its service can only be joined with one of them.
    fn older_packages(&self) -> Option<&'static str> {
        None
    }
    /// Start that release for `errand`, and install it before if need be. `true`: it is coming,
    /// and this program closes; `false`: the engine does it itself.
    fn start_release(&self, _version: &str, _errand: &crate::releases::Errand) -> anyhow::Result<bool> {
        Ok(false)
    }
    /// Send a crash report; `false` = not handled (the engine's own then). Not asked where the
    /// player has switched crash reports off.
    fn report_crash(&self, _report: &CrashReport) -> bool {
        false
    }
    /// Whether reports of problems and ideas (`report`) can be sent from here. Without it the page
    /// writes a file that people can pass on.
    fn sends_reports(&self) -> bool {
        !crate::report::URL.is_empty()
    }
    /// The name of the server they go to: the page says it before anything is sent.
    fn reports_go_to(&self) -> String {
        crate::report::host_of(crate::report::URL).into()
    }
    /// Send a report that somebody has written, and wait for the answer (it is called on a thread
    /// of its own, again later after `Refused::Later`). `None`: not handled, it goes where this
    /// build sends them. `report::post::post` speaks with a Warpzone server, with an account or
    /// without.
    fn send_report(&self, _letter: &crate::report::Letter) -> Option<Result<crate::report::Receipt, crate::report::Refused>> {
        None
    }
    /// Where the player's savegames, progress and options live.
    fn save_dir(&self) -> PathBuf {
        crate::paths::user_dir()
    }
    /// Other builds on this machine that keep the player's savegames in a folder of
    /// their own: the lists show them, too, and say so. Nothing is written there.
    fn neighbours(&self) -> Vec<crate::neighbours::Neighbour> {
        crate::neighbours::told()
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
    /// who is signed in and change it with `use_account`.
    fn accounts(&self) -> Option<Accounts> {
        None
    }
    /// Sign in with another account: the player's folder (`save_dir`), name and
    /// settings are those of that one afterwards. This may ask a server; it is
    /// called on a thread of its own.
    fn use_account(&self, _to: ToAccount) -> anyhow::Result<()> {
        Ok(())
    }
    /// A code with which another machine gets the account that plays (`ToAccount::Link` there), and how
    /// long it is good. Whoever has it signs in as them: it is shown, and written nowhere. On a
    /// thread of its own.
    fn link_code(&self) -> anyhow::Result<(String, std::time::Duration)> {
        anyhow::bail!("there are no codes here")
    }
    /// The switch of the account page: savegames and progress are in the account as well from now on,
    /// or not any more. Nobody is asked about it anywhere else. On a thread of its own.
    fn keep_saves(&self, _on: bool) -> anyhow::Result<()> {
        Ok(())
    }
    /// Delete what the account has of them, and switch it off; the player's own files stay. On a
    /// thread of its own.
    fn forget_saves(&self) -> anyhow::Result<()> {
        Ok(())
    }
    /// The local player's name (seat lists, network games).
    fn player_name(&self) -> String {
        crate::settings::player_name()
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
    /// Where the recordings of earlier releases are, and how a match gets to its spectators. (What is
    /// played now is in the engine's own files: `replay::matches`.)
    fn replays(&self) -> Option<Arc<dyn crate::replay::Store>> {
        None
    }
    /// Who reads this file, if it is a recording in a form of the platform's own (known by its first
    /// bytes, not by its name). Also asked while `replays` is `None`: somebody may have been given one.
    fn replay_reader(&self, _path: &std::path::Path) -> Option<Arc<dyn crate::replay::Store>> {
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
    /// The player has got a key of this secret match, which is kept in the engine's own folder: an account may keep it,
    /// too, and give back what another machine of the player knows with [`crate::keyring::Keyring::add`].
    fn keys_changed(&self, _match_id: &str, _known: &crate::keyring::Known) {}
    /// A game started from the menus or the command line.
    fn game_started(&self, _launch: Option<&launch::Launch>) {}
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
    /// Whether savegames and progress are in the account as well; `None`: it cannot have them.
    pub keeps: Option<Keeps>,
    /// The one that is signed in has no name at the service yet, or somebody else has it: what they
    /// read (`Online::about`) and the name to offer. The new one comes with `Online::open`.
    pub nameless: Option<(String, String)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keeps {
    /// The switch (`Platform::keep_saves`).
    pub on: bool,
    /// The account did not take everything: no room, or a savegame is too large.
    pub full: bool,
}

pub enum ToAccount {
    /// In `Accounts::names`.
    Number(usize),
    /// A new one with this name.
    New(String),
    /// The one behind a code that another machine shows. Somebody who has not said yes to the
    /// service yet (`Online::opened`) does so with it.
    Link(String),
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

/// The name of the player here as everybody reads it in a match, its rooms, savegames and replays.
pub fn own_name() -> String {
    known_as(&get().player_name())
}

/// A name that somebody here has, for others: whoever has started with the debug view is known
/// for it.
pub fn known_as(name: &str) -> String {
    if crate::options::started_with_debug() { wusel_match::cheats::marked(name) } else { name.to_owned() }
}
