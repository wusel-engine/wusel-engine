//! Front end: the original main menu (GUISetStartscreens.DAT, Gfx/0,
//! 800×600 design space, 4:3 pillar-boxed) plus a map browser and a join
//! screen for multiplayer.

use crate::camera::Camera;
use crate::gpu::Gpu;
use crate::objects::{Sets, SpriteCache};
use crate::sprite::{Batch, SpritePipeline};
use crate::text::{Align, TextRenderer};
use wusel_formats::guidat::GuiDat;
use std::path::{Path, PathBuf};
use wusel_match::ai::Computer;
use wusel_match::setup::{MapData, Problem, Setup, Tribe, Wish};

pub enum MenuAction {
    /// Start a single-player game (campaign mission, tutorial, free map).
    Launch(crate::spmenu::Launch),
    Host(PathBuf),
    Join(crate::online::Target),
    Load(PathBuf),
    /// A cloud savegame (its blob name): download, then load.
    Download(String),
    Exit,
    /// A network game has started.
    Started(crate::session::Session, u32),
    /// Watch a replay (replay.rs).
    Watch(PathBuf),
    /// Play a video over the menu (a campaign's intro before its briefing).
    Video(usize),
    /// The settings changed the window: resizing as the preset says, and
    /// fullscreen on or off when it was switched.
    Display(Option<bool>),
}

/// What a background connection ends in.
enum Connected {
    Lobby(NetLobby),
    /// A saved network game hosted again: it starts right away.
    Started(crate::session::Session, u32),
}

/// A multiplayer lobby in progress.
enum NetLobby {
    Host {
        lobby: Box<wusel_net::lobby::HostLobby<wusel_net::transport::DynLink>>,
        map: wusel_formats::map::MapFile,
        texture_set: u8,
        code: Option<String>,
        /// The map file (the platform records it).
        path: PathBuf,
    },
    Guest(Box<wusel_net::lockstep::GuestSession<wusel_net::transport::DynLink>>),
}

/// A line of the lobby's list: a place of the match and who has it.
#[derive(Clone)]
struct Seat {
    player: u8,
    /// Everybody who plays here; the computer's name; empty: nobody yet.
    names: Vec<String>,
    tribe: u8,
    /// The map decides about the tribe.
    fixed: bool,
    team: u8,
    /// A computer player's place.
    computer: bool,
}

fn seats(s: &Setup) -> Vec<Seat> {
    (1..)
        .zip(&s.places)
        .map(|(player, p)| Seat {
            player,
            names: match &p.computer {
                None if p.closed => vec!["—".into()],
                None => s.at(player).map(|p| p.name.clone()).collect(),
                Some(_) if s.campaign => vec![tr!("ai-computer")],
                Some(c) => vec![crate::computers::name(c)],
            },
            tribe: p.tribe.map_or(0, |t| t.number),
            fixed: p.fixed,
            team: p.team,
            computer: p.computer.is_some(),
        })
        .collect()
}

/// Host: a click on a place nobody plays: open → every computer player that
/// can play here, at all its levels → open.
fn cycle_computer(s: &mut Setup, player: u8) {
    if s.campaign || s.at(player).next().is_some() {
        return;
    }
    let choices = s.computers(player);
    let now = s.place(player).and_then(|p| p.computer.as_ref()).and_then(|c| choices.iter().position(|o| o == c));
    s.set_computer(player, choices.get(now.map_or(0, |i| i + 1)).cloned());
}

fn s4_tribe(number: u8) -> Wish {
    Wish::Tribe { local: 0, tribe: Some(Tribe { game: wusel_match::GameId::S4, number }) }
}

/// Tribe names (our own text; the lobby shows them).
fn tribe(t: usize) -> String {
    tr!(["tribe-romans", "tribe-vikings", "tribe-mayans", "tribe-dark", "tribe-trojans"][t % 5])
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Main,
    /// A single-player screen (`spmenu`).
    Single,
    Maps {
        host: bool,
    },
    Join,
    Lobby,
    /// Friends on the multiplayer service (`online::friends`).
    Friends,
    /// Replays on this machine (replay.rs).
    Replays,
    /// The engine settings (settings_ui.rs).
    Settings,
    /// The first-launch screen, once before the main menu.
    FirstLaunch,
}

/// The text buttons of the secondary screens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Btn {
    /// Map list: host the map / start it.
    MapGo,
    Back,
    HostVis,
    Ranked,
    Join,
    HostGame,
    Leave,
    StartGame,
    Friends,
    FriendJoin,
    FriendAdd,
    FriendAccept,
    FriendDecline,
    FriendRemove,
    Watch,
    Extra,
    Replays,
    /// Join screen: watch the selected room as a spectator.
    WatchRoom,
}

/// A row of the friends screen.
#[derive(Clone, Debug, PartialEq)]
enum FriendRow {
    Incoming(i64, String),
    Friend(crate::online::friends::Friend),
    Outgoing(i64, String),
}

#[derive(Clone)]
struct MapEntry {
    path: PathBuf,
    label: String,
}

/// Main menu buttons: control id → (caption text name, fallback). 2533 is
/// an unused button of the HE file; it opens the options here.
/// The platform's button on the main screen (`Platform::main_button`), in
/// design pixels: bottom left, clear of the original's own buttons.
const EXTRA_BUTTON: [f32; 4] = [90.0, 520.0, 161.0, 30.0];
/// The Replays button, above the platform's button (when there are replays).
const REPLAYS_BUTTON: [f32; 4] = [90.0, 482.0, 161.0, 30.0];

const MAIN_BUTTONS: &[(u16, &str, &str)] = &[
    (2535, "GUI_CAPTION_MENU_TUTORIAL", "Tutorial"),
    (2548, "AO_B_CAPTION_MENU_MAIN_ADD_ON", "Add On"),
    (2531, "MD_B_CAPTION_MENU_MAIN_MISSION_CD", "Mission CD"),
    (2532, "MD2_B_CAPTION_MENU_MAIN_MISSION_CD2", "The New World"),
    (2534, "XMD3_BUTTON_MAINMENU", "Great Campaigns"),
    (2536, "GUI_S4S_SINGLE_TT", "Single Player"),
    (2537, "GUI_S4S_MP_TT", "Multiplayer"),
    (2538, "GUI_S4S_MANUAL_TT", "Manual"),
    (2533, "GUI_MAIN_OPT_TT", "Options"),
    (2549, "GUI_S4S_LOAD_TT", "Load Game"),
    (2550, "GUI_S4S_CREDITS_TT", "Credits"),
    (2551, "GUI_S4S_EXIT_TT", "Exit"),
];
/// Main-menu buttons of the campaign packs and the map name prefix that shows
/// a pack is installed. The GOG Gold Edition has the Trojan add-on and the
/// Mission CD but not "The New World" or the "Great Campaigns".
const PACK_BUTTONS: &[(u16, &str)] = &[
    (2548, "ao_"),
    (2531, "md_"),
    (2532, "mcd2_"),
    (2534, "xmd3_"),
];

/// Drop the buttons of packs whose campaign maps are missing and close the
/// gaps: the remaining main buttons keep their order on the file's 35-pixel
/// grid, centred on the full column as before.
fn hide_missing_packs(dat: &mut GuiDat, data: &std::path::Path) {
    let names: Vec<String> = wusel_formats::text::find_ci(&data.join("Map"), "Campaign")
        .and_then(|d| std::fs::read_dir(d).ok())
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    let missing: Vec<u16> = PACK_BUTTONS
        .iter()
        .filter(|(_, prefix)| !names.iter().any(|n| n.starts_with(prefix)))
        .map(|b| b.0)
        .collect();
    let Some(Some(c)) = dat.containers.first_mut() else {
        return;
    };
    if missing.is_empty() {
        return;
    }
    let mut ys: Vec<i32> = c
        .controls
        .iter()
        .filter(|k| MAIN_BUTTONS.iter().any(|b| b.0 == k.id))
        .map(|k| k.y as i32)
        .collect();
    ys.sort();
    let (Some(&top), Some(&step)) = (ys.first(), ys.get(1).map(|y| y - ys[0]).as_ref()) else {
        return;
    };
    c.controls.retain(|k| !missing.contains(&k.id));
    let mut main: Vec<usize> = (0..c.controls.len())
        .filter(|&i| MAIN_BUTTONS.iter().any(|b| b.0 == c.controls[i].id))
        .collect();
    main.sort_by_key(|&i| c.controls[i].y);
    let start = top + (ys.len() - main.len()) as i32 * step / 2;
    for (n, i) in main.into_iter().enumerate() {
        c.controls[i].y = (start + n as i32 * step) as _;
    }
}

/// Buttons without a function yet (manual, credits).
const DISABLED: &[u16] = &[2538, 2550];

pub struct Menu {
    /// A question to the player, drawn over everything; the answer waits
    /// in `answer` for whoever asked (`take_answer` with the question's id).
    pub question: Option<Question>,
    answer: Option<(&'static str, u8)>,
    question_rows: Vec<([f32; 4], u8)>,
    /// When the question appeared: the key or click that led to it (Esc to
    /// quit) must not answer it too.
    question_since: std::time::Instant,
    /// The account row of the multiplayer screen (`Platform::account_row`).
    account: Option<Box<dyn crate::platform::AccountRow>>,
    /// The platform's main-screen button (label, tooltip), if it has one.
    main_extra: Option<(String, String)>,
    dat: GuiDat,
    sets: Sets,
    sprites: SpriteCache,
    pipe: SpritePipeline,
    batch: Batch,
    text: TextRenderer,
    texts: Option<wusel_formats::text::Texts>,
    screen: Screen,
    maps: Vec<MapEntry>,
    scroll: usize,
    selected: Option<usize>,
    pub code: String,
    /// Status line (e.g. "Connecting…", errors).
    pub status: String,
    view: (u32, u32),
    white: Option<crate::sprite::SpriteRef>,
    net: Option<NetLobby>,
    /// Hosting or joining in progress on a background thread (logging in to
    /// a service and opening/joining a room can take many seconds; the UI
    /// thread must not wait for it — Android kills an app that does).
    connecting: Option<std::sync::mpsc::Receiver<anyhow::Result<Connected>>>,
    /// Chat line being typed in the lobby.
    pub chat_line: String,
    /// Single-player screens.
    pub sp: crate::spmenu::SpMenu,
    /// Menu music and click sounds (silent until `start_audio`).
    audio: crate::audio::Audio,
    /// Pointer in window pixels.
    pointer: (f32, f32),
    /// Public room list (join screen).
    browser: Option<crate::online::Browser>,
    /// Room picked in the list.
    room_sel: Option<usize>,
    /// Who may join a game we host: code room, friends-only or public.
    pub host_vis: crate::online::HostVis,
    /// Friends screen: the name or code being typed, the row picked.
    friend_input: String,
    friend_sel: Option<usize>,
    /// Replays screen: the list (newest first).
    replays: Vec<crate::replay::Entry>,
    /// There are replays to watch (the main screen's Replays button).
    has_replays: bool,
    /// Hosting again with the last settings (`HostAgain`), applied to the
    /// lobby once it is open; then it starts by itself when everybody is
    /// in, unless `auto_wait` (the platform starts it, `auto_start_now`).
    auto_lobby: Option<(HostAgain, bool)>,
    pub auto_wait: bool,
    /// Ranked search in progress: cancel flag and progress.
    ranked: Option<(
        std::sync::Arc<std::sync::atomic::AtomicBool>,
        std::sync::mpsc::Receiver<crate::online::RankedStatus>,
    )>,
    /// Campaign maps: in the host list with the co-op campaign option.
    campaign_maps: Vec<MapEntry>,
    /// The settings screen and whether it was opened from the options.
    settings: Option<crate::settings_ui::SettingsScreen>,
    settings_from_options: bool,
    /// Typing a map's name in the map list (`map_search` option).
    map_search: crate::mapsearch::Search,
    first_launch: Option<crate::settings_ui::FirstLaunch>,
}

/// A network game to host again with its last settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HostAgain {
    /// The map (absolute, or a random map's name).
    pub map: Option<PathBuf>,
    /// Per seat: team, computer player.
    pub seats: Vec<(u8, Option<Computer>)>,
    /// Start resources 1..3.
    pub resources: u8,
    /// The host's tribe.
    pub tribe: Option<u8>,
    /// Humans in the last match (the lobby starts by itself once they are in).
    pub humans: usize,
    /// The running match saved when it was left.
    pub save: Option<PathBuf>,
}

