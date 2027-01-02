//! Multiplayer over the local network and direct addresses (no server):
//! the host opens a UDP port (47625 or the next free one), guests find the
//! game on the local network or type the host's address (`host[:port]`).
//! Free-text chat is on: these games are among people who know each other.

use crate::online::{self, Browser, BrowserMsg, Caps, HostMap, HostVis, Online, RoomEntry, Target, VERSION};
use crate::session::Session;
use anyhow::{Context, Result, bail};
use std::net::{SocketAddr, ToSocketAddrs};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};
use wusel_match::{GameId, Rulebook};
use wusel_match::setup::Setup;
use wusel_net::lobby::HostLobby;
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::transport::{DynLink, Link};
use wusel_net::udp::{Advert, ConnectError, DEFAULT_PORT, UdpGuest, UdpHost, UdpTransport};

/// How long joining waits for the host's answer.
const CONNECT: Duration = Duration::from_secs(10);
/// … and then for the match, from when the host has it itself.
const STATE: Duration = Duration::from_secs(60);

pub struct Lan;

/// This player's identity on the network: a random id kept in the user
/// directory, so a reconnect (also after a restart) gets the seat back. A second
/// program with the same directory is another player.
pub fn identity() -> String {
    match wusel_formats::home::instance() {
        1 => identity_kept(),
        n => format!("{}-{n}", identity_kept()),
    }
}

fn identity_kept() -> String {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(|| {
        let path = crate::paths::user_dir().join("player-id");
        if let Ok(s) = std::fs::read_to_string(&path) {
            let s = s.trim().to_string();
            if s.len() >= 8 {
                return s;
            }
        }
        let id = format!("{:016x}", rand::random::<u64>());
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&path, &id);
        id
    })
    .clone()
}

fn name() -> String {
    crate::platform::own_name()
}

/// Whether this looks like an address and not like a code. The bare name of a computer looks like
/// neither.
pub fn is_address(text: &str) -> bool {
    let t = text.trim();
    t.contains(['.', ':', '[']) || t.eq_ignore_ascii_case("localhost")
}

/// `host[:port]` (the default port when none is given) as an address.
pub fn resolve(text: &str) -> Result<SocketAddr> {
    let t = text.trim();
    anyhow::ensure!(!t.is_empty(), "type the host's address");
    if let Ok(a) = t.parse::<SocketAddr>() {
        return Ok(a);
    }
    let with_port = if t.rsplit_once(':').is_some_and(|(h, p)| !h.contains(':') && p.parse::<u16>().is_ok()) {
        t.to_string()
    } else if t.starts_with('[') || !t.contains(':') {
        format!("{t}:{DEFAULT_PORT}")
    } else {
        // a bare IPv6 address
        format!("[{t}]:{DEFAULT_PORT}")
    };
    with_port
        .to_socket_addrs()
        .with_context(|| format!("unknown address {t}"))?
        .next()
        .with_context(|| format!("unknown address {t}"))
}

fn bind(advert: Option<Advert>) -> Result<UdpTransport> {
    // 0: the default port, else the next free one of its range
    let mut t = UdpHost::bind(0, &name(), &identity()).context("opening the game's network port")?;
    t.set_advert(advert);
    log::info!("hosting on UDP port {} ({})", t.local_port(), t.code());
    Ok(t)
}

fn connect(target: &Target) -> Result<UdpTransport> {
    let addr = match target {
        Target::Code(c) => resolve(c)?,
        Target::Room { id, .. } => resolve(id)?,
    };
    log::info!("joining {addr}");
    UdpGuest::connect(addr, &name(), &identity(), CONNECT).map_err(|e| match e {
        // (as it is: there is a way out)
        ConnectError::Other(other) => anyhow::Error::new(other),
        e => anyhow::anyhow!("{e}"),
    })
}

impl Online for Lan {
    fn caps(&self) -> Caps {
        Caps { address: true, ..Caps::default() }
    }

    fn knows(&self, target: &Target) -> bool {
        match target {
            Target::Code(c) => is_address(c),
            Target::Room { id, .. } => id.parse::<SocketAddr>().is_ok(),
        }
    }

    /// (see [`identity`])
    fn knows_player(&self, identity: &str) -> bool {
        let kept = identity.split('-').next().unwrap_or(identity);
        kept.len() == 16 && kept.bytes().all(|b| b.is_ascii_hexdigit())
    }

    fn host_lobby(&self, map: &Path, _vis: HostVis) -> Result<(HostLobby<DynLink>, HostMap)> {
        let map = HostMap::open(map)?;
        let setup = map.setup(&name())?;
        let most = setup.places.len().min(255) as u8;
        let t = bind(Some(Advert { name: name(), map: map.title.clone(), players: 1, game: setup.rules(), max_players: most }))?;
        let lobby = HostLobby::new(Box::new(t) as DynLink, setup);
        Ok((lobby, map))
    }

    fn host_show(&self, setup: Setup, _vis: HostVis) -> Result<HostLobby<DynLink>> {
        let max_players = online::WATCHERS as u8;
        let mut t = bind(Some(Advert { name: name(), map: setup.title(), players: 1, game: setup.map.game, max_players }))?;
        t.shows_replay(true);
        Ok(HostLobby::new(Box::new(t) as DynLink, setup))
    }

    fn host_closed(&self, _path: &Path, setup: Setup, _games: &[GameId]) -> Result<HostLobby<DynLink>> {
        let t = bind(Some(Advert { name: name(), map: setup.title(), players: 1, game: setup.map.game, max_players: u8::MAX }))?;
        Ok(HostLobby::new(Box::new(t) as DynLink, setup))
    }

