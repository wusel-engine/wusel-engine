//! Wire messages and fragmentation of large payloads into datagrams.

use crate::transport::MAX_DATAGRAM;
use wusel_match::Order;
use wusel_match::setup::{Setup, Wish};
use wusel_match::starts::No;
use serde::{Deserialize, Serialize};

pub const PROTOCOL: u32 = 17;

/// How the people at a machine of a room are doing.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Stand {
    #[default]
    There,
    /// Something is being read or fetched.
    Loading,
    /// Nobody has touched anything for a while.
    Away,
    /// Nothing has been heard from the machine lately; only the host tells.
    Lost,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Msg {
    // guest → host
    Hello {
        protocol: u32,
        game_version: String,
    },
    /// Orders with the players who give them: a machine may have several
    /// (split screen), and speaks only for its own.
    Commands {
        cmds: Vec<(u8, Order)>,
    },
    Hash {
        tick: u32,
        hash: u64,
        /// Hashes of the state's parts (see `Match::part_hashes`), to
        /// tell where a desync started.
        parts: Vec<u64>,
    },
    Progress {
        tick: u32,
    },
    // host → guest
    Welcome {
        /// Player number of each person at the guest's machine (0: watches).
        players: Vec<u8>,
        texture_set: u8,
        /// This connection's number in the roster's `members` (several
        /// people can share a seat).
        member: u32,
    },
    /// Commands (with their issuing player) to run at `tick`.
    Bundle {
        tick: u32,
        cmds: Vec<(u8, Order)>,
    },
    /// A full game state follows in fragments; resume after `tick`.
    SnapshotBegin {
        tick: u32,
        id: u32,
        parts: u32,
        size: u32,
    },
    SnapshotPart {
        id: u32,
        index: u32,
        data: Vec<u8>,
    },
    Kicked {
        reason: String,
    },
    // lobby (before the game starts)
    /// Guest → host: what a person at our machine wants.
    Wish(Wish),
    /// Either way: a chat line (host relays guests' lines to everybody).
    Chat {
        from: String,
        text: String,
    },
    /// Host → guest: the match as arranged so far ([`pack`]ed: with many
    /// places most of it repeats), and the guest's machine number in it.
    Lobby {
        machine: u32,
        setup: Vec<u8>,
    },
    /// Host → guests (in game): who plays which seat, so the guests can
    /// carry on with a new host if this one goes away.
    Roster(Roster),
    /// Guest → host: please pause/resume. Host → guests: the game is paused
    /// by player `by` (0 = running).
    Pause {
        on: bool,
        by: u8,
    },
    /// Host → guests: the host's values of the options that must be the
    /// same for every player (key, value); they apply on every machine for
    /// the rest of the game. Sent after `Welcome` and whenever they change.
    Options {
        values: Vec<(String, i32)>,
    },
    /// Either way: part `index` of `count` of a message too large for one
    /// datagram (an order for thousands of units); see `frames`/`Joiner`.
    Part {
        id: u32,
        index: u16,
        count: u16,
        data: Vec<u8>,
    },
    /// Host → guest: people choose where they begin. The land without
    /// anybody on it ([`crate::lobby::Land`], compressed), so that nobody
    /// needs the file of the map.
    Land(Vec<u8>),
    /// Host → guest: this person cannot begin there.
    NoStart {
        local: u8,
        why: No,
    },
    /// Either way: another message, compressed ([`frames`] does that with
    /// large ones, such as the orders of a hundred players in one tick).
    Packed(Vec<u8>),
    /// Guest → host, again and again while people arrange the match: how
    /// this machine is doing, and that it still is there.
    Stand(Stand),
    /// Host → guests, when it changes: how all others are doing, and that
    /// the host is looking for something else to play.
    Stands {
        chooses: bool,
        stands: Vec<(u32, Stand)>,
    },
}

