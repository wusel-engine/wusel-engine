//! The keys of a secret match, whose savegame and recording nobody can open alone.
//!
//! What is written of such a match is closed with one key. That one is in no file: it is split into as many
//! shares as there are teams of people, and only all of them together are the key. Every team keeps its own
//! share. All but one of them say nothing at all about the key, however much somebody calculates: the
//! last one is the key itself, mixed (XOR) with all others, and each of those is as random as the key. (That
//! is the usual way to split a secret that needs everybody.)
//!
//! * A file is closed with XChaCha20-Poly1305, from the crate `chacha20poly1305`: whoever changes a part of it
//!   makes it unreadable, and nobody can read it without the key.
//! * For each share, and for the key, there is a check value in the open: a SHA-256 of it. So it is known at
//!   once whether a key belongs to this match, and to which team.
//!
//! **While the match runs every machine has all shares in its memory.** It calculates the whole match (that
//! is how lockstep works) and writes all of it down, so it could not do without. An honest program
//! puts nothing but the share of its own team on the disk. Against a program that somebody has changed nothing of this
//! helps, and it does not say so anywhere.
//!
//! When the match is decided, or all teams have agreed to end it, the key is for everybody. A team that is
//! beaten while others play on gives its share away: nobody has to wait for it to open the savegame.

use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use wusel_match::Match;

/// So many bytes a nonce has: enough to take a random one each time.
const NONCE: usize = 24;
/// What is closed is at least so long, and a multiple of this: how much was ordered in a second is nobody's business.
const STEP: usize = 256;

/// The key of a file, or the share of one team. It is never shown, not even in a log.
#[derive(Clone, PartialEq, Eq)]
pub struct Key([u8; 32]);

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Key(…)")
    }
}

/// (As text: for people in JSON, and the same in a message.)
impl Serialize for Key {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&hex::encode(self.0))
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Key, D::Error> {
        let text = String::deserialize(d)?;
        let bytes = hex::decode(&text).ok().and_then(|b| b.try_into().ok());
        bytes.map(Key).ok_or_else(|| serde::de::Error::custom("this is no key"))
    }
}

impl Key {
    /// (`rand`'s generator for a thread is one for keys, and begins with random numbers of the system.)
    fn random() -> Key {
        Key(rand::random())
    }

    fn mixed(&self, other: &Key) -> Key {
        Key(std::array::from_fn(|i| self.0[i] ^ other.0[i]))
    }

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new(&self.0.into())
    }

    /// `content`, readable with this key only, and only as what it is `about`.
    pub fn close(&self, about: &[u8], content: &[u8]) -> Vec<u8> {
        let nonce: [u8; NONCE] = rand::random();
        let mut msg = (content.len() as u64).to_le_bytes().to_vec();
        msg.extend_from_slice(content);
        // (of something large a few bytes more or less would still tell something)
        let step = (msg.len() / 16).next_power_of_two().max(STEP);
        msg.resize(msg.len().next_multiple_of(step), 0);
        let closed = self.cipher().encrypt(&XNonce::from(nonce), Payload { msg: &msg, aad: about });
        [&nonce[..], &closed.expect("there is room for it")].concat()
    }

    /// What [`Key::close`] was given. Nothing: it is another key, or about something else, or damaged.
    pub fn open(&self, about: &[u8], closed: &[u8]) -> Option<Vec<u8>> {
        let (nonce, msg) = closed.split_first_chunk::<NONCE>()?;
        let mut content = self.cipher().decrypt(&XNonce::from(*nonce), Payload { msg, aad: about }).ok()?;
        let length = usize::try_from(u64::from_le_bytes(*content.first_chunk::<8>()?)).ok()?;
        content.drain(..8);
        (length <= content.len()).then(|| content.truncate(length))?;
        Some(content)
    }
}

