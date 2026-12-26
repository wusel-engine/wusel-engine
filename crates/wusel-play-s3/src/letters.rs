// SPDX-License-Identifier: GPL-3.0-or-later

//! The messages behind the four buttons at the bottom of the panel. The rules
//! only call out what happened, once; the messages are kept here. They are not
//! part of the state, so a client that saves a match should save them too: see
//! [`crate::Table::memory`].
//!
//! Some things the original tells are not called out by the rules: that nobody
//! can work in a new building, or what a geologist has found. They are looked
//! for in the state, see [`Letters::watch`].

use crate::names;
use crate::words::Word;
use serde::{Deserialize, Serialize};
use wusel_players::marks::{self, ATTACK_LASTS, Mark};
use wusel_s3::building::status::Idle;
use wusel_s3::geo::Pos;
use wusel_s3::kinds::{Arm, BuildingKind, Good, MovableKind, Resource};
use wusel_s3::notify::Notice;
use wusel_s3::objects::Object;
use wusel_s3::state::State;
use wusel_ui_s3::game::{Message, Point, Topic, Words};
use wusel_ui_s3::words::Language;

/// Older messages are thrown away.
const MOST: usize = 100;
/// An attack on traders is one message, not one for every stroke: until
/// nothing happened there for so many milliseconds. The rules themselves call
/// out only the beginning of any other fight.
const ATTACK: u32 = 30_000;
/// So far around counts as the same fight.
const FIGHT: i32 = 30;
/// Milliseconds until the player is told again that the same worker finds
/// nothing to do. In the original between 16 and 20 minutes, no matter whether
/// there was work in between or the area was moved.
const REMIND: u32 = 1_050_000;
/// Milliseconds nobody has worked in a finished building.
const EMPTY: u32 = 20_000;
/// Milliseconds between two looks at the player's buildings and geologists.
const LOOK: u32 = 500;
/// The same mineral in reach of so many points is found only once.
const FOUND: i32 = 25;

/// What a message is about.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum News {
    Attacked,
    BuildingAttacked,
    ShipAttacked,
    DonkeyAttacked,
    ShipLost,
    LandLost { ally: bool },
    Captured,
    BuildingCaptured,
    BuildingDestroyed,
    Promoted,
    /// Nobody is free, or a tool is missing (its name in the rules).
    NoWorker { tool: Option<String> },
    NoSoldier,
    /// The mine is empty, or nothing is in reach (the building's name).
    NoWork { building: String },
    Found { resource: String },
    TradeShipReady,
    TransportShipReady,
    DockLost,
    NewPriest,
    CastFailed,
    Lost,
    Won,
    PlayerLost { name: String },
    AllianceOffered { name: String },
    AllianceMade { name: String },
    AllianceEnded { name: String },
    MachineReady,
    GaveUp { name: String },
    PeaceEnds,
    PeaceOver,
}

impl News {
    /// The topic, and how important it is: the player can hide what is below a
    /// number from 0 to 9.
    fn about(&self) -> (Topic, u8) {
        use News::*;
        match self {
            Lost | Won | PeaceEnds | PeaceOver => (Topic::General, 9),
            AllianceOffered { .. } | AllianceMade { .. } | AllianceEnded { .. } => (Topic::General, 9),
            MachineReady => (Topic::Battle, 5),
            Attacked | BuildingAttacked | BuildingCaptured | BuildingDestroyed => (Topic::Battle, 9),
            LandLost { .. } | Captured | PlayerLost { .. } | GaveUp { .. } => (Topic::Battle, 8),
            ShipAttacked | DonkeyAttacked | ShipLost => (Topic::Trade, 8),
            Promoted => (Topic::Battle, 6),
            NewPriest | CastFailed => (Topic::General, 6),
            NoWorker { .. } | NoSoldier => (Topic::General, 5),
            NoWork { .. } => (Topic::Resources, 4),
            DockLost | TradeShipReady | TransportShipReady => (Topic::Trade, 5),
            Found { .. } => (Topic::Resources, 3),
        }
    }

