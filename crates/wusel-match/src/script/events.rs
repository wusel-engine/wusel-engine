// SPDX-License-Identifier: GPL-3.0-or-later

//! What scripts hear of, and where it comes from: out of the news of the games after every tick.
//! It comes in the order in which it happened. What a script does itself is reported in the next
//! tick, so nothing turns in a circle within one.

use super::in_s2::{self, at2};
use super::in_wl::{self, at_wl};
use super::objects::{House, Unit};
use super::state::{Area, At, Fight, Handle, Measure, Shared};
use super::words::{self, Thing, find};
use crate::{GameId, Match};
use serde::{Deserialize, Serialize};
use wusel_game::grid::Pos as Pos4;
use wusel_game::happened::{Happened, Named};
use wusel_s2::data::SOLDIERS;
use wusel_s2::geometry::Pt;
use wusel_s2::ground::ResourceKind;
use wusel_s2::notes::{Message, Note as Note2};
use wusel_s3::geo::Pos as Pos3;
use wusel_s3::kinds::Resource;
use wusel_s3::notify::Notice;
use wusel_wl::Note as NoteWl;
use wusel_wl::scripted::Deed;

macro_rules! kinds {
    ($($kind:ident $name:literal [$($field:literal)*] $says:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename = "ScriptEventKind")]
        pub enum EventKind { $(#[doc = $says] $kind,)* }

        impl EventKind {
            pub const ALL: &'static [EventKind] = &[$(EventKind::$kind,)*];

            pub fn name(self) -> &'static str {
                match self { $(EventKind::$kind => $name,)* }
            }

            /// What the event has, and what one can ask for in the middle of `on`.
            pub fn fields(self) -> &'static [&'static str] {
                match self { $(EventKind::$kind => &[$($field),*],)* }
            }

            pub fn says(self) -> &'static str {
                match self { $(EventKind::$kind => $says,)* }
            }
        }
    };
}

kinds! {
    BuildingPlaced "building_placed" ["player" "place" "building" "what"] "A building site was set up.",
    BuildingFinished "building_finished" ["player" "place" "building" "what"] "A building is ready.",
    BuildingLost "building_lost" ["player" "place" "what" "by"] "A building is gone: burnt, torn down, lost with the land. `by` is nil if nobody else did it.",
    BuildingTaken "building_taken" ["player" "place" "building" "what" "from"] "A tower has a new owner, `player`.",
    UnitMade "unit_made" ["player" "place" "unit" "what"] "Somebody came out of a house or learned a trade.",
    UnitDied "unit_died" ["player" "place" "what" "by"] "Somebody is dead. `by` is nil if nobody else did it.",
    Attacked "attacked" ["player" "place" "by"] "A fight begins: `player` was hit. More hits near there belong to the same fight.",
    AreaEntered "area_entered" ["player" "place" "area" "unit" "what"] "Somebody walked into an area. It is looked at once a second.",
    AreaLeft "area_left" ["player" "place" "area" "unit" "what"] "Somebody walked out of an area.",
    AreaTaken "area_taken" ["place" "area" "team" "from"] "More than half of an area belongs to `team` now, or no longer to anybody. It is looked at once a second.",
    Found "found" ["player" "place" "what"] "A geologist found something.",
    ShipFinished "ship_finished" ["player" "place" "unit" "what"] "A ship is ready.",
    VehicleFinished "vehicle_finished" ["player" "place" "unit" "what"] "A war machine or a cart is ready.",
    SpellCast "spell_cast" ["player" "place" "what"] "A priest cast a spell.",
    PlayerLost "player_lost" ["player" "place"] "A player is out: no tower left, or beaten by a rule. This is told also with `match.usual_end = false`.",
    MatchOver "match_over" ["teams"] "Somebody has won.",
    ClockOver "clock_over" ["clock"] "A clock of this script is at zero.",
    GoalDone "goal_done" ["goal"] "A goal of this script is reached.",
}

impl EventKind {
    pub fn named(name: &str) -> Option<EventKind> {
        Self::ALL.iter().copied().find(|k| k.name() == words::plain(name))
    }

