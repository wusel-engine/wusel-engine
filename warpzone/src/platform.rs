//! `Warpzone`: the engine's platform hooks, filled with Warpzone — what
//! used to sit in the client's own code before the engine went public.

use crate::{accounts, achievements, cloud, online_warp, warp, warpmenu};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use wusel_engine::input::{Hints, PadButton, PadFamily, PadNav};
use wusel_engine::menu::{Choice, MenuAction, Question, QuestionKey};
use wusel_engine::platform::{AccountApplied, AccountRow, Action, CrashReport, Defaults, Platform, Start, Win};
use wusel_engine::scene::Scene;
use wusel_engine::session::Session;
use wusel_engine::{Running, spmenu};
use wusel_formats::home::{self, Rule};
use wusel_game::game::Command;
use wusel_match::ai::Computer;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};

/// The Warpzone layer's state for the open window (`Running::ext`).
pub struct State {
    /// Progress and settings following the account (cloud.rs).
    pub cloud: Option<cloud::Cloud>,
    /// When the menu's list of cloud savegames was refreshed.
    pub cloud_list_at: std::time::Instant,
    /// `accounts::generation` the sync was started for.
    pub cloud_gen: u32,
    /// Switching games from warp mode, standby (online_warp.rs).
    pub warp_net: online_warp::WarpNet,
    /// Asked of the engine on the next frame.
    pub pending: Option<Action>,
}

/// The state of `r` (set up by `Platform::open`).
#[macro_export]
macro_rules! state {
    ($r:expr) => {
        $r.ext.as_mut().and_then(|e| e.downcast_mut::<$crate::platform::State>()).expect("warpzone state")
    };
}

/// `state!` of a shared `Running`.
#[macro_export]
macro_rules! state_ref {
    ($r:expr) => {
        $r.ext.as_ref().and_then(|e| e.downcast_ref::<$crate::platform::State>()).expect("warpzone state")
    };
}

/// A value only the main thread touches (the standby holds libwarpzone
/// handles; `init` and `open` both run on the main thread).
struct MainThread<T>(T);
// SAFETY: see above; the platform is shared, its standby is not.
unsafe impl<T> Send for MainThread<T> {}

pub struct Warpzone {
    /// Started in standby (B of a seamless switch): moves into `State`.
    standby: Mutex<MainThread<Option<online_warp::StandbyRun>>>,
    standby_at_start: std::sync::atomic::AtomicBool,
}

impl Default for Warpzone {
    fn default() -> Self {
        Self::new()
    }
}

impl Warpzone {
    pub fn new() -> Warpzone {
        Warpzone { standby: Mutex::new(MainThread(None)), standby_at_start: false.into() }
    }
}

/// A folder `portable` beside the program holds everything (`wusel_formats::home`), Warpzone's own
/// things too. A program that the launcher has installed lies in the launcher's data folder: a
/// `portable` there is not meant for it. If the launcher itself is portable, ours is in its folder.
fn choose_place() {
    let named = std::env::var_os("WARPZONE_HOME").filter(|h| !h.is_empty()).map(PathBuf::from);
    if let Some(h) = &named {
        home::set_rule(rule(h, home::program_folder().as_deref()));
    } else if home::is_portable() {
        // SAFETY: at start, before any other thread of the game runs
        unsafe { std::env::set_var("WARPZONE_HOME", home::folder()) };
    }
}

fn rule(warpzone: &Path, program: Option<&Path>) -> Rule {
    if program.is_some_and(|p| p.join(home::PORTABLE) == warpzone) {
        return Rule::Beside;
    }
    if warpzone.file_name().is_some_and(|n| n == home::PORTABLE) {
        return Rule::Here(warpzone.join("wusel-engine"));
    }
    let inside = program.is_some_and(|p| p.starts_with(warpzone.canonicalize().as_deref().unwrap_or(warpzone)));
    if inside { Rule::Usual } else { Rule::Beside }
}