    /// Numbers of the game's own texts, where it has one.
    fn words(&self, language: Language) -> Words {
        let plain = |word: Word| Words::Plain(word.get(language).to_string());
        let about = |word: Word, name: &str| Words::Plain(word.get(language).replace("{}", name));
        let number = match self {
            News::Attacked => 194,
            News::BuildingAttacked => 195,
            News::LandLost { ally: false } => 196,
            News::LandLost { ally: true } => 197,
            News::Captured => 198,
            News::BuildingCaptured => 199,
            News::BuildingDestroyed => 200,
            News::ShipAttacked => 201,
            News::ShipLost => 202,
            News::DonkeyAttacked => 225,
            News::Promoted => 193,
            News::NoWorker { tool } => match tool.as_deref().and_then(Good::from_name) {
                Some(Good::Blade) => 204,
                Some(Good::Hammer) => 205,
                Some(Good::Axe) => 206,
                Some(Good::Pick) => 207,
                Some(Good::Saw) => 208,
                Some(Good::FishingRod) => 209,
                Some(Good::Scythe) => 210,
                _ => 203,
            },
            News::NoSoldier => 211,
            News::NoWork { building } => match BuildingKind::from_name(building) {
                Some(BuildingKind::Lumberjack) => 223,
                Some(BuildingKind::Stonecutter) => 224,
                Some(BuildingKind::Fisher) => return plain(Word::NoFish),
                Some(kind) if kind.is_mine() => 222,
                _ => return plain(Word::NothingToDo),
            },
            News::Found { resource } => match resource.as_str() {
                "Coal" => 212,
                "IronOre" => 213,
                "GoldOre" => 214,
                "Gemstone" => 215,
                _ => 216,
            },
            News::TradeShipReady => 226,
            News::TransportShipReady => 227,
            News::DockLost => return plain(Word::DockLost),
            News::NewPriest => return plain(Word::NewPriest),
            News::CastFailed => return plain(Word::CastFailed),
            News::MachineReady => return plain(Word::MachineReady),
            News::PeaceEnds => return plain(Word::PeaceEnds),
            News::PeaceOver => return plain(Word::PeaceOver),
            News::GaveUp { name } => return about(Word::GaveUp, name),
            News::AllianceOffered { name } => return about(Word::AllianceOffered, name),
            News::AllianceMade { name } => return about(Word::AllianceMade, name),
            News::AllianceEnded { name } => return about(Word::AllianceEnded, name),
            News::Lost => 275,
            News::Won => 277,
            News::PlayerLost { name } => return Words::Game(276, vec![name.clone()]),
        };
        Words::Game(number, Vec::new())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Letter {
    #[serde(default)]
    id: u32,
    /// Milliseconds of the game.
    pub time: u32,
    pub at: Option<(u16, u16)>,
    #[serde(default)]
    pub read: bool,
    pub news: News,
}

/// A building nobody works in, and since when. `true`: told already.
type Empty = (u32, u32, bool);

#[derive(Clone, Debug, Default)]
pub struct Letters {
    list: Vec<Letter>,
    next: u32,
    /// For the words of [`Self::messages`].
    pub language: Option<Language>,
    /// Place and time of the last stroke of each attack on traders.
    fights: Vec<(Pos, u32)>,
    empty: Vec<Empty>,
    /// When was looked last.
    looked: u32,
    /// Sum of the levels of all arms.
    levels: Option<u8>,
}

impl Letters {
    pub fn list(&self) -> &[Letter] {
        &self.list
    }

    /// Where the player has been attacked just now, for the small map.
    pub fn attacks(&self, now: u32) -> impl Iterator<Item = Mark> + '_ {
        use News::{Attacked, BuildingAttacked, DonkeyAttacked, ShipAttacked};
        self.list.iter().rev().filter_map(move |l| {
            let is_attack = matches!(l.news, Attacked | BuildingAttacked | DonkeyAttacked | ShipAttacked);
            let age = now.checked_sub(l.time)? as f32 / 1000.0;
            let at = l.at.filter(|_| is_attack && age < ATTACK_LASTS)?;
            Some(Mark { at, color: marks::ATTACK, age, dot: false })
        })
    }

    /// All of them in words, with the second of the game they came in.
    pub fn log(&self) -> impl Iterator<Item = (u32, Words)> + '_ {
        let language = self.language.unwrap_or(Language::English);
        self.list.iter().map(move |l| (l.time / 1000, l.news.words(language)))
    }