/// Who has one share together.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Team {
    /// Its number in the room, as people know it.
    pub number: u8,
    /// The places of its people, and what those are called.
    pub people: Vec<(u8, String)>,
    /// By which its share is known.
    pub check: String,
    /// Its share, once the team is beaten.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub given: Option<Key>,
}

impl Team {
    pub fn has(&self, player: u8) -> bool {
        self.people.iter().any(|p| p.0 == player)
    }
}

/// What everybody may know of a closed match. It is in the file (JSON: new fields need a default).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lock {
    /// Of the match: a random one.
    pub id: String,
    /// Those with people in them; computers need no key.
    pub teams: Vec<Team>,
    /// By which the key itself is known.
    pub check: String,
}

/// A check value says what it is of, so that none can be taken for another.
fn check(id: &str, of: &str, key: &Key) -> String {
    let mut sum = Sha256::new();
    for part in ["wusel secret match", id, of].map(str::as_bytes) {
        sum.update((part.len() as u32).to_le_bytes());
        sum.update(part);
    }
    sum.update(key.0);
    hex::encode(sum.finalize())
}

/// Whether this is the key of the match with this number, as its lock tells: for whoever has kept no more of it
/// than that.
pub fn is_key_of(id: &str, file: &str, key: &Key) -> bool {
    file == check(id, "file", key)
}

impl Lock {
    fn check_of(&self, team: usize, key: &Key) -> String {
        check(&self.id, &format!("team {team}"), key)
    }

    /// The team whose share this is, by its place in `teams`.
    pub fn team_of_key(&self, key: &Key) -> Option<usize> {
        (0..self.teams.len()).find(|t| self.teams[*t].check == self.check_of(*t, key))
    }

    /// Whether the file can be read with this key.
    pub fn fits(&self, key: &Key) -> bool {
        is_key_of(&self.id, &self.check, key)
    }

    pub fn team_of(&self, player: u8) -> Option<usize> {
        self.teams.iter().position(|t| t.has(player))
    }
}

/// A secret match that is played here: its lock, and everything that opens it. (Between machines as JSON.)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Secret {
    pub lock: Lock,
    /// One for each team, in the order of the lock.
    shares: Vec<Key>,
    /// The match is over: everything is for everybody from now on, also what is played afterwards.
    #[serde(default)]
    pub open: bool,
}

impl Secret {
    /// For a match that begins, with the teams of its people: number, places and names. Fewer than two: nobody
    /// would have a secret from anybody.
    pub fn new(teams: Vec<(u8, Vec<(u8, String)>)>) -> Option<Secret> {
        if teams.len() < 2 {
            return None;
        }
        let key = Key::random();
        let mut shares: Vec<Key> = (1..teams.len()).map(|_| Key::random()).collect();
        shares.push(shares.iter().fold(key.clone(), |k, s| k.mixed(s)));
        let id = hex::encode(rand::random::<[u8; 16]>());
        let teams = teams.into_iter().map(|(number, people)| Team { number, people, ..Team::default() }).collect();
        let mut lock = Lock { check: check(&id, "file", &key), id, teams };
        for (team, share) in shares.iter().enumerate() {
            lock.teams[team].check = lock.check_of(team, share);
        }
        Some(Secret { lock, shares, open: false })
    }

    /// The key of the file.
    pub fn key(&self) -> Key {
        self.shares.iter().fold(Key([0; 32]), |k, s| k.mixed(s))
    }

    pub fn share(&self, team: usize) -> Option<&Key> {
        self.shares.get(team)
    }

    /// Whether everything in it belongs together. (It comes from another machine.)
    pub fn is_whole(&self) -> bool {
        let all = self.shares.len() == self.lock.teams.len() && !self.shares.is_empty();
        all && (0usize..).zip(&self.shares).all(|(t, s)| self.lock.teams[t].check == self.lock.check_of(t, s)) && self.lock.fits(&self.key())
    }