/// The player's folders from before the rename (`s4`) move to the new
/// place once, so Warpzone players keep their settings, saves and caches.
fn migrate_old_folders() {
    if std::env::var_os("WUSEL_HOME").is_some() {
        return;
    }
    let new = wusel_engine::paths::user_dir();
    let Some(parent) = new.parent() else { return };
    let old = parent.join("s4");
    if new.exists() || !old.is_dir() {
        return;
    }
    match std::fs::rename(&old, &new) {
        Ok(()) => log::info!("moved {} to {}", old.display(), new.display()),
        Err(e) => log::warn!("moving {} to {}: {e}", old.display(), new.display()),
    }
}

fn kit_family(f: PadFamily) -> warpzone_kit::input::PadFamily {
    match f {
        PadFamily::PlayStation => warpzone_kit::input::PadFamily::PlayStation,
        PadFamily::Nintendo => warpzone_kit::input::PadFamily::Nintendo,
        PadFamily::Xbox | PadFamily::SteamDeck => warpzone_kit::input::PadFamily::Xbox,
    }
}

pub fn kit_hints(h: Hints) -> warpzone_kit::input::Hints {
    match h {
        Hints::Pad(f) => warpzone_kit::input::Hints::Pad(kit_family(f)),
        Hints::Keys => warpzone_kit::input::Hints::Keys,
        Hints::None => warpzone_kit::input::Hints::None,
    }
}

pub fn kit_button(b: PadButton) -> warpzone_kit::input::PadButton {
    use warpzone_kit::input::PadButton as K;
    match b {
        PadButton::South => K::South,
        PadButton::East => K::East,
        PadButton::West => K::West,
        PadButton::North => K::North,
        PadButton::LeftBumper => K::LeftBumper,
        PadButton::RightBumper => K::RightBumper,
        PadButton::LeftTrigger => K::LeftTrigger,
        PadButton::RightTrigger => K::RightTrigger,
        PadButton::View => K::View,
        PadButton::Menu => K::Menu,
        PadButton::Guide => K::Guide,
    }
}

fn engine_button(b: warpzone_kit::input::PadButton) -> Option<PadButton> {
    use warpzone_kit::input::PadButton as K;
    Some(match b {
        K::South => PadButton::South,
        K::East => PadButton::East,
        K::West => PadButton::West,
        K::North => PadButton::North,
        K::LeftBumper => PadButton::LeftBumper,
        K::RightBumper => PadButton::RightBumper,
        K::LeftTrigger => PadButton::LeftTrigger,
        K::RightTrigger => PadButton::RightTrigger,
        K::View => PadButton::View,
        K::Menu => PadButton::Menu,
        K::Guide => PadButton::Guide,
        K::Touchpad => return None,
    })
}

fn answer_code(a: warpzone_kit::sync::Answer) -> u8 {
    use warpzone_kit::sync::Answer;
    match a {
        Answer::Yes => 0,
        Answer::No => 1,
        Answer::Always => 2,
    }
}

fn answer_of(code: u8) -> warpzone_kit::sync::Answer {
    use warpzone_kit::sync::Answer;
    match code {
        0 => Answer::Yes,
        2 => Answer::Always,
        _ => Answer::No,
    }
}

/// A sync question as the engine's menu shows it: Enter = yes, Esc = no.
fn question(p: &warpzone_kit::sync::Prompt) -> Question {
    use warpzone_kit::input::Key;
    use warpzone_kit::sync::Answer;
    Question {
        id: "sync",
        title: p.title.clone(),
        text: p.text.clone(),
        choices: p
            .options
            .iter()
            .map(|o| Choice {
                answer: answer_code(o.answer),
                label: o.label.clone(),
                key: match (&o.key, o.answer) {
                    (_, Answer::Yes) => QuestionKey::Enter,
                    (_, Answer::No) => QuestionKey::Esc,
                    (Key::Char(c), _) => QuestionKey::Char(c.to_ascii_uppercase()),
                    _ => QuestionKey::None,
                },
                button: engine_button(o.button),
            })
            .collect(),
    }
}

/// Seat 1 picked another account (account row): the new account's sync is
/// fetched and its cloud savegames listed. The old account's data stays in
/// its own save directory; its sync publishes it the next time it plays
/// (publishing now would read the new account's files).
fn follow_account(r: &mut Running) {
    let g = accounts::generation();
    if g == state!(r).cloud_gen || r.exiting.is_some() {
        return;
    }
    let st = state!(r);
    st.cloud_gen = g;
    if st.cloud.take().is_some() {
        st.cloud = cloud::Cloud::start();
    }
    if let Some(mut f) = r.front() {
        f.set_remote_saves(Vec::new());
    }
    log::info!("account: now {}, sync restarted", accounts::current());
}