/// A question to the player with a few answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// Who asked (`Menu::take_answer`).
    pub id: &'static str,
    pub title: String,
    pub text: String,
    pub choices: Vec<Choice>,
}

/// An answer of a question: its number, its label and the key and
/// controller button that choose it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub answer: u8,
    pub label: String,
    pub key: QuestionKey,
    pub button: Option<crate::input::PadButton>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestionKey {
    Enter,
    Esc,
    /// A letter (upper case).
    Char(char),
    None,
}

/// What a launcher (or an invitation) asked for at start.
#[derive(Clone, Debug)]
pub enum LaunchIntent {
    Join(crate::online::Target),
    Host,
    /// Watch a room as a spectator (the platform asks for it with the join).
    Watch(crate::online::Target),
}

fn collect_maps(dir: &Path, out: &mut Vec<MapEntry>, group: &str) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut v: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("map")))
        .collect();
    v.sort();
    for path in v {
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        out.push(MapEntry {
            label: format!("{group}: {name}"),
            path,
        });
    }
}

impl Menu {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> anyhow::Result<Self> {
        let data =
            wusel_formats::install::find().ok_or_else(|| anyhow::anyhow!("game data not found"))?;
        let path = wusel_formats::text::find_ci(&data.join("Menu"), "GUISetStartscreens.DAT")
            .ok_or_else(|| anyhow::anyhow!("GUISetStartscreens.DAT missing"))?;
        let mut dat = GuiDat::open(&path)?;
        hide_missing_packs(&mut dat, &data);
        let (texts, _) = crate::settings::load_texts(&data);
        let mut audio = crate::audio::Audio::new(&data, 0);
        let s = audio.settings;
        audio.set_settings(crate::settings::get().audio(s));
        let mut maps = Vec::new();
        for (title, path) in crate::online::provider().mod_maps() {
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            maps.push(MapEntry {
                label: tr!("maps-mod", title = title.as_str(), name = name.as_str()),
                path,
            });
        }
        for (sub, group) in [
            ("Singleplayer", "Single"),
            ("Multiplayer", "Multi"),
            ("User", "User"),
            ("Campaign", "Campaign"),
        ] {
            collect_maps(&data.join("Map").join(sub), &mut maps, group);
        }
        let campaign_maps: Vec<MapEntry> = maps.iter().filter(|m| is_campaign(&m.path)).cloned().collect();
        maps.retain(|m| !is_campaign(&m.path));
        let sprites = SpriteCache::new(&gpu.device);
        let pipe = SpritePipeline::new(&gpu.device, format, &sprites.atlas);
        Ok(Menu {
            question: None,
            answer: None,
            question_rows: Vec::new(),
            question_since: std::time::Instant::now(),
            account: None,
            main_extra: crate::platform::get().main_button(),
            dat,
            sets: Sets::new(&data.join("Gfx")),
            sprites,
            pipe,
            batch: Batch::default(),
            text: TextRenderer::new()?,
            texts,
            screen: Screen::Main,
            maps,
            scroll: 0,
            selected: None,
            code: String::new(),
            status: String::new(),
            view: (800, 600),
            white: None,
            net: None,
            connecting: None,
            chat_line: String::new(),
            sp: crate::spmenu::SpMenu::new(&data),
            audio,
            pointer: (0.0, 0.0),
            browser: None,
            room_sel: None,
            host_vis: crate::platform::get().host_visibility(),
            friend_input: String::new(),
            friend_sel: None,
            replays: Vec::new(),
            has_replays: crate::options::on("replays") && crate::replay::any(),
            auto_lobby: None,
            auto_wait: false,
            ranked: None,
            campaign_maps,
            settings: None,
            settings_from_options: false,
            map_search: Default::default(),
            first_launch: None,
        })
    }

    /// Start where the launcher asked: joining its room, or the host screen.
    pub fn apply_launch(&mut self, intent: &LaunchIntent) {
        match intent {
            LaunchIntent::Join(t) => {
                log::info!("launcher: joining {t}");
                self.screen = Screen::Join;
                self.join_room(t.clone());
            }
            LaunchIntent::Watch(t) => {
                log::info!("launcher: watching {t}");
                self.screen = Screen::Join;
                self.watch_room(t.clone());
            }
            LaunchIntent::Host if self.host_again() => {}
            LaunchIntent::Host => {
                log::info!("launcher: host screen");
                self.show_maps(true);
            }
        }
    }

    /// Host the platform's last network game again (`Platform::host_again`):
    /// the one left running (its save), else a lobby with its settings
    /// (computer players included) that starts once the players are in.
    /// False when there is none (the map list then).
    pub fn host_again(&mut self) -> bool {
        let Some(o) = crate::platform::get().host_again() else {
            return false;
        };
        if let Some(save) = o.save.clone() {
            log::info!("hosting {} again", save.display());
            self.host_resume(&save);
            self.screen = Screen::Join;
            return true;
        }
        let Some(map) = o.map.clone() else { return false };
        log::info!("hosting {} with the last settings", map.display());
        self.auto_lobby = Some((o, false));
        let _ = self.host_lobby(&map);
        self.screen = Screen::Join;
        true
    }

    /// The lobby hosted again: the last settings once, then start when the
    /// humans of last time are in (or on `start_now`). Returns the started game.
    fn auto_lobby_step(&mut self, start_now: bool) -> Option<MenuAction> {
        let Some(NetLobby::Host { lobby, .. }) = self.net.as_mut() else {
            return None;
        };
        let (o, applied) = self.auto_lobby.as_mut()?;
        if !*applied {
            *applied = true;
            lobby.change(|s| {
                for (player, (team, computer)) in (1..).zip(&o.seats) {
                    if let Some(p) = s.place_mut(player) {
                        p.team = (*team).max(1);
                    }
                    if s.place(player).is_some() && s.at(player).next().is_none() {
                        s.set_computer(player, computer.clone());
                    }
                }
                s.goods = o.resources;
            });
            if let Some(t) = o.tribe {
                lobby.wish(s4_tribe(t));
            }
        }
        let seats = seats(&lobby.setup);
        let humans = seats.iter().filter(|s| !s.computer && !s.names.is_empty()).count();
        let open = seats.iter().any(|s| s.names.is_empty());
        let all_in = humans >= o.humans.max(2) || (!open && humans >= 2);
        if !(start_now || (all_in && !self.auto_wait)) {
            return None;
        }
        let seats: Vec<String> = seats
            .iter()
            .map(|s| format!("{}:{}{}", s.player, s.names.join("+"), if s.team > 0 { format!("/t{}", s.team) } else { String::new() }))
            .collect();
        self.auto_lobby = None;
        log::info!("starting the match ({humans} players; {})", seats.join(", "));
        match self.start_hosted_game() {
            Ok(a) => Some(a),
            Err(e) => {
                self.status = format!("{e:#}");
                None
            }
        }
    }

    /// Start the lobby hosted again now (`auto_wait`).
    pub fn auto_start_now(&mut self) -> Option<MenuAction> {
        self.auto_wait = false;
        self.auto_lobby_step(true)
    }

    /// The link of the game this machine hosts in the lobby.
    pub fn hosted_link(&self) -> Option<&wusel_net::transport::DynLink> {
        match self.net.as_ref()? {
            NetLobby::Host { lobby, .. } => Some(&lobby.transport),
            NetLobby::Guest(_) => None,
        }
    }

    /// In a lobby (hosting or joined).
    pub fn in_lobby(&self) -> bool {
        self.net.is_some()
    }

    /// Hosting or joining failed (the status line says why).
    pub fn connect_failed(&self) -> bool {
        self.connecting.is_none() && self.net.is_none() && !self.status.is_empty()
    }

