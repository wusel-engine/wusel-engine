//! Multiplayer services: hosting, joining, the list of games to join and
//! what a service may add (friends, rated matches, spectators). The engine
//! itself brings the local network and direct addresses (`lan.rs`); a
//! platform can offer its own service instead (`Platform::online`).
//!
//! Setting up a session blocks (connecting can take seconds), so the menu
//! runs these calls on a background thread.

use crate::session::Session;
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::atomic::AtomicBool;
use wusel_game::rules::Rules;
use wusel_match::repeat::Repeat;
use wusel_match::setup::{Device, MapData, Problem, Setup, Tribe, Wish, is_campaign_map};
use wusel_match::{GameId, Match, Rulebook};
use wusel_net::lobby::HostLobby;
use wusel_net::lockstep::GuestSession;
use wusel_net::release::{Other, Release, Why};
use wusel_net::transport::DynLink;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Which game to join.
#[derive(Clone, Debug)]
pub enum Target {
    /// What the player typed: a code, or an address (`host[:port]`).
    Code(String),
    /// A game from the list (or a launcher's invitation, with its secret).
    Room { id: String, secret: Option<String> },
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Target::Code(c) => f.write_str(c),
            Target::Room { id, .. } => f.write_str(id),
        }
    }
}

/// Who may join a hosted game (services that list games).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HostVis {
    /// Not listed: players join with its code.
    #[default]
    Private,
    /// Listed for the host's friends only.
    Friends,
    /// Listed for everybody.
    Public,
}

impl HostVis {
    pub fn next(self) -> HostVis {
        match self {
            HostVis::Private => HostVis::Friends,
            HostVis::Friends => HostVis::Public,
            HostVis::Public => HostVis::Private,
        }
    }
}

/// So many can watch a replay together, as far as the list of games says it.
pub const WATCHERS: usize = 32;

/// A game in the list of games to join.
#[derive(Clone, Debug, Default)]
pub struct RoomEntry {
    pub id: String,
    pub name: String,
    pub map: String,
    /// Whose map it is.
    pub game: GameId,
    pub players: u32,
    pub max_players: u32,
    pub version: String,
    /// What else is known about the host's release; `None`: only its version.
    pub release: Option<Release>,
    pub modded: bool,
    pub language: Option<String>,
    /// Listed for the host's friends only.
    pub friends: bool,
    /// Spectators may watch.
    pub watchable: bool,
    /// They do not play: they watch a replay together.
    pub replay: bool,
    /// The rules of the match allow cheats.
    pub cheats: bool,
    /// Who is in it, the host first, and when their accounts were made (Unix time; 0: not known).
    /// Empty where there are no accounts.
    pub people: Vec<(String, i64)>,
}

impl RoomEntry {
    pub fn playable(&self) -> bool {
        self.other().is_none()
    }

    /// What it is played with, if this release cannot take part.
    pub fn other(&self) -> Option<Other> {
        let oldest = if self.replay { wusel_net::show::PROTOCOL } else { 0 };
        let too_old = |r: &Release| r.protocol < oldest;
        let other = other_release(&self.version, self.release.as_ref(), &[self.game]);
        other.or_else(|| {
            let release = self.release.clone().filter(too_old)?;
            Some(Other { release, why: Why::Messages, games: vec![self.game] })
        })
    }
}

/// The release of a match of these games, if this one cannot take part in it.
pub fn other_release(version: &str, release: Option<&Release>, games: &[GameId]) -> Option<Other> {
    let release = release.cloned().unwrap_or_else(|| Release::named(version));
    let why = Release::own().apart(&release, games)?;
    Some(Other { release, why, games: games.to_vec() })
}

/// What a service offers besides hosting and joining (the menus show the
/// matching buttons).
#[derive(Clone, Copy, Debug, Default)]
pub struct Caps {
    /// Hosted games can be listed publicly or for friends (`HostVis`).
    pub visibility: bool,
    pub friends: bool,
    /// Rated one-against-one matches from a queue.
    pub ranked: bool,
    /// Watching a running game.
    pub spectate: bool,
    /// What the player types to join is an address (`host:port`), not a code.
    pub address: bool,
}