/// The sync flow: its question on the menu, the answer back, the exit.
fn poll_cloud(r: &mut Running, el: &ActiveEventLoop) {
    let Some(c) = state!(r).cloud.as_mut() else { return };
    c.poll();
    if let Some(mut f) = wusel_engine::front::Front::of(&mut r.home, &mut r.menu) {
        if let Some(a) = f.take_answer("sync") {
            c.answer(answer_of(a));
            c.poll();
        }
        // the sync's own question only: others (the engine's) stay
        match c.prompt().map(question) {
            Some(q) if f.question() != Some(&q) => {
                f.ask(Some(q));
                r.window.request_redraw();
            }
            None if f.question().is_some_and(|q| q.id == "sync") => {
                f.ask(None);
                r.window.request_redraw();
            }
            _ => {}
        }
    }
    if let Some(t) = r.exiting {
        if c.done() || t.elapsed() > std::time::Duration::from_secs(20) {
            el.exit();
        }
    }
}

fn warp_ui(sc: &mut Scene) -> Option<&mut warpmenu::WarpUi> {
    sc.overlay.as_mut().and_then(|o| o.as_any_mut().downcast_mut::<warpmenu::WarpUi>())
}

/// Esc / START in warp mode: the warp menu over the game.
fn open_warp_ui(sc: &mut Scene, remote: Vec<Vec<String>>) {
    let network = sc.session.roster().is_some();
    let game = sc.game();
    let me = sc.own_player();
    let names = sc.session.player_names();
    let tiles = (1..=game.players.len() as u8)
        .map(|p| {
            let tribe = warpmenu::tribe_name(game.players[p as usize - 1].tribe);
            let level = game.ai_level(p);
            let seat = tr!("warp-seat-player", player = p as u32);
            if p == me {
                let name = accounts::display_name(&accounts::current());
                warpmenu::Tile { player: p, name, lines: vec![tribe, seat], seat: warpmenu::Seat::Me }
            } else if level > 0 {
                let lines = vec![tribe, seat, warpmenu::level_name(level)];
                warpmenu::Tile { player: p, name: tr!("warp-tile-computer"), lines, seat: warpmenu::Seat::Computer(level) }
            } else if network {
                // the other human's Warpzone name, the seat below it
                match names.get(&p) {
                    Some(n) => warpmenu::Tile { player: p, name: n.clone(), lines: vec![tribe, seat], seat: warpmenu::Seat::Human },
                    None => warpmenu::Tile { player: p, name: seat, lines: vec![tribe], seat: warpmenu::Seat::Human },
                }
            } else {
                // a single-player game: nobody plays this settlement
                warpmenu::Tile { player: p, name: ktr!("wz-tile-idle"), lines: vec![tribe, seat], seat: warpmenu::Seat::Idle }
            }
        })
        .collect();
    let online = |host: bool| {
        if !host {
            return tr!("warp-online-guest");
        }
        let map = warp::online()
            .and_then(|o| o.map)
            .and_then(|m| m.file_stem().map(|f| format!(" · {}", f.to_string_lossy())))
            .unwrap_or_default();
        tr!("warp-online-host", map = map.as_str())
    };
    let ui = match &sc.session {
        Session::Local { .. } | Session::Replay(_) => warpmenu::WarpUi::new(warp::summary(), tiles),
        Session::Host(_) => warpmenu::WarpUi::online(online(true), tiles, Some(remote), false),
        Session::Guest(_) => warpmenu::WarpUi::online(online(false), tiles, None, true),
    };
    sc.overlay = Some(Box::new(ui));
}