    /// Those that are at least as important as `least`.
    pub fn messages(&self, least: u8) -> Vec<Message> {
        let language = self.language.unwrap_or(Language::English);
        let shown = self.list.iter().map(|l| (l, l.news.about())).filter(|(_, (_, weight))| *weight >= least);
        shown
            .map(|(l, (topic, _))| Message {
                id: l.id,
                topic,
                text: l.news.words(language),
                at: l.at.map(|(x, y)| Point { x, y }),
                read: l.read,
            })
            .collect()
    }

    pub fn read(&mut self, id: u32) {
        self.list.iter_mut().filter(|l| l.id == id).for_each(|l| l.read = true);
    }

    /// The place of the newest message that has one, for jumping there.
    pub fn last_place(&self) -> Option<(u32, Point)> {
        self.list.iter().rev().find_map(|l| l.at.map(|(x, y)| (l.id, Point { x, y })))
    }

    /// For a savegame: a message a line, as JSON, so that later versions can
    /// still read it.
    pub fn to_text(&self) -> String {
        self.list.iter().filter_map(|l| serde_json::to_string(l).ok()).map(|l| l + "\n").collect()
    }

    /// Messages from a savegame. Those this version does not know are left out.
    pub fn restore(&mut self, text: &str) {
        self.list = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        let too_many = self.list.len().saturating_sub(MOST);
        self.list.drain(..too_many);
        for (id, letter) in self.list.iter_mut().enumerate() {
            letter.id = id as u32 + 1;
        }
        self.next = self.list.len() as u32;
    }

    /// The state was replaced: messages from its future have not come yet.
    pub fn reset(&mut self, state: &State) {
        self.list.retain(|l| l.time <= state.now);
        self.fights.clear();
        self.empty.clear();
        (self.looked, self.levels) = (state.now, None);
    }

    pub fn write(&mut self, time: u32, news: News, at: Option<Pos>) {
        self.next += 1;
        let at = at.map(names::point).map(|p| (p.x, p.y));
        self.list.push(Letter { id: self.next, time, at, read: false, news });
        if self.list.len() > MOST {
            self.list.remove(0);
        }
    }

    /// Whether this is an attack on traders nobody was told about yet.
    fn is_new_fight(&mut self, now: u32, at: Pos) -> bool {
        self.fights.retain(|f| now.saturating_sub(f.1) < ATTACK);
        match self.fights.iter_mut().find(|f| f.0.distance(at) <= FIGHT) {
            Some(fight) => {
                fight.1 = now;
                false
            }
            None => {
                self.fights.push((at, now));
                true
            }
        }
    }

    /// Whether the player got the same message about the same place not long ago.
    fn was_told(&self, now: u32, news: &News, at: Pos) -> bool {
        let at = names::point(at);
        let same = |l: &&Letter| l.news == *news && l.at == Some((at.x, at.y));
        self.list.iter().rev().find(same).is_some_and(|l| now.saturating_sub(l.time) < REMIND)
    }