/// What a rated-match search reports to the menu.
pub enum RankedStatus {
    Waiting(u32),
    Found,
}

/// A multiplayer service.
pub trait Online: Send + Sync {
    fn caps(&self) -> Caps;
    /// Open a lobby for `map`.
    fn host_lobby(&self, map: &Path, vis: HostVis) -> Result<(HostLobby<DynLink>, HostMap)>;
    /// Open a room for a replay that people watch together; `setup` has the settlements of its
    /// match and the people at this screen. The host gives the replay to everybody through the
    /// link, as in a match, and all may play on from it: then the link stays, and the match has it.
    fn host_show(&self, _setup: Setup, _vis: HostVis) -> Result<HostLobby<DynLink>> {
        bail!("{}", tr!("show-not-here"))
    }
    /// Join a game's lobby (returns once connected to its host).
    fn join_lobby(&self, target: &Target, book: Rulebook) -> Result<GuestSession<DynLink>>;
    /// Host `map` straight away, without a lobby (`--host`).
    fn host(&self, map: &Path) -> Result<(Session, u32)>;
    /// Join a running game by its code or address and wait for its state (`--join`).
    fn join(&self, code: &str, book: Rulebook) -> Result<(Session, u32)>;
    /// Host a saved network game again: its players get their seats back.
    fn host_resume(&self, path: &Path, book: Rulebook) -> Result<(Session, u32)>;
    /// Watch a running game.
    fn spectate(&self, _target: &Target) -> Result<(Session, u32)> {
        bail!("watching games is not available here")
    }
    /// The list of games to join (and friends), kept up to date while the
    /// returned browser lives.
    fn browser(&self) -> Browser;
    /// Queue for a rated match and start it when found.
    fn ranked(&self, _book: Rulebook, _cancel: Arc<AtomicBool>, _status: std::sync::mpsc::Sender<RankedStatus>) -> Result<(Session, u32)> {
        bail!("rated matches are not available here")
    }
    /// Maps from add-ons the service installed: (title, map file).
    fn mod_maps(&self) -> Vec<(String, PathBuf)> {
        Vec::new()
    }
}

/// The service in use: the platform's, else the local network.
pub fn provider() -> Arc<dyn Online> {
    static LAN: std::sync::OnceLock<Arc<dyn Online>> = std::sync::OnceLock::new();
    crate::platform::get()
        .online()
        .unwrap_or_else(|| LAN.get_or_init(|| Arc::new(crate::lan::Lan)).clone())
}

/// Messages from a browser's background work.
pub enum BrowserMsg {
    Rooms(Result<Vec<RoomEntry>, String>),
    Friends(friends::View),
    Note(String),
}

/// The list of games to join and the friends, refreshed in the background
/// while it lives (dropping it stops the work).
pub struct Browser {
    rx: std::sync::mpsc::Receiver<BrowserMsg>,
    ops: Option<std::sync::mpsc::Sender<friends::Op>>,
    stop: Arc<AtomicBool>,
    pub rooms: Vec<RoomEntry>,
    pub error: Option<String>,
    pub loaded: bool,
    pub friends: Option<friends::View>,
    /// The answer to the last friends action.
    pub note: Option<String>,
}

impl Browser {
    /// A browser fed by background work through `rx`; `stop` is set when
    /// it is dropped; `ops` takes friends actions (if the service has friends).
    pub fn new(rx: std::sync::mpsc::Receiver<BrowserMsg>, ops: Option<std::sync::mpsc::Sender<friends::Op>>, stop: Arc<AtomicBool>) -> Browser {
        Browser { rx, ops, stop, rooms: Vec::new(), error: None, loaded: false, friends: None, note: None }
    }

