//! Wire messages and fragmentation of large payloads into datagrams.
//!
//! Releases with the same rules play together, whatever else is new in them ([`crate::release`]),
//! so messages may only grow in ways an older release does not notice:
//!
//! - **a new kind** goes to the very end of [`Msg`]. Who does not know it skips it;
//! - **a new field** goes to the very end of its message. Who does not know it does not read it, and
//!   from an older release it arrives as zero, `false`, `None` or empty ([`tolerant`]). That works
//!   only for the outermost message: whatever is inside a list or another type must stay as it is;
//! - the [`Setup`] travels with the names of its fields: there a new one may be anywhere, with
//!   `#[serde(default)]`.
//!
//! The number [`PROTOCOL`] goes up with every release that sends something new. [`OLDEST`] follows
//! only when an older release must not go on without understanding it, and then nobody with an older
//! release can join any more: the last resort. `tests/messages.txt` keeps every form that was ever
//! released, and a test reads them all.

use crate::release::{Other, Release, Rules};
use crate::show::Word;
use crate::transport::MAX_DATAGRAM;
use wusel_match::Order;
use wusel_match::setup::{Setup, Wish};
use wusel_match::starts::No;
use serde::{Deserialize, Serialize};

pub const PROTOCOL: u32 = 31;
/// The oldest protocol whose messages can still be understood, and that understands ours.
pub const OLDEST: u32 = 19;

/// The first protocol with [`Msg::Talk`].
pub const TALK: u32 = 20;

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
        /// (since 19, like the next)
        oldest: u32,
        rules: Rules,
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
        /// It has many more that could run: its computer is what takes so long. (Since 30.)
        behind: bool,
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
        /// Another release is needed (since 19).
        other: Option<Other>,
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
    /// this machine is doing, and that it still is there. In a match: that it is
    /// loading it, and once that it is there (since 25; [`crate::loading`]).
    Stand(Stand),
    /// Host → guests, when it changes: how all others are doing, and that
    /// the host is looking for something else to play.
    Stands {
        chooses: bool,
        stands: Vec<(u32, Stand)>,
    },
    /// Host → guest, first of all: what the host is (since 19).
    Release(Release),
    /// Either way: a replay that everybody watches together (since 20).
    Show(Word),
    /// Either way, in a match: a chat line of player `by` that only the players `to` are to read (since
    /// 20; [`TALK`]). The host hands it on to nobody else.
    Talk {
        by: u8,
        from: String,
        to: Vec<u8>,
        text: String,
    },
    /// Host → guests: a match that goes on from a replay begins after so many milliseconds
    /// (since 21).
    Begins {
        ms: u16,
    },
    /// Host → guests, when it changes: the match stands still for these machines, which are still
    /// loading it (the first player of each, 0: who watches). After so many milliseconds it goes on
    /// without them (0: nobody can say, the host itself is loading, and says it again and again; in a
    /// room: the match has begun there).
    /// None: it does not. (since 25)
    Waits {
        players: Vec<u8>,
        ms: u32,
    },
    /// Host → guests, before the state and when somebody came or went: what the people of the match
    /// are called, by player. Whoever comes back has not been in the room where they said so. (An
    /// older release does not read it.)
    Names(Vec<(u8, String)>),
    /// Host → guests, when it changes: whose computer and whose line the match has to wait for again and
    /// again, as [`crate::slow::Slow`] has them. (Since 30; an older release does not read it.)
    Slow {
        computers: Vec<(u32, String)>,
        lines: Vec<(u32, String)>,
    },
    /// Both ways, in a secret match and where its savegame is opened: a [`crate::secret::Word`]. (Since 31; an older
    /// release does not read it.)
    Secret(Vec<u8>),
    // New kinds go here, and nowhere else: see above.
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

/// The setup of a match as [`Msg::Lobby`] carries it, with the names of its fields.
pub fn pack(s: &Setup) -> Vec<u8> {
    compress(&serde_json::to_vec(s).expect("encode setup"))
}