    fn join_lobby(&self, target: &Target, book: Rulebook) -> Result<GuestSession<DynLink>> {
        let t = connect(target)?;
        let host = t.host_peer().context("not connected")?;
        Ok(GuestSession::new(Box::new(t) as DynLink, host, VERSION, book))
    }

    fn host(&self, map: &Path) -> Result<(Session, u32)> {
        let map = HostMap::open(map)?;
        let game = map.begin_open()?;
        let players = game.players().max(1);
        let t = bind(Some(Advert { name: name(), map: map.title.clone(), players: 1, game: map.game(), max_players: players }))?;
        let mut host = Host::new(Box::new(t) as DynLink, game, 1, (2..=players).collect());
        host.name = name();
        host.identity = Some(identity());
        host.set_ring(crate::keyring::ring());
        host.texture_set = map.texture_set();
        Ok((Session::Host(Box::new(host)), u32::from(map.texture_set())))
    }

    fn join(&self, code: &str, book: Rulebook) -> Result<(Session, u32)> {
        let t = connect(&Target::Code(code.to_string()))?;
        let host = t.host_peer().context("not connected")?;
        let mut g = GuestSession::new(Box::new(t) as DynLink, host, VERSION, book);
        g.set_ring(crate::keyring::ring());
        let mut deadline = Instant::now() + STATE;
        while g.game.is_none() {
            anyhow::ensure!(Instant::now() < deadline, "timed out waiting for the game state");
            g.poll();
            if g.host_loads() {
                deadline = Instant::now() + STATE;
            }
            online::fit_rules(&mut g);
            if let Some(other) = &g.other {
                return Err(anyhow::Error::new(other.clone()));
            }
            if let Some(r) = &g.kicked {
                bail!("kicked: {r}");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        log::info!("joined as player {}", g.player);
        let ts = g.texture_set as u32;
        Ok((Session::Guest(Box::new(g)), ts))
    }

    fn host_resume(&self, path: &Path, book: Rulebook) -> Result<(Session, u32)> {
        let (saved, roster) = crate::savegame::load_network(path, book)?;
        saved.begins();
        let texture_set = saved.texture_set;
        let t = bind(Some(Advert { name: name(), map: String::new(), players: 1, game: saved.game.games()[0], max_players: (roster.seats.len() + 1) as u8 }))?;
        let id = identity();
        let mut host = Host::resume(Box::new(t) as DynLink, saved.game, &roster, Some(&id));
        host.game.set_crew(saved.crew);
        if saved.desk.again {
            host.set_options(crate::options::session_rules_again(&host.game));
        }
        host.name = name();
        host.set_ring(crate::keyring::ring());
        log::info!("resuming {} as player {} (paused until everybody is back, or P)", path.display(), host.player);
        Ok((Session::Host(Box::new(host)), texture_set))
    }

    /// Games on the local network, refreshed every second.
    fn browser(&self) -> Browser {
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let st = stop.clone();
        let _ = std::thread::Builder::new().name("lan-games".into()).spawn(move || {
            let mut b = match wusel_net::udp::discovery::LanBrowser::new() {
                Ok(b) => b,
                Err(e) => {
                    let _ = tx.send(BrowserMsg::Rooms(Err(format!("{e}"))));
                    return;
                }
            };
            let mut last = Instant::now() - Duration::from_secs(10);
            while !st.load(std::sync::atomic::Ordering::Relaxed) {
                let games = b.poll();
                if last.elapsed() >= Duration::from_millis(500) {
                    last = Instant::now();
                    let rooms = games
                        .iter()
                        .map(|g| RoomEntry {
                            id: g.addr.to_string(),
                            name: g.advert.name.clone(),
                            map: g.advert.map.clone(),
                            game: g.advert.game,
                            players: g.advert.players as u32,
                            max_players: g.advert.max_players as u32,
                            version: g.release.version.clone(),
                            release: Some(g.release.clone()),
                            modded: false,
                            language: None,
                            friends: false,
                            lan: true,
                            watchable: false,
                            replay: g.replay,
                            cheats: g.cheats,
                            people: Vec::new(),
                        })
                        .collect();
                    if tx.send(BrowserMsg::Rooms(Ok(rooms))).is_err() {
                        return;
                    }
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        Browser::new(rx, None, stop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(resolve("127.0.0.1").unwrap(), format!("127.0.0.1:{DEFAULT_PORT}").parse().unwrap());
        assert_eq!(resolve(" 10.0.0.5:5000 ").unwrap(), "10.0.0.5:5000".parse().unwrap());
        assert_eq!(resolve("::1").unwrap(), format!("[::1]:{DEFAULT_PORT}").parse().unwrap());
        assert_eq!(resolve("[::1]:7").unwrap(), "[::1]:7".parse().unwrap());
        assert!(resolve("").is_err());
    }

    /// What is typed to join a match, and what a savegame or a list says of one.
    #[test]
    fn what_is_ours() {
        let code = |c: &str| Lan.knows(&Target::Code(c.into()));
        assert!(["127.0.0.1", " 10.0.0.5:5000 ", "::1", "[::1]:7", "anna.example.org", "LocalHost"].into_iter().all(code));
        assert!(!["K7QM3X", "k7q-m3x", "anna-pc", ""].into_iter().any(code));
        let room = |id: &str| Lan.knows(&Target::Room { id: id.into(), secret: None });
        assert!(room("192.168.0.5:47625") && room("[fe80::1]:47626") && !room("k3x9q2m7ab") && !room("b.example.org/k3x9q2m7ab"));
        assert!(Lan.knows_player("0123456789abcdef") && Lan.knows_player("0123456789abcdef-2") && !Lan.knows_player("4711"));
    }
}
