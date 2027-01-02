// SPDX-License-Identifier: GPL-3.0-or-later

//! The letters in a player's post office. The rules only call out what
//! happened, once; the letters are kept here. They are not part of the state,
//! so a client that saves a match should save them too: [`Letters`] is plain
//! data, see [`Letters::list`] and [`Letters::restore`].

use crate::names;
use wusel_s2::State;
use wusel_s2::data::{BuildingType, FRAME_MS};
use wusel_s2::notes::Message as News;
use wusel_s2::object::Kind;
use wusel_s2::pacts::{PactKind, PactState};
use serde::{Deserialize, Serialize};
use wusel_ui_s2::game::{self as ui, Building};

/// Older letters are thrown away.
const MOST: usize = 100;

/// A treaty somebody offers; needed to accept it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub by: u8,
    pub kind: PactKind,
    pub id: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Letter {
    pub message: ui::Message,
    #[serde(default)]
    pub offer: Option<Offer>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Letters {
    list: Vec<Letter>,
    next: u32,
}

/// Words for what the original has no letters about.
pub struct Words<'a> {
    pub names: &'a [String],
    pub german: bool,
}

impl Words<'_> {
    fn name(&self, player: u8) -> &str {
        self.names.get(player as usize).map_or("?", String::as_str)
    }

    fn pick(&self, german: String, english: String) -> String {
        if self.german { german } else { english }
    }
}

/// Played time in seconds.
pub fn seconds(state: &State) -> u32 {
    state.now() / (1000 / FRAME_MS)
}

impl Letters {
    pub fn list(&self) -> &[Letter] {
        &self.list
    }

    /// Letters from a savegame.
    pub fn restore(&mut self, mut list: Vec<Letter>) {
        list.truncate(MOST);
        for (id, letter) in list.iter_mut().enumerate() {
            letter.message.id = id as u32;
        }
        self.next = list.len() as u32;
        self.list = list;
    }

    /// For a savegame: a letter a line, as JSON, so that later versions can
    /// still read it.
    pub fn to_text(&self) -> String {
        self.list.iter().filter_map(|l| serde_json::to_string(l).ok()).map(|l| l + "\n").collect()
    }

    /// What [`Letters::to_text`] wrote; letters this version does not know are
    /// left out.
    pub fn from_text(text: &str) -> Vec<Letter> {
        text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
    }

    pub fn messages(&self) -> Vec<ui::Message> {
        self.list.iter().map(|l| l.message.clone()).collect()
    }

    /// The place of the newest message that has one.
    pub fn last_place(&self) -> Option<(u16, u16)> {
        self.list.iter().rev().find_map(|l| l.message.at.map(|p| (p.x, p.y)))
    }

    pub fn remove(&mut self, id: u32) {
        self.list.retain(|l| l.message.id != id);
    }

    /// The state was replaced: letters from its future have not come yet.
    pub fn reset(&mut self, state: &State) {
        let now = seconds(state);
        self.list.retain(|l| l.message.time <= now);
    }

    /// The offer of a treaty that is still open.
    pub fn offer(&self, state: &State, me: u8, by: u8, kind: PactKind) -> Option<Offer> {
        let open = state.pact(kind, by, me) == PactState::Offered;
        let letters = self.list.iter().rev().filter_map(|l| l.offer);
        open.then(|| letters.into_iter().find(|o| o.by == by && o.kind == kind)).flatten()
    }

    pub fn write(&mut self, time: u32, kind: ui::MessageKind, news: ui::News, at: Option<ui::Point>) {
        let message = ui::Message { id: self.next, kind, time, news, at };
        self.add(Letter { message, offer: None });
    }

    fn add(&mut self, letter: Letter) {
        self.next += 1;
        self.list.push(letter);
        if self.list.len() > MOST {
            self.list.remove(0);
        }
    }