    /// Something the rules called out. `true`: `me` got a message.
    pub fn take(&mut self, state: &State, me: u8, names: &[String], notice: &Notice) -> bool {
        let now = state.now;
        let allies = |a: u8, b: u8| state.read().is_some_and(|r| r.same_team(a, b));
        let name = |player: u8| names.get(player as usize).cloned().unwrap_or_default();
        let (news, at) = match *notice {
            Notice::Attacked { player, at, .. } if player == me => {
                let is_building = state.read().is_some_and(|r| {
                    wusel_s3::geo::rings(at, 0, 2).any(|p| r.building_at(p).is_some())
                });
                (if is_building { News::BuildingAttacked } else { News::Attacked }, Some(at))
            }
            Notice::LandLost { player, by, at, .. } if player == me && by != me => {
                (News::LandLost { ally: allies(me, by) }, Some(at))
            }
            Notice::TowerConquered { by, at, .. } if by == me => (News::Captured, Some(at)),
            Notice::TowerConquered { player, at, .. } if player == me => (News::BuildingCaptured, Some(at)),
            Notice::BuildingGone { player, by: Some(by), at, .. } if player == me && by != me => {
                (News::BuildingDestroyed, Some(at))
            }
            Notice::MovableDied { player, kind, at, .. } if player == me && kind.is_ship() => (News::ShipLost, Some(at)),
            Notice::TradeAttacked { player, movable, at } if player == me => {
                if !self.is_new_fight(now, at) {
                    return false;
                }
                let is_ship = state.movables.get(movable).is_some_and(|m| m.kind.is_ship());
                (if is_ship { News::ShipAttacked } else { News::DonkeyAttacked }, Some(at))
            }
            Notice::NoWork { player, building, at } if player == me => {
                let Some(b) = state.buildings.get(building) else { return false };
                let news = News::NoWork { building: b.kind.name().to_string() };
                if self.was_told(now, &news, at) {
                    return false;
                }
                (news, Some(at))
            }
            Notice::ShipFinished { player, movable, at } if player == me => {
                let trade = state.movables.get(movable).is_some_and(|m| m.kind == MovableKind::CargoShip);
                (if trade { News::TradeShipReady } else { News::TransportShipReady }, Some(at))
            }
            Notice::DockLost { player, at, .. } if player == me => (News::DockLost, Some(at)),
            Notice::NewPriest { player, at, .. } if player == me => (News::NewPriest, Some(at)),
            Notice::CastFailed { player, at, .. } if player == me => (News::CastFailed, Some(at)),
            Notice::PlayerWon { player } if player == me => (News::Won, None),
            Notice::PlayerLost { player } | Notice::GaveUp { player } if player == me => (News::Lost, None),
            Notice::GaveUp { player } => (News::GaveUp { name: name(player) }, None),
            Notice::PeaceEnds => (News::PeaceEnds, None),
            Notice::PeaceOver => (News::PeaceOver, None),
            Notice::PlayerLost { player } => {
                (News::PlayerLost { name: name(player) }, None)
            }
            Notice::AllianceOffered { player, by } if player == me => (News::AllianceOffered { name: name(by) }, None),
            Notice::AllianceMade { player, with } if player == me => (News::AllianceMade { name: name(with) }, None),
            Notice::AllianceEnded { player, by } if player == me => (News::AllianceEnded { name: name(by) }, None),
            Notice::MachineFinished { player, at, .. } if player == me => (News::MachineReady, Some(at)),
            _ => return false,
        };
        self.write(now, news, at);
        true
    }