    /// [`EventKind::says`] for a reader of this language.
    pub fn says_in(self, language: &str) -> &'static str {
        super::help::of_event(self, language)
    }

    /// Somebody has to look all the time.
    pub fn is_about_areas(self) -> bool {
        matches!(self, EventKind::AreaEntered | EventKind::AreaLeft | EventKind::AreaTaken)
    }
}

/// Something that has happened. What a kind has is in [`EventKind::fields`]; players are 0 if
/// there is none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename = "ScriptEvent")]
pub struct Event {
    pub kind: EventKind,
    pub player: u8,
    pub at: Option<At>,
    /// The name in its own game, which says most.
    pub what: String,
    /// `by` or `from`.
    pub other: u8,
    /// The building, unit, clock or goal.
    pub thing: Option<Handle>,
    pub area: Option<Area>,
    pub team: Option<u32>,
    pub from_team: Option<u32>,
}

impl Event {
    pub fn new(kind: EventKind) -> Event {
        Event { kind, player: 0, at: None, what: String::new(), other: 0, thing: None, area: None, team: None, from_team: None }
    }
}

/// The middle part of `on`: what is `None` does not matter.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename = "ScriptFilter")]
pub struct Filter {
    pub player: Option<Vec<u8>>,
    /// Of `by` and `from`.
    pub other: Option<Vec<u8>>,
    pub what: Option<Vec<String>>,
    pub area: Option<Area>,
    pub team: Option<u32>,
    pub from_team: Option<u32>,
    pub thing: Option<Handle>,
}

impl Filter {
    pub fn fits(&self, e: &Event, measure: Measure) -> bool {
        let among = |wanted: &Option<Vec<u8>>, p: u8| wanted.as_ref().is_none_or(|w| w.contains(&p));
        let same_area = |a: &Area| if e.kind.is_about_areas() { e.area == Some(*a) } else { e.at.is_some_and(|p| measure.has(*a, p)) };
        among(&self.player, e.player)
            && among(&self.other, e.other)
            && self.what.as_ref().is_none_or(|w| w.iter().any(|w| means(w, &e.what)))
            && self.area.as_ref().is_none_or(same_area)
            && self.team.is_none_or(|t| e.team == Some(t))
            && self.from_team.is_none_or(|t| e.from_team == Some(t))
            && self.thing.is_none_or(|t| e.thing == Some(t))
    }
}

/// Whether a thing with this name of its own game belongs to a word.
pub(super) fn means(word: &str, own: &str) -> bool {
    fn meet<T: PartialEq>(a: &[T], b: &[T]) -> bool {
        a.iter().any(|x| b.contains(x))
    }
    let (Some(word), Some(own)) = (find(word), find(own)) else { return false };
    let (a, b) = (&word.what, &own.what);
    meet(&a.s4.goods, &b.s4.goods)
        || meet(&a.s4.houses, &b.s4.houses)
        || meet(&a.s4.people, &b.s4.people)
        || meet(&a.s4.vehicles, &b.s4.vehicles)
        || meet(&a.s4.spells, &b.s4.spells)
        || meet(&a.s3.goods, &b.s3.goods)
        || meet(&a.s3.houses, &b.s3.houses)
        || meet(&a.s3.people, &b.s3.people)
        || meet(&a.s3.spells, &b.s3.spells)
        || meet(&a.s2.goods, &b.s2.goods)
        || meet(&a.s2.houses, &b.s2.houses)
        || meet(&a.s2.people, &b.s2.people)
        || a.s2.ships && b.s2.ships
        || meet(&a.wl.goods, &b.wl.goods)
        || meet(&a.wl.houses, &b.wl.houses)
        || meet(&a.wl.people, &b.wl.people)
        || a.wl.ships && b.wl.ships
}

pub(super) fn at4(p: Pos4) -> Option<At> {
    Some([u16::try_from(p.x).ok()?, u16::try_from(p.y).ok()?])
}

pub(super) fn at3(p: Pos3) -> Option<At> {
    Some([u16::try_from(p.x).ok()?, u16::try_from(p.y).ok()?])
}