    /// The match is decided, or a team is beaten while the others play on. Every machine sees that for itself, as all of them
    /// calculate the same match. True: something is known now that was not before.
    pub fn look(&mut self, m: &Match) -> bool {
        if self.open {
            return false;
        }
        let beaten = |t: &Team| t.given.is_none() && t.people.iter().all(|p| m.defeated(p.0));
        let gone: Vec<usize> = (0usize..).zip(&self.lock.teams).filter(|(_, t)| beaten(t)).map(|(n, _)| n).collect();
        for team in &gone {
            self.lock.teams[*team].given = Some(self.shares[*team].clone());
        }
        self.open = is_over(m);
        self.open || !gone.is_empty()
    }
}

/// Somebody has won, or all who are left are on the same side.
pub fn is_over(m: &Match) -> bool {
    let all = || (1..=m.players()).filter(|p| m.plays(*p));
    let left: Vec<u8> = all().filter(|p| !m.defeated(*p)).collect();
    // (Settlers IV names a team, also when it was decided by time or goods)
    let named = m.s4().is_some_and(|g| g.winner().is_some());
    named || all().any(|p| m.won(p)) || left.iter().all(|a| left.iter().all(|b| a == b || m.are_allies(*a, *b)))
}

/// The keys that have come together so far to open a match again.
#[derive(Clone, Debug)]
pub struct Bunch {
    pub lock: Lock,
    shares: BTreeMap<usize, Key>,
    whole: Option<Key>,
}

impl Bunch {
    /// The shares of beaten teams are there already.
    pub fn new(lock: Lock) -> Bunch {
        let given: Vec<Key> = lock.teams.iter().filter_map(|t| t.given.clone()).collect();
        let mut bunch = Bunch { lock, shares: BTreeMap::new(), whole: None };
        given.iter().for_each(|k| _ = bunch.add(k));
        bunch
    }

    /// Whether the key belongs to this match.
    pub fn add(&mut self, key: &Key) -> bool {
        if self.lock.fits(key) {
            self.whole = Some(key.clone());
            return true;
        }
        let Some(team) = self.lock.team_of_key(key) else { return false };
        self.shares.insert(team, key.clone());
        true
    }

    pub fn has(&self, team: usize) -> bool {
        self.whole.is_some() || self.shares.contains_key(&team)
    }

    /// The teams whose share is not there.
    pub fn missing(&self) -> Vec<usize> {
        (0..self.lock.teams.len()).filter(|t| !self.has(*t)).collect()
    }

    /// The key of the file, if nothing is missing.
    pub fn key(&self) -> Option<Key> {
        let all = || self.secret().map(|s| s.key());
        self.whole.clone().or_else(all)
    }

