// SPDX-License-Identifier: GPL-3.0-or-later

//! A machine that opens a match looks at nothing else meanwhile: seconds on a computer, a minute and
//! more on an old phone. Nobody shall take it for gone because of that, and nobody shall begin
//! without it.
//!
//! - **Signs of life.** All links only work while somebody asks them, every frame. While a machine
//!   loads, another thread does ([`Loading`]): answers and what others have sent go their way, and
//!   what comes in is kept for later. So the usual time after which a link is dead can stay short.
//! - **Everybody knows.** Through the same thread a guest says again and again that it is loading
//!   (`Msg::Stand`), and a host that all wait for it (`Msg::Waits`). Guests hear that in the room, as
//!   soon as the host begins, and long before they have the match ([`GuestSession::match_comes`]).
//! - **The match waits** at the host's: it stands still until everybody has loaded, at most for
//!   [`PATIENCE`] ([`Host::loads`]), or until the host does not want to wait any longer
//!   ([`Host::go_on_without`]). Whoever comes later catches up; the computer does not play for them.
//!   The same holds for those who come back and those who join a match that runs.
//! - **Gone** is only who gives no signs of life, as ever.
//!
//! `load` goes before the long work and `loaded` behind it, for all that have a link: [`Host`],
//! [`GuestSession`] and [`HostLobby`]. In between the session has a link that hears nothing.

use crate::lobby::{BEAT, HOST, HostLobby};
use crate::lockstep::{GuestSession, Host};
use crate::msg::{Msg, Stand, encode};
use crate::transport::{DynLink, Link, LinkEvent, NetEvent, PeerId, Transport};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use wusel_match::GameId;

/// So long a match waits for somebody who is still loading it.
pub const PATIENCE: Duration = Duration::from_secs(120);
/// The first protocol whose guests say in a match that they are loading it, and that they are done.
pub(crate) const PROTOCOL: u32 = 25;
/// The link is looked after about as often as with every picture.
const EVERY: Duration = Duration::from_millis(20);
/// A machine that has not come back by then hangs. The others shall see it as what it is.
const MOST: Duration = Duration::from_secs(600);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A link while its machine has no time for it.
struct Served {
    link: DynLink,
    /// What has come in, for later.
    heard: Vec<NetEvent>,
    /// Who is connected, and what they are told.
    peers: Vec<PeerId>,
    word: Option<Vec<u8>>,
    told: Instant,
    /// A guest looks for its host if that one is lost.
    guest: bool,
}

impl Served {
    fn tell(&mut self, to: Option<PeerId>) {
        let Some(word) = &self.word else { return };
        for peer in self.peers.iter().filter(|p| to.is_none_or(|to| to == **p)) {
            self.link.send(*peer, true, word);
        }
    }

    fn serve(&mut self) {
        for event in self.link.poll() {
            match event {
                NetEvent::PeerJoined(peer) => {
                    self.peers.push(peer);
                    self.tell(Some(peer));
                }
                NetEvent::PeerLeft(peer) => self.peers.retain(|p| *p != peer),
                NetEvent::Data { .. } => {}
            }
            self.heard.push(event);
        }
        if self.guest && self.peers.is_empty() && !self.link.host_gone() {
            self.link.reconnect();
        }
        if self.told.elapsed() >= BEAT {
            self.told = Instant::now();
            self.tell(None);
        }
    }
}

struct Shared {
    /// Empty when it is over.
    served: Mutex<Option<Served>>,
    over: Mutex<bool>,
    news: Condvar,
}

impl Shared {
    fn work(&self) {
        let begun = Instant::now();
        loop {
            if let Some(served) = lock(&self.served).as_mut() {
                served.serve();
            }
            let waited = self.news.wait_timeout_while(lock(&self.over), EVERY, |over| !*over);
            if *waited.unwrap_or_else(PoisonError::into_inner).0 {
                return;
            }
            if begun.elapsed() >= MOST {
                log::warn!("loading takes more than {} s: the link is left alone", MOST.as_secs());
                return;
            }
        }
    }
}

/// As long as this lives, another thread looks after a session's link: see `load` and `loaded` of the
/// sessions. Dropped without `loaded` (the match did not open), the link goes with its session.
#[must_use]
pub struct Loading {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Loading {
    fn begin(link: &mut DynLink, peers: Vec<PeerId>, word: Option<Msg>, guest: bool) -> Loading {
        let shared = Arc::new(Shared { served: Mutex::new(None), over: Mutex::new(false), news: Condvar::new() });
        let real = std::mem::replace(link, Box::new(Away(shared.clone())));
        let mut served = Served { link: real, heard: Vec::new(), peers, word: word.map(|w| encode(&w)), told: Instant::now(), guest };
        served.tell(None);
        *lock(&shared.served) = Some(served);
        let of_thread = shared.clone();
        let thread = std::thread::Builder::new().name("net-loading".into()).spawn(move || of_thread.work());
        let thread = thread.inspect_err(|e| log::warn!("no thread for the link while the match loads: {e}")).ok();
        Loading { shared, thread }
    }

    fn stop(&mut self) {
        *lock(&self.shared.over) = true;
        self.shared.news.notify_all();
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            log::warn!("the link's thread has failed while the match was loading");
        }
    }

    /// The session gets its link back, and what has come in meanwhile.
    fn end(mut self, link: &mut DynLink) -> Vec<NetEvent> {
        self.stop();
        let served = lock(&self.shared.served).take();
        served.map_or_else(Vec::new, |s| {
            *link = s.link;
            s.heard
        })
    }
}