    /// Ask for a friends action (the answer comes as `note`).
    pub fn friend_op(&self, op: friends::Op) {
        if let Some(o) = &self.ops {
            let _ = o.send(op);
        }
    }

    /// Take the newest list.
    pub fn update(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                BrowserMsg::Rooms(Ok(l)) => {
                    self.rooms = l;
                    self.error = None;
                    self.loaded = true;
                }
                BrowserMsg::Rooms(Err(e)) => self.error = Some(e),
                BrowserMsg::Friends(v) => self.friends = Some(v),
                BrowserMsg::Note(n) => self.note = Some(n),
            }
        }
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Friends on a service that has them (`Caps::friends`): what the friends
/// screen shows and what the player can ask for there.
pub mod friends {
    /// What the player asks for on the friends screen.
    #[derive(Clone, Debug, PartialEq)]
    pub enum Op {
        /// A name or a friend code.
        Add(String),
        Answer(i64, bool),
        Remove(String),
    }

    /// A friend as the screen shows them.
    #[derive(Clone, Debug, PartialEq)]
    pub struct Friend {
        pub name: String,
        pub online: bool,
        /// Plays this game right now.
        pub in_this_game: bool,
        /// Plays something else (its name).
        pub other_game: Option<String>,
        /// The game they are in, if we may join it.
        pub room: Option<FriendRoom>,
        /// When their account was made (Unix time; 0: not known yet).
        pub since: i64,
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct FriendRoom {
        pub id: String,
        pub map: String,
        pub players: u32,
        pub max_players: u32,
        pub version: String,
        /// As in [`super::RoomEntry`].
        pub release: Option<wusel_net::release::Release>,
        pub game: wusel_match::GameId,
    }

    impl FriendRoom {
        pub fn playable(&self) -> bool {
            self.other().is_none()
        }

        pub fn other(&self) -> Option<wusel_net::release::Other> {
            super::other_release(&self.version, self.release.as_ref(), &[self.game])
        }
    }

    /// The friends screen's data.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct View {
        /// Online first, then by name.
        pub friends: Vec<Friend>,
        /// Requests to us: (id, name).
        pub incoming: Vec<(i64, String)>,
        /// Our requests nobody answered yet: (id, name).
        pub outgoing: Vec<(i64, String)>,
        /// Our friend code (others add us with it).
        pub code: Option<String>,
        /// When the accounts of those who ask us were made, by name (Unix time).
        pub since: std::collections::BTreeMap<String, i64>,
    }
}

/// A map somebody hosts, of any game.
#[derive(Clone)]
pub struct HostMap {
    pub data: Arc<MapData>,
    pub path: PathBuf,
    /// The name the match is listed under.
    pub title: String,
    /// Which map it is, whatever its name ([`wusel_library::fingerprint`]).
    pub checksum: u64,
    /// The land it is repeated to, as it was asked for last.
    large: Arc<Mutex<Option<Large>>>,
}

/// How often, and what came of it.
type Large = ((u16, u16, bool), Arc<MapData>);

/// How often a match without a page to arrange it repeats its map (`--repeat 2x3`).
static REPEAT: Mutex<(u16, u16, bool)> = Mutex::new((1, 1, false));

/// `2x3`, or `2x3m`: every other copy mirrored.
pub fn set_repeat(how: &str) -> Result<()> {
    let (how, mirrored) = how.strip_suffix('m').map_or((how, false), |h| (h, true));
    let (across, down) = how.split_once('x').context("--repeat 2x3")?;
    *REPEAT.lock().unwrap_or_else(|e| e.into_inner()) = (across.parse()?, down.parse()?, mirrored);
    Ok(())
}

/// Why this device refuses land that is too large for it (in MB).
pub fn no_memory(need: u32, have: u32) -> String {
    use wusel_match::repeat::gigabytes;
    tr!("page-repeat-memory", need = &gigabytes(need), name = &tr!("page-this-device"), have = &gigabytes(have))
}

