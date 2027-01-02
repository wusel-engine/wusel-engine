//! Multiplayer services: hosting, joining, the list of games to join and
//! what a service may add (friends, rated matches, spectators). The engine
//! itself brings the local network and direct addresses (`lan.rs`); a
//! platform can offer its own service beside them (`Platform::online`), and
//! the pages show the matches of both in one list ([`Several`]). Nothing
//! asks that service for anything before somebody here has said that they want
//! to play there ([`Online::opened`]), nor while the option `online_service` is off.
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
use wusel_match::script::mistakes::said;
use wusel_match::setup::{Device, MapData, Problem, Setup, Wish, is_campaign_map};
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
    /// In the local network and by address: no service hears of it.
    Local,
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
            HostVis::Local | HostVis::Private => HostVis::Friends,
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
    /// It is in the local network.
    pub lan: bool,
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
    let why = Release::own().apart(&release, games, false)?;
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
    /// One can join by an address (`host:port`).
    pub address: bool,
    /// One can join with a code.
    pub code: bool,
}

impl Caps {
    /// What there is with the other service, too.
    fn and(self, o: Caps) -> Caps {
        Caps {
            visibility: self.visibility || o.visibility,
            friends: self.friends || o.friends,
            ranked: self.ranked || o.ranked,
            spectate: self.spectate || o.spectate,
            address: self.address || o.address,
            code: self.code || o.code,
        }
    }
}

/// What a rated-match search reports to the menu.
pub enum RankedStatus {
    Waiting(u32),
    Found,
}