/// Keys and clicks while the warp menu is open; true if it took the event.
fn warp_ui_event(r: &mut Running, el: &ActiveEventLoop, event: &WindowEvent) -> bool {
    use warpzone_kit::input::Key;
    let cursor = r.cursor;
    let Some(m) = r.scene.as_mut().and_then(warp_ui) else {
        return false;
    };
    let outcome = match event {
        WindowEvent::KeyboardInput { event, .. } => {
            let down = event.state == ElementState::Pressed;
            let PhysicalKey::Code(code) = event.physical_key else {
                return true;
            };
            if code == KeyCode::F11 {
                if down {
                    wusel_engine::toggle_fullscreen(r);
                }
                return true;
            }
            if event.repeat {
                return true;
            }
            let key = match code {
                KeyCode::Escape => Key::Esc,
                KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
                KeyCode::Space => Key::Space,
                KeyCode::Backspace => Key::Backspace,
                KeyCode::ArrowUp => Key::Up,
                KeyCode::ArrowDown => Key::Down,
                KeyCode::ArrowLeft => Key::Left,
                KeyCode::ArrowRight => Key::Right,
                KeyCode::KeyM => Key::Char('M'),
                KeyCode::KeyG => Key::Char('G'),
                KeyCode::KeyP => Key::Char('P'),
                KeyCode::KeyQ => Key::Char('Q'),
                _ => return true,
            };
            m.key(key, down)
        }
        WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
            m.click(cursor.0 as f32, cursor.1 as f32)
        }
        WindowEvent::MouseWheel { delta, .. } => {
            let d = match delta {
                MouseScrollDelta::LineDelta(_, y) => *y,
                MouseScrollDelta::PixelDelta(p) => p.y as f32 / 50.0,
            };
            // wheel up = up the list
            if d.abs() >= 0.5 {
                m.wheel(if d > 0.0 { -1 } else { 1 });
            }
            None
        }
        WindowEvent::MouseInput { .. } => None,
        _ => return false,
    };
    if let Some(o) = outcome {
        warp_outcome(r, el, o);
    }
    true
}

/// What the warp menu asked for.
fn warp_outcome(r: &mut Running, el: &ActiveEventLoop, o: warpmenu::Outcome) {
    use warpmenu::Outcome;
    match o {
        Outcome::Resume => {
            if let Some(sc) = r.scene.as_mut() {
                sc.overlay = None;
            }
            r.last_frame = std::time::Instant::now();
        }
        Outcome::FullSetup => {
            wusel_engine::back_to_menu(r, el);
            if let Some(mut f) = r.front() {
                f.arrange();
            }
        }
        Outcome::NewGame(l) => warp_new_game(r, el, l),
        Outcome::SetAi { player, level } => {
            if let Some(sc) = r.scene.as_mut() {
                log::info!("warp menu: player {player} now computer level {level}");
                sc.session.system_command(Command::SetAi { player, level });
            }
        }
        Outcome::Quit => {
            warp::set_active(false);
            wusel_engine::back_to_menu(r, el);
        }
        Outcome::Switch(to) => {
            if let Some(sc) = r.scene.as_mut() {
                sc.overlay = None;
            }
            online_warp::begin_switch(r, el, to);
        }
        Outcome::Notice(text) => {
            if let Some(sc) = r.scene.as_mut() {
                sc.overlay = None;
                sc.ui.push_forced(text);
            }
        }
    }
    r.window.request_redraw();
}

/// The warp menu's mode page started a new game: it replaces the running
/// one straight away (the warp state records the new settings), without
/// going through the main menu.
fn warp_new_game(r: &mut Running, el: &ActiveEventLoop, l: spmenu::Launch) {
    if let Some(sc) = r.scene.as_mut() {
        sc.audio.stop_music();
    }
    if let Err(e) = wusel_engine::drop_to_menu(r) {
        log::error!("{e:#}");
        el.exit();
        return;
    }
    log::info!("warp menu: new game on {}", l.map.display());
    state!(r).pending = Some(Action::Menu(MenuAction::Launch(l)));
}

/// The player leaves a running single-player game: save it, so warp mode
/// (the launcher's ⚡ button) goes on from here (warp.rs).
pub fn keep_for_warp(sc: &Scene) {
    if wusel_engine::vanilla() || sc.session.roster().is_some() || sc.finished() || sc.flow.ended.is_some() {
        return;
    }
    let path = wusel_engine::savegame::path_of(warp::LAST_GAME, sc.session.running());
    match sc.save(&path) {
        Ok(()) => {
            warp::record_save(&path);
            cloud::saved(&path);
        }
        Err(e) => log::warn!("saving the game for warp mode: {e:#}"),
    }
}