/// Also the head of network savegames: a change of its layout needs the
/// old one kept as `RosterV<n>` and tried on loading (`roster_layout_is_kept`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Roster {
    /// Identifies this game; a migrated room carries it in its metadata.
    pub token: u64,
    /// The host's player number and identity.
    pub host: u8,
    pub host_identity: Option<String>,
    /// Every seat taken so far: (player, peer identity).
    pub seats: Vec<(u8, String)>,
    /// Players connected right now (guests only).
    pub connected: Vec<u8>,
    /// Seats nobody has taken yet.
    pub free: Vec<u8>,
    pub room_code: Option<String>,
    pub texture_set: u8,
    /// People at connected guests in order: (member number, player,
    /// identity). A seat may have several people and a guest several players,
    /// so a host migration goes by member, not by player.
    pub members: Vec<(u32, u8, String)>,
    /// Players who join a full game share a seat with somebody.
    pub archon: bool,
}

/// The roster as saved by 0.2.41 and older (`.s4mp` files).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RosterV1 {
    pub token: u64,
    pub host: u8,
    pub host_identity: Option<String>,
    pub seats: Vec<(u8, String)>,
    pub connected: Vec<u8>,
    pub free: Vec<u8>,
    pub room_code: Option<String>,
    pub texture_set: u8,
}

impl From<RosterV1> for Roster {
    fn from(r: RosterV1) -> Roster {
        Roster {
            token: r.token,
            host: r.host,
            host_identity: r.host_identity,
            seats: r.seats,
            connected: r.connected,
            free: r.free,
            room_code: r.room_code,
            texture_set: r.texture_set,
            members: Vec::new(),
            archon: false,
        }
    }
}

/// The setup of a match as [`Msg::Lobby`] carries it.
pub fn pack(s: &Setup) -> Vec<u8> {
    compress(&bincode::serialize(s).expect("encode setup"))
}

pub fn unpack(data: &[u8]) -> Option<Setup> {
    bincode::deserialize(&inflate(data)?).ok()
}

/// Of a message that is not a game state.
fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    miniz_oxide::inflate::decompress_to_vec_with_limit(data, MAX_MESSAGE).ok()
}

/// More bytes than any message has, unpacked.
const MAX_MESSAGE: usize = 64 << 20;
/// From this size on it is worth trying to make a message smaller.
const WORTH: usize = 200;

pub fn encode(m: &Msg) -> Vec<u8> {
    bincode::serialize(m).expect("encode message")
}

pub fn decode(b: &[u8]) -> Option<Msg> {
    bincode::deserialize(b).ok()
}

/// The datagrams of a message: itself, or compressed, or `Msg::Part`s when
/// it is too large for one (they need a reliable, ordered link).
pub fn frames(m: &Msg) -> Vec<Vec<u8>> {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    let mut bytes = encode(m);
    let small = matches!(m, Msg::SnapshotPart { .. } | Msg::Lobby { .. } | Msg::Land(_));
    if bytes.len() >= WORTH && !small {
        let packed = encode(&Msg::Packed(compress(&bytes)));
        if packed.len() < bytes.len() {
            bytes = packed;
        }
    }
    if bytes.len() <= MAX_DATAGRAM {
        return vec![bytes];
    }
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let chunks: Vec<&[u8]> = bytes.chunks(PART).collect();
    let count = chunks.len() as u16;
    chunks
        .into_iter()
        .enumerate()
        .map(|(i, c)| encode(&Msg::Part { id, index: i as u16, count, data: c.to_vec() }))
        .collect()
}

/// Puts `Msg::Part`s back together, per sending peer.
#[derive(Default)]
pub struct Joiner {
    open: std::collections::BTreeMap<crate::transport::PeerId, (u32, u16, Vec<u8>)>,
}

impl Joiner {
    /// A datagram from `peer`: the message, once it is complete.
    pub fn push(&mut self, peer: crate::transport::PeerId, data: &[u8]) -> Option<Msg> {
        match self.join(peer, data)? {
            Msg::Packed(data) => decode(&inflate(&data)?),
            m => Some(m),
        }
    }

    fn join(&mut self, peer: crate::transport::PeerId, data: &[u8]) -> Option<Msg> {
        match decode(data)? {
            Msg::Part { id, index, count, data } => {
                let e = self.open.entry(peer).or_insert((id, 0, Vec::new()));
                if e.0 != id || e.1 != index {
                    // a lost or new message: only a first part starts one
                    *e = (id, 0, Vec::new());
                    if index != 0 {
                        return None;
                    }
                }
                e.1 += 1;
                e.2.extend_from_slice(&data);
                if e.1 < count {
                    return None;
                }
                let (_, _, whole) = self.open.remove(&peer)?;
                decode(&whole)
            }
            m => Some(m),
        }
    }