/// What geologists find, by the numbers of Settlers IV.
const GROUND_4: [&str; 6] = ["fish", "coal", "iron_ore", "gold_ore", "sulfur", "stone"];

fn ground3(what: Resource) -> &'static str {
    match what {
        Resource::Coal => "coal",
        Resource::GoldOre => "gold_ore",
        Resource::IronOre => "iron_ore",
        Resource::Fish => "fish",
        Resource::Gemstone => "gems",
        Resource::Brimstone => "sulfur",
        Resource::Nothing => "",
    }
}

fn ground2(what: ResourceKind) -> &'static str {
    match what {
        ResourceKind::Coal => "coal",
        ResourceKind::Gold => "gold_ore",
        ResourceKind::Iron => "iron_ore",
        ResourceKind::Granite => "stone",
        ResourceKind::Water => "water",
        ResourceKind::Fish => "fish",
        ResourceKind::Nothing => "",
    }
}

/// Hits nearer than this and not longer ago belong to the same fight, as in Settlers III.
const FIGHT_CELLS: u16 = 30;
const FIGHT_ENDS: u64 = 30_000;

impl Shared {
    /// Whether this hit begins a fight.
    fn is_new_fight(&mut self, measure: Measure, player: u8, by: u8, at: At, now: u64) -> bool {
        self.fights.retain(|f| now < f.last + FIGHT_ENDS);
        let near = Area { at, radius: FIGHT_CELLS };
        match self.fights.iter_mut().find(|f| (f.player, f.by) == (player, by) && measure.has(near, f.at)) {
            Some(f) => {
                (f.at, f.last) = (at, now);
                false
            }
            None => {
                self.fights.push(Fight { player, by, at, last: now });
                true
            }
        }
    }

    /// The object of a building; a tower in two games is one.
    pub(super) fn house(&mut self, m: &Match, house: House) -> Handle {
        match m.mixed().filter(|m| m.s3().is_some()).and_then(|_| self.tower_number(m, house)) {
            Some(n) => House::tower(n),
            None => house.handle(),
        }
    }

    fn tower_number(&mut self, m: &Match, house: House) -> Option<u32> {
        let same = |b: &super::state::Both| match house {
            House::S4(id, uid) => b.s4 == Some((id, uid)),
            House::S3(id) => b.s3 == Some(id),
            House::S2(_) | House::Wl(_) => false,
        };
        if let Some((n, _)) = self.towers.iter().find(|(_, b)| same(b)) {
            return Some(*n);
        }
        if !m.is_tower(house) {
            return None;
        }
        self.next_tower += 1;
        let both = match house {
            House::S4(id, uid) => super::state::Both { s4: Some((id, uid)), s3: None },
            House::S3(id) => super::state::Both { s4: None, s3: Some(id) },
            House::S2(_) | House::Wl(_) => return None,
        };
        self.towers.insert(self.next_tower, both);
        Some(self.next_tower)
    }

    /// The towers that stand in both games, as they are after a tick.
    pub(super) fn match_towers(&mut self, m: &Match) {
        let Some(mixed) = m.mixed().filter(|m| m.s3().is_some()) else { return };
        for pair in mixed.s3_pairs() {
            let s4 = m.s4().and_then(|g| g.named(pair.s4)).map(|n| (n.id, n.uid));
            let known = self.towers.values().any(|b| b.s4 == s4 && b.s3 == Some(pair.s3));
            if known || s4.is_none() {
                continue;
            }
            let both = super::state::Both { s4, s3: Some(pair.s3) };
            let same = self.towers.iter().find(|(_, b)| b.s4 == s4 || b.s3 == Some(pair.s3)).map(|(n, _)| *n);
            let n = same.unwrap_or_else(|| {
                self.next_tower += 1;
                self.next_tower
            });
            self.towers.insert(n, both);
        }
        self.towers.retain(|_, b| {
            let in4 = b.s4.is_some_and(|(id, uid)| m.is_there(House::S4(id, uid)));
            let in3 = b.s3.is_some_and(|id| m.is_there(House::S3(id)));
            // (what is left when one of them is gone is still the same tower)
            in4 || in3
        });
    }