/// The account row of account_row.rs behind the engine's interface.
struct Row(crate::account_row::AccountRow);

fn applied(a: Option<crate::account_row::Applied>) -> Option<AccountApplied> {
    a.map(|a| AccountApplied { tribe: a.tribe })
}

fn entry(i: wusel_engine::input::TextInput) -> warpzone_kit::accounts::EntryInput {
    use warpzone_kit::accounts::EntryInput;
    use wusel_engine::input::TextInput;
    match i {
        TextInput::Char(c) => EntryInput::Char(c),
        TextInput::Backspace => EntryInput::Backspace,
        TextInput::Done => EntryInput::Done,
        TextInput::Cancel => EntryInput::Cancel,
    }
}

impl AccountRow for Row {
    fn label(&self) -> String {
        self.0.label()
    }
    fn seat_name(&self) -> String {
        self.0.seat_name()
    }
    fn typing(&self) -> bool {
        self.0.typing()
    }
    fn step(&mut self, forward: bool) -> Option<AccountApplied> {
        applied(self.0.step(forward))
    }
    fn input(&mut self, i: wusel_engine::input::TextInput) -> Option<AccountApplied> {
        applied(self.0.input(entry(i)))
    }
    fn click(&mut self, x: f32, y: f32) -> Option<Option<AccountApplied>> {
        self.0.click(x, y).map(applied)
    }
    fn save_tribe(&mut self, tribe: u8) {
        self.0.save_tribe(tribe)
    }
    fn commit(&mut self) {
        self.0.commit()
    }
    fn draw(&self, p: &mut wusel_engine::painter::Painter) {
        self.0.draw(p)
    }
}

impl Platform for Warpzone {
    fn init(&self) {
        choose_place();
        migrate_old_folders();
        // the folder the launcher found the game in (the others are found by the engine)
        if std::env::var_os("WUSEL_DATA").is_none()
            && let Some(d) = std::env::var_os("WARPZONE_DATA_GAME").filter(|d| !d.is_empty())
        {
            // SAFETY: at start, before any other thread of the game runs
            unsafe { std::env::set_var("WUSEL_DATA", d) };
        }
        // a seamless switch into this game (before anything reads the warp state)
        let sb = online_warp::open_standby();
        self.standby_at_start.store(sb.is_some(), std::sync::atomic::Ordering::Relaxed);
        self.standby.lock().unwrap().0 = sb;
        accounts::remember_launcher_choice();
    }

    fn own_arg(&self, a: &str) -> Option<bool> {
        match a {
            "--warpzone-join" | "--warpzone-code" | "--warpzone-handoff" | "--warpzone-players" | "--warpzone-replay"
            | "--warpzone-resume" | "--warpzone-tick" => Some(true),
            _ if a.starts_with("--warpzone-") || a.starts_with("warpzone://") => Some(false),
            _ => None,
        }
    }

    fn start(&self, args: &[String]) -> Start {
        let mut s = Start { intent: crate::intent::launch_intent(args), ..Start::default() };
        match warpzone_kit::replay::ReplayLaunch::from_args(args) {
            Some(warpzone_kit::replay::ReplayLaunch::Watch { file }) => s.replay = Some(file),
            Some(warpzone_kit::replay::ReplayLaunch::Resume { file, tick }) => {
                s.replay = Some(file);
                s.replay_tick = Some(tick);
            }
            None => {}
        }
        // warp mode: the game this player set left running, or a new one
        // with the same settings as last time (warp.rs); a hand-off with a
        // room is an online match (online_warp.rs)
        let online_handoff = warp::launch().handoff.as_ref().is_some_and(|h| h.room.is_some());
        if warp::launch().warp && s.replay.is_none() && !online_handoff && s.intent.is_none() {
            match warp::start() {
                Some(warp::Start::Resume(p)) => {
                    s.load = Some(p);
                    s.resume = true;
                }
                Some(warp::Start::New(l)) => s.launch = Some(l),
                None => log::info!("warp: no game data, showing the menu"),
            }
        }
        s
    }

    fn resume_failed(&self) -> Option<spmenu::Launch> {
        if warp::active() { warp::resume_failed() } else { None }
    }

