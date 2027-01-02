//! Transport abstraction: a star of peers around the host, reliable ordered
//! and unreliable datagrams.

pub type PeerId = u32;

/// Largest datagram payload.
pub const MAX_DATAGRAM: usize = 1100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetEvent {
    PeerJoined(PeerId),
    PeerLeft(PeerId),
    Data { peer: PeerId, data: Vec<u8> },
}

pub trait Transport {
    /// Send to one peer (guests only ever talk to the host).
    fn send(&mut self, peer: PeerId, reliable: bool, data: &[u8]);
    fn poll(&mut self) -> Vec<NetEvent>;
    /// Round-trip time to `peer` in milliseconds, if known.
    fn rtt_ms(&self, peer: PeerId) -> Option<u32>;
    /// By how many milliseconds that usually differs from one time to the next, if known.
    fn rtt_spread_ms(&self, _peer: PeerId) -> Option<u32> {
        None
    }
    /// Stable identity of `peer` (its account), the same after a reconnect.
    fn peer_identity(&self, _peer: PeerId) -> Option<String> {
        None
    }
    /// Display name of `peer`.
    fn peer_name(&self, _peer: PeerId) -> Option<String> {
        None
    }
    /// When the account of `peer` was made, or this machine's own (`None`): Unix time. 0: not known,
    /// or there are no accounts.
    fn since(&self, _peer: Option<PeerId>) -> i64 {
        0
    }
    /// Whether free-text chat may run here. Only private rooms (reachable
    /// by code or invite, never listed) carry chat; a public room has none.
    fn chat_allowed(&self) -> bool {
        false
    }
    /// The time that passes here is that of the clock. (In tests it often is not: an hour takes a
    /// second. Then nobody can say when something is done that another thread works at, so it is
    /// done when the next one asks.)
    fn real_time(&self) -> bool {
        true
    }
}

impl<T: Transport + ?Sized> Transport for Box<T> {
    fn send(&mut self, peer: PeerId, reliable: bool, data: &[u8]) {
        (**self).send(peer, reliable, data)
    }
    fn poll(&mut self) -> Vec<NetEvent> {
        (**self).poll()
    }
    fn rtt_ms(&self, peer: PeerId) -> Option<u32> {
        (**self).rtt_ms(peer)
    }
    fn rtt_spread_ms(&self, peer: PeerId) -> Option<u32> {
        (**self).rtt_spread_ms(peer)
    }
    fn peer_identity(&self, peer: PeerId) -> Option<String> {
        (**self).peer_identity(peer)
    }
    fn peer_name(&self, peer: PeerId) -> Option<String> {
        (**self).peer_name(peer)
    }
    fn since(&self, peer: Option<PeerId>) -> i64 {
        (**self).since(peer)
    }
    fn chat_allowed(&self) -> bool {
        (**self).chat_allowed()
    }
    fn real_time(&self) -> bool {
        (**self).real_time()
    }
}

/// What a multiplayer service adds to the datagrams: the code players join
/// with, admission to a continued game, reconnecting after a dropped link
/// and opening the continuation when the host is gone for good.
///
/// It only has to work while somebody calls [`Transport::poll`], every frame. While this machine has
/// no time for frames because it opens a match, another thread does so ([`crate::loading`]).
pub trait Link: Transport + std::any::Any + Send {
    /// Service events since the last call.
    fn take_events(&mut self) -> Vec<LinkEvent> {
        Vec::new()
    }
    /// Admit (or refuse) someone who knocked at a continued game.
    fn answer_knock(&mut self, _knock: &str, _admit: bool) {}
    /// Guest: the code of the game (from the host's roster), for reconnecting.
    fn set_code(&mut self, _code: Option<String>) {}
    /// Guest: connected to a host again (after a reconnect or a migration).
    fn host_back(&mut self) {}
    /// Guest: the host is gone for good, not just a dropped link.
    fn host_gone(&self) -> bool {
        false
    }
    /// Guest: try to reach the host again (called every frame while the
    /// host is lost and not gone).
    fn reconnect(&mut self) {}
    /// Guest, host gone: find the continuation of game `token` a successor
    /// opened and connect to it (its host then appears as `PeerJoined`), or
    /// return true when it is our `turn` (place in the line of successors,
    /// 0 = first) to open it ourselves. Called every frame.
    fn migrate(&mut self, _token: u64, _turn: usize) -> bool {
        false
    }
    /// Open the continuation of game `token` as its new host.
    fn host_continuation(&mut self, _token: u64, _max_players: u32) {}
    /// Host: the map as the list of matches shows it, whose it is, and how many
    /// places it has. Called every frame: only what is new goes anywhere.
    fn announce(&mut self, _map: &str, _game: wusel_match::GameId, _places: usize) {}
    /// Host: the games in the match as it is arranged now: they say which rules a guest needs
    /// (`release::stamp`). Called every frame, like `announce`.
    fn plays(&mut self, _games: &[wusel_match::GameId]) {}
    /// Host: people do not play here, they watch a replay together. For the list of matches;
    /// called every frame, like `announce` and before it.
    fn shows_replay(&mut self, _on: bool) {}
    /// Host: the rules of the match allow cheats. Like `shows_replay`.
    fn allows_cheats(&mut self, _on: bool) {}
    /// Peers connected now.
    fn peer_count(&self) -> usize;
    /// A rated match whose result is not reported yet.
    fn rated(&self) -> bool {
        false
    }
    /// Report the rated match's result (once): `won` for us, else a loss.
    fn report_result(&mut self, _won: bool) {}
    /// Our own identity and name on this link.
    fn identity(&self) -> Option<String> {
        None
    }
    fn name(&self) -> Option<String> {
        None
    }
    fn as_any(&self) -> &dyn std::any::Any;
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

/// Service events of a [`Link`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkEvent {
    /// The code players join this game with (host).
    Code(Option<String>),
    /// Somebody asks to enter a continued game: `answer_knock(knock, …)`.
    Knock { knock: String, identity: String, name: String },
}