    /// A message of the rules for this player. `false`: it is not worth a
    /// letter.
    pub fn take(
        &mut self,
        state: &State,
        words: &Words,
        news: &News,
        at: Option<wusel_s2::geometry::Pt>,
    ) -> bool {
        use ui::MessageKind as K;
        let place = at.map(names::point);
        let mut offer = None;
        let (kind, news) = match news {
            News::LostLand => (K::Military, ui::News::LandLost(built_at(state, at))),
            News::BuildingFinished(typ) => {
                (K::Economy, ui::News::StoreReady(names::building_shown(*typ).into()))
            }
            News::Exhausted(typ) => (K::Economy, exhausted(*typ)),
            News::EmergencyStarted => (K::Economy, ui::News::Emergency(true)),
            News::EmergencyOver => (K::Economy, ui::News::Emergency(false)),
            // The flags show it already.
            News::DonkeyRoad => return false,
            News::PactOffered { by, kind, id, .. } => {
                offer = Some(Offer { by: *by, kind: *kind, id: *id });
                let alliance = *kind == PactKind::Alliance;
                (K::Other, ui::News::Offer { from: *by as usize, alliance })
            }
            News::Pact { with, kind, made } => {
                let who = words.name(*with);
                let text = match (kind, made) {
                    (PactKind::Alliance, true) => {
                        words.pick(format!("Bündnis mit {who} geschlossen."), format!("Alliance with {who} made."))
                    }
                    (PactKind::NonAggression, true) => {
                        words.pick(format!("Frieden mit {who} geschlossen."), format!("Peace with {who} made."))
                    }
                    (PactKind::Alliance, false) => words
                        .pick(format!("Das Bündnis mit {who} ist beendet."), format!("The alliance with {who} is over.")),
                    (PactKind::NonAggression, false) => words
                        .pick(format!("Der Frieden mit {who} ist beendet."), format!("The peace with {who} is over.")),
                };
                (K::Other, ui::News::Text(text))
            }
            News::PactCancelRequest { by, .. } => {
                let who = words.name(*by);
                let text = words.pick(
                    format!("{who} möchte den Vertrag mit euch beenden."),
                    format!("{who} wants to end the treaty with you."),
                );
                (K::Other, ui::News::Text(text))
            }
            News::LocationFromAlly { by } => {
                let who = words.name(*by);
                let text =
                    words.pick(format!("{who} zeigt euch einen Ort."), format!("{who} shows you a place."));
                (K::Other, ui::News::Text(text))
            }
            News::ToolsFinished => {
                let text = words.pick(
                    "Alle bestellten Werkzeuge sind fertig.".to_string(),
                    "All ordered tools are finished.".to_string(),
                );
                (K::Economy, ui::News::Text(text))
            }
            News::Occupied(typ) => (K::Military, ui::News::Occupied(names::building_shown(*typ).into())),
            News::UnderAttack(_) => (K::Military, ui::News::Attacked),
            News::Captured(typ) => (K::Military, ui::News::Captured(names::building_shown(*typ).into())),
            News::Lost(typ) | News::Destroyed(typ) => {
                (K::Military, ui::News::Lost(names::building_shown(*typ).into()))
            }
            News::CatapultFires => (K::Military, ui::News::Bombarded),
            News::ShipReady { .. } => (K::Economy, ui::News::ShipReady),
            News::ExpeditionReady { .. } => (K::Economy, ui::News::ExpeditionReady),
            News::ExpeditionArrived { .. } => (K::Economy, ui::News::ExpeditionLanded),
            News::EnemyLand => {
                let text = words.pick(
                    "Ein Schiff hat feindliches Land entdeckt.".to_string(),
                    "A ship has discovered enemy land.".to_string(),
                );
                (K::Military, ui::News::Text(text))
            }
            News::Caravan { from, .. } => {
                let who = words.name(*from);
                let text = words.pick(
                    format!("Eine Karawane von {who} ist angekommen."),
                    format!("A caravan from {who} has arrived."),
                );
                (K::Economy, ui::News::Text(text))
            }
            News::TowerOccupied => (K::Military, ui::News::LookoutOccupied),
            News::Found(kind) => (K::Geologist, ui::News::Found(names::resource(*kind))),
            News::Other(text) => (K::Other, ui::News::Text((*text).to_string())),
        };
        let message = ui::Message { id: self.next, kind, time: seconds(state), news, at: place };
        self.add(Letter { message, offer });
        true
    }
}

fn built_at(state: &State, at: Option<wusel_s2::geometry::Pt>) -> Building {
    let id = at.and_then(|p| state.object_at(p)).and_then(|id| state.obj(id));
    match id.map(|o| &o.kind) {
        Some(Kind::Building(b)) => names::building_shown(b.typ).into(),
        Some(Kind::Site(s)) => names::building_shown(s.typ).into(),
        _ => Building::Barracks,
    }
}

fn exhausted(typ: BuildingType) -> ui::News {
    match typ {
        BuildingType::Well => ui::News::WellDry,
        BuildingType::Fishery => ui::News::NoFish,
        BuildingType::Quarry => ui::News::NoStone,
        typ => ui::News::MineExhausted(names::building_shown(typ).into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Letters survive a savegame, and one that a later version wrote does not
    /// take the others with it.
    #[test]
    fn text_and_back() {
        let mut a = Letters::default();
        a.write(5, ui::MessageKind::Military, ui::News::LandLost(Building::Barracks), Some(ui::Point { x: 3, y: 9 }));
        a.write(70, ui::MessageKind::Other, ui::News::Text("Hello\nthere".into()), None);
        let offer = Offer { by: 2, kind: PactKind::Alliance, id: 77 };
        let news = ui::News::Offer { from: 2, alliance: true };
        a.add(Letter { message: ui::Message { id: 2, kind: ui::MessageKind::Other, time: 80, news, at: None }, offer: Some(offer) });
        let text = a.to_text() + "{\"message\":{\"id\":1,\"kind\":\"Weather\",\"time\":3,\"news\":\"Rain\",\"at\":null}}\n";
        let mut b = Letters::default();
        b.restore(Letters::from_text(&text));
        assert!(text.contains("{\"LandLost\":\"Barracks\"}"), "as in every savegame: {text}");
        assert_eq!(a, b);
    }
}