    fn start_failed(&self, error: &str) {
        if let Some(sb) = self.standby.lock().unwrap().0.as_mut() {
            sb.fail(error);
        }
    }

    #[cfg(target_os = "android")]
    fn android_start(&self) -> Vec<String> {
        crate::android::start()
    }

    #[cfg(target_os = "android")]
    fn data_folders(&self) -> Vec<PathBuf> {
        crate::android::data_folders()
    }

    fn defaults(&self) -> Defaults {
        let w = crate::settings_common::common();
        let written = crate::settings_common::written();
        Defaults {
            fullscreen: Some(w.display != warpzone_kit::settings::DisplayMode::Windowed),
            size: match w.resolution {
                warpzone_kit::settings::Resolution::Size(w, h) => Some((w, h)),
                warpzone_kit::settings::Resolution::Desktop => None,
            },
            vsync: Some(w.vsync),
            // perceptual (gain = v²) in the launcher; ours are amplitudes in percent
            volumes: written.then(|| {
                let pct = |g: f32| (g * 100.0).round().clamp(0.0, 100.0) as u8;
                let v = &w.volume;
                (
                    pct(warpzone_kit::settings::gain(v.master)),
                    pct(warpzone_kit::settings::gain(v.effects)),
                    pct(warpzone_kit::settings::gain(v.music)),
                )
            }),
            language: written.then(|| w.language_or("").to_string()).filter(|l| !l.is_empty()),
        }
    }

    fn catalogs(&self) -> Vec<(&'static str, &'static str)> {
        crate::i18n::CATALOGS.to_vec()
    }

    fn manages_updates(&self) -> bool {
        true
    }

    fn release_advice(&self, version: &str) -> Option<String> {
        crate::release::advice(version)
    }

    fn can_keep_beside(&self) -> bool {
        false
    }

    fn report_crash(&self, report: &CrashReport) -> bool {
        crate::crash::report(report)
    }

    fn save_dir(&self) -> PathBuf {
        if wusel_engine::fresh::is_clean() {
            return wusel_engine::paths::user_dir();
        }
        accounts::save_dir()
    }

    fn vanilla(&self) -> bool {
        warp::vanilla()
    }

    fn party(&self) -> Vec<String> {
        warp::party_devices()
    }

    fn account_row(&self, at: Option<[f32; 4]>) -> Option<Box<dyn AccountRow>> {
        let row = crate::account_row::AccountRow::new();
        Some(Box::new(Row(match at {
            Some(r) => row.compact_at(r),
            None => row,
        })))
    }

    fn player_name(&self) -> String {
        accounts::display_name(&accounts::current())
    }

    fn accounts(&self) -> Option<wusel_engine::platform::Accounts> {
        accounts::on_this_machine()
    }

    fn use_account(&self, to: wusel_engine::platform::ToAccount) -> anyhow::Result<()> {
        accounts::sign_in(to)
    }

    fn main_button(&self) -> Option<(String, String)> {
        warp::ready().then(|| (tr!("menu-warp"), tr!("menu-warp-tip")))
    }

    fn main_button_clicked(&self) -> Option<MenuAction> {
        warp::set_active(true);
        match warp::start() {
            Some(warp::Start::Resume(p)) => Some(MenuAction::Load(p)),
            Some(warp::Start::New(l)) => Some(MenuAction::Launch(l)),
            None => None,
        }
    }

    fn host_again(&self) -> Option<wusel_engine::rooms::HostAgain> {
        if !warp::launch().warp {
            return None;
        }
        let o = warp::online();
        if o.is_none() {
            log::info!("warp: no online match recorded yet; choose a map");
        }
        o
    }

    fn network_game(&self, map: &Path, seats: &[(u8, Option<Computer>)], resources: u8, tribe: u8, humans: usize) {
        warp::record_online(map, seats, resources, tribe, humans);
    }

    fn host_visibility(&self) -> wusel_engine::online::HostVis {
        crate::net::host_vis_from_launcher().unwrap_or_default()
    }

    fn online(&self) -> Option<Arc<dyn wusel_engine::online::Online>> {
        static WZ: std::sync::OnceLock<Arc<dyn wusel_engine::online::Online>> = std::sync::OnceLock::new();
        Some(WZ.get_or_init(|| Arc::new(crate::net::WarpzoneOnline)).clone())
    }