pub fn is_repeated() -> bool {
    let (across, down, _) = *REPEAT.lock().unwrap_or_else(|e| e.into_inner());
    across.max(1) * down.max(1) > 1
}

impl HostMap {
    pub fn open(path: &Path) -> Result<HostMap> {
        let game = wusel_catalog::format_of(path, &wusel_catalog::FORMATS).map_or(GameId::S4, |f| f.game);
        let data = match game {
            // (random maps have no file)
            GameId::S4 => {
                let map = wusel_match::setup::random::settlers_iv(path).with_context(|| format!("loading {}", path.display()))?;
                MapData::S4(Box::new(map))
            }
            _ => MapData::open(game, path).map_err(anyhow::Error::msg)?,
        };
        // the maps of Settlers II know their name, the files are just numbered
        let own = match &data {
            MapData::S1(world) => wusel_catalog::worlds::title(world),
            MapData::S2(m) => m.header.title.trim().to_string(),
            _ => String::new(),
        };
        let title = match own.as_str() {
            "" => path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
            own => own.to_string(),
        };
        let checksum = wusel_library::fingerprint(path);
        Ok(HostMap { data: Arc::new(data), path: path.to_path_buf(), title, checksum, large: Arc::default() })
    }

    pub fn game(&self) -> GameId {
        self.data.game()
    }

    /// The land that is played on: the map, or the map as often as the setup
    /// says. Takes a moment for a large one.
    pub fn land(&self, repeat: &Repeat) -> Result<Arc<MapData>> {
        if repeat.is_once() {
            return Ok(self.data.clone());
        }
        let how = (repeat.across, repeat.down, repeat.mirrored);
        // (whoever asks for the same meanwhile waits for it)
        let mut large = self.large.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, land)) = large.as_ref().filter(|l| l.0 == how) {
            return Ok(land.clone());
        }
        *large = None;
        let begun = std::time::Instant::now();
        let land = Arc::new(self.data.repeated(repeat).map_err(anyhow::Error::msg)?);
        let (w, h) = land.sides();
        log::info!("{} repeated {} × {}: {w} × {h} after {:?}", self.title, repeat.across, repeat.down, begun.elapsed());
        *large = Some((how, land.clone()));
        Ok(land)
    }

    /// Of the ground of Settlers IV (else 0).
    pub fn texture_set(&self) -> u8 {
        match &*self.data {
            MapData::S4(m) if m.general().is_ok_and(|g| g.mcd2_textures()) => 41,
            // (with tribes of Settlers IV it is played on that game's ground)
            MapData::S4(_) | MapData::S3(_) => 2,
            _ => 0,
        }
    }

    /// The set-up a lobby begins with; `host` is this player's name. A
    /// campaign mission is played together by everybody.
    pub fn setup(&self, host: &str) -> Result<Setup> {
        let mut setup = Setup::for_map(&self.data, &self.title, host, wusel_match::files::installed()).map_err(anyhow::Error::msg)?;
        setup.map.checksum = self.checksum;
        if let MapData::S4(map) = &*self.data {
            for p in &mut setup.places {
                p.tribe.get_or_insert(Tribe { game: GameId::S4, number: 0 });
            }
            if is_campaign_map(&self.path) {
                setup.set_campaign(map);
            }
        }
        if !setup.campaign {
            for game in played_on(self.game()) {
                setup.set_changes(game, crate::options::numbers(game));
            }
            // (they also say which tribes there are to choose from)
            setup.set_options(crate::options::rules(self.game().rules()));
            setup.repeat_as_optioned();
        }
        Ok(setup)
    }

    pub fn lobby(&self, link: DynLink, host: &str) -> Result<HostLobby<DynLink>> {
        Ok(HostLobby::new(link, self.setup(host)?))
    }

    /// Begin the match as it is arranged.
    pub fn begin(&self, setup: &Setup) -> Result<Match> {
        let mut setup = setup.clone();
        // those of this match, else the preset's as they are now; campaigns
        // have one preset for all their missions
        if setup.options.is_empty() || setup.campaign {
            setup.options = crate::options::rules(&[setup.rules()]);
        }
        let land = self.land(&setup.repeat)?;
        let begun = setup.begin(&*land, Some(&self.path), &rulebook(!setup.campaign)?, seed());
        // (a large one is not kept beside the match, which has it, too)
        self.large.lock().unwrap_or_else(|e| e.into_inner()).take();
        begun.map_err(anyhow::Error::msg)
    }

    /// Begin without a lobby: every start position waits for somebody.
    pub fn begin_open(&self) -> Result<Match> {
        let (across, down, mirrored) = *REPEAT.lock().unwrap_or_else(|e| e.into_inner());
        let once = !is_repeated();
        let mut m = match &*self.data {
            MapData::S4(map) if once => {
                let rules = rulebook(true)?.s4.context("the files of Settlers IV are missing")?;
                let rules = match is_campaign_map(&self.path) {
                    true => rules,
                    false => wusel_match::changed_rules(&rules, &crate::options::numbers(GameId::S4)),
                };
                let mut g = wusel_game::game::Game::from_map(map, rules)?;
                g.tweaks = crate::options::tweaks();
                if is_campaign_map(&self.path) {
                    g.tweaks.agreed = Default::default();
                }
                let mut m = Match::from(g);
                m.agree_on_cheats(wusel_options::value_in(&crate::options::rules(&[GameId::S4]), "cheats") != 0);
                m
            }
            _ => {
                let mut setup = self.setup("")?;
                if !once && !setup.set_repeat(across, down, mirrored) {
                    let large = Repeat { across, down, ..setup.repeat.clone() };
                    let words = setup.too_large(&large).and_then(|p| if let Problem::Memory { need, have, .. } = p { Some(no_memory(need, have)) } else { None });
                    anyhow::bail!("{across} × {down}: {}", words.unwrap_or_else(|| "this map cannot be repeated like that".into()));
                }
                for n in 0..setup.places.len() as u32 {
                    setup.add_machine(n, "");
                    setup.apply(n, Wish::Join { local: 0, name: String::new(), device: Device::Mouse });
                }
                self.begin(&setup)?
            }
        };
        crate::seat_computers(&mut m);
        Ok(m)
    }
}