/// The link a client session runs on.
pub type DynLink = Box<dyn Link>;

/// In-memory star network for tests: a hub with simulated latency.
pub mod loopback {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    struct Packet {
        from: PeerId,
        to: PeerId,
        due: u64,
        data: Vec<u8>,
    }

    #[derive(Default)]
    pub struct Hub {
        now: u64,
        queue: VecDeque<Packet>,
        events: Vec<(PeerId, NetEvent)>,
        pub latency_ms: u64,
        identities: std::collections::BTreeMap<PeerId, String>,
        /// When the accounts of the endpoints were made ([`Transport::since`]).
        pub since: std::collections::BTreeMap<PeerId, i64>,
        /// What they are called ([`Transport::peer_name`]).
        pub names: std::collections::BTreeMap<PeerId, String>,
        /// Endpoints whose traffic is dropped (simulated outage).
        pub cut: std::collections::BTreeSet<PeerId>,
        /// Simulate a public room (no chat).
        pub public: bool,
        /// See [`Transport::real_time`].
        pub real_time: bool,
    }

    impl Hub {
        pub fn new(latency_ms: u64) -> Rc<RefCell<Hub>> {
            Rc::new(RefCell::new(Hub {
                latency_ms,
                ..Default::default()
            }))
        }

        pub fn advance(&mut self, ms: u64) {
            self.now += ms;
            let now = self.now;
            let mut keep = VecDeque::new();
            while let Some(p) = self.queue.pop_front() {
                if p.due <= now {
                    self.events.push((
                        p.to,
                        NetEvent::Data {
                            peer: p.from,
                            data: p.data,
                        },
                    ));
                } else {
                    keep.push_back(p);
                }
            }
            self.queue = keep;
        }

        pub fn join(&mut self, host: PeerId, guest: PeerId) {
            self.events.push((host, NetEvent::PeerJoined(guest)));
        }

        /// `guest` connects under the account `identity` (both sides see a join).
        pub fn join_as(&mut self, host: PeerId, guest: PeerId, identity: &str) {
            self.identities.insert(guest, identity.to_string());
            self.events.push((host, NetEvent::PeerJoined(guest)));
            self.events.push((guest, NetEvent::PeerJoined(host)));
        }

        /// The link between `host` and `guest` times out (both sides see it).
        pub fn drop_link(&mut self, host: PeerId, guest: PeerId) {
            self.events.push((host, NetEvent::PeerLeft(guest)));
            self.events.push((guest, NetEvent::PeerLeft(host)));
            self.queue.retain(|p| p.from != guest && p.to != guest);
        }
    }

    pub struct Endpoint {
        pub id: PeerId,
        pub hub: Rc<RefCell<Hub>>,
    }

    impl Transport for Endpoint {
        fn send(&mut self, peer: PeerId, _reliable: bool, data: &[u8]) {
            assert!(
                data.len() <= MAX_DATAGRAM,
                "datagram too large: {}",
                data.len()
            );
            let mut h = self.hub.borrow_mut();
            if h.cut.contains(&self.id) || h.cut.contains(&peer) {
                return;
            }
            let due = h.now + h.latency_ms;
            h.queue.push_back(Packet {
                from: self.id,
                to: peer,
                due,
                data: data.to_vec(),
            });
        }

        fn poll(&mut self) -> Vec<NetEvent> {
            let mut h = self.hub.borrow_mut();
            let (mine, rest): (Vec<_>, Vec<_>) =
                h.events.drain(..).partition(|(to, _)| *to == self.id);
            h.events = rest;
            mine.into_iter().map(|(_, e)| e).collect()
        }

        fn peer_name(&self, peer: PeerId) -> Option<String> {
            self.hub.borrow().names.get(&peer).cloned()
        }

        fn rtt_ms(&self, _peer: PeerId) -> Option<u32> {
            Some(2 * self.hub.borrow().latency_ms as u32)
        }

        fn peer_identity(&self, peer: PeerId) -> Option<String> {
            self.hub.borrow().identities.get(&peer).cloned()
        }

        fn since(&self, peer: Option<PeerId>) -> i64 {
            self.hub.borrow().since.get(&peer.unwrap_or(self.id)).copied().unwrap_or(0)
        }

        fn chat_allowed(&self) -> bool {
            !self.hub.borrow().public
        }

        fn real_time(&self) -> bool {
            self.hub.borrow().real_time
        }
    }
}