    /// Join a room (in the background; the rules load there too).
    pub fn join_room(&mut self, target: crate::online::Target) {
        self.connect(move || {
            let data = wusel_formats::install::find()
                .ok_or_else(|| anyhow::anyhow!("game data not found"))?;
            let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, true)?);
            let g = crate::online::provider().join_lobby(&target, rules)?;
            Ok(Connected::Lobby(NetLobby::Guest(Box::new(g))))
        });
        if self.connecting.is_some() {
            self.status = tr!("mp-joining");
        }
    }

    /// Watch a room's game as a spectator (in the background).
    pub fn watch_room(&mut self, target: crate::online::Target) {
        self.connect(move || {
            let (session, ts) = crate::online::provider().spectate(&target)?;
            Ok(Connected::Started(session, ts))
        });
        if self.connecting.is_some() {
            self.status = tr!("mp-watching");
        }
    }

    /// Play on from a replay with players who join online: host it (in the
    /// background); the game starts paused until they are in.
    pub fn host_replay(&mut self, r: crate::replay::Resumed) {
        self.screen = Screen::Join;
        self.connect(move || {
            let (session, ts) = crate::online::provider().host_replay(r)?;
            Ok(Connected::Started(session, ts))
        });
    }

    /// Queue for a ranked 1v1 match (or leave the queue).
    pub fn toggle_ranked(&mut self) {
        if let Some((cancel, _)) = &self.ranked {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            self.status = tr!("mp-ranked-leaving");
            return;
        }
        if self.connecting.is_some() {
            return;
        }
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        let c = cancel.clone();
        self.connect(move || {
            let data = wusel_formats::install::find()
                .ok_or_else(|| anyhow::anyhow!("game data not found"))?;
            let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, true)?);
            let (session, ts) = crate::online::provider().ranked(rules, c, tx)?;
            Ok(Connected::Started(session, ts))
        });
        if self.connecting.is_some() {
            self.ranked = Some((cancel, rx));
            self.status = tr!("mp-ranked-looking");
        }
    }

    /// A ranked search is running.
    pub fn in_ranked_queue(&self) -> bool {
        self.ranked.is_some()
    }

    /// Rooms in the public list (tests).
    pub fn listed_rooms(&self) -> Vec<crate::online::RoomEntry> {
        self.browser.as_ref().map_or(Vec::new(), |b| b.rooms.clone())
    }

    /// Show the join screen (with the room list).
    pub fn open_join(&mut self) {
        self.screen = Screen::Join;
        // online play goes as this account (`Platform::account_row`)
        if !crate::vanilla() {
            self.account = crate::platform::get().account_row(Some([545.0, 250.0, 175.0, 26.0]));
        }
        self.status = if crate::online::provider().caps().address {
            tr!("mp-join-help-lan")
        } else if crate::vanilla() {
            tr!("mp-join-help-vanilla")
        } else {
            tr!("mp-join-help")
        };
    }

    /// Show the friends screen (the room browser's session serves it).
    pub fn open_friends(&mut self) {
        self.screen = Screen::Friends;
        self.friend_sel = None;
        self.status = tr!("friends-help");
    }

    /// Show the replays on this machine.
    pub fn open_replays(&mut self) {
        self.replays = crate::replay::list();
        self.has_replays = !self.replays.is_empty();
        self.screen = Screen::Replays;
        self.scroll = 0;
        self.selected = (!self.replays.is_empty()).then_some(0);
        self.status = if self.replays.is_empty() { tr!("replays-none") } else { tr!("replays-help") };
    }

    /// Show the engine settings (`from_options`: Back returns to the
    /// original's options screen).
    pub fn open_settings(&mut self, from_options: bool) {
        self.settings = Some(crate::settings_ui::SettingsScreen::new());
        self.settings_from_options = from_options;
        self.sp.screen = None;
        self.screen = Screen::Settings;
        self.status.clear();
    }

    /// The settings screen (offscreen pictures).
    pub fn settings_screen(&mut self) -> Option<&mut crate::settings_ui::SettingsScreen> {
        self.settings.as_mut()
    }

    /// Show the first-launch screen (before the main menu).
    pub fn open_first_launch(&mut self) {
        self.first_launch = Some(crate::settings_ui::FirstLaunch::new());
        self.screen = Screen::FirstLaunch;
    }

    /// Leave the settings screen.
    fn close_settings(&mut self) {
        self.settings = None;
        if std::mem::take(&mut self.settings_from_options) {
            self.open_single(crate::spmenu::Sp::Options);
        } else {
            self.screen = Screen::Main;
        }
    }

    /// Apply what a settings change needs (language, volumes, window).
    fn settings_effect(&mut self, e: crate::settings_ui::Effect) -> Option<MenuAction> {
        use crate::settings_ui::Effect;
        match e {
            Effect::Back => {
                if self.screen == Screen::FirstLaunch {
                    self.first_launch = None;
                    self.screen = Screen::Main;
                } else {
                    self.close_settings();
                }
                None
            }
            Effect::Language => {
                if let Some(d) = wusel_formats::install::find() {
                    self.texts = crate::settings::load_texts(&d).0;
                    self.sp.reload_texts();
                }
                crate::tr::sync_language();
                None
            }
            Effect::Audio => {
                let a = self.audio.settings;
                self.audio.set_settings(crate::settings::get().audio(a));
                None
            }
            Effect::Display => {
                self.has_replays = crate::options::on("replays") && crate::replay::any();
                Some(MenuAction::Display(None))
            }
            Effect::Fullscreen(on) => Some(MenuAction::Display(Some(on))),
            Effect::None => None,
        }
    }

    /// Arrow and paging keys (the settings screens use them).
    pub fn key(&mut self, k: crate::settings_ui::Key) -> Option<MenuAction> {
        if self.question.is_some() {
            return None;
        }
        let e = match self.screen {
            Screen::Settings => self.settings.as_mut()?.key(k),
            Screen::FirstLaunch => self.first_launch.as_mut()?.key(k),
            Screen::Single => {
                self.sp.map_key(k);
                return None;
            }
            Screen::Maps { .. } if crate::options::on("map_search") => {
                if let Some(i) = crate::mapsearch::step(k, self.selected, self.maps.len(), self.rows()) {
                    self.pick_map(i);
                }
                return None;
            }
            _ => return None,
        };
        self.settings_effect(e)
    }

    /// A right click (window pixels): steps a setting back.
    pub fn right_click(&mut self, x: f32, y: f32) -> Option<MenuAction> {
        if self.screen != Screen::Settings || self.question.is_some() {
            return None;
        }
        let (dx, dy) = self.to_design(x, y);
        let e = self.settings.as_mut()?.click(dx, dy, true);
        self.settings_effect(e)
    }

    /// The row of the first friend in a game we can join (tests).
    pub fn friend_with_room(&self) -> Option<usize> {
        self.friend_rows()
            .iter()
            .position(|r| matches!(r, FriendRow::Friend(f) if f.room.as_ref().is_some_and(|r| r.playable())))
    }

    /// The friends screen's rows: requests to us, friends, our requests.
    fn friend_rows(&self) -> Vec<FriendRow> {
        let Some(v) = self.browser.as_ref().and_then(|b| b.friends.as_ref()) else {
            return Vec::new();
        };
        v.incoming
            .iter()
            .map(|(i, n)| FriendRow::Incoming(*i, n.clone()))
            .chain(v.friends.iter().cloned().map(FriendRow::Friend))
            .chain(v.outgoing.iter().map(|(i, n)| FriendRow::Outgoing(*i, n.clone())))
            .collect()
    }

    /// Open the sound device and play the menu music (windowed runs only).
    pub fn mute(&mut self, on: bool) {
        self.audio.mute(on);
    }

    pub fn audio_mut(&mut self) -> &mut crate::audio::Audio {
        &mut self.audio
    }

    pub fn start_audio(&mut self) {
        self.audio.start();
        self.audio.menu_music();
    }

    /// Show the end-of-game screen.
    pub fn show_result(&mut self, r: crate::spmenu::GameResult) {
        self.sp.show_result(r);
        self.screen = Screen::Single;
    }

    /// Open a single-player screen directly (screenshots, tests).
    pub fn open_single(&mut self, s: crate::spmenu::Sp) {
        self.sp.open(s);
        self.screen = Screen::Single;
    }

    /// Start or host the map picked in the map list.
    fn map_go(&self, host: bool) -> Option<MenuAction> {
        let p = self.maps.get(self.selected?)?.path.clone();
        Some(if host {
            MenuAction::Host(p)
        } else {
            MenuAction::Launch(crate::spmenu::Launch {
                map: p,
                difficulty: 0,
                slots: None,
                tribes: Vec::new(),
                start_resources: None,
                mode: None,
                views: Vec::new(),
            })
        })
    }

    /// Pick map `i` of the map list and scroll it into view.
    fn pick_map(&mut self, i: usize) {
        self.selected = Some(i);
        self.scroll = crate::mapsearch::scroll_to(i, self.scroll, self.rows());
    }

    /// A text field has the keyboard (join code, lobby chat).
    fn join_typing(&self) -> bool {
        self.screen == Screen::Join && self.account.as_ref().is_some_and(|a| a.typing())
    }

    pub fn wants_text(&self) -> bool {
        matches!(self.screen, Screen::Join | Screen::Lobby | Screen::Friends)
            || (self.screen == Screen::Settings && self.settings.as_ref().is_some_and(|s| s.wants_text()))
            || (self.screen == Screen::Single && (self.sp.account_typing() || self.sp.field_typing()))
    }

    /// Escape: back to the main menu; false if already there.
    pub fn escape(&mut self) -> bool {
        if self.screen == Screen::Single && self.sp.field_typing() {
            self.sp.field_done();
            return true;
        }
        if self.screen == Screen::Single && self.sp.account_typing() {
            self.sp.account_input(crate::input::TextInput::Cancel);
            return true;
        }
        if self.join_typing() {
            if let Some(a) = self.account.as_mut() {
                a.input(crate::input::TextInput::Cancel);
            }
            return true;
        }
        match self.screen {
            Screen::Main => false,
            Screen::Lobby => true,
            Screen::FirstLaunch => {
                if let Some(e) = self.first_launch.as_mut().map(|f| f.escape()) {
                    self.settings_effect(e);
                }
                true
            }
            Screen::Settings => {
                if !self.settings.as_mut().is_some_and(|s| s.escape()) {
                    self.close_settings();
                }
                true
            }
            Screen::Friends => {
                self.open_join();
                true
            }
            _ => {
                if let Some((c, _)) = &self.ranked {
                    c.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                self.sp.screen = None;
                self.screen = Screen::Main;
                true
            }
        }
    }

    /// A click at design coordinates (offscreen tests).
    pub fn design_click(&mut self, x: f32, y: f32) -> Option<MenuAction> {
        let (k, ox) = self.xf();
        self.mouse_move(ox + x * k, y * k);
        self.click(ox + x * k, y * k)
    }

    pub fn mouse_move(&mut self, x: f32, y: f32) {
        self.pointer = (x, y);
        let (dx, dy) = self.to_design(x, y);
        self.sp.pointer(dx, dy);
        if let Some(s) = self.settings.as_mut() {
            s.mouse_move(dx, dy);
        }
        if let Some(f) = self.first_launch.as_mut() {
            f.mouse_move(dx, dy);
        }
    }

    /// Main-menu button under the pointer.
    fn extra_hover(&self) -> bool {
        let (dx, dy) = self.to_design(self.pointer.0, self.pointer.1);
        self.screen == Screen::Main && crate::painter::inside(EXTRA_BUTTON, dx, dy)
    }

    fn main_hover(&self) -> Option<u16> {
        if self.screen != Screen::Main {
            return None;
        }
        let (dx, dy) = self.to_design(self.pointer.0, self.pointer.1);
        let c = self.dat.containers.first()?.as_ref()?;
        c.controls
            .iter()
            .filter(|k| MAIN_BUTTONS.iter().any(|b| b.0 == k.id) && !DISABLED.contains(&k.id))
            .find(|k| {
                crate::painter::inside(
                    [k.x as f32, k.y as f32, k.width as f32, k.height as f32],
                    dx,
                    dy,
                )
            })
            .map(|k| k.id)
    }

    fn caption(&self, name: &str, fallback: &str) -> String {
        if !name.is_empty() {
            if let Some(t) = self.texts.as_ref().and_then(|t| t.by_name(name)) {
                if !t.is_empty() && !t.starts_with('<') && t != "???" {
                    return t.to_string();
                }
            }
        }
        fallback.to_string()
    }

    /// Design → window transform (scale, x offset).
    fn xf(&self) -> (f32, f32) {
        let (w, h) = (self.view.0 as f32, self.view.1 as f32);
        let k = h / 600.0;
        (k, (w - 800.0 * k) / 2.0)
    }

    fn to_design(&self, x: f32, y: f32) -> (f32, f32) {
        let (k, ox) = self.xf();
        ((x - ox) / k, y / k)
    }

    // list area of the map browser (design coordinates)
    const LIST: [f32; 4] = [60.0, 70.0, 460.0, 440.0];
    const ROW: f32 = 22.0;
    // the public room list on the join screen
    const ROOMS: [f32; 4] = [60.0, 70.0, 460.0, 264.0];

    fn rows(&self) -> usize {
        (Self::LIST[3] / Self::ROW) as usize
    }

    pub fn render_size(&mut self, size: (u32, u32)) {
        self.view = size;
    }

    pub fn scroll(&mut self, lines: i32) {
        if self.screen == Screen::Settings {
            if let Some(s) = self.settings.as_mut() {
                s.scroll(lines);
            }
            return;
        }
        if self.screen == Screen::Single {
            self.sp.scroll_wheel(lines);
            return;
        }
        if self.screen == Screen::Replays {
            let max = self.replays.len().saturating_sub(self.rows());
            self.scroll = (self.scroll as i32 - lines).clamp(0, max as i32) as usize;
        }
        if let Screen::Maps { .. } = self.screen {
            let max = self.maps.len().saturating_sub(self.rows());
            self.scroll = (self.scroll as i32 - lines).clamp(0, max as i32) as usize;
        }
    }

    /// A typed character (Enter is `'\n'`); the settings screens may ask
    /// for something to be applied.
    pub fn type_char(&mut self, c: char) -> Option<MenuAction> {
        let e = match self.screen {
            Screen::Settings => self.settings.as_mut().map(|s| s.type_char(c)),
            Screen::FirstLaunch => self.first_launch.as_mut().map(|f| f.type_char(c)),
            _ => None,
        };
        if let Some(e) = e {
            return self.settings_effect(e);
        }
        if let Screen::Maps { host } = self.screen
            && crate::options::on("map_search")
        {
            if c == '\n' || c == '\r' {
                return self.map_go(host);
            }
            // the name without its folder ("Multi: Marathon")
            let names: Vec<String> =
                self.maps.iter().map(|m| m.label.split_once(": ").map_or(&*m.label, |x| x.1).to_string()).collect();
            if let Some(i) = self.map_search.type_char(c, &names, self.selected) {
                self.pick_map(i);
            }
            return None;
        }
        self.type_text(c);
        None
    }

    fn type_text(&mut self, c: char) {
        use crate::input::TextInput as EntryInput;
        if self.screen == Screen::Single && self.sp.field_typing() {
            self.sp.field_char(c);
            return;
        }
        if self.screen == Screen::Single && !self.sp.account_typing() && self.sp.map_char(c) {
            return;
        }
        if self.screen == Screen::Single && self.sp.account_typing() {
            let i = if c == '\n' || c == '\r' { EntryInput::Done } else { EntryInput::Char(c) };
            if !c.is_control() || matches!(i, EntryInput::Done) {
                self.sp.account_input(i);
            }
            return;
        }
        if self.join_typing() {
            let i = if c == '\n' || c == '\r' { EntryInput::Done } else { EntryInput::Char(c) };
            if let Some(a) = self.account.as_mut() {
                if !c.is_control() || matches!(i, EntryInput::Done) {
                    a.input(i);
                }
            }
            return;
        }
        if self.screen == Screen::Friends {
            if c == '\r' || c == '\n' {
                let who = self.friend_input.trim().to_string();
                if !who.is_empty() {
                    self.friend_input.clear();
                    self.status = tr!("friends-working");
                    if let Some(b) = &self.browser {
                        b.friend_op(crate::online::friends::Op::Add(who));
                    }
                }
            } else if !c.is_control() && !c.is_whitespace() && self.friend_input.chars().count() < 40 {
                self.friend_input.push(c);
            }
            return;
        }
        if self.screen == Screen::Join && crate::online::provider().caps().address {
            // a host's address: name or IP, an optional port
            if (c.is_ascii_alphanumeric() || ".:-[]_".contains(c)) && self.code.len() < 64 {
                self.code.push(c);
            }
        } else if self.screen == Screen::Join && c.is_ascii_alphanumeric() && self.code.len() < 6 {
            self.code.push(c.to_ascii_uppercase());
        } else if self.screen == Screen::Lobby {
            if c == '\r' || c == '\n' {
                let line = std::mem::take(&mut self.chat_line);
                if !line.is_empty() {
                    match &mut self.net {
                        Some(NetLobby::Host { lobby, .. }) => lobby.say(&line),
                        Some(NetLobby::Guest(g)) => g.say(&line),
                        None => {}
                    }
                }
            } else if !c.is_control() && self.chat_line.len() < 120 {
                self.chat_line.push(c);
            }
        }
    }

    pub fn backspace(&mut self) {
        if self.screen == Screen::Settings {
            if let Some(s) = self.settings.as_mut() {
                s.backspace();
            }
            return;
        }
        if self.screen == Screen::Single && self.sp.field_typing() {
            self.sp.field_backspace();
            return;
        }
        if self.screen == Screen::Single && self.sp.account_typing() {
            self.sp.account_input(crate::input::TextInput::Backspace);
            return;
        }
        if self.join_typing() {
            if let Some(a) = self.account.as_mut() {
                a.input(crate::input::TextInput::Backspace);
            }
            return;
        }
        if self.screen == Screen::Friends {
            self.friend_input.pop();
        } else if self.screen == Screen::Join {
            self.code.pop();
        } else if self.screen == Screen::Lobby {
            self.chat_line.pop();
        }
    }

    /// Map list for single player or hosting; hosting also lists saved
    /// network games (`saves/network/*.s4mp`) at the top.
    fn show_maps(&mut self, host: bool) {
        self.maps.retain(|m| {
            m.path.extension().is_none_or(|e| e != "s4mp")
                && wusel_game::randmap::key_of_name(&m.path.to_string_lossy()).is_none()
                && !is_campaign(&m.path)
        });
        // campaign missions for several players together (co-op campaign)
        if !host || crate::options::on("coop_campaign") {
            self.maps.extend(self.campaign_maps.iter().cloned());
        }
        // random maps (randmap.rs), a new one every time: 2, 4 and 8 players
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| (d.as_nanos() % 1_000_000) as u32);
        for (i, (players, size)) in [(2u32, 384u32), (4, 512), (8, 768)].into_iter().enumerate() {
            let p = wusel_game::randmap::Params { seed: (seed + i as u32 * 7919) % 1_000_000, size, players, ..Default::default() };
            let name = wusel_game::randmap::name_of(&p);
            self.maps.insert(
                i,
                MapEntry {
                    label: tr!("maps-random", players = players, size = size, key = p.key().as_str()),
                    path: PathBuf::from(name),
                },
            );
        }
        if host {
            let mut saves: Vec<(std::time::SystemTime, PathBuf)> =
                std::fs::read_dir(crate::savegame::network_dir())
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|e| e == "s4mp"))
                    .map(|p| {
                        (
                            std::fs::metadata(&p)
                                .and_then(|m| m.modified())
                                .unwrap_or(std::time::UNIX_EPOCH),
                            p,
                        )
                    })
                    .collect();
            saves.sort_by(|a, b| b.0.cmp(&a.0));
            for (i, (_, p)) in saves.into_iter().enumerate() {
                let name = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.maps.insert(
                    i,
                    MapEntry {
                        label: tr!("maps-resume", name = name.as_str()),
                        path: p,
                    },
                );
            }
        }
        self.selected = None;
        self.scroll = 0;
        self.screen = Screen::Maps { host };
    }

    /// Run `f` (connect to the service, open or join a room) on a background
    /// thread; `update` picks up the lobby when it is ready.
    fn connect(&mut self, f: impl FnOnce() -> anyhow::Result<Connected> + Send + 'static) {
        if self.connecting.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("net-connect".into())
            .spawn(move || {
                let _ = tx.send(f());
            });
        match spawned {
            Ok(_) => {
                self.connecting = Some(rx);
                self.status = tr!("mp-connecting");
            }
            Err(e) => self.status = tr!("mp-could-not-start", error = e.to_string().as_str()),
        }
    }

    /// Open a hosting lobby for `map` (in the background).
    pub fn host_lobby(&mut self, map: &Path) -> anyhow::Result<()> {
        let map = map.to_path_buf();
        let vis = self.host_vis;
        self.connect(move || {
            let (lobby, mapfile, ts) = crate::online::provider().host_lobby(&map, vis)?;
            Ok(Connected::Lobby(NetLobby::Host {
                lobby: Box::new(lobby),
                map: mapfile,
                texture_set: ts,
                code: None,
                path: map,
            }))
        });
        Ok(())
    }

    /// Join a lobby by room code (in the background).
    pub fn join_lobby(
        &mut self,
        target: &crate::online::Target,
        rules: std::sync::Arc<wusel_game::rules::Rules>,
    ) -> anyhow::Result<()> {
        let target = target.clone();
        self.connect(move || {
            let g = crate::online::provider().join_lobby(&target, rules)?;
            Ok(Connected::Lobby(NetLobby::Guest(Box::new(g))))
        });
        Ok(())
    }

    /// Host a saved network game again (in the background); `update`
    /// returns `Started` once the room is open.
    pub fn host_resume(&mut self, save: &Path) {
        let save = save.to_path_buf();
        self.connect(move || {
            let data = wusel_formats::install::find()
                .ok_or_else(|| anyhow::anyhow!("game data not found"))?;
            let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, true)?);
            let (session, ts) = crate::online::provider().host_resume(&save, rules)?;
            Ok(Connected::Started(session, ts))
        });
    }

    /// The background connection finished: show the lobby or the error, or
    /// return the game that started.
    fn poll_connecting(&mut self) -> Option<MenuAction> {
        let rx = self.connecting.as_ref()?;
        let r = match rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err(anyhow::anyhow!("connecting failed"))
            }
        };
        self.connecting = None;
        self.ranked = None;
        match r {
            Ok(Connected::Lobby(net)) => {
                self.browser = None;
                self.status = match net {
                    NetLobby::Host { .. } if crate::online::provider().caps().address => tr!("mp-wait-address"),
                    NetLobby::Host { .. } => match self.host_vis {
                        crate::online::HostVis::Public => tr!("mp-wait-public"),
                        crate::online::HostVis::Friends => tr!("mp-wait-friends"),
                        crate::online::HostVis::Private => tr!("mp-wait-code"),
                    },
                    NetLobby::Guest(_) => tr!("mp-joined"),
                };
                self.net = Some(net);
                self.screen = Screen::Lobby;
                None
            }
            Ok(Connected::Started(session, ts)) => {
                self.status.clear();
                Some(MenuAction::Started(session, ts))
            }
            Err(e) => {
                log::warn!("{e:#}");
                self.status = format!("{e:#}");
                None
            }
        }
    }

    /// Network housekeeping every frame; returns `Started` when a game begins.
    pub fn update(&mut self) -> Option<MenuAction> {
        if let Some((_, rx)) = &self.ranked {
            while let Ok(st) = rx.try_recv() {
                self.status = match st {
                    crate::online::RankedStatus::Waiting(n) => tr!("mp-ranked-waiting", count = n),
                    crate::online::RankedStatus::Found => tr!("mp-ranked-found"),
                };
            }
        }
        if let Some(a) = self.poll_connecting() {
            return Some(a);
        }
        // the room list and the friends run while their screens are open
        if matches!(self.screen, Screen::Join | Screen::Friends) && self.net.is_none() {
            let b = self.browser.get_or_insert_with(|| crate::online::provider().browser());
            b.update();
            if self.room_sel.is_some_and(|i| i >= b.rooms.len()) {
                self.room_sel = None;
            }
            if let Some(n) = b.note.take() {
                self.status = n;
            }
            if self.friend_sel.is_some_and(|i| i >= self.friend_rows().len()) {
                self.friend_sel = None;
            }
        } else {
            self.browser = None;
        }
        match self.net.as_mut()? {
            NetLobby::Host { lobby, code, .. } => {
                lobby.poll(|t, p| t.peer_name(p));
                for e in lobby.transport.take_events() {
                    if let wusel_net::transport::LinkEvent::Code(c) = e {
                        log::info!("lobby: code {}", c.as_deref().unwrap_or("-"));
                        *code = c;
                    }
                }
                self.auto_lobby_step(false)
            }
            NetLobby::Guest(g) => {
                g.poll();
                // a co-op campaign plays with the single-player rules
                let campaign = g.lobby.as_ref().is_some_and(|l| l.campaign);
                if campaign != g.single_player_rules
                    && let Some(data) = wusel_formats::install::find()
                {
                    match wusel_game::rules::Rules::load(&data, !campaign) {
                        Ok(r) => g.set_rules(std::sync::Arc::new(r)),
                        Err(e) => log::warn!("rules: {e:#}"),
                    }
                }
                if let Some(r) = &g.kicked {
                    self.status = tr!("mp-kicked", reason = r.as_str());
                    self.net = None;
                    self.screen = Screen::Main;
                    return None;
                }
                if g.game.is_some() {
                    let ts = g.texture_set as u32;
                    let Some(NetLobby::Guest(g)) = self.net.take() else {
                        return None;
                    };
                    return Some(MenuAction::Started(crate::session::Session::Guest(g), ts));
                }
                None
            }
        }
    }

    /// Room code once the host's room is open.
    pub fn lobby_code(&self) -> Option<String> {
        match self.net.as_ref()? {
            NetLobby::Host { code, .. } => code.clone(),
            NetLobby::Guest(_) => None,
        }
    }

    /// Named players in the lobby.
    pub fn lobby_players(&self) -> usize {
        self.lobby_view().map_or(0, |v| v.0.players().len())
    }

    /// Pick my own tribe (as the tribe buttons do).
    pub fn lobby_tribe(&mut self, t: u8) {
        match &mut self.net {
            Some(NetLobby::Host { lobby, .. }) => lobby.wish(s4_tribe(t)),
            Some(NetLobby::Guest(g)) => g.wish(s4_tribe(t)),
            None => {}
        }
    }

    pub fn start_hosted_game(&mut self) -> anyhow::Result<MenuAction> {
        if let Some(NetLobby::Host { lobby, .. }) = &self.net {
            let missing: Vec<String> = lobby
                .setup
                .problems()
                .into_iter()
                .filter_map(|p| match p {
                    Problem::Files { machine, game } => {
                        let m = lobby.setup.machines.iter().find(|m| m.number == machine)?;
                        Some(tr!("lobby-missing-files", name = m.name.as_str(), game = game.title()))
                    }
                    _ => None,
                })
                .collect();
            anyhow::ensure!(missing.is_empty(), "{}", missing.join(", "));
        }
        let Some(NetLobby::Host { lobby, map, texture_set, code, path }) = self.net.take() else {
            anyhow::bail!("not hosting")
        };
        let data =
            wusel_formats::install::find().ok_or_else(|| anyhow::anyhow!("game data not found"))?;
        let s = &lobby.setup;
        let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, !s.campaign)?);
        let teams: Vec<(u8, Option<Computer>)> = s.places.iter().map(|p| (p.team, p.computer.clone())).collect();
        let humans = s.players().iter().filter(|&&p| s.at(p).next().is_some()).count();
        let tribe = s.places.first().and_then(|p| p.tribe).map_or(0, |t| t.number);
        crate::platform::get().network_game(&path, &teams, s.goods, tribe, humans);
        let mut game = s.begin(&MapData::S4(Box::new(map)), Some(&path), &rules.into(), 0).map_err(anyhow::Error::msg)?;
        if let Some(g) = game.s4_mut() {
            g.tweaks = crate::options::tweaks();
        }
        let name = lobby.name();
        let identity = lobby.transport.identity();
        let mut host = lobby.start(game, texture_set);
        host.set_options(crate::options::session_rules());
        host.name = name;
        host.identity = identity;
        host.set_room_code(code);
        Ok(MenuAction::Started(
            crate::session::Session::Host(Box::new(host)),
            texture_set as u32,
        ))
    }

    /// Lobby: my player number and whether I host.
    /// Free-text chat runs only in private rooms.
    fn lobby_chat_allowed(&self) -> bool {
        use wusel_net::transport::Transport;
        match &self.net {
            Some(NetLobby::Host { lobby, .. }) => lobby.transport.chat_allowed(),
            Some(NetLobby::Guest(g)) => g.transport.chat_allowed(),
            None => false,
        }
    }

    fn lobby_view(
        &self,
    ) -> Option<(
        Setup,
        Vec<(String, String)>,
        u8,
        bool,
        Option<String>,
    )> {
        match self.net.as_ref()? {
            NetLobby::Host { lobby, code, .. } => Some((
                lobby.setup.clone(),
                lobby.chat.clone(),
                1,
                true,
                code.clone(),
            )),
            NetLobby::Guest(g) => Some((
                g.lobby.clone().unwrap_or_default(),
                g.chat.clone(),
                g.player,
                false,
                None,
            )),
        }
    }

    /// Text buttons of the secondary screens: (what, label, rect in design px).
    fn side_buttons(&self) -> Vec<(Btn, String, [f32; 4])> {
        const B1: [f32; 4] = [550.0, 300.0, 161.0, 30.0];
        const B2: [f32; 4] = [550.0, 340.0, 161.0, 30.0];
        const B4: [f32; 4] = [550.0, 440.0, 161.0, 30.0];
        const BACK: [f32; 4] = [550.0, 480.0, 161.0, 30.0];
        match self.screen {
            Screen::Settings | Screen::FirstLaunch => Vec::new(),
            Screen::Main | Screen::Single => {
                let mut v = Vec::new();
                if let Some((label, _)) = &self.main_extra {
                    v.push((Btn::Extra, label.clone(), EXTRA_BUTTON));
                }
                if self.has_replays {
                    v.push((Btn::Replays, tr!("menu-replays"), REPLAYS_BUTTON));
                }
                if self.screen == Screen::Single {
                    v.clear();
                }
                v
            }
            Screen::Maps { host } => vec![
                (Btn::MapGo, if host { tr!("menu-host-game") } else { tr!("menu-start") }, B4),
                (Btn::Back, tr!("menu-back"), BACK),
            ],
            // vanilla mode: the original's buttons only (no friends,
            // visibility switch or ladder)
            Screen::Join if crate::vanilla() => vec![
                (Btn::HostGame, tr!("menu-host-game"), [550.0, 380.0, 161.0, 30.0]),
                (Btn::Join, tr!("mp-join"), B4),
                (Btn::Back, tr!("menu-back"), BACK),
            ],
            Screen::Join => {
                // what the multiplayer service offers
                let caps = crate::online::provider().caps();
                let mut v = Vec::new();
                if caps.friends {
                    v.push((Btn::Friends, tr!("menu-friends"), [550.0, 200.0, 161.0, 30.0]));
                }
                if caps.visibility {
                    let label = match self.host_vis {
                        crate::online::HostVis::Public => tr!("mp-host-public"),
                        crate::online::HostVis::Friends => tr!("mp-host-friends"),
                        crate::online::HostVis::Private => tr!("mp-host-private"),
                    };
                    v.push((Btn::HostVis, label, B1));
                }
                if caps.ranked {
                    v.push((Btn::Ranked, if self.ranked.is_some() { tr!("mp-leave-queue") } else { tr!("mp-ranked") }, B2));
                }
                v.push((Btn::HostGame, tr!("menu-host-game"), [550.0, 380.0, 161.0, 30.0]));
                v.push((Btn::Join, tr!("mp-join"), B4));
                v.push((Btn::Back, tr!("menu-back"), BACK));
                if caps.spectate
                    && self.room_sel.and_then(|i| self.listed_rooms().get(i).cloned()).is_some_and(|r| r.watchable && r.playable())
                {
                    v.push((Btn::WatchRoom, tr!("mp-watch"), [360.0, 345.0, 161.0, 30.0]));
                }
                v
            }
            Screen::Lobby => {
                let mut v = vec![(Btn::Leave, tr!("mp-leave"), BACK)];
                if matches!(self.net, Some(NetLobby::Host { .. })) {
                    v.push((Btn::StartGame, tr!("mp-start-game"), B4));
                }
                v
            }
            Screen::Friends => {
                let mut v = Vec::new();
                match self.friend_sel.and_then(|i| self.friend_rows().get(i).cloned()) {
                    Some(FriendRow::Incoming(..)) => {
                        v.push((Btn::FriendAccept, tr!("friends-accept"), B1));
                        v.push((Btn::FriendDecline, tr!("friends-decline"), B2));
                    }
                    Some(FriendRow::Friend(f)) => {
                        if f.room.is_some() {
                            v.push((Btn::FriendJoin, tr!("friends-join"), B1));
                        }
                        v.push((Btn::FriendRemove, tr!("friends-remove"), B2));
                    }
                    Some(FriendRow::Outgoing(..)) => v.push((Btn::FriendDecline, tr!("friends-withdraw"), B2)),
                    None => {}
                }
                v.push((Btn::FriendAdd, tr!("friends-add"), B4));
                v.push((Btn::Back, tr!("menu-back"), BACK));
                v
            }
            Screen::Replays => vec![(Btn::Watch, tr!("replays-watch"), B4), (Btn::Back, tr!("menu-back"), BACK)],
        }
    }

    /// The button under a design point.
    fn button_at(&self, dx: f32, dy: f32) -> Option<Btn> {
        self.side_buttons()
            .into_iter()
            .find(|(_, _, r)| crate::painter::inside(*r, dx, dy))
            .map(|b| b.0)
    }

    pub fn click(&mut self, x: f32, y: f32) -> Option<MenuAction> {
        if self.question_click(x, y) {
            return None;
        }
        let (dx, dy) = self.to_design(x, y);
        if self.screen == Screen::Join {
            if let Some(a) = self.account.as_mut() {
                if a.click(dx, dy).is_some() {
                    self.audio.gui_click();
                    return None;
                }
            }
        }
        let inside = |r: [f32; 4]| dx >= r[0] && dy >= r[1] && dx < r[0] + r[2] && dy < r[1] + r[3];
        match self.screen {
            Screen::Settings => {
                self.audio.gui_click();
                let e = self.settings.as_mut()?.click(dx, dy, false);
                self.settings_effect(e)
            }
            Screen::FirstLaunch => {
                let e = self.first_launch.as_mut()?.click(dx, dy);
                self.settings_effect(e)
            }
            Screen::Single => {
                self.audio.gui_click();
                let action = self.sp.click(dx, dy);
                // volumes changed on the options screen apply at once
                let a = self.audio.settings;
                self.audio.set_settings(crate::settings::get().audio(a));
                match action? {
                    crate::spmenu::SpAction::Main => {
                        self.screen = Screen::Main;
                        // the language may have changed on the options screen
                        if let Some(d) = wusel_formats::install::find() {
                            self.texts = crate::settings::load_texts(&d).0;
                        }
                        crate::tr::sync_language();
                        None
                    }
                    crate::spmenu::SpAction::Launch(l) => Some(MenuAction::Launch(l)),
                    crate::spmenu::SpAction::Load(p) => Some(MenuAction::Load(p)),
                    crate::spmenu::SpAction::Download(n) => Some(MenuAction::Download(n)),
                    crate::spmenu::SpAction::Video(v) => Some(MenuAction::Video(v)),
                    crate::spmenu::SpAction::EngineSettings => {
                        self.open_settings(true);
                        None
                    }
                }
            }
            Screen::Main => {
                if self.has_replays && inside(REPLAYS_BUTTON) {
                    self.audio.gui_click();
                    self.open_replays();
                    return None;
                }
                if self.main_extra.is_some() && inside(EXTRA_BUTTON) {
                    self.audio.gui_click();
                    let a = crate::platform::get().main_button_clicked();
                    if a.is_none() {
                        self.main_extra = None;
                    }
                    return a;
                }
                let c = self.dat.containers.first()?.as_ref()?;
                let hit = c
                    .controls
                    .iter()
                    .filter(|k| !DISABLED.contains(&k.id))
                    .find(|k| inside([k.x as f32, k.y as f32, k.width as f32, k.height as f32]))?;
                use crate::spmenu::{Dat, Sp};
                let single = match hit.id {
                    2535 => Some(Sp::Tutorials),
                    2548 => Some(Sp::Pack(Dat::AddOn, 0)),
                    2531 => Some(Sp::Pack(Dat::MissionCd, 0)),
                    2532 => Some(Sp::Pack(Dat::NewWorld, 0)),
                    2534 => Some(Sp::Pack(Dat::Great, 0)),
                    2536 => Some(Sp::LocalType),
                    2533 => Some(Sp::Options),
                    2549 => Some(Sp::Load),
                    _ => None,
                };
                if let Some(s) = single {
                    self.audio.gui_click();
                    self.open_single(s);
                    return None;
                }
                match hit.id {
                    2537 => {
                        self.audio.gui_click();
                        self.open_join();
                    }
                    2551 => return Some(MenuAction::Exit),
                    _ => {}
                }
                None
            }
            Screen::Maps { host } => {
                if inside(Self::LIST) {
                    let i = self.scroll + ((dy - Self::LIST[1]) / Self::ROW) as usize;
                    if i < self.maps.len() {
                        self.selected = Some(i);
                    }
                    return None;
                }
                match self.button_at(dx, dy)? {
                    Btn::Back => self.screen = Screen::Main,
                    _ => return self.map_go(host),
                }
                None
            }
            Screen::Replays => {
                if inside(Self::LIST) {
                    let i = self.scroll + ((dy - Self::LIST[1]) / Self::ROW) as usize;
                    if i < self.replays.len() {
                        if self.selected == Some(i) {
                            // a second click watches it
                            return Some(MenuAction::Watch(self.replays[i].path.clone()));
                        }
                        self.selected = Some(i);
                    }
                    return None;
                }
                match self.button_at(dx, dy)? {
                    Btn::Back => {
                        self.status.clear();
                        self.screen = Screen::Main;
                    }
                    _ => return Some(MenuAction::Watch(self.replays.get(self.selected?)?.path.clone())),
                }
                None
            }
            Screen::Lobby => {
                // host: teams and start resources
                if let Some(NetLobby::Host { lobby, .. }) = &mut self.net {
                    let n = lobby.setup.places.len().max(1) as u8;
                    for player in 1..=lobby.setup.places.len() as u8 {
                        let y = 85.0 + (player - 1) as f32 * 24.0;
                        if inside([440.0, y, 80.0, 22.0]) {
                            lobby.change(|s| s.places[player as usize - 1].team = s.places[player as usize - 1].team % n + 1);
                        } else if inside([60.0, y, 370.0, 22.0]) {
                            lobby.change(|s| cycle_computer(s, player));
                        }
                    }
                    if inside([60.0, 295.0, 220.0, 22.0]) {
                        lobby.change(|s| match s.campaign {
                            true => s.difficulty = 1 - s.difficulty.min(1),
                            false => s.goods = s.goods % 3 + 1,
                        });
                    } else if inside([290.0, 295.0, 230.0, 22.0])
                        && (lobby.setup.shared || crate::options::on("shared_tribes"))
                    {
                        lobby.change(|s| s.set_shared(!s.shared));
                    }
                }
                // a guest picks a seat (shared tribes: also one somebody plays)
                if let Some(NetLobby::Guest(g)) = &mut self.net {
                    for player in 1..=g.lobby.as_ref().map_or(0, |s| s.places.len()) as u8 {
                        if player != g.player && inside([60.0, 85.0 + (player - 1) as f32 * 24.0, 370.0, 22.0]) {
                            g.wish(Wish::Sit { local: 0, place: Some(player) });
                        }
                    }
                }
                // tribe choice for my own slot
                for t in 0..5 {
                    if t != 3 && inside([60.0 + t as f32 * 92.0, 330.0, 88.0, 26.0]) {
                        match &mut self.net {
                            Some(NetLobby::Host { lobby, .. }) => lobby.wish(s4_tribe(t)),
                            Some(NetLobby::Guest(g)) => g.wish(s4_tribe(t)),
                            None => {}
                        }
                    }
                }
                match self.button_at(dx, dy)? {
                    Btn::Leave => {
                        self.net = None;
                        self.screen = Screen::Main;
                        self.status.clear();
                    }
                    _ => match self.start_hosted_game() {
                        Ok(a) => return Some(a),
                        Err(e) => self.status = format!("{e:#}"),
                    },
                }
                None
            }
            Screen::Friends => {
                if inside(Self::ROOMS) {
                    let i = ((dy - Self::ROOMS[1]) / Self::ROW) as usize;
                    if i < self.friend_rows().len() {
                        self.friend_sel = Some(i);
                    }
                    return None;
                }
                let b = self.button_at(dx, dy)?;
                self.audio.gui_click();
                let row = self.friend_sel.and_then(|i| self.friend_rows().get(i).cloned());
                let op = match (b, row) {
                    (Btn::Back, _) => {
                        self.open_join();
                        return None;
                    }
                    (Btn::FriendAdd, _) => {
                        let who = self.friend_input.trim().to_string();
                        if who.is_empty() {
                            self.status = tr!("friends-type-name");
                            return None;
                        }
                        self.friend_input.clear();
                        crate::online::friends::Op::Add(who)
                    }
                    (Btn::FriendAccept, Some(FriendRow::Incoming(id, _))) => crate::online::friends::Op::Answer(id, true),
                    (Btn::FriendDecline, Some(FriendRow::Incoming(id, _) | FriendRow::Outgoing(id, _))) => {
                        crate::online::friends::Op::Answer(id, false)
                    }
                    (Btn::FriendRemove, Some(FriendRow::Friend(f))) => crate::online::friends::Op::Remove(f.name),
                    (Btn::FriendJoin, Some(FriendRow::Friend(f))) => {
                        let r = f.room?;
                        if !r.playable() {
                            self.status = tr!("mp-other-version", version = r.version.as_str(), mine = env!("CARGO_PKG_VERSION"));
                            return None;
                        }
                        return Some(MenuAction::Join(crate::online::Target::Room { id: r.id, secret: None }));
                    }
                    _ => return None,
                };
                self.friend_sel = None;
                self.status = tr!("friends-working");
                if let Some(b) = &self.browser {
                    b.friend_op(op);
                }
                None
            }
            Screen::Join => {
                if inside(Self::ROOMS) {
                    let i = ((dy - Self::ROOMS[1]) / Self::ROW) as usize;
                    if i < self.listed_rooms().len() {
                        self.room_sel = Some(i);
                        self.code.clear();
                    }
                    return None;
                }
                let b = self.button_at(dx, dy)?;
                self.audio.gui_click();
                match b {
                    Btn::HostGame => {
                        if self.ranked.is_none() {
                            self.show_maps(true);
                        }
                    }
                    Btn::Back => {
                        if let Some((c, _)) = &self.ranked {
                            c.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                        self.screen = Screen::Main
                    }
                    Btn::Friends => self.open_friends(),
                    Btn::HostVis => {
                        self.host_vis = self.host_vis.next();
                        self.status = match self.host_vis {
                            crate::online::HostVis::Public => tr!("mp-host-public-help"),
                            crate::online::HostVis::Friends => tr!("mp-host-friends-help"),
                            crate::online::HostVis::Private => tr!("mp-host-private-help"),
                        };
                    }
                    Btn::Ranked => self.toggle_ranked(),
                    Btn::WatchRoom => {
                        let r = self.room_sel.and_then(|i| self.listed_rooms().get(i).cloned())?;
                        self.watch_room(crate::online::Target::Room { id: r.id, secret: None });
                    }
                    _ if self.code.len() == 6 || (!self.code.is_empty() && crate::online::provider().caps().address) => {
                        return Some(MenuAction::Join(crate::online::Target::Code(self.code.clone())));
                    }
                    _ => {
                        let rooms = self.listed_rooms();
                        match self.room_sel.and_then(|i| rooms.get(i)) {
                            Some(r) if !r.playable() => {
                                self.status = tr!(
                                    "mp-other-version",
                                    version = r.version.as_str(),
                                    mine = env!("CARGO_PKG_VERSION")
                                )
                            }
                            Some(r) => {
                                return Some(MenuAction::Join(crate::online::Target::Room {
                                    id: r.id.clone(),
                                    secret: None,
                                }));
                            }
                            None if crate::online::provider().caps().address => self.status = tr!("mp-pick-game-lan"),
                            None => self.status = tr!("mp-pick-game"),
                        }
                    }
                }
                None
            }
        }
    }

    pub fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, w: u32, h: u32) {
        self.view = (w, h);
        let (k, ox) = self.xf();
        let at = |x: f32, y: f32| [ox + x * k, y * k];
        let (dev, q) = (&gpu.device, &gpu.queue);
        self.batch.clear();
        if self.white.is_none() {
            // a 3×3 white sprite; its centre texel is sampled for panels
            self.white = Some(self.sprites.atlas.add(dev, q, 3, 3, &[255; 36], [0.0, 0.0]));
        }
        let mut white = self.white.unwrap();
        let (cu, cv) = (
            (white.uv[0] + white.uv[2]) / 2.0,
            (white.uv[1] + white.uv[3]) / 2.0,
        );
        white.uv = [cu, cv, cu, cv];
        if self.screen == Screen::Single {
            let mut p = crate::painter::Painter {
                dev,
                q,
                sets: &mut self.sets,
                sprites: &mut self.sprites,
                batch: &mut self.batch,
                text: &mut self.text,
                white,
                k,
                ox,
                hover: None,
            };
            self.sp.render(&mut p);
            self.draw_question(dev, q, k, ox, white);
            self.submit(gpu, target, w, h);
            return;
        }
        if matches!(self.screen, Screen::Settings | Screen::FirstLaunch) {
            let bg = self.dat.containers.first().and_then(|c| c.as_ref()).map(|c| c.background);
            let mut p = crate::painter::Painter {
                dev,
                q,
                sets: &mut self.sets,
                sprites: &mut self.sprites,
                batch: &mut self.batch,
                text: &mut self.text,
                white,
                k,
                ox,
                hover: None,
            };
            if let Some(b) = bg {
                p.image(0, b, 0.0, 0.0, [255; 4]);
            }
            if let Some(s) = self.settings.as_mut().filter(|_| self.screen == Screen::Settings) {
                s.render(&mut p);
            }
            if let Some(f) = self.first_launch.as_mut().filter(|_| self.screen == Screen::FirstLaunch) {
                f.render(&mut p);
            }
            self.draw_question(dev, q, k, ox, white);
            self.submit(gpu, target, w, h);
            return;
        }
        let hover = self.main_hover();
        let mut texts: Vec<(String, u8, [f32; 4], Align, bool)> = Vec::new();
        let captions: Vec<(u16, String)> = MAIN_BUTTONS
            .iter()
            .map(|b| (b.0, self.caption(b.1, b.2)))
            .collect();
        let side = self.side_buttons();
        let screen = self.screen;
        if let Some(gfx) = self.sets.get(0) {
            let c = self.dat.containers[0].as_ref().unwrap();
            if let Some(s) = self.sprites.get(dev, q, gfx, c.background as usize, 0) {
                self.batch.push_scaled(&s, at(0.0, 0.0), k, [255; 4]);
            }
            let main = screen == Screen::Main;
            for ctl in &c.controls {
                let is_button = MAIN_BUTTONS.iter().any(|b| b.0 == ctl.id);
                if is_button && !main {
                    continue;
                }
                if ctl.image > 0 && ctl.kind != 4 {
                    if let Some(s) = self.sprites.get(dev, q, gfx, ctl.image as usize, 0) {
                        let enabled = !DISABLED.contains(&ctl.id);
                        let tint = if enabled { [255; 4] } else { [90, 90, 90, 255] };
                        self.batch
                            .push_scaled(&s, at(ctl.x as f32, ctl.y as f32), k, tint);
                        if hover == Some(ctl.id) {
                            let p = at(ctl.x as f32, ctl.y as f32);
                            self.batch.push_rect(
                                &white,
                                [p[0], p[1], ctl.width as f32 * k, ctl.height as f32 * k],
                                [255, 240, 200, 40],
                            );
                        }
                    }
                }
                if let Some((_, cap)) = captions.iter().find(|b| b.0 == ctl.id) {
                    if main {
                        let r = at(ctl.x as f32, ctl.y as f32);
                        texts.push((
                            cap.clone(),
                            3,
                            [r[0], r[1], ctl.width as f32 * k, ctl.height as f32 * k],
                            Align::Center,
                            true,
                        ));
                    }
                }
            }
            // secondary screens: buttons drawn with the main-menu button frame
            let frame = self.sprites.get(dev, q, gfx, 196, 0);
            let buttons = side;
            if main && self.main_extra.is_some() {
                if self.extra_hover() {
                    let p = at(EXTRA_BUTTON[0], EXTRA_BUTTON[1]);
                    self.batch.push_rect(
                        &white,
                        [p[0], p[1], EXTRA_BUTTON[2] * k, EXTRA_BUTTON[3] * k],
                        [255, 240, 200, 40],
                    );
                }
            }
            for (_, label, r) in buttons {
                if let Some(f) = &frame {
                    self.batch.push_scaled(f, at(r[0], r[1]), k, [255; 4]);
                }
                let p = at(r[0], r[1]);
                texts.push((
                    label,
                    3,
                    [p[0], p[1], r[2] * k, r[3] * k],
                    Align::Center,
                    true,
                ));
            }
        }
        if self.white.is_none() {
            // a 3×3 white sprite; its centre texel is sampled for panels
            self.white = Some(self.sprites.atlas.add(dev, q, 3, 3, &[255; 36], [0.0, 0.0]));
        }
        let panel = |m: &mut Self, r: [f32; 4]| {
            if let Some(wt) = m.white {
                let mut s = wt;
                let (cu, cv) = ((s.uv[0] + s.uv[2]) / 2.0, (s.uv[1] + s.uv[3]) / 2.0);
                s.uv = [cu, cv, cu, cv];
                let p = at(r[0], r[1]);
                m.batch
                    .push_rect(&s, [p[0], p[1], r[2] * k, r[3] * k], [0, 0, 0, 215]);
            }
        };
        match self.screen {
            Screen::Main | Screen::Single | Screen::Settings | Screen::FirstLaunch => {}
            Screen::Maps { .. } => panel(self, [50.0, 35.0, 480.0, 485.0]),
            Screen::Join | Screen::Lobby | Screen::Friends | Screen::Replays => {
                panel(self, [50.0, 35.0, 480.0, 485.0])
            }
        }
        if !self.status.is_empty() {
            panel(self, [50.0, 535.0, 700.0, 32.0]);
        }
        match self.screen {
            Screen::Settings | Screen::FirstLaunch => {}
            Screen::Main | Screen::Single => {
                // tooltip of the hovered button in the bottom label (2547)
                let tip = hover
                    .and_then(|id| c0_tooltip(&self.dat, id))
                    .and_then(|t| self.texts.as_ref().map(|x| x.get(t as usize).to_string()))
                    .filter(|t| !t.starts_with('<') && t != "???")
                    .unwrap_or_else(|| {
                        if let (Some((_, tip)), true) = (&self.main_extra, self.extra_hover()) {
                            tip.clone()
                        } else {
                            String::new()
                        }
                    });
                if !tip.is_empty() {
                    let p = at(178.0, 580.0);
                    texts.push((
                        tip,
                        12,
                        [p[0], p[1], 380.0 * k, 20.0 * k],
                        Align::Left,
                        true,
                    ));
                }
                let p = at(697.0, 580.0);
                texts.push((
                    concat!("Wusel Engine ", env!("CARGO_PKG_VERSION")).into(),
                    12,
                    [p[0], p[1], 100.0 * k, 20.0 * k],
                    Align::Right,
                    true,
                ));
            }
            Screen::Maps { host } => {
                let l = Self::LIST;
                let p = at(l[0], l[1] - 30.0);
                texts.push((
                    if host { tr!("menu-choose-map-host") } else { tr!("menu-choose-map") },
                    1,
                    [p[0], p[1], l[2] * k, 24.0 * k],
                    Align::Left,
                    false,
                ));
                for (row, i) in (self.scroll..self.maps.len()).take(self.rows()).enumerate() {
                    let p = at(l[0], l[1] + row as f32 * Self::ROW);
                    let font = if self.selected == Some(i) { 12 } else { 9 };
                    texts.push((
                        self.maps[i].label.clone(),
                        font,
                        [p[0], p[1], l[2] * k, Self::ROW * k],
                        Align::Left,
                        true,
                    ));
                }
            }
            Screen::Lobby => {
                if let Some((st, chat, me, host, code)) = self.lobby_view() {
                    let p = at(60.0, 45.0);
                    let address = crate::online::provider().caps().address;
                    let title = match (&code, host) {
                        (Some(c), true) if address => tr!("lobby-title-address", map = st.map.name.as_str(), address = c.as_str()),
                        (Some(c), true) => tr!("lobby-title-code", map = st.map.name.as_str(), code = c.as_str()),
                        (None, true) => tr!("lobby-title-opening", map = st.map.name.as_str()),
                        _ => st.map.name.clone(),
                    };
                    texts.push((
                        title,
                        1,
                        [p[0], p[1], 460.0 * k, 26.0 * k],
                        Align::Left,
                        true,
                    ));
                    for (row, slot) in seats(&st).iter().enumerate() {
                        let p = at(60.0, 85.0 + row as f32 * 24.0);
                        let who = if slot.names.is_empty() {
                            if host { tr!("lobby-open-host") } else { tr!("lobby-open") }
                        } else {
                            slot.names.join(" + ")
                        };
                        let font = if slot.player == me { 12 } else { 9 };
                        let line = format!(
                            "{}. {}  ({}{})",
                            slot.player,
                            who,
                            tribe(slot.tribe as usize),
                            if slot.fixed { tr!("lobby-set-by-map") } else { String::new() }
                        );
                        texts.push((
                            line,
                            font,
                            [p[0], p[1], 460.0 * k, 22.0 * k],
                            Align::Left,
                            true,
                        ));
                        // team: the host clicks it to cycle
                        texts.push((
                            tr!("lobby-team", team = slot.team as u32),
                            if host { 7 } else { 9 },
                            [p[0] + 380.0 * k, p[1], 80.0 * k, 22.0 * k],
                            Align::Center,
                            true,
                        ));
                    }
                    let p = at(60.0, 295.0);
                    let first = if st.campaign {
                        tr!(
                            "lobby-difficulty",
                            level = tr!(["lobby-diff-easy", "lobby-diff-hard"][st.difficulty.min(1) as usize]).as_str()
                        )
                    } else {
                        tr!(
                            "lobby-resources",
                            amount = tr!(["lobby-res-few", "lobby-res-medium", "lobby-res-many"]
                                [(st.goods.clamp(1, 3) - 1) as usize])
                            .as_str()
                        )
                    };
                    texts.push((
                        first,
                        if host { 7 } else { 9 },
                        [p[0], p[1], 220.0 * k, 22.0 * k],
                        Align::Left,
                        true,
                    ));
                    let p = at(290.0, 295.0);
                    // the host offers shared tribes with the option on
                    let archon_offered = st.campaign || st.shared || !host || crate::options::on("shared_tribes");
                    texts.push((
                        if !archon_offered {
                            String::new()
                        } else if st.campaign {
                            tr!("lobby-coop-campaign")
                        } else if st.shared {
                            tr!("lobby-archon-on")
                        } else {
                            tr!("lobby-archon-off")
                        },
                        if host && !st.campaign { 7 } else { 9 },
                        [p[0], p[1], 230.0 * k, 22.0 * k],
                        Align::Left,
                        true,
                    ));
                    let mine_fixed = st.place(me).is_some_and(|p| p.fixed);
                    if !mine_fixed {
                        for t in 0..5 {
                            if t == 3 {
                                continue;
                            }
                            let p = at(60.0 + t as f32 * 92.0, 330.0);
                            texts.push((
                                tribe(t),
                                7,
                                [p[0], p[1], 88.0 * k, 26.0 * k],
                                Align::Center,
                                true,
                            ));
                        }
                    }
                    for (row, (from, text)) in chat.iter().rev().take(5).rev().enumerate() {
                        let p = at(60.0, 370.0 + row as f32 * 20.0);
                        texts.push((
                            format!("{from}: {text}"),
                            9,
                            [p[0], p[1], 460.0 * k, 20.0 * k],
                            Align::Left,
                            true,
                        ));
                    }
                    if self.lobby_chat_allowed() {
                        let p = at(60.0, 480.0);
                        texts.push((
                            format!("> {}_", self.chat_line),
                            11,
                            [p[0], p[1], 460.0 * k, 24.0 * k],
                            Align::Left,
                            true,
                        ));
                    }
                }
            }
            Screen::Join => {
                let p = at(60.0, 40.0);
                texts.push((tr!("mp-open-games"), 1, [p[0], p[1], 460.0 * k, 24.0 * k], Align::Left, false));
                let rooms = self.listed_rooms();
                let r0 = Self::ROOMS;
                let empty = match &self.browser {
                    Some(b) if b.error.is_some() => Some(tr!("mp-unreachable")),
                    Some(b) if !b.loaded => Some(tr!("mp-looking")),
                    _ if rooms.is_empty() => Some(tr!("mp-no-games")),
                    _ => None,
                };
                if let Some(t) = empty {
                    let p = at(r0[0], r0[1]);
                    texts.push((t, 9, [p[0], p[1], r0[2] * k, Self::ROW * k], Align::Left, true));
                }
                for (row, r) in rooms.iter().take((r0[3] / Self::ROW) as usize).enumerate() {
                    let p = at(r0[0], r0[1] + row as f32 * Self::ROW);
                    let font = if self.room_sel == Some(row) { 12 } else { 9 };
                    let mut line = format!("{} — {} ({}/{})", r.name, r.map, r.players, r.max_players);
                    if r.friends {
                        line.push_str(&format!(", {}", tr!("mp-room-friends")));
                    }
                    if r.modded {
                        line.push_str(&format!(", {}", tr!("mp-room-mods")));
                    }
                    if let Some(l) = &r.language {
                        line.push_str(&format!(", {l}"));
                    }
                    if !r.playable() {
                        line.push_str(&format!(", {}", tr!("mp-room-version", version = r.version.as_str())));
                    }
                    texts.push((line, font, [p[0], p[1], r0[2] * k, Self::ROW * k], Align::Left, true));
                }
                let p = at(60.0, 400.0);
                let label = if crate::online::provider().caps().address { tr!("mp-address") } else { tr!("mp-room-code") };
                texts.push((label, 1, [p[0], p[1], 300.0 * k, 30.0 * k], Align::Left, true));
                let p = at(60.0, 435.0);
                texts.push((format!("{}_", self.code), 0, [p[0], p[1], 300.0 * k, 40.0 * k], Align::Left, true));
            }
            Screen::Friends => {
                let p = at(60.0, 40.0);
                texts.push((tr!("friends-title"), 1, [p[0], p[1], 200.0 * k, 24.0 * k], Align::Left, false));
                let view = self.browser.as_ref().and_then(|b| b.friends.clone());
                if let Some(c) = view.as_ref().and_then(|v| v.code.clone()) {
                    let p = at(260.0, 40.0);
                    texts.push((tr!("friends-your-code", code = c.as_str()), 9, [p[0], p[1], 260.0 * k, 24.0 * k], Align::Right, true));
                }
                let r0 = Self::ROOMS;
                let rows = self.friend_rows();
                let empty = match &self.browser {
                    Some(b) if b.error.is_some() => Some(tr!("mp-unreachable")),
                    _ if view.is_none() => Some(tr!("friends-loading")),
                    _ if rows.is_empty() => Some(tr!("friends-none")),
                    _ => None,
                };
                if let Some(t) = empty {
                    let p = at(r0[0], r0[1]);
                    texts.push((t, 9, [p[0], p[1], r0[2] * k, Self::ROW * k], Align::Left, true));
                }
                for (row, f) in rows.iter().take((r0[3] / Self::ROW) as usize).enumerate() {
                    let p = at(r0[0], r0[1] + row as f32 * Self::ROW);
                    let sel = self.friend_sel == Some(row);
                    let (line, font) = match f {
                        FriendRow::Incoming(_, n) => (tr!("friends-row-incoming", name = n.as_str()), 14),
                        FriendRow::Outgoing(_, n) => (tr!("friends-row-outgoing", name = n.as_str()), 9),
                        FriendRow::Friend(f) => {
                            let state = match (&f.room, &f.other_game) {
                                (Some(r), _) => tr!(
                                    "friends-in-game",
                                    map = r.map.as_str(),
                                    players = r.players,
                                    max = r.max_players
                                ),
                                (None, _) if f.in_this_game => tr!("friends-playing-game"),
                                (None, Some(g)) => tr!("friends-playing-other", game = g.as_str()),
                                (None, None) if f.online => tr!("friends-online"),
                                _ => tr!("friends-offline"),
                            };
                            (format!("{} — {state}", f.name), if f.online { 9 } else { 8 })
                        }
                    };
                    texts.push((line, if sel { 12 } else { font }, [p[0], p[1], r0[2] * k, Self::ROW * k], Align::Left, true));
                }
                let p = at(60.0, 400.0);
                texts.push((tr!("friends-add-label"), 1, [p[0], p[1], 460.0 * k, 30.0 * k], Align::Left, true));
                let p = at(60.0, 435.0);
                texts.push((format!("{}_", self.friend_input), 0, [p[0], p[1], 460.0 * k, 40.0 * k], Align::Left, true));
            }
            Screen::Replays => {
                let l = Self::LIST;
                let p = at(l[0], l[1] - 30.0);
                texts.push((tr!("replays-title"), 1, [p[0], p[1], l[2] * k, 24.0 * k], Align::Left, false));
                for (row, i) in (self.scroll..self.replays.len()).take(self.rows()).enumerate() {
                    let e = &self.replays[i];
                    let p = at(l[0], l[1] + row as f32 * Self::ROW);
                    let font = if self.selected == Some(i) { 12 } else { 9 };
                    let mut line = format!(
                        "{}  {}  {}",
                        crate::replay::date(e.started),
                        e.map.replace('_', " "),
                        crate::replay::clock(e.seconds)
                    );
                    if e.multiplayer {
                        line.push_str(&format!("  ({})", e.players.join(", ")));
                    }
                    texts.push((line, font, [p[0], p[1], l[2] * k, Self::ROW * k], Align::Left, true));
                }
            }
        }
        if !self.status.is_empty() {
            let p = at(60.0, 540.0);
            texts.push((
                self.status.clone(),
                11,
                [p[0], p[1], 680.0 * k, 24.0 * k],
                Align::Left,
                true,
            ));
        }
        for (s, font, rect, align, vc) in texts {
            self.text.draw_scaled(
                dev,
                q,
                &mut self.sprites.atlas,
                &mut self.batch,
                &s,
                font,
                rect,
                align,
                vc,
                k,
            );
        }
        if self.screen == Screen::Join {
            if let Some(a) = &self.account {
                let mut p = crate::painter::Painter {
                    dev,
                    q,
                    sets: &mut self.sets,
                    sprites: &mut self.sprites,
                    batch: &mut self.batch,
                    text: &mut self.text,
                    white,
                    k,
                    ox,
                    hover: None,
                };
                a.draw(&mut p);
            }
        }
        self.draw_question(dev, q, k, ox, white);
        self.submit(gpu, target, w, h);
    }

    /// The question, over everything (design pixels).
    fn draw_question(&mut self, dev: &wgpu::Device, q: &wgpu::Queue, k: f32, ox: f32, white: crate::sprite::SpriteRef) {
        let at = |x: f32, y: f32| [ox + x * k, y * k];
        if let Some(pr) = self.question.clone() {
            let line = |m: &mut Self, s: &str, t: u8, r: [f32; 4], a: Align| {
                let p = at(r[0], r[1]);
                m.text.draw_scaled(dev, q, &mut m.sprites.atlas, &mut m.batch, s, t, [p[0], p[1], r[2] * k, r[3] * k], a, true, k);
            };
            let rect = |m: &mut Self, r: [f32; 4], c: [u8; 4]| {
                let p = at(r[0], r[1]);
                m.batch.push_rect(&white, [p[0], p[1], r[2] * k, r[3] * k], c);
            };
            // taller for longer texts (up to 12 lines)
            let lines = wrap_words(&pr.text, 62);
            let n_lines = lines.len().clamp(1, 12) as f32;
            let h = 160.0 + n_lines * 22.0;
            let top = ((600.0 - h) / 2.0).max(20.0);
            rect(self, [0.0, 0.0, 800.0, 600.0], [0, 0, 0, 140]);
            rect(self, [130.0, top, 540.0, h], [20, 16, 10, 240]);
            rect(self, [130.0, top, 540.0, 3.0], [200, 160, 80, 255]);
            line(self, &pr.title, 1, [150.0, top + 15.0, 500.0, 28.0], Align::Left);
            let mut y = top + 52.0;
            for l in lines.iter().take(12) {
                line(self, l, 4, [150.0, y, 500.0, 22.0], Align::Left);
                y += 22.0;
            }
            self.question_rows.clear();
            let n = pr.choices.len().max(1) as f32;
            let bw = (500.0 - (n - 1.0) * 10.0) / n;
            for (i, o) in pr.choices.iter().enumerate() {
                let r = [150.0 + i as f32 * (bw + 10.0), top + h - 50.0, bw, 32.0];
                rect(self, r, [90, 70, 30, 240]);
                line(self, &o.label, 3, r, Align::Center);
                self.question_rows.push((r, o.answer));
            }
        }
    }

    /// Show a question (or none).
    pub fn set_question(&mut self, p: Option<Question>) {
        if p.is_some() && self.question.is_none() {
            self.question_since = std::time::Instant::now();
        }
        self.question = p;
    }

    /// The answer to the question `id`, once it was given.
    pub fn take_answer(&mut self, id: &str) -> Option<u8> {
        match self.answer {
            Some((who, a)) if who == id => {
                self.answer = None;
                Some(a)
            }
            _ => None,
        }
    }

    /// The question was answered: it closes.
    fn answered(&mut self, a: u8) {
        if let Some(q) = self.question.take() {
            self.answer = Some((q.id, a));
        }
    }

    fn question_fresh(&self) -> bool {
        self.question_since.elapsed() < std::time::Duration::from_millis(300)
    }

    /// A click while a question is open: its answer. True if the question
    /// took the click.
    fn question_click(&mut self, x: f32, y: f32) -> bool {
        if self.question.is_none() {
            return false;
        }
        if self.question_fresh() {
            return true;
        }
        let (dx, dy) = self.to_design(x, y);
        if let Some(&(_, a)) = self.question_rows.iter().find(|(r, _)| crate::painter::inside(*r, dx, dy)) {
            self.answered(a);
        }
        true
    }

    /// A key while a question is open.
    pub fn question_key(&mut self, key: QuestionKey) -> bool {
        let Some(p) = &self.question else { return false };
        if self.question_fresh() {
            return true;
        }
        if let Some(a) = p.choices.iter().find(|o| o.key == key).map(|o| o.answer) {
            self.answered(a);
        }
        true
    }

    /// A controller button while a question is open.
    pub fn question_button(&mut self, b: crate::input::PadButton) -> bool {
        let Some(p) = &self.question else { return false };
        if self.question_fresh() {
            return true;
        }
        if let Some(a) = p.choices.iter().find(|o| o.button == Some(b)).map(|o| o.answer) {
            self.answered(a);
        }
        true
    }

    fn submit(&mut self, gpu: &Gpu, target: &wgpu::TextureView, w: u32, h: u32) {
        let (dev, q) = (&gpu.device, &gpu.queue);
        let view = Camera {
            center: [w as f32 / 2.0, h as f32 / 2.0],
            zoom: 1.0,
        }
        .matrix(w, h);
        self.pipe.prepare(dev, q, &self.batch, view);
        let mut enc = dev.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("menu"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.pipe.draw(&mut pass, &self.sprites.atlas, &self.batch);
        }
        q.submit([enc.finish()]);
    }
}

/// Tooltip text id of a main-menu control (container 0).
fn c0_tooltip(dat: &GuiDat, id: u16) -> Option<u16> {
    dat.containers
        .first()?
        .as_ref()?
        .controls
        .iter()
        .find(|k| k.id == id)
        .map(|k| k.tooltip)
        .filter(|&t| t != 0xFFFF)
}

/// A campaign mission's map (`Map/Campaign/…`).
fn is_campaign(p: &Path) -> bool {
    p.parent().and_then(|d| d.file_name()).is_some_and(|n| n.eq_ignore_ascii_case("campaign"))
}

/// Split text into lines of at most `n` characters at spaces.
fn wrap_words(s: &str, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    for para in s.lines() {
        let mut line = String::new();
        for w in para.split_whitespace() {
            if !line.is_empty() && line.chars().count() + 1 + w.chars().count() > n {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(w);
        }
        out.push(line);
    }
    out
}