    fn replays(&self) -> Option<Arc<dyn wusel_engine::replay::Store>> {
        static KIT: std::sync::OnceLock<Arc<dyn wusel_engine::replay::Store>> = std::sync::OnceLock::new();
        Some(KIT.get_or_init(|| Arc::new(crate::replay_kit::KitStore)).clone())
    }

    fn serve_spectators(&self, link: &mut wusel_net::transport::DynLink, rec: &mut wusel_engine::replay::Recorder) {
        crate::replay_kit::serve(link, rec);
    }

    fn open(&self, r: &mut Running) {
        let standby = self.standby.lock().unwrap().0.take();
        if let Some(mut f) = r.front() {
            // standby: the warp lobby starts on the take-over
            f.rooms().auto_wait = standby.is_some();
        }
        r.ext = Some(Box::new(State {
            cloud: cloud::Cloud::start(),
            cloud_list_at: std::time::Instant::now(),
            cloud_gen: accounts::generation(),
            warp_net: online_warp::WarpNet::new(standby),
            pending: None,
        }));
    }

    fn start_hidden(&self) -> bool {
        self.standby_at_start.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn hidden(&self, r: &Running) -> bool {
        r.ext.is_some() && state_ref!(r).warp_net.standing_by()
    }

    fn frame(&self, r: &mut Running, el: &ActiveEventLoop) -> Option<Action> {
        r.ext.as_ref()?;
        // the launcher started us again (another player, a room, warp)
        #[cfg(target_os = "android")]
        if crate::android::new_launch_pending() {
            if let Some(sc) = r.scene.as_ref() {
                online_warp::keep_scene(sc);
            }
            crate::android::restart();
        }
        if let Some(a) = state!(r).pending.take() {
            return Some(a);
        }
        let now = std::time::Instant::now();
        follow_account(r);
        poll_cloud(r, el);
        // a cloud savegame arrived: load it like a local one
        if r.front().is_some() {
            if let Some(p) = state!(r).cloud.as_mut().and_then(|c| c.take_download()) {
                return Some(Action::Menu(MenuAction::Load(p)));
            }
            let st = state!(r);
            if now - st.cloud_list_at > std::time::Duration::from_secs(2) {
                st.cloud_list_at = now;
                let saves = st.cloud.as_ref().map(|c| c.cloud_saves());
                if let (Some(saves), Some(mut f)) = (saves, r.front()) {
                    let remote = |s: warpzone_kit::sync::SaveInfo| wusel_engine::platform::RemoteSave { name: s.name, title: s.title, updated_at: s.updated_at };
                    f.set_remote_saves(saves.into_iter().map(remote).collect());
                }
            }
        }
        // switching games: standby, the room's warp messages, the switch
        online_warp::poll(r, el).map(|(s, ts)| Action::Start(s, ts))
    }

    fn window_event(&self, r: &mut Running, el: &ActiveEventLoop, e: &WindowEvent) -> bool {
        r.scene.as_mut().and_then(warp_ui).is_some() && warp_ui_event(r, el, e)
    }

    fn overlay_open(&self, r: &Running) -> bool {
        r.scene.as_ref().and_then(|s| s.overlay.as_ref()).is_some()
    }

    fn pad(&self, r: &mut Running, el: &ActiveEventLoop, input: PadNav) {
        let Some(m) = r.scene.as_mut().and_then(warp_ui) else { return };
        let o = match input {
            PadNav::Button(b, down) => m.button(kit_button(b), down),
            PadNav::Nav(d) => {
                m.nav(d);
                None
            }
            PadNav::NavX(d) => m.nav_x(d),
        };
        if let Some(o) = o {
            warp_outcome(r, el, o);
        }
    }

    fn escape(&self, r: &mut Running, _el: &ActiveEventLoop) -> bool {
        if !warp::active() {
            return false;
        }
        let remote = state!(r).warp_net.remote_lists();
        if let Some(sc) = r.scene.as_mut() {
            open_warp_ui(sc, remote);
        }
        true
    }

    fn before_draw(&self, r: &mut Running, el: &ActiveEventLoop) {
        if let Some(o) = r.scene.as_mut().and_then(warp_ui).and_then(|m| m.tick()) {
            warp_outcome(r, el, o);
        }
    }

    fn exit(&self, r: &mut Running, el: &ActiveEventLoop) -> bool {
        // a running game is kept for warp mode, then progress is uploaded
        // (asking first, unless the player chose "always"); the window
        // closes when that is done (or after 20 s, or on a second close)
        if r.ext.is_none() || state!(r).cloud.is_none() {
            if let Some(sc) = r.scene.as_ref() {
                online_warp::keep_scene(sc);
            }
            return false;
        }
        if r.scene.is_some() {
            wusel_engine::back_to_menu(r, el);
        }
        if let Some(c) = state!(r).cloud.as_mut() {
            c.quit();
        }
        r.exiting = Some(std::time::Instant::now());
        poll_cloud(r, el);
        true
    }

    fn saved(&self, path: &Path) {
        warp::record_save(path);
        cloud::saved(path);
    }

    fn game_started(&self, launch: Option<&spmenu::Launch>) {
        if let Some(l) = launch {
            warp::record_new(l);
        }
    }

    fn leave_game(&self, r: &mut Running, finished: bool) {
        if let (false, Some(sc)) = (finished, r.scene.as_ref()) {
            online_warp::keep_scene(sc);
        }
    }

    fn menu_opened(&self, r: &mut Running) {
        // the savegames of this game: upload them to the account?
        if r.ext.is_some()
            && let Some(c) = state!(r).cloud.as_mut()
        {
            c.offer_session_saves();
        }
    }

    fn game_finished(&self, network: bool) {
        if network {
            warp::record_online_ended();
        } else {
            warp::record_ended();
        }
    }

    fn download_save(&self, r: &mut Running, name: &str) -> String {
        match r.ext.as_mut().and_then(|e| e.downcast_mut::<State>()).and_then(|s| s.cloud.as_mut()) {
            Some(c) => {
                c.download(name);
                tr!("menu-downloading-save")
            }
            None => tr!("menu-sync-off"),
        }
    }

    fn progress(&self, sc: &mut Scene) -> Vec<String> {
        let (game, player) = (sc.session.game(), sc.own_player());
        let t = sc
            .ext
            .get_or_insert_with(|| Box::new(achievements::Tracker::default()))
            .downcast_mut::<achievements::Tracker>();
        match t {
            Some(t) => t.check(game, player),
            None => Vec::new(),
        }
    }

    fn won(&self, w: &Win) -> Vec<String> {
        let win = achievements::Win {
            campaign: w.campaign,
            tutorial: w.tutorial,
            multiplayer: w.multiplayer,
            ai_opponents: w.ai_opponents,
            hard_ai: w.hard_ai,
        };
        achievements::unlock(&win.earned())
    }

    fn shutdown(&self) {
        achievements::shutdown();
    }
}

impl wusel_engine::scene::Overlay for warpmenu::WarpUi {
    fn draw(
        &mut self,
        hints: Hints,
        text: &mut wusel_engine::text::TextRenderer,
        dev: &wgpu::Device,
        q: &wgpu::Queue,
        atlas: &mut wusel_engine::sprite::Atlas,
        batch: &mut wusel_engine::sprite::Batch,
        w: u32,
        h: u32,
    ) {
        warpmenu::WarpUi::draw(self, kit_hints(hints), text, dev, q, atlas, batch, w, h)
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_of_our_data() {
        let of = |warpzone: &str, program: &str| rule(Path::new(warpzone), Some(Path::new(program)));
        let normal = "/home/anna/.local/share/warpzone";
        // on its own, with a `portable` that Warpzone uses as well
        assert_eq!(of("/stick/Wusel Engine/portable", "/stick/Wusel Engine"), Rule::Beside);
        // installed by the launcher
        assert_eq!(of(normal, "/home/anna/.local/share/warpzone/games/wusel-engine"), Rule::Usual);
        // started by the launcher, but installed by the player
        assert_eq!(of(normal, "/opt/Wusel Engine"), Rule::Beside);
        // the launcher is portable
        let own = Rule::Here("/stick/Warpzone/portable/wusel-engine".into());
        assert_eq!(of("/stick/Warpzone/portable", "/stick/Warpzone/portable/games/wusel-engine"), own);
    }
}