/// All games whose tribes can play on a map of this one, in one way or another.
pub fn played_on(map: GameId) -> Vec<GameId> {
    let mut all: Vec<GameId> = map.rules().iter().flat_map(|g| g.guests()).copied().collect();
    all.sort();
    all.dedup();
    all
}

/// What the rules need from the installed games. `multiplayer`: a co-op campaign
/// mission of Settlers IV plays with the single-player values.
pub fn rulebook(multiplayer: bool) -> Result<Rulebook> {
    match wusel_formats::install::find() {
        Some(data) => Ok(Arc::new(Rules::load(&data, multiplayer)?).into()),
        None => Ok(Rulebook::default()),
    }
}

/// A guest's match may need other values of Settlers IV than network games have: a mission, or one
/// that goes on from a replay.
pub fn fit_rules(g: &mut GuestSession<DynLink>) {
    if g.needs_values_alone() == g.single_player_rules || wusel_formats::install::find().is_none() {
        return;
    }
    match rulebook(!g.needs_values_alone()) {
        Ok(book) => g.set_rules(book),
        Err(e) => log::warn!("rules: {e:#}"),
    }
}

/// The beginning of a match's chance. (`WUSEL_SEED`: the same one, for tests.)
pub fn seed() -> u64 {
    let given = std::env::var("WUSEL_SEED").ok().and_then(|s| s.parse().ok());
    given.unwrap_or_else(|| std::time::UNIX_EPOCH.elapsed().map_or(1, |d| d.as_nanos() as u64))
}