    /// Takes what has happened in the rules since the last time.
    pub(super) fn collect(&mut self, m: &mut Match, notices: &[Notice], now: u64) -> Vec<Event> {
        let happened = m.s4_mut().map(|g| g.take_happened()).unwrap_or_default();
        let mut all = Vec::new();
        for h in happened {
            all.extend(self.of_s4(m, h, now));
        }
        for n in notices {
            all.extend(self.of_s3(m, *n));
        }
        all
    }

    fn of_s4(&mut self, m: &Match, h: Happened, now: u64) -> Option<Event> {
        use EventKind as K;
        let plays = |p: u8| p != 0 && m.game_of(p) == GameId::S4;
        let own = |thing: Thing| words::own_name(thing).to_owned();
        let house = |shared: &mut Shared, b: Named| Some(shared.house(m, House::S4(b.id, b.uid)));
        let unit = |u: Named| Some(Unit::S4(u.id, u.uid).handle());
        let kind_of = |b: Named| m.house(House::S4(b.id, b.uid)).map(|i| i.thing);
        let sort = |u: Named| m.unit(Unit::S4(u.id, u.uid)).map(|i| i.thing);
        let foe = |by: u8, player: u8| if by == player { 0 } else { by };
        Some(match h {
            Happened::Placed { player, building, at } => {
                Event { player, at: at4(at), what: own(kind_of(building)?), thing: house(self, building), ..Event::new(K::BuildingPlaced) }
            }
            Happened::Finished { player, building, at } => {
                Event { player, at: at4(at), what: own(kind_of(building)?), thing: house(self, building), ..Event::new(K::BuildingFinished) }
            }
            Happened::Gone { player, btype, at, by, .. } => {
                Event { player, at: at4(at), what: own(Thing::House4(btype)), other: foe(by, player), ..Event::new(K::BuildingLost) }
            }
            Happened::Taken { building, from, to, at } if plays(to) => {
                Event { player: to, at: at4(at), what: own(kind_of(building)?), thing: house(self, building), other: from, ..Event::new(K::BuildingTaken) }
            }
            Happened::Made { player, unit: u, at } => {
                Event { player, at: at4(at), what: own(sort(u)?), thing: unit(u), ..Event::new(K::UnitMade) }
            }
            Happened::Died { player, stype, at, by, .. } => {
                Event { player, at: at4(at), what: own(Thing::Unit4(stype)), other: foe(by, player), ..Event::new(K::UnitDied) }
            }
            Happened::Hit { player, at, by } if plays(player) && by != player => {
                let place = at4(at)?;
                self.is_new_fight(Measure::Slanted, player, by, place, now).then(|| Event { player, at: Some(place), other: by, ..Event::new(K::Attacked) })?
            }
            Happened::Found { player, what, at } => {
                Event { player, at: at4(at), what: GROUND_4.get(usize::from(what))?.to_string(), ..Event::new(K::Found) }
            }
            Happened::VehicleMade { player, unit: u, vtype, at } => {
                let kind = if wusel_game::vehicle::is_ship(vtype) { K::ShipFinished } else { K::VehicleFinished };
                Event { player, at: at4(at), what: own(Thing::Vehicle4(vtype)), thing: unit(u), ..Event::new(kind) }
            }
            Happened::VehicleGone { player, vtype, at, by, .. } => {
                Event { player, at: at4(at), what: own(Thing::Vehicle4(vtype)), other: foe(by, player), ..Event::new(K::UnitDied) }
            }
            Happened::Spell { player, spell, at } => {
                Event { player, at: at4(at), what: own(Thing::Spell4(spell)), ..Event::new(K::SpellCast) }
            }
            // (told for all games together)
            Happened::PlayerLost { .. } | Happened::Taken { .. } | Happened::Hit { .. } => return None,
        })
    }