    /// What the rules do not call out.
    pub fn watch(&mut self, state: &State, me: u8) {
        let now = state.now;
        if now < self.looked + LOOK && now >= self.looked {
            return;
        }
        self.looked = now;
        let (Some(reader), Some(player)) = (state.read(), state.players.get(me as usize)) else { return };
        let levels: u8 = names::ARMS.iter().map(|&a: &Arm| player.mana.level(a)).sum();
        if self.levels.replace(levels).is_some_and(|before| before < levels) {
            self.write(now, News::Promoted, None);
        }
        let mut told = Vec::new();
        let before = std::mem::take(&mut self.empty);
        for b in state.buildings.iter().filter(|b| b.player == me && b.is_finished() && !b.is_occupied()) {
            let (_, since, done) = before.iter().copied().find(|e| e.0 == b.id.0).unwrap_or((b.id.0, now, false));
            let mut done = done;
            if !done && now.saturating_sub(since) >= EMPTY {
                done = true;
                if b.kind.is_military() {
                    told.push((News::NoSoldier, b.pos));
                } else if let Some(Idle::NoWorker { tool, .. }) = reader.why_idle(b.id) {
                    let tool = tool.map(|t| t.name().to_string());
                    told.push((News::NoWorker { tool }, b.pos));
                }
            }
            self.empty.push((b.id.0, since, done));
        }
        for m in state.movables.iter().filter(|m| m.kind == MovableKind::Geologist && m.player == me) {
            let sign = reader.objects_at(m.pos).find_map(|o| match *o {
                Object::Sign { resource, amount } if resource != Resource::Nothing && amount > 0 => Some(resource),
                _ => None,
            });
            let Some(resource) = sign else { continue };
            let news = News::Found { resource: format!("{resource:?}") };
            let known = |l: &Letter| {
                let near = |(x, y)| Pos::new(x as i32, y as i32).distance(m.pos) <= FOUND;
                l.news == news && l.at.is_some_and(near)
            };
            if !self.list.iter().any(known) && !told.iter().any(|t| t.0 == news) {
                told.push((news, m.pos));
            }
        }
        for (news, at) in told {
            self.write(now, news, Some(at));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Messages survive a savegame, and one that a later version wrote does not
    /// take the others with it.
    #[test]
    fn text_and_back() {
        let mut a = Letters::default();
        a.write(5, News::LandLost { ally: false }, Some(Pos::new(3, 9)));
        a.write(70, News::PlayerLost { name: "A\nB".into() }, None);
        a.write(90, News::NoWork { building: "COALMINE".into() }, Some(Pos::new(8, 8)));
        a.read(1);
        let text = a.to_text() + "{\"time\":3,\"at\":null,\"news\":\"Rain\"}\n";
        let mut b = Letters::default();
        b.restore(&text);
        assert_eq!(a.list(), b.list());
        assert!(b.list()[0].read && !b.list()[1].read);
        assert_eq!(b.last_place().unwrap().1, Point { x: 8, y: 8 });
    }

    #[test]
    fn the_slider_hides_what_is_not_important() {
        let mut letters = Letters::default();
        letters.write(1, News::Found { resource: "Coal".into() }, None);
        letters.write(2, News::Attacked, None);
        assert_eq!(letters.messages(0).len(), 2);
        assert_eq!(letters.messages(9).len(), 1);
        assert_eq!(letters.messages(0)[0].text, Words::Game(212, vec![]));
    }

    #[test]
    fn attacks_are_marked_for_a_while() {
        let mut letters = Letters::default();
        letters.write(1_000, News::Attacked, Some(Pos::new(3, 9)));
        letters.write(2_000, News::NewPriest, Some(Pos::new(4, 9)));
        letters.write(20_000, News::ShipAttacked, Some(Pos::new(5, 9)));
        let at = |now: u32| letters.attacks(now).map(|m| (m.at, m.age)).collect::<Vec<_>>();
        assert_eq!(at(21_000), [((5, 9), 1.0), ((3, 9), 20.0)]);
        assert_eq!(at(31_000), [((5, 9), 11.0)]);
        // a savegame from before it
        assert_eq!(at(500), []);
    }

    #[test]
    fn a_fight_is_one_message() {
        let mut letters = Letters::default();
        let at = Pos::new(50, 50);
        assert!(letters.is_new_fight(1000, at));
        for i in 0..100 {
            assert!(!letters.is_new_fight(1000 + i * 20_000, Pos::new(50 + (i % 20) as i32, 50)));
        }
        assert!(letters.is_new_fight(2_000_000, Pos::new(200, 50)), "another place");
        assert!(letters.is_new_fight(4_000_000, at), "much later");
    }

    #[test]
    fn nothing_to_do_is_told_once_in_a_while() {
        let mut letters = Letters::default();
        let (hut, other) = (Pos::new(50, 50), Pos::new(70, 50));
        let news = News::NoWork { building: "LUMBERJACK".into() };
        assert!(!letters.was_told(60_000, &news, hut));
        letters.write(60_000, news.clone(), Some(hut));
        assert!(letters.was_told(105_000, &news, hut) && letters.was_told(900_000, &news, hut));
        assert!(!letters.was_told(105_000, &news, other), "each hut tells for itself");
        assert!(!letters.was_told(105_000, &News::NoWork { building: "STONECUTTER".into() }, hut));
        assert!(!letters.was_told(60_000 + REMIND, &news, hut));
    }

    /// The names in the words are those of the rules.
    #[test]
    fn everything_has_words() {
        for good in Good::TOOLS {
            let news = News::NoWorker { tool: Some(good.name().into()) };
            assert!(matches!(news.words(Language::English), Words::Game(204..=210, _)), "{good:?}");
        }
        for resource in [Resource::Coal, Resource::IronOre, Resource::GoldOre, Resource::Gemstone, Resource::Brimstone] {
            let i = [Resource::Coal, Resource::IronOre, Resource::GoldOre, Resource::Gemstone, Resource::Brimstone]
                .iter()
                .position(|r| *r == resource)
                .unwrap() as u16;
            let news = News::Found { resource: format!("{resource:?}") };
            assert_eq!(news.words(Language::English), Words::Game(212 + i, vec![]));
        }
    }
}
