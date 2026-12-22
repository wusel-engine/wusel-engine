// Copyright (C) 2005 - 2025 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What happens in a mission.
//!
//! Most conditions are looked up every frame while an event waits for them: a building that
//! stands, the owner of a place, whether it was seen. So nothing is missed when it has come
//! true too early. Three things pass and have to be written down when they happen; the
//! functions for them are called by the rest of the rules and do nothing without a mission.

use super::{
    Campaign, Event, Goal, HUMAN, Mission, Outcome, Page, PageKind, Picture, Place, TextFile, TextId, Trigger,
};
use crate::State;
use crate::geometry::Pt;
use crate::ground::ResourceKind;
use crate::nature::Picture as MapPicture;
use crate::notes::Note;
use crate::object::Kind;
use crate::statistics::Stat;
use crate::visibility::Fog;

/// Pictures of the gate in the archive of the landscape.
pub(crate) const CLOSED_GATE: MapPicture = MapPicture { archive: 0, index: 560 };
pub(crate) const OPEN_GATE: MapPicture = MapPicture { archive: 0, index: 561 };

impl From<Place> for Pt {
    fn from((x, y): Place) -> Self {
        Self::new(x, y)
    }
}

impl State {
    // Called from other parts of the rules

    /// A player is about to see a node. To be called before the fog changes.
    pub(crate) fn mission_sees(&mut self, p: Pt, player: u8) {
        if self.mission.is_some() && *self.fog(p, player) == Fog::Unseen {
            self.contact(p, player);
        }
    }

    /// These nodes have a new owner.
    pub(crate) fn mission_land_changed(&mut self, nodes: &[Pt]) {
        if self.mission.is_none() {
            return;
        }
        for &p in nodes {
            for player in 0..self.players.len() as u8 {
                if self.sees(p, player) {
                    self.contact(p, player);
                }
            }
        }
    }

    /// `player` sees a node; does the human player meet somebody there?
    fn contact(&mut self, p: Pt, player: u8) {
        let Some(owner) = self.world.owner(p).checked_sub(1) else { return };
        let other = match (player, owner) {
            (HUMAN, HUMAN) => return,
            (HUMAN, other) | (other, HUMAN) => other,
            _ => return,
        };
        if let Some(progress) = &mut self.mission
            && !progress.contacts.iter().any(|&(who, _)| who == other)
        {
            progress.contacts.push((other, p));
        }
    }

    /// A geologist has found something.
    pub(crate) fn mission_found(&mut self, player: u8, kind: ResourceKind, at: Pt) {
        if let Some(progress) = &mut self.mission
            && player == HUMAN
            && !progress.found.iter().any(|&(known, _)| known == kind)
        {
            progress.found.push((kind, at));
        }
    }

    /// Once per frame.
    pub(crate) fn mission_step(&mut self) {
        let Some(progress) = &self.mission else { return };
        let Some(mission) = progress.id.mission() else { return };
        self.play_mission(mission);
    }

    /// The same for any script, so that tests can bring their own.
    pub(crate) fn play_mission(&mut self, mission: &Mission) {
        let now = self.now();
        let human_is_out = self.player(HUMAN).defeated;
        let Some(progress) = &mut self.mission else { return };
        if progress.outcome == Outcome::Lost {
            return;
        }
        if progress.outcome == Outcome::Open && human_is_out {
            progress.outcome = Outcome::Lost;
            self.decided = true;
            self.note(Note::Mission(Page {
                mission: mission.id,
                kind: PageKind::Lost,
                frame: now,
                text: None,
                hint: None,
                picture: picture(mission),
                at: None,
                allows: &[],
            }));
            return;
        }
        for event in mission.events {
            if self.event_waits(event) && self.event_is_due(event) {
                self.event_happens(mission, event);
            }
        }
    }

    fn event_waits(&self, event: &Event) -> bool {
        self.mission.as_ref().is_some_and(|progress| {
            !progress.has_happened(event.id) && event.after.is_none_or(|other| progress.has_happened(other))
        })
    }

    /// Looks at the conditions and remembers those that are true.
    fn event_is_due(&mut self, event: &Event) -> bool {
        let known = self.conditions_met(event);
        let bits = event.when.iter().enumerate().fold(known, |bits, (i, when)| {
            let bit = 1 << i;
            if bits & bit != 0 || self.is_true(when) { bits | bit } else { bits }
        });
        if bits != known
            && let Some(progress) = &mut self.mission
        {
            progress.met.retain(|&(id, _)| id != event.id);
            progress.met.push((event.id, bits));
        }
        bits.count_ones() as usize == event.when.len()
    }

    fn conditions_met(&self, event: &Event) -> u8 {
        let met = self.mission.iter().flat_map(|progress| &progress.met);
        met.filter(|&&(id, _)| id == event.id).map(|&(_, bits)| bits).next().unwrap_or(0)
    }

    fn is_true(&self, when: &Trigger) -> bool {
        let Some(progress) = &self.mission else { return false };
        let land = |player: usize| self.players[player].statistics.current[Stat::Country];
        match *when {
            Trigger::Built(typ) => self.count_buildings(HUMAN, typ).0 > 0,
            Trigger::Occupied(at) => self.world.owner(at.into()) == HUMAN + 1,
            Trigger::Explored(at) => *self.fog(at.into(), HUMAN) != Fog::Unseen,
            Trigger::Contact(player) => progress.contacts.iter().any(|&(who, _)| who == player),
            Trigger::Land(size) => land(usize::from(HUMAN)) >= size as i32,
            Trigger::Stock(good, count) => self.player(HUMAN).stock.goods[good.counted()] >= count,
            Trigger::Found(kind) => progress.found.iter().any(|&(known, _)| known == kind),
            Trigger::AllLand => {
                let others = (0..self.players.len()).filter(|&p| p != usize::from(HUMAN));
                land(usize::from(HUMAN)) > 0 && others.map(land).all(|size| size <= 0)
            }
        }
    }