/// `None`: damaged, or it has something in it that this release does not know.
pub fn unpack(data: &[u8]) -> Option<Setup> {
    serde_json::from_slice(&inflate(data)?).ok()
}

/// Of a message that is not a game state.
pub(crate) fn inflate(data: &[u8]) -> Option<Vec<u8>> {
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
    tolerant(b)
}

/// Reads what another release may have written: whatever comes after the fields we know is not
/// looked at, and fields that are not there are zero, `false`, `None` or empty.
pub(crate) fn tolerant<T: serde::de::DeserializeOwned>(b: &[u8]) -> Option<T> {
    use bincode::Options;
    if let Ok(m) = bincode::deserialize(b) {
        return Some(m);
    }
    // (the limit: a damaged length shall not ask for all memory)
    let limit = b.len() as u64 + 1024;
    bincode::options().with_fixint_encoding().allow_trailing_bytes().with_limit(limit).deserialize_from(ThenZeros(b)).ok()
}

/// Behind its end there are only zeros. But what ends in the middle of a value is damaged.
struct ThenZeros<'a>(&'a [u8]);

impl std::io::Read for ThenZeros<'_> {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        self.read_exact(to).map(|()| to.len())
    }

    fn read_exact(&mut self, to: &mut [u8]) -> std::io::Result<()> {
        if self.0.is_empty() {
            to.fill(0);
        } else {
            let (now, later) = self.0.split_at_checked(to.len()).ok_or(std::io::ErrorKind::UnexpectedEof)?;
            to.copy_from_slice(now);
            self.0 = later;
        }
        Ok(())
    }
}