    fn of_s3(&mut self, m: &Match, n: Notice) -> Option<Event> {
        use EventKind as K;
        // (its players count from 0; those of other games are only guests)
        let mine = |p: u8| Some(p + 1).filter(|&p| m.game_of(p) == GameId::S3);
        let own = |thing: Thing| words::own_name(thing).to_owned();
        let kind_of = |b| m.house(House::S3(b)).map(|i| i.thing);
        let foe = |by: Option<u8>, player: u8| by.filter(|&b| b != player).map_or(0, |b| b + 1);
        Some(match n {
            Notice::BuildingPlaced { player, building, at } => {
                let what = own(kind_of(building)?);
                Event { player: mine(player)?, at: at3(at), what, thing: Some(self.house(m, House::S3(building))), ..Event::new(K::BuildingPlaced) }
            }
            Notice::BuildingFinished { player, building, at } => {
                let what = own(kind_of(building)?);
                Event { player: mine(player)?, at: at3(at), what, thing: Some(self.house(m, House::S3(building))), ..Event::new(K::BuildingFinished) }
            }
            Notice::BuildingGone { player, kind, at, by, .. } => {
                Event { player: mine(player)?, at: at3(at), what: own(Thing::House3(kind)), other: foe(by, player), ..Event::new(K::BuildingLost) }
            }
            Notice::TowerConquered { building, player: from, by: to, at } | Notice::TowerGiven { building, player: from, to, at } => {
                let (player, what) = (mine(to)?, own(kind_of(building)?));
                Event { player, at: at3(at), what, thing: Some(self.house(m, House::S3(building))), other: from + 1, ..Event::new(K::BuildingTaken) }
            }
            Notice::Made { player, movable, kind, at } => {
                Event { player: mine(player)?, at: at3(at), what: own(Thing::Unit3(kind)), thing: Some(Unit::S3(movable).handle()), ..Event::new(K::UnitMade) }
            }
            Notice::MovableDied { player, kind, at, by, .. } => {
                Event { player: mine(player)?, at: at3(at), what: own(Thing::Unit3(kind)), other: foe(by, player), ..Event::new(K::UnitDied) }
            }
            Notice::Attacked { player, by, at } => Event { player: mine(player)?, at: at3(at), other: by + 1, ..Event::new(K::Attacked) },
            Notice::Found { player, what, at } => Event { player: mine(player)?, at: at3(at), what: ground3(what).into(), ..Event::new(K::Found) },
            Notice::ShipFinished { player, movable, at } | Notice::MachineFinished { player, movable, at } => {
                let ship = matches!(n, Notice::ShipFinished { .. });
                let what = own(m.unit(Unit::S3(movable))?.thing);
                let kind = if ship { K::ShipFinished } else { K::VehicleFinished };
                Event { player: mine(player)?, at: at3(at), what, thing: Some(Unit::S3(movable).handle()), ..Event::new(kind) }
            }
            Notice::SpellCast { player, spell, at } => Event { player: mine(player)?, at: at3(at), what: own(Thing::Spell3(spell)), ..Event::new(K::SpellCast) },
            _ => return None,
        })
    }

