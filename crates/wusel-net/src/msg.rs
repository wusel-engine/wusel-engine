//! Wire messages and fragmentation of large payloads into datagrams.

use crate::transport::MAX_DATAGRAM;
use wusel_game::game::Command;
use serde::{Deserialize, Serialize};

pub const PROTOCOL: u32 = 9;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Msg {
    // guest → host
    Hello {
        protocol: u32,
        game_version: String,
    },
    Commands {
        cmds: Vec<Command>,
    },
    Hash {
        tick: u32,
        hash: u64,
        /// Hashes of the state's parts (see `lockstep::HASH_PARTS`), to
        /// tell where a desync started.
        parts: Vec<u64>,
    },
    Progress {
        tick: u32,
    },
    // host → guest
    Welcome {
        player: u8,
        texture_set: u8,
        /// This connection's number in the roster's `members` (several
        /// players can share a seat: archon mode).
        member: u32,
    },
    /// Commands (with their issuing player) to run at `tick`.
    Bundle {
        tick: u32,
        cmds: Vec<(u8, Command)>,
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
    /// Guest → host: my tribe choice (0..4).
    SetTribe {
        tribe: u8,
    },
    /// Guest → host: move me to seat `player` (archon mode: also a seat
    /// another human already plays, whose tribe we then share).
    SetSeat {
        player: u8,
    },
    /// Either way: a chat line (host relays guests' lines to everybody).
    Chat {
        from: String,
        text: String,
    },
    /// Host → guests: the lobby as it is now.
    Lobby(LobbyState),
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
    /// Connected guests in order: (member number, player, identity). A
    /// seat may have several (archon mode), so a host migration goes by
    /// member, not by player.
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

pub fn encode(m: &Msg) -> Vec<u8> {
    bincode::serialize(m).expect("encode message")
}

pub fn decode(b: &[u8]) -> Option<Msg> {
    bincode::deserialize(b).ok()
}

/// Bytes of snapshot data per fragment (fits a datagram with framing).
pub const PART: usize = MAX_DATAGRAM - 32;

pub fn compress(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec(data, 6)
}

pub fn decompress(data: &[u8]) -> Option<Vec<u8>> {
    miniz_oxide::inflate::decompress_to_vec(data).ok()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct LobbyState {
    pub map: String,
    pub slots: Vec<LobbySlot>,
    /// Start resources on maps without settlers: 1 few, 2 medium, 3 many.
    pub resources: u8,
    /// Archon mode: several players may share a seat (one tribe, each
    /// with their own view and selection).
    pub archon: bool,
    /// A campaign mission played together: everybody shares seat 1, the
    /// other seats are the mission's own computer players.
    pub campaign: bool,
    /// Campaign difficulty: 0 easy, 1 hard.
    pub difficulty: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LobbySlot {
    /// Player number 1..8.
    pub player: u8,
    /// Who takes it ("" = free).
    pub name: String,
    pub tribe: u8,
    /// The map fixes this slot's tribe.
    pub fixed: bool,
    /// Team (alliance) 1..N, chosen by the host.
    pub team: u8,
    /// Computer player level (0 = none/human, 1 easy, 2 normal, 3 hard).
    pub ai: u8,
    /// Further players sharing this seat (archon mode).
    pub partners: Vec<String>,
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