impl Drop for Loading {
    fn drop(&mut self) {
        self.stop();
    }
}

/// What a session has instead of its link while that is looked after elsewhere: it knows the same
/// and sends as ever, but hears nothing.
struct Away(Arc<Shared>);

impl Away {
    fn with<R>(&self, or: R, f: impl FnOnce(&mut DynLink) -> R) -> R {
        match lock(&self.0.served).as_mut() {
            Some(served) => f(&mut served.link),
            None => or,
        }
    }
}

impl Transport for Away {
    fn send(&mut self, peer: PeerId, reliable: bool, data: &[u8]) {
        self.with((), |l| l.send(peer, reliable, data));
    }
    fn poll(&mut self) -> Vec<NetEvent> {
        Vec::new()
    }
    fn rtt_ms(&self, peer: PeerId) -> Option<u32> {
        self.with(None, |l| l.rtt_ms(peer))
    }
    fn rtt_spread_ms(&self, peer: PeerId) -> Option<u32> {
        self.with(None, |l| l.rtt_spread_ms(peer))
    }
    fn peer_identity(&self, peer: PeerId) -> Option<String> {
        self.with(None, |l| l.peer_identity(peer))
    }
    fn peer_name(&self, peer: PeerId) -> Option<String> {
        self.with(None, |l| l.peer_name(peer))
    }
    fn since(&self, peer: Option<PeerId>) -> i64 {
        self.with(0, |l| l.since(peer))
    }
    fn chat_allowed(&self) -> bool {
        self.with(false, |l| l.chat_allowed())
    }
    fn real_time(&self) -> bool {
        self.with(true, |l| l.real_time())
    }
}

impl Link for Away {
    fn take_events(&mut self) -> Vec<LinkEvent> {
        // (they wait at the link)
        Vec::new()
    }
    fn answer_knock(&mut self, knock: &str, admit: bool) {
        self.with((), |l| l.answer_knock(knock, admit));
    }
    fn set_code(&mut self, code: Option<String>) {
        self.with((), |l| l.set_code(code));
    }
    fn announce(&mut self, map: &str, game: GameId, places: usize) {
        self.with((), |l| l.announce(map, game, places));
    }
    fn plays(&mut self, games: &[GameId]) {
        self.with((), |l| l.plays(games));
    }
    fn shows_replay(&mut self, on: bool) {
        self.with((), |l| l.shows_replay(on));
    }
    fn allows_cheats(&mut self, on: bool) {
        self.with((), |l| l.allows_cheats(on));
    }
    fn peer_count(&self) -> usize {
        self.with(0, |l| l.peer_count())
    }
    fn rated(&self) -> bool {
        self.with(false, |l| l.rated())
    }
    fn report_result(&mut self, won: bool) {
        self.with((), |l| l.report_result(won));
    }
    fn identity(&self) -> Option<String> {
        self.with(None, |l| l.identity())
    }
    fn name(&self) -> Option<String> {
        self.with(None, |l| l.name())
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Host<DynLink> {
    /// The match is being opened here, and this machine has time for nothing else until
    /// [`Host::loaded`].
    pub fn load(&mut self) -> Loading {
        // (first of all: the match itself is on its way for a while)
        let word = self.loads_itself();
        self.broadcast(&word);
        // (the guests get all of it now, so that everybody loads it at the same time)
        self.tell_roster_now();
        self.send_packed(true);
        Loading::begin(&mut self.transport, self.guests.keys().copied().collect(), Some(word), false)
    }

    pub fn loaded(&mut self, loading: Loading) {
        self.early.extend(loading.end(&mut self.transport));
        self.has_loaded();
    }
}

impl GuestSession<DynLink> {
    /// See [`Host::load`].
    pub fn load(&mut self) -> Loading {
        let host = Some(self.host).filter(|_| !self.host_lost);
        Loading::begin(&mut self.transport, host.into_iter().collect(), Some(Msg::Stand(Stand::Loading)), true)
    }

    pub fn loaded(&mut self, loading: Loading) {
        self.early.extend(loading.end(&mut self.transport));
        self.has_loaded = true;
    }
}

impl HostLobby<DynLink> {
    /// See [`Host::load`]: the match is being made, or a replay opened.
    pub fn load(&mut self) -> Loading {
        self.stand(Stand::Loading, self.chooses());
        self.tell_stands();
        let peers = self.peers();
        let player = self.setup.players_of(HOST).into_iter().find(|p| *p > 0).unwrap_or(0);
        let word = self.show.is_none().then(|| Msg::Waits { players: vec![player], ms: 0 });
        Loading::begin(&mut self.transport, peers, word, false)
    }

    pub fn loaded(&mut self, loading: Loading) {
        self.early.extend(loading.end(&mut self.transport));
        self.stand(Stand::There, self.chooses());
    }
}

/// Does `work` on another thread, and looks after `link` until it is done.
pub(crate) fn meanwhile<T: Transport, R: Send>(link: &mut T, heard: &mut Vec<NetEvent>, work: impl Fn() -> R + Sync) -> R {
    std::thread::scope(|s| {
        // (as much room as the first thread of a program usually has)
        let worker = std::thread::Builder::new().name("net-reading".into()).stack_size(8 << 20);
        let Ok(thread) = worker.spawn_scoped(s, &work) else { return work() };
        while !thread.is_finished() {
            heard.extend(link.poll());
            std::thread::sleep(EVERY / 10);
        }
        thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}