    /// The news of The Settlers II, and of the first game: its players count from 0.
    pub(super) fn of_s2<'a>(&mut self, m: &'a Match, notes: impl Iterator<Item = &'a Note2>, now: u64) -> Vec<Event> {
        use EventKind as K;
        let Some(g) = m.s2().filter(|_| m.mixed().is_none()) else { return Vec::new() };
        let own = |thing: Thing| words::own_name(thing).to_owned();
        let house = |at: Pt| in_s2::house_at(g, at).map(|id| House::S2(id).handle());
        let new = |kind, player: u8, at: Pt| Event { player: player + 1, at: Some(at2(at)), ..Event::new(kind) };
        let mut all = Vec::new();
        // (a tower is lost before somebody else has it, and a castle falls before it is gone)
        let (mut lost, mut fallen) = (None, None);
        for n in notes {
            let e = match n {
                Note2::SitePlaced { player, at, building } => Event { what: own(Thing::House2(*building)), thing: house(*at), ..new(K::BuildingPlaced, *player, *at) },
                Note2::BuildingFinished { player, at, building } => {
                    Event { what: own(Thing::House2(*building)), thing: house(*at), ..new(K::BuildingFinished, *player, *at) }
                }
                Note2::CastleFalls { by, at, .. } => {
                    fallen = Some((*at, by + 1));
                    continue;
                }
                Note2::BuildingDestroyed { player, at, building } => {
                    let by = fallen.take().filter(|f| f.0 == *at).map_or(0, |f| f.1);
                    Event { what: own(Thing::House2(*building)), other: by, ..new(K::BuildingLost, *player, *at) }
                }
                Note2::Message { player, message: Message::Lost(_), at: Some(at) } => {
                    lost = Some((*at, player + 1));
                    continue;
                }
                Note2::Message { player, message: Message::Captured(typ), at: Some(at) } => {
                    let from = lost.take().filter(|l| l.0 == *at).map_or(0, |l| l.1);
                    Event { what: own(Thing::House2(*typ)), thing: house(*at), other: from, ..new(K::BuildingTaken, *player, *at) }
                }
                Note2::Message { player, message: Message::UnderAttack(_), at: Some(at) } => {
                    let who = in_s2::house_at(g, *at).map(|id| g.attackers_of(id)).unwrap_or_default();
                    for by in who.iter().map(|p| p as u8 + 1).filter(|by| *by != player + 1) {
                        if self.is_new_fight(m.measure(), player + 1, by, at2(*at), now) {
                            all.push(Event { other: by, ..new(K::Attacked, *player, *at) });
                        }
                    }
                    continue;
                }
                Note2::Message { player, message: Message::Found(what), at: Some(at) } => Event { what: ground2(*what).into(), ..new(K::Found, *player, *at) },
                Note2::ShipBuilt { player, ship } if m.unit(Unit::S2(*ship)).is_some() => {
                    Event { what: own(Thing::Ship2), thing: Some(Unit::S2(*ship).handle()), ..new(K::ShipFinished, *player, g.pos(*ship)) }
                }
                Note2::Recruited { player, at, count } => {
                    let one = Event { what: own(Thing::Unit2(SOLDIERS[0])), ..new(K::UnitMade, *player, *at) };
                    all.extend(std::iter::repeat_n(one, *count as usize));
                    continue;
                }
                Note2::SoldierDied { player, by, rank, at } => {
                    Event { what: own(Thing::Unit2(SOLDIERS[*rank])), other: by.map_or(0, |b| b + 1), ..new(K::UnitDied, *player, *at) }
                }
                _ => continue,
            };
            all.push(e);
        }
        all
    }

    /// The news of Widelands.
    pub(super) fn of_wl<'a>(&mut self, m: &'a Match, notes: impl Iterator<Item = &'a NoteWl>, now: u64) -> Vec<Event> {
        use EventKind as K;
        let Some(g) = m.wl() else { return Vec::new() };
        let own = |thing: Thing| words::own_name(thing).to_owned();
        let kind_of = |b| own(in_wl::house_thing(&g.data, b));
        let trade_of = |w| own(in_wl::worker_thing(&g.data, w));
        let house = |at| in_wl::house_at(g, at).map(|id| House::Wl(id).handle());
        let new = |kind, player: u8, at| Event { player, at: Some(at_wl(at)), ..Event::new(kind) };
        let mut all = Vec::new();
        for n in notes {
            let NoteWl::Deed(deed) = n else { continue };
            all.push(match *deed {
                Deed::Placed { player, at, kind } => Event { what: kind_of(kind), thing: house(at), ..new(K::BuildingPlaced, player, at) },
                Deed::Finished { player, at, kind } => Event { what: kind_of(kind), thing: house(at), ..new(K::BuildingFinished, player, at) },
                Deed::Gone { player, at, kind, by } => Event { what: kind_of(kind), other: by, ..new(K::BuildingLost, player, at) },
                Deed::Taken { player, from, at, kind } => Event { what: kind_of(kind), thing: house(at), other: from, ..new(K::BuildingTaken, player, at) },
                Deed::Made { player, at, kind } => Event { what: trade_of(kind), ..new(K::UnitMade, player, at) },
                Deed::Died { player, at, kind, by } => Event { what: trade_of(kind), other: by, ..new(K::UnitDied, player, at) },
                Deed::Attacked { player, at, by } if self.is_new_fight(m.measure(), player, by, at_wl(at), now) => {
                    Event { other: by, ..new(K::Attacked, player, at) }
                }
                Deed::Found { player, at, what } => {
                    let what = match g.data.resources[what.index()].name.as_str() {
                        "resource_coal" => "coal",
                        "resource_iron" => "iron_ore",
                        "resource_gold" => "gold_ore",
                        "resource_stones" => "stone",
                        "resource_water" => "water",
                        "resource_fish" => "fish",
                        _ => "",
                    };
                    Event { what: what.into(), ..new(K::Found, player, at) }
                }
                Deed::ShipBuilt { player, ship } => {
                    let unit = Unit::Wl(ship);
                    let Some(at) = m.unit(unit).map(|i| i.at) else { continue };
                    Event { player, at: Some(at), what: own(Thing::ShipWl), thing: Some(unit.handle()), ..Event::new(K::ShipFinished) }
                }
                Deed::Attacked { .. } => continue,
            });
        }
        all
    }

    /// Who is out since the last look, and whether the match is.
    pub(super) fn look_for_losers(&mut self, m: &Match) -> Vec<Event> {
        let mut all = Vec::new();
        for player in 1..=m.players() {
            if !m.plays(player) || self.lost.contains(&player) {
                continue;
            }
            let has_tower = m.has_tower(player);
            if has_tower {
                self.settled.insert(player);
            }
            // (without the usual end nobody else says it)
            let homeless = self.own_end && self.settled.contains(&player) && !has_tower;
            if m.defeated(player) || homeless {
                self.lost.insert(player);
                all.push(Event { player, at: m.start_of(player), ..Event::new(EventKind::PlayerLost) });
            }
        }
        if !self.over && m.is_decided() {
            self.over = true;
            all.push(Event::new(EventKind::MatchOver));
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_look_at_every_part() {
        let e = Event { player: 2, at: Some([50, 60]), what: "s4:guardtowersmall".into(), other: 3, ..Event::new(EventKind::BuildingTaken) };
        let none = Filter::default();
        assert!(none.fits(&e, Measure::Slanted));
        let what = |w: &str| Filter { what: Some(vec![w.into()]), ..Filter::default() };
        assert!(["towers", "tower", "buildings", "s4:guardtowersmall"].iter().all(|w| what(w).fits(&e, Measure::Slanted)));
        assert!(["castle", "s3:tower", "land", "board"].iter().all(|w| !what(w).fits(&e, Measure::Slanted)));
        assert!(Filter { player: Some(vec![1, 2]), other: Some(vec![3]), ..none.clone() }.fits(&e, Measure::Slanted));
        assert!(!Filter { player: Some(vec![1]), ..none.clone() }.fits(&e, Measure::Slanted) && !Filter { other: Some(vec![2]), ..none.clone() }.fits(&e, Measure::Slanted));
        let near = |radius| Filter { area: Some(Area { at: [50, 65], radius }), ..Filter::default() };
        assert!(near(5).fits(&e, Measure::Slanted) && !near(4).fits(&e, Measure::Slanted));
    }

    #[test]
    fn many_hits_are_one_fight() {
        let mut s = Shared::default();
        assert!(s.is_new_fight(Measure::Slanted, 1, 2, [50, 50], 0));
        assert!(!s.is_new_fight(Measure::Slanted, 1, 2, [60, 60], 20_000));
        assert!(s.is_new_fight(Measure::Slanted, 1, 3, [60, 60], 20_000) && s.is_new_fight(Measure::Slanted, 1, 2, [150, 60], 20_000));
        assert!(!s.is_new_fight(Measure::Slanted, 1, 2, [70, 60], 45_000));
        assert!(s.is_new_fight(Measure::Slanted, 1, 2, [70, 60], 80_000));
    }

    #[test]
    fn kinds_have_names() {
        for &k in EventKind::ALL {
            assert_eq!(EventKind::named(k.name()), Some(k));
            assert!(!k.says().is_empty() && !k.fields().is_empty());
        }
    }
}