    /// For the match that goes on as a secret. Nothing: a share is missing, or the match was over already, and then it is
    /// no secret any more.
    pub fn secret(&self) -> Option<Secret> {
        let shares: Option<Vec<Key>> = (0..self.lock.teams.len()).map(|t| self.shares.get(&t).cloned()).collect();
        Some(Secret { lock: self.lock.clone(), shares: shares?, open: false }).filter(Secret::is_whole)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ann and Bob against Cora against Dan.
    fn three() -> Secret {
        let people = |all: &[(u8, &str)]| all.iter().map(|(p, n)| (*p, n.to_string())).collect::<Vec<_>>();
        Secret::new(vec![(1, people(&[(1, "Ann"), (2, "Bob")])), (2, people(&[(3, "Cora")])), (4, people(&[(5, "Dan")]))]).unwrap()
    }

    /// If a part of the shares were enough, or the order mattered, a team could look alone or nobody could.
    #[test]
    fn all_shares_together_are_the_key() {
        let s = three();
        assert!(s.is_whole());
        let closed = s.key().close(b"state", b"the whole match");
        for order in [[0, 1, 2], [2, 0, 1], [1, 2, 0]] {
            let mut bunch = Bunch::new(s.lock.clone());
            for (n, team) in order.into_iter().enumerate() {
                assert!(bunch.key().is_none() && bunch.secret().is_none(), "{n} shares are not enough");
                assert_eq!(bunch.missing().len(), 3 - n);
                assert!(bunch.add(s.share(team).unwrap()));
                assert!(bunch.has(team));
            }
            assert_eq!(bunch.key().unwrap().open(b"state", &closed).as_deref(), Some(&b"the whole match"[..]));
            assert_eq!(bunch.secret().unwrap(), s);
        }
        // two shares mixed, or one alone, are not the key and do not open anything
        for wrong in [s.shares[0].clone(), s.shares[0].mixed(&s.shares[1]), s.shares[1].mixed(&s.shares[2])] {
            assert!(wrong.open(b"state", &closed).is_none() && !s.lock.fits(&wrong));
        }
    }

    /// Otherwise the lock, which is in the file, would give the match away.
    #[test]
    fn what_everybody_sees_does_not_open_it() {
        let s = three();
        let seen = serde_json::to_string(&s.lock).unwrap();
        for key in s.shares.iter().chain([&s.key()]) {
            assert!(!seen.contains(&hex::encode(key.0)));
            assert!(!format!("{key:?} {s:?}").contains(&hex::encode(key.0)), "keys are in no log");
        }
        assert_eq!(serde_json::from_str::<Lock>(&seen).unwrap(), s.lock);
    }

    /// The same match twice is closed in two ways, and nobody can take one part for another.
    #[test]
    fn what_is_closed_says_nothing() {
        let key = Key::random();
        let (a, b) = (key.close(b"1", b"orders"), key.close(b"1", b"orders"));
        assert_ne!(a, b);
        assert_eq!(a.len(), key.close(b"1", b"").len(), "how much it was is not to be seen");
        assert!(key.open(b"2", &a).is_none(), "it is about something else");
        assert!(key.open(b"1", &a[..a.len() - 1]).is_none() && key.open(b"1", &[]).is_none());
        let mut changed = a.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(key.open(b"1", &changed).is_none());
        for length in [0, 1, 247, 248, 249, 5000, 100_000] {
            let content: Vec<u8> = (0..length).map(|i| i as u8).collect();
            assert_eq!(key.open(b"", &key.close(b"", &content)).unwrap(), content);
        }
    }

    /// Keys of another match must not count, or a room would say that all are there and then not open.
    #[test]
    fn other_keys_do_not_count() {
        let (s, other) = (three(), three());
        let mut bunch = Bunch::new(s.lock.clone());
        assert!(!bunch.add(other.share(0).unwrap()) && !bunch.add(&other.key()));
        assert_eq!(bunch.missing(), [0, 1, 2]);
        let mut mixed = s.clone();
        mixed.shares[1] = other.shares[1].clone();
        assert!(!mixed.is_whole());
        mixed.shares.pop();
        assert!(!mixed.is_whole());
    }

    /// The key that everybody gets at the end is enough alone, and a beaten team need not be there.
    #[test]
    fn what_was_given_away_opens_it() {
        let mut s = three();
        let mut bunch = Bunch::new(s.lock.clone());
        assert!(bunch.add(&s.key()));
        assert!(bunch.missing().is_empty() && bunch.key() == Some(s.key()));
        assert!(bunch.secret().is_none(), "it is no secret any more");

        s.lock.teams[1].given = s.share(1).cloned();
        let lock: Lock = serde_json::from_slice(&serde_json::to_vec(&s.lock).unwrap()).unwrap();
        let mut bunch = Bunch::new(lock);
        assert_eq!(bunch.missing(), [0, 2]);
        bunch.add(s.share(0).unwrap());
        bunch.add(s.share(2).unwrap());
        assert_eq!(bunch.secret().unwrap(), s);
    }

    #[test]
    fn one_team_has_no_secrets() {
        assert!(Secret::new(vec![(1, vec![(1, "Ann".into())])]).is_none());
        assert!(Secret::new(Vec::new()).is_none());
    }
}