    /// Forget what `peer` had begun to send (it left).
    pub fn forget(&mut self, peer: crate::transport::PeerId) {
        self.open.remove(&peer);
    }
}

/// Bytes of snapshot data per fragment (fits a datagram with framing).
pub const PART: usize = MAX_DATAGRAM - 32;

pub fn compress(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec(data, 6)
}

/// More bytes than any game state has.
const MAX_RAW: usize = 1 << 30;

/// `None`: damaged, or far larger than anything we pack.
pub fn decompress(data: &[u8]) -> Option<Vec<u8>> {
    miniz_oxide::inflate::decompress_to_vec_with_limit(data, MAX_RAW).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Network savegames start with a [`Roster`]: its encoding must not
    /// change silently. When this fails, keep the old struct as the next
    /// `RosterV<n>`, try it in `savegame::load_network`, then update the bytes.
    #[test]
    fn roster_layout_is_kept() {
        let r = Roster {
            token: 7,
            host: 1,
            host_identity: Some("h".into()),
            seats: vec![(2, "g".into())],
            connected: vec![2],
            free: vec![3],
            room_code: None,
            texture_set: 2,
            members: vec![(5, 2, "g".into())],
            archon: true,
        };
        let b = bincode::serialize(&r).unwrap();
        let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
        assert_eq!(
            hex,
            "07000000000000000101010000000000000068010000000000000002010000000000000067010000000000000002\
             010000000000000003000201000000000000000500000002010000000000000067\
             01",
            "the saved roster layout changed"
        );
        assert_eq!(bincode::deserialize::<Roster>(&b).unwrap(), r);
    }
}

#[cfg(test)]
mod part_tests {
    use super::*;

    #[test]
    fn large_messages_travel_in_parts() {
        // (numbers that do not repeat, or they would be packed into one datagram)
        let ids: Vec<u32> = (0..2500u32).map(|i| i.wrapping_mul(0x9e37_79b1).rotate_left(i % 31)).collect();
        let m = Msg::Commands {
            cmds: vec![(1, Order::S4(wusel_game::game::Command::MoveUnits { player: 1, ids, to: wusel_game::grid::Pos::new(3, 4), flags: 0 }))],
        };
        let f = frames(&m);
        assert!(f.len() > 1);
        assert!(f.iter().all(|d| d.len() <= MAX_DATAGRAM));
        let mut j = Joiner::default();
        let small = encode(&Msg::Progress { tick: 5 });
        // another peer's message in between does not disturb it
        let mut got = None;
        for (i, d) in f.iter().enumerate() {
            if i == 1 {
                assert_eq!(j.push(9, &small), Some(Msg::Progress { tick: 5 }));
            }
            let r = j.push(7, d);
            assert_eq!(r.is_some(), i == f.len() - 1);
            got = got.or(r);
        }
        assert_eq!(got, Some(m.clone()));
        // a message cut short is dropped, the next one comes through whole
        let mut j = Joiner::default();
        assert_eq!(j.push(7, &f[0]), None);
        for d in frames(&m) {
            got = j.push(7, &d);
        }
        assert_eq!(got, Some(m));
        assert_eq!(frames(&Msg::Progress { tick: 1 }).len(), 1);
    }

    /// The orders of a hundred players in one tick look much alike.
    #[test]
    fn what_repeats_travels_packed() {
        let flag = |p: u8| Order::S2(wusel_s2::commands::Command::SetFlag { at: wusel_s2::geometry::Pt::new(100 + u16::from(p), 7) });
        let m = Msg::Bundle { tick: 9, cmds: (1..=100).map(|p| (p, flag(p))).collect() };
        let f = frames(&m);
        assert!(f.len() == 1 && f[0].len() * 2 < encode(&m).len(), "{} of {}", f[0].len(), encode(&m).len());
        assert_eq!(Joiner::default().push(3, &f[0]), Some(m));
        // damage is no message, and no panic
        assert_eq!(Joiner::default().push(3, &f[0][..f[0].len() / 2]), None);
        assert_eq!(Joiner::default().push(3, &encode(&Msg::Packed(vec![1, 2, 3]))), None);
    }
}