/// The datagrams of a message: itself, or compressed, or `Msg::Part`s when
/// it is too large for one (they need a reliable, ordered link).
pub fn frames(m: &Msg) -> Vec<Vec<u8>> {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    let mut bytes = encode(m);
    let small = matches!(m, Msg::SnapshotPart { .. } | Msg::Lobby { .. } | Msg::Land(_) | Msg::Show(Word::Part { .. }));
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

/// More bytes than most game states have. Where the machine has more memory to give, that is the
/// limit: the largest maps with hundreds of players need it.
const MAX_RAW: usize = 1 << 30;

/// `None`: damaged, or far larger than anything we pack.
pub fn decompress(data: &[u8]) -> Option<Vec<u8>> {
    let here = usize::try_from(u64::from(wusel_match::repeat::memory_here()) << 20).unwrap_or(usize::MAX);
    miniz_oxide::inflate::decompress_to_vec_with_limit(data, MAX_RAW.max(here / 2)).ok()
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
        let small = encode(&Msg::Progress { tick: 5, behind: false });
        // another peer's message in between does not disturb it
        let mut got = None;
        for (i, d) in f.iter().enumerate() {
            if i == 1 {
                assert_eq!(j.push(9, &small), Some(Msg::Progress { tick: 5, behind: false }));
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
        assert_eq!(frames(&Msg::Progress { tick: 1, behind: true }).len(), 1);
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

/// What was sent once must be readable for ever, see the top of this file.
#[cfg(test)]
mod forms {
    use super::*;
    use wusel_match::GameId;
    use wusel_match::ai::{Cheat, Computer};
    use wusel_match::modes::Mode;
    use wusel_match::script::state::{Kind, Setting};
    use wusel_match::setup::{Device, Map, RulesName, Show, Tribe, WlGame};
    use wusel_match::signals::Signal;
    use crate::show::{Ask, Did, Eye, Now, Other as Watcher, Point, Who};

    fn one_of_each() -> Vec<(&'static str, Msg)> {
        let text = |s: &str| s.to_string();
        let rules = Rules([(text("s4"), 0x1122)].into());
        let release = Release { version: text("0.5.9"), protocol: 19, oldest: 19, rules: rules.clone() };
        let other = Other { release: release.clone(), why: crate::release::Why::Messages, games: vec![GameId::S3] };
        let tribe = Some(Tribe { game: GameId::S2, number: 3 });
        let mut all = vec![
            ("hello", Msg::Hello { protocol: 19, game_version: text("0.5.9"), oldest: 19, rules }),
            ("commands", Msg::Commands { cmds: vec![] }),
            ("hash", Msg::Hash { tick: 32, hash: 5, parts: vec![6, 7] }),
            ("progress", Msg::Progress { tick: 8, behind: true }),
            ("welcome", Msg::Welcome { players: vec![1, 0], texture_set: 2, member: 3 }),
            ("bundle", Msg::Bundle { tick: 9, cmds: vec![] }),
            ("snapshot-begin", Msg::SnapshotBegin { tick: 9, id: 1, parts: 2, size: 1000 }),
            ("snapshot-part", Msg::SnapshotPart { id: 1, index: 0, data: vec![1, 2, 3] }),
            ("kicked", Msg::Kicked { reason: text("no"), other: Some(other) }),
            ("chat", Msg::Chat { from: text("a"), text: text("b") }),
            ("lobby", Msg::Lobby { machine: 1, setup: vec![1, 2] }),
            ("roster", Msg::Roster(Roster { token: 7, seats: vec![(2, text("g"))], members: vec![(5, 2, text("g"))], ..Roster::default() })),
            ("pause", Msg::Pause { on: true, by: 2 }),
            ("options", Msg::Options { values: vec![(text("a"), -1)] }),
            ("part", Msg::Part { id: 1, index: 0, count: 2, data: vec![4] }),
            ("land", Msg::Land(vec![5])),
            ("no-start", Msg::NoStart { local: 1, why: No::Near(2) }),
            ("packed", Msg::Packed(vec![6])),
            ("stand", Msg::Stand(Stand::Away)),
            ("stands", Msg::Stands { chooses: true, stands: vec![(0, Stand::There), (1, Stand::Lost)] }),
            ("release", Msg::Release(release)),
            ("talk", Msg::Talk { by: 1, from: text("a"), to: vec![2, 5], text: text("b") }),
            ("begins", Msg::Begins { ms: 3000 }),
            ("waits", Msg::Waits { players: vec![1, 3], ms: 90_000 }),
            ("names", Msg::Names(vec![(1, text("a")), (3, text("b"))])),
            ("slow", Msg::Slow { computers: vec![(0, text("a")), (3, text("b"))], lines: vec![(2, text("c"))] }),
            ("secret", Msg::Secret(vec![7])),
        ];
        let wishes = [
            ("wish-join", Wish::Join { local: 1, name: text("n"), device: Device::Touch }),
            ("wish-leave", Wish::Leave { local: 1 }),
            ("wish-sit", Wish::Sit { local: 1, place: Some(2) }),
            ("wish-ready", Wish::Ready { local: 0, on: true }),
            ("wish-tribe", Wish::Tribe { local: 0, tribe }),
            ("wish-team", Wish::Team { local: 0, team: 2 }),
            ("wish-color", Wish::Color { local: 0, color: 9 }),
            ("wish-files", Wish::Files { games: GameId::ALL.to_vec() }),
            ("wish-start", Wish::Start { local: 0, at: None }),
            ("wish-guise", Wish::Guise { local: 0, tribe, guise: None }),
            ("wish-memory", Wish::Memory { mb: 4096 }),
        ];
        all.extend(wishes.map(|(name, w)| (name, Msg::Wish(w))));
        let who = Who { machine: 2, local: 1 };
        let eye = Eye { view: 3, at: [100, 200], wide: 900 };
        let now = Now { serial: 9, tick: 1000, speed: 3, paused: true, waits: false, by: who, did: Did::Jump };
        let words = [
            ("show-need", Word::Need { file: 0, from: 64, count: 32 }),
            ("show-part", Word::Part { file: 1680, parts: 9, index: 8, data: vec![1, 2] }),
            ("show-now", Word::Now(now)),
            ("show-ask-pause", Word::Ask { local: 1, ask: Ask::Pause(true) }),
            ("show-ask-speed", Word::Ask { local: 0, ask: Ask::Speed(4) }),
            ("show-ask-go", Word::Ask { local: 0, ask: Ask::Go(5000) }),
            ("show-ask-take", Word::Ask { local: 0, ask: Ask::Take(true) }),
            ("show-now-take", Word::Now(Now { did: Did::Take, ..now })),
            ("show-at", Word::At(Some(77))),
            ("show-eye", Word::Eye { local: 1, eye }),
            ("show-others", Word::Others(vec![Watcher { who, eye: Some(eye), behind: None }])),
            ("show-point", Word::Point(Point { who, signal: Signal::Look, at: [5, 6] })),
        ];
        all.extend(words.map(|(name, w)| (name, Msg::Show(w))));
        all
    }

    /// A setup with something in all of its lists.
    fn setup() -> Setup {
        let map = Map { game: GameId::S4, name: "Map".into(), checksum: u64::MAX };
        let mut s = Setup::new(map, vec![Some(Tribe { game: GameId::S4, number: 1 }), None, None], "Host", vec![GameId::S4]);
        (s.machines[0].memory, s.machines[0].since) = (1, 9);
        s.add_machine(1, "Guest");
        s.apply(1, Wish::Files { games: vec![GameId::S2] });
        s.apply(0, Wish::Join { local: 0, name: "Host".into(), device: Device::Mouse });
        s.apply(1, Wish::Join { local: 0, name: "Guest".into(), device: Device::Touch });
        s.places[2].computer = Some(Computer { ai: "x".into(), level: 2, name: "X".into(), cheats: vec![Cheat::Sight], recipe: String::new(), gifts: vec![] });
        s.options = vec![("a".into(), 1)];
        s.changes.insert(GameId::S4, wusel_match::Changes([("b".to_string(), 2)].into()));
        s.mission = Some(("c".into(), "1".into()));
        s.wl = Some(WlGame::default());
        s.rules = Some(GameId::Wl);
        let script = Mode::read(Kind::Map, "Map", "map{ name = \"M\" }").unwrap();
        s.set_script(Some(script));
        let mode = r#"mode{
            name = { en = "M", de = "N" }, about = "A", author = "B", games = { "s4" }, areas = { hill = 8 },
            settings = {
                a = { text = "a", default = 2, from = 1, to = 3 },
                b = { text = "b", default = true },
                c = { text = "c", default = "x", choices = { x = "X", y = "Y" } },
            },
        }"#;
        assert!(s.add_mode(Mode::read(Kind::Mode, "mode", mode).unwrap()));
        assert!(s.choose(Some("mode"), "a", Setting::Number(3)));
        s.show = Some(Show { games: vec![GameId::S4], length: 60, size: 5, checksum: u64::MAX, from: Some(7), token: 1, of: 9, ..Show::default() });
        s.called = RulesName { id: "vanilla".into(), name: "d".into(), changed: true };
        s
    }

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
    }

    /// Everything of `old` is in `new`, too.
    fn has(new: &serde_json::Value, old: &serde_json::Value) -> bool {
        use serde_json::Value::{Array, Object};
        match (new, old) {
            (Object(n), Object(o)) => o.iter().all(|(k, v)| n.get(k).is_some_and(|w| has(w, v))),
            (Array(n), Array(o)) => n.len() == o.len() && n.iter().zip(o).all(|(n, o)| has(n, o)),
            (n, o) => n == o,
        }
    }

    #[test]
    fn every_form_can_be_read() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/messages.txt");
        let mut there = std::fs::read_to_string(path).unwrap_or_default().replace("\r\n", "\n");
        for line in there.lines().filter(|l| !l.starts_with('#')) {
            let (name, form) = line.split_once(' ').expect("name and form");
            if name == "setup" {
                let s = serde_json::from_str::<Setup>(form).unwrap_or_else(|e| panic!("an older release sends a setup like this: {e}\n{form}"));
                assert!(has(&serde_json::to_value(&s).unwrap(), &serde_json::from_str(form).unwrap()), "what an older release sends must keep its meaning: {form}");
                continue;
            }
            let bytes = unhex(form);
            let m = decode(&bytes).unwrap_or_else(|| panic!("an older release sends {name} like this, and it cannot be read: {form}"));
            assert!(encode(&m).starts_with(&bytes), "{name} must begin like that of older releases, with new fields only at its end:\n{form}\n{}", hex(&encode(&m)));
        }
        let today = one_of_each().iter().map(|(name, m)| format!("{name} {}\n", hex(&encode(m)))).chain([format!("setup {}\n", serde_json::to_string(&setup()).unwrap())]).collect::<Vec<_>>();
        let new: Vec<&String> = today.iter().filter(|l| !there.contains(l.as_str())).collect();
        if !new.is_empty() {
            assert!(std::env::var_os("WUSEL_WRITE_LAYOUT").is_some(), "messages have a new form. If older releases can still read it (see the top of msg.rs), add it with WUSEL_WRITE_LAYOUT=1:\n{new:#?}");
            new.iter().for_each(|l| there.push_str(l));
            std::fs::write(path, there).unwrap();
        }
    }

    /// The list above has every kind, and none has moved.
    #[test]
    fn no_kind_is_forgotten() {
        let number = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        let mut kinds: Vec<u32> = one_of_each().iter().map(|(_, m)| number(&encode(m), 0)).collect();
        let mut wishes: Vec<u32> = one_of_each().iter().filter(|(_, m)| matches!(m, Msg::Wish(_))).map(|(_, m)| number(&encode(m), 4)).collect();
        let mut words: Vec<u32> = one_of_each().iter().filter(|(_, m)| matches!(m, Msg::Show(_))).map(|(_, m)| number(&encode(m), 4)).collect();
        for all in [&mut kinds, &mut wishes, &mut words] {
            all.sort_unstable();
            all.dedup();
            assert!(all.iter().copied().eq(0..all.len() as u32), "{all:?}");
        }
        assert_eq!(decode(&(kinds.len() as u32).to_le_bytes()), None, "a kind of message has no line in `one_of_each`");
        let wish = number(&encode(&Msg::Wish(Wish::Leave { local: 0 })), 0);
        assert_eq!(decode(&[wish.to_le_bytes(), (wishes.len() as u32).to_le_bytes()].concat()), None, "a wish has no line in `one_of_each`");
        let show = number(&encode(&Msg::Show(Word::At(None))), 0);
        assert_eq!(decode(&[show.to_le_bytes(), (words.len() as u32).to_le_bytes()].concat()), None, "a word about replays has no line in `one_of_each`");
    }

    #[test]
    fn what_is_missing_is_nothing() {
        // as protocol 16 says hello
        let mut hello = encode(&Msg::Hello { protocol: 16, game_version: "0.5.1".into(), oldest: 0, rules: Rules::default() });
        hello.truncate(hello.len() - 12);
        assert_eq!(decode(&hello), Some(Msg::Hello { protocol: 16, game_version: "0.5.1".into(), oldest: 0, rules: Rules::default() }));
        // cut in the middle of a value: damaged
        assert_eq!(decode(&hello[..hello.len() - 1]), None);
        // no length makes us take all memory
        let mut m = encode(&Msg::Land(vec![1, 2, 3]));
        m[4..12].copy_from_slice(&u64::MAX.to_le_bytes());
        assert_eq!(decode(&m), None);
        // more than we know
        let mut m = encode(&Msg::Pause { on: true, by: 3 });
        m.extend([9; 40]);
        assert_eq!(decode(&m), Some(Msg::Pause { on: true, by: 3 }));
        assert_eq!(unpack(&compress(br#"{"goods":3,"of_later":{"a":[1]}}"#)).map(|s| s.goods), Some(3));
    }
}