/// A multiplayer service.
pub trait Online: Send + Sync {
    fn caps(&self) -> Caps;
    /// Somebody here has said that they want to play there. Until then nothing below
    /// is called: a service connects with nobody and leaves nothing behind before.
    fn opened(&self) -> bool {
        true
    }
    /// One sentence for whoever is asked whether they want to play there: who runs it, and what
    /// goes there. If they were asked before and the service did not give them the name they
    /// wanted, it is not `opened` until they have chosen another, and this says so.
    fn about(&self) -> String {
        String::new()
    }
    /// The name to offer to whoever is asked for one, before the service is opened. `None`: nobody
    /// has to be asked, it knows them (a launcher may have an account).
    fn asks_name(&self) -> Option<String> {
        None
    }
    /// Somebody wants to play there, under this name (empty: it knows one). An error says
    /// what is wrong with the name.
    fn open(&self, _name: &str) -> Result<()> {
        Ok(())
    }
    /// Whether this leads to one of its matches, by its look: nobody is asked.
    fn knows(&self, _target: &Target) -> bool {
        true
    }
    /// Whether a savegame of a network game is from here, by the identity of its host.
    fn knows_player(&self, _identity: &str) -> bool {
        true
    }
    /// Open a lobby for `map`.
    fn host_lobby(&self, map: &Path, vis: HostVis) -> Result<(HostLobby<DynLink>, HostMap)>;
    /// Open a room for a replay that people watch together; `setup` has the settlements of its
    /// match and the people at this screen. The host gives the replay to everybody through the
    /// link, as in a match, and all may play on from it: then the link stays, and the match has it.
    fn host_show(&self, _setup: Setup, _vis: HostVis) -> Result<HostLobby<DynLink>> {
        bail!("{}", tr!("show-not-here"))
    }
    /// Open a room for those who go on with a closed savegame, with its map in `setup` and no places: whoever is
    /// called may come, and it is not listed for strangers. The keys and the match come through the link.
    fn host_closed(&self, _path: &Path, _setup: Setup, _games: &[GameId]) -> Result<HostLobby<DynLink>> {
        bail!("{}", tr!("secret-not-here"))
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

/// All there is to play with others: the local network, and the platform's service.
pub fn provider() -> Arc<dyn Online> {
    static LAN: std::sync::OnceLock<Arc<dyn Online>> = std::sync::OnceLock::new();
    let lan = LAN.get_or_init(|| Arc::new(crate::lan::Lan)).clone();
    match service() {
        Some(s) => Arc::new(Several(vec![lan, s])),
        None => lan,
    }
}

/// The platform's service, unless the player has switched it off. It may not be opened yet.
pub fn service() -> Option<Arc<dyn Online>> {
    crate::platform::get().online().filter(|_| crate::settings::now().online_service)
}

/// Who may come to a match that needs a door for those still to come: with a code, or, where the
/// service is not used, from the local network.
pub fn usual_door() -> HostVis {
    if service().is_some_and(|s| s.opened()) { HostVis::Private } else { HostVis::Local }
}

/// Whether a match of this kind is on the platform's service.
pub fn on_service(vis: HostVis) -> bool {
    vis != HostVis::Local && service().is_some()
}

/// Several services as one: each match is on one of them. The first is the local network.
pub struct Several(pub Vec<Arc<dyn Online>>);

impl Several {
    /// Those that may be spoken with.
    fn open_ones(&self) -> impl Iterator<Item = &Arc<dyn Online>> {
        self.0.iter().filter(|o| o.opened())
    }

    fn one(&self, fits: impl Fn(&dyn Online) -> bool) -> Result<&dyn Online> {
        let found = self.0.iter().map(|o| &**o).find(|o| fits(*o)).with_context(|| tr!("online-no-service"))?;
        anyhow::ensure!(found.opened(), "{}", tr!("online-not-opened"));
        Ok(found)
    }

    fn of(&self, target: &Target) -> Result<&dyn Online> {
        // (what looks like nothing in particular may be the name of a computer in the network)
        self.one(|o| o.knows(target)).or_else(|e| if matches!(target, Target::Code(_)) { self.one(|o| o.caps().address) } else { Err(e) })
    }

    /// Where the match of this savegame was played: only there the others are the same people.
    fn as_before(&self, path: &Path) -> Result<&dyn Online> {
        let host = crate::savegame::network_host(path)?;
        self.one(|o| host.as_ref().map_or(o.caps().address, |h| o.knows_player(h)))
    }

    fn for_all_who(&self, vis: HostVis) -> Result<&dyn Online> {
        match vis {
            HostVis::Local => self.one(|o| o.caps().address),
            _ => self.one(|o| !o.caps().address),
        }
    }
}

impl Online for Several {
    fn caps(&self) -> Caps {
        self.0.iter().fold(Caps::default(), |c, o| c.and(o.caps()))
    }
    fn opened(&self) -> bool {
        self.0.iter().all(|o| o.opened())
    }
    fn knows(&self, target: &Target) -> bool {
        self.0.iter().any(|o| o.knows(target))
    }
    fn host_lobby(&self, map: &Path, vis: HostVis) -> Result<(HostLobby<DynLink>, HostMap)> {
        self.for_all_who(vis)?.host_lobby(map, vis)
    }
    fn host_show(&self, setup: Setup, vis: HostVis) -> Result<HostLobby<DynLink>> {
        self.for_all_who(vis)?.host_show(setup, vis)
    }
    fn host_closed(&self, path: &Path, setup: Setup, games: &[GameId]) -> Result<HostLobby<DynLink>> {
        self.as_before(path)?.host_closed(path, setup, games)
    }
    fn join_lobby(&self, target: &Target, book: Rulebook) -> Result<GuestSession<DynLink>> {
        self.of(target)?.join_lobby(target, book)
    }
    /// (who wants the service opens a room from the menu or through its launcher)
    fn host(&self, map: &Path) -> Result<(Session, u32)> {
        self.for_all_who(HostVis::Local)?.host(map)
    }
    fn join(&self, code: &str, book: Rulebook) -> Result<(Session, u32)> {
        self.of(&Target::Code(code.into()))?.join(code, book)
    }
    fn host_resume(&self, path: &Path, book: Rulebook) -> Result<(Session, u32)> {
        self.as_before(path)?.host_resume(path, book)
    }
    fn spectate(&self, target: &Target) -> Result<(Session, u32)> {
        self.of(target)?.spectate(target)
    }
    fn browser(&self) -> Browser {
        let mut all = self.open_ones().map(|o| o.browser());
        let first = all.next().unwrap_or_else(Browser::empty);
        first.with(all.collect())
    }
    fn ranked(&self, book: Rulebook, cancel: Arc<AtomicBool>, status: std::sync::mpsc::Sender<RankedStatus>) -> Result<(Session, u32)> {
        self.one(|o| o.caps().ranked)?.ranked(book, cancel, status)
    }
    fn mod_maps(&self) -> Vec<(String, PathBuf)> {
        self.open_ones().flat_map(|o| o.mod_maps()).collect()
    }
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
    /// Its own matches; `rooms` has those of the others, too.
    own: Vec<RoomEntry>,
    /// Those of other services.
    others: Vec<Browser>,
}

impl Browser {
    /// A browser fed by background work through `rx`; `stop` is set when
    /// it is dropped; `ops` takes friends actions (if the service has friends).
    pub fn new(rx: std::sync::mpsc::Receiver<BrowserMsg>, ops: Option<std::sync::mpsc::Sender<friends::Op>>, stop: Arc<AtomicBool>) -> Browser {
        Browser { rx, ops, stop, rooms: Vec::new(), error: None, loaded: false, friends: None, note: None, own: Vec::new(), others: Vec::new() }
    }

    /// One in which nothing is ever found.
    fn empty() -> Browser {
        let mut b = Browser::new(std::sync::mpsc::channel().1, None, Arc::default());
        b.loaded = true;
        b
    }

    /// With the matches, the friends and the troubles of these, too.
    fn with(mut self, others: Vec<Browser>) -> Browser {
        self.others = others;
        self
    }

    /// Ask for a friends action (the answer comes as `note`).
    pub fn friend_op(&self, op: friends::Op) {
        match (&self.ops, self.others.iter().find(|b| b.ops.is_some())) {
            (Some(o), _) => _ = o.send(op),
            (None, Some(b)) => b.friend_op(op),
            _ => {}
        }
    }

    /// Take the newest list.
    pub fn update(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                BrowserMsg::Rooms(Ok(l)) => {
                    self.own = l;
                    self.error = None;
                    self.loaded = true;
                }
                BrowserMsg::Rooms(Err(e)) => self.error = Some(e),
                BrowserMsg::Friends(v) => self.friends = Some(v),
                BrowserMsg::Note(n) => self.note = Some(n),
            }
        }
        self.rooms.clone_from(&self.own);
        for b in &mut self.others {
            b.update();
            self.rooms.extend_from_slice(&b.rooms);
            if b.friends.is_some() {
                self.friends.clone_from(&b.friends);
            }
            self.note = b.note.take().or(self.note.take());
        }
    }

