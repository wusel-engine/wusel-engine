// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Treaties between players.

use crate::State;
use crate::notes::{Message, Note};
use crate::settings::Control;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PactKind {
    Alliance,
    NonAggression,
}

impl PactKind {
    pub const ALL: [Self; 2] = [Self::Alliance, Self::NonAggression];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PactState {
    #[default]
    None,
    Offered,
    Accepted,
}

/// One side of a treaty with another player.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Pact {
    state: PactState,
    /// Offered or accepted in this frame; the offer is answered with this number.
    start: u32,
    /// `None` lasts forever.
    length: Option<u32>,
    wants_out: bool,
}

/// All treaties of a player: by other player, then by kind.
pub type Pacts = Vec<[Pact; 2]>;

impl State {
    pub(crate) fn start_pacts(&mut self) {
        let teams: Vec<_> = self.players.iter().map(|p| p.team).collect();
        for player in &mut self.players {
            let friend = Pact { state: PactState::Accepted, ..Pact::default() };
            let pact = |&team: &Option<u8>| {
                let same = team.is_some() && team == player.team;
                [if same { friend } else { Pact::default() }; 2]
            };
            player.pacts = teams.iter().map(pact).collect();
        }
    }

    pub fn pact(&self, kind: PactKind, player: u8, other: u8) -> PactState {
        let Some(pact) = self.players[usize::from(player)].pacts.get(usize::from(other)) else {
            return PactState::None;
        };
        let pact = pact[kind as usize];
        match (pact.state, pact.length) {
            (PactState::Accepted, Some(length)) if self.events.now() >= pact.start.saturating_add(length) => {
                PactState::None
            }
            (state, _) => state,
        }
    }

    /// Everybody is his own ally.
    pub fn is_ally(&self, player: u8, other: u8) -> bool {
        player == other || self.pact(PactKind::Alliance, player, other) == PactState::Accepted
    }

    pub fn can_attack(&self, player: u8, other: u8) -> bool {
        !self.is_ally(player, other) && self.pact(PactKind::NonAggression, player, other) != PactState::Accepted
    }

    fn pact_mut(&mut self, kind: PactKind, player: u8, other: u8) -> &mut Pact {
        &mut self.players[usize::from(player)].pacts[usize::from(other)][kind as usize]
    }

    /// `frames` is how long it shall last, `None` forever.
    pub(crate) fn offer_pact(&mut self, player: u8, other: u8, kind: PactKind, frames: Option<u32>) {
        let now = self.events.now();
        let pact = self.pact_mut(kind, player, other);
        if player == other || pact.state == PactState::Accepted || frames == Some(0) {
            return;
        }
        *pact = Pact { state: PactState::Offered, start: now, length: frames, wants_out: false };
        self.message(other, Message::PactOffered { by: player, kind, id: now, frames }, None);
    }

    /// `player` accepts the offer `id` of `other`.
    pub(crate) fn accept_pact(&mut self, player: u8, other: u8, kind: PactKind, id: u32) {
        let now = self.events.now();
        let offer = *self.pact_mut(kind, other, player);
        if player == other || offer.state != PactState::Offered || offer.start != id {
            return;
        }
        for (a, b) in [(other, player), (player, other)] {
            *self.pact_mut(kind, a, b) =
                Pact { state: PactState::Accepted, start: now, length: offer.length, wants_out: false };
            self.message(a, Message::Pact { with: b, kind, made: true }, None);
        }
        for p in [other, player] {
            self.pact_changed(p);
        }
    }

    /// Withdraws an offer or asks to end a treaty. A treaty ends when both want it;
    /// computer players always agree.
    pub(crate) fn cancel_pact(&mut self, player: u8, other: u8, kind: PactKind) {
        if player == other {
            return;
        }
        let pact = self.pact_mut(kind, player, other);
        if pact.state != PactState::Accepted {
            *pact = Pact::default();
            return;
        }
        pact.wants_out = true;
        let agreed = self.pact_mut(kind, other, player).wants_out;
        if agreed || self.players[usize::from(other)].control != Control::Human {
            self.end_pact(player, other, kind);
            if agreed {
                self.message(other, Message::Pact { with: player, kind, made: false }, None);
                self.message(player, Message::Pact { with: other, kind, made: false }, None);
                self.pact_changed(player);
                self.pact_changed(other);
            }
        } else {
            self.message(other, Message::PactCancelRequest { by: player, kind }, None);
        }
    }

    /// Two players have a treaty for ever, or none at all, whatever they think of it.
    pub(crate) fn set_pact(&mut self, kind: PactKind, a: u8, b: u8, on: bool) {
        if a == b || on == (self.pact(kind, a, b) == PactState::Accepted) && self.pact_mut(kind, a, b).length.is_none() {
            return;
        }
        self.end_pact(a, b, kind);
        if on {
            let pact = Pact { state: PactState::Accepted, start: self.events.now(), ..Pact::default() };
            (*self.pact_mut(kind, a, b), *self.pact_mut(kind, b, a)) = (pact, pact);
        }
        self.pact_changed(a);
        self.pact_changed(b);
    }

    fn end_pact(&mut self, a: u8, b: u8, kind: PactKind) {
        *self.pact_mut(kind, a, b) = Pact::default();
        *self.pact_mut(kind, b, a) = Pact::default();
    }

    fn pact_changed(&mut self, player: u8) {
        for building in self.players[usize::from(player)].military.clone() {
            self.look_for_enemies(building);
        }
    }

    /// Ends treaties whose time is over.
    pub(crate) fn test_pacts(&mut self, player: u8) {
        for other in 0..self.players.len() as u8 {
            for kind in PactKind::ALL {
                let over = other != player
                    && self.pact_mut(kind, player, other).state == PactState::Accepted
                    && self.pact(kind, player, other) == PactState::None;
                if over {
                    self.end_pact(player, other, kind);
                    self.pact_changed(player);
                    self.pact_changed(other);
                }
            }
        }
    }

    pub(crate) fn message(&mut self, player: u8, message: Message, at: Option<crate::geometry::Pt>) {
        self.note(Note::Message { player, message, at });
    }
}