    fn event_happens(&mut self, mission: &Mission, event: &Event) {
        let now = self.now();
        let Some(progress) = &mut self.mission else { return };
        progress.history.push((event.id, now));
        progress.met.retain(|&(id, _)| id != event.id);
        for player in &mut self.players {
            player.forbidden.retain(|typ| !event.allows.contains(typ));
        }
        self.note(Note::Mission(self.page(mission, event, now)));
        if event.wins {
            if let Some(gate) = mission.gate {
                self.open_gate(gate.into());
            }
            if let Some(progress) = &mut self.mission {
                progress.outcome = Outcome::Won;
            }
            self.decided = true;
            self.note(Note::Won { players: 1 << HUMAN });
        }
    }

    fn open_gate(&mut self, at: Pt) {
        if let Some(id) = self.object_at(at)
            && let Kind::Decoration(gate) = &mut self.get_mut(id).kind
            && gate.picture == CLOSED_GATE
        {
            gate.picture = OPEN_GATE;
            self.note(Note::NodeChanged { at });
        }
    }

    // For the client

    fn page(&self, mission: &Mission, event: &Event, frame: u32) -> Page {
        let kind = match event {
            Event { wins: true, .. } => PageKind::Won,
            Event { when: [], .. } => PageKind::Briefing,
            _ => PageKind::Event,
        };
        let place = |when: &Trigger| match *when {
            Trigger::Occupied(at) | Trigger::Explored(at) => Some(at.into()),
            Trigger::Contact(player) => {
                let contacts = self.mission.iter().flat_map(|progress| &progress.contacts);
                contacts.filter(|&&(who, _)| who == player).map(|&(_, at)| at).next()
            }
            Trigger::Found(kind) => {
                let found = self.mission.iter().flat_map(|progress| &progress.found);
                found.filter(|&&(what, _)| what == kind).map(|&(_, at)| at).next()
            }
            _ => None,
        };
        Page {
            mission: mission.id,
            kind,
            frame,
            text: event.text.map(|n| text(mission, n)),
            hint: event.text.filter(|_| event.hint).map(|n| text(mission, n + 1)),
            picture: picture(mission),
            at: event.when.iter().find_map(place),
            allows: event.allows,
        }
    }

    /// Everything that has happened in the mission so far, the oldest first.
    pub fn diary(&self) -> Vec<Page> {
        let Some(progress) = &self.mission else { return Vec::new() };
        let Some(mission) = progress.id.mission() else { return Vec::new() };
        let page = |&(id, frame): &(u8, u32)| {
            let event = mission.events.iter().find(|event| event.id == id)?;
            Some(self.page(mission, event, frame))
        };
        progress.history.iter().filter_map(page).collect()
    }

    /// The latest hint: what the player is asked to do at the moment.
    pub fn mission_task(&self) -> Option<TextId> {
        self.diary().iter().rev().find_map(|page| page.hint)
    }

    /// What the player has been asked for so far, and at the end the goal of the mission.
    pub fn mission_goals(&self) -> Vec<Goal> {
        let Some(progress) = &self.mission else { return Vec::new() };
        let Some(mission) = progress.id.mission() else { return Vec::new() };
        let hints: Vec<_> = self.diary().iter().filter_map(|page| page.hint).collect();
        let asked = |event: &&Event| event.task.is_some_and(|n| hints.contains(&text(mission, n)));
        let small = mission.events.iter().filter(asked);
        let main = mission.events.iter().filter(|event| event.wins);
        small
            .chain(main)
            .map(|event| {
                let done = progress.has_happened(event.id);
                let met = self.conditions_met(event);
                let part = |(i, when): (usize, &Trigger)| (*when, done || met & 1 << i != 0);
                Goal {
                    text: event.task.map(|n| text(mission, n)),
                    main: event.wins,
                    done,
                    parts: event.when.iter().enumerate().map(part).collect(),
                }
            })
            .collect()
    }

    /// Finds contradictions, for [`State::check`].
    pub(crate) fn check_mission(&self, faults: &mut Vec<String>) {
        let Some(progress) = &self.mission else { return };
        for (i, (id, frame)) in progress.history.iter().enumerate() {
            if progress.history[..i].iter().any(|(other, _)| other == id) {
                faults.push(format!("event {id} of the mission has happened twice"));
            }
            if *frame > self.now() {
                faults.push(format!("event {id} of the mission is in the future"));
            }
        }
        let lost = progress.outcome == Outcome::Lost;
        if (progress.outcome == Outcome::Open) == self.decided || lost && !self.player(HUMAN).defeated {
            faults.push(format!("the mission is {:?}, decided: {}", progress.outcome, self.decided));
        }
    }
}

fn text(mission: &Mission, number: u16) -> TextId {
    let file = match mission.id.campaign {
        Campaign::Roman => TextFile::Chapter(mission.id.number),
        Campaign::World => TextFile::Game,
    };
    TextId { file, number }
}

fn picture(mission: &Mission) -> Picture {
    match mission.id.campaign {
        Campaign::Roman => Picture::Soldier,
        Campaign::World => Picture::Continent(super::world::picture(mission.id.number)),
    }
}