    /// Everybody has answered, or cannot be asked.
    pub fn is_loaded(&self) -> bool {
        (self.loaded || self.error.is_some()) && self.others.iter().all(Browser::is_loaded)
    }

    /// Why the matches of one of them are not to be had now.
    pub fn trouble(&self) -> Option<&str> {
        self.error.as_deref().or_else(|| self.others.iter().find_map(Browser::trouble))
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
    pub use wusel_menu::world::Seen;

    /// What the player asks for on the friends screen.
    #[derive(Clone, Debug, PartialEq)]
    pub enum Op {
        /// A name or a friend code.
        Add(String),
        Answer(i64, bool),
        Remove(String),
        /// What friends see of us from now on ([`View::seen`]).
        Seen(Seen),
    }

    /// A friend as the screen shows them.
    #[derive(Clone, Debug, PartialEq)]
    pub struct Friend {
        pub name: String,
        pub online: bool,
        /// Online, but not to expect a quick answer from.
        pub away: bool,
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
        /// What friends see of us. `None`: the service has no such thing.
        pub seen: Option<Seen>,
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

/// A lesson of Settlers IV: its map lies in the folder with them.
fn is_lesson(path: &Path) -> bool {
    path.parent().and_then(|p| p.file_name()).is_some_and(|n| n.eq_ignore_ascii_case("tutorial"))
}

pub fn is_repeated() -> bool {
    let (across, down, _) = *REPEAT.lock().unwrap_or_else(|e| e.into_inner());
    across.max(1) * down.max(1) > 1
}

impl HostMap {
    pub fn open(path: &Path) -> Result<HostMap> {
        // (random maps of Settlers IV have no file)
        let format = wusel_catalog::format_of(path, &wusel_catalog::FORMATS);
        let data = MapData::open(format.map_or(GameId::S4, |f| f.game), path).map_err(anyhow::Error::msg)?;
        // some maps know their name, others have only that of the file
        let own = format.and_then(|f| (f.head)(path).ok()?.name);
        let title = own.unwrap_or_else(|| path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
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
        setup.language = crate::tr::language();
        setup.clock = crate::dates::on_the_wall();
        if let MapData::S4(map) = &*self.data
            && is_campaign_map(&self.path)
        {
            setup.set_campaign(map);
        }
        if !setup.campaign {
            for game in played_on(self.game()) {
                setup.set_changes(game, crate::options::numbers(game));
            }
            // (they also say which tribes there are to choose from)
            setup.set_options(crate::options::rules(self.game().rules()));
            setup.repeat_as_optioned();
            setup.look_beside(self.game(), &self.path).map_err(|e| anyhow::Error::msg(said(&e, &setup.language)))?;
        }
        Ok(setup)
    }

    pub fn lobby(&self, link: DynLink, host: &str) -> Result<HostLobby<DynLink>> {
        Ok(HostLobby::new(link, self.setup(host)?))
    }

    /// Begin the match as it is arranged.
    pub fn begin(&self, setup: &Setup) -> Result<Match> {
        self.begin_with(setup, seed())
    }

    /// The same, with this chance.
    pub fn begin_with(&self, setup: &Setup, seed: u64) -> Result<Match> {
        let mut setup = setup.clone();
        // those of this match, else the preset's as they are now; campaigns
        // have one preset for all their missions
        if setup.options.is_empty() || setup.campaign {
            setup.options = crate::options::rules(&[setup.rules()]);
        }
        let rules = setup.rules().into();
        wusel_options::settle(&mut setup.options, rules);
        // (what a script has fixed stays as it says)
        for (key, v) in setup.fixed_options().into_iter().filter(|_| !setup.campaign) {
            setup.options.iter_mut().filter(|o| o.0 == key).for_each(|o| o.1 = v);
        }
        let land = self.land(&setup.repeat)?;
        let network = !wusel_match::options::values_alone(&setup.options, setup.campaign);
        let begun = setup.begin(&*land, Some(&self.path), &rulebook(network)?, seed);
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
                g.tweaks.quarter_strength &= !is_campaign_map(&self.path) && !is_lesson(&self.path);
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

/// What the rules need from the installed games. `multiplayer`: which table of soldiers
/// Settlers IV has (`wusel_match::options::values_alone`).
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
