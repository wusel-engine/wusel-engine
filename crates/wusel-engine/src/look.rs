// SPDX-License-Identifier: GPL-3.0-or-later

//! With the debug view one can look at every other player: their land without fog, their panels
//! and numbers, and what a computer player plans. Whoever looks gives no orders meanwhile, and
//! comes back to where they were.
//!
//! That is for whoever plays alone, for replays and spectators; in a network match only if its
//! rules allow cheats, and never in a ranked one. A match in which somebody has looked counts for
//! nothing outside itself ([`Trick::Look`]).

use crate::computers;
use crate::mil_view::MilView;
use crate::scene::Scene;
use crate::session::Session;
use wusel_match::cheats::Trick;
use wusel_match::chronicle::Number;
use wusel_match::{Match, Order};

/// Whether the people at this screen may look at others.
pub fn may(session: &Session) -> bool {
    match session {
        Session::Local { .. } | Session::Replay(_) => true,
        _ => session.running().cheats().is_rule() && !session.is_ranked(),
    }
}

/// Everybody who can be looked at. Of a replay that shows somebody already, too: without fog there
/// is more to see.
fn others(session: &Session) -> Vec<u8> {
    let m = session.running();
    let own = (!session.is_replay()).then(|| session.player());
    (1..=m.players()).filter(|p| m.plays(*p) && Some(*p) != own).collect()
}

/// Who comes after `now`, or before; `None`: the own view.
fn turn(others: &[u8], now: Option<u8>, back: bool) -> Option<u8> {
    let at = now.and_then(|p| others.iter().position(|o| *o == p)).map_or(0, |i| i + 1);
    let all = others.len() + 1;
    let to = if back { at + all - 1 } else { at + 1 } % all;
    to.checked_sub(1).map(|i| others[i])
}

/// The next one to look at, or the one before.
pub fn next(session: &Session, now: Option<u8>, back: bool) -> Option<u8> {
    turn(&others(session), now, back)
}

/// From now on the match counts for nothing: once, before somebody looks.
pub fn note(session: &mut Session) {
    if !session.is_replay() && !session.running().cheats().used() {
        session.command(session.player(), Order::Cheat(Trick::Look));
    }
}

fn name(session: &Session, player: u8) -> String {
    let m = session.running();
    match m.computer(player) {
        Some(c) => computers::name(&c),
        None => session.player_names().remove(&player).unwrap_or_default(),
    }
}

/// The line that says whom one sees, and changes it; none where nobody may be looked at.
pub fn title(session: &Session, now: Option<u8>) -> Option<String> {
    if !may(session) || others(session).is_empty() {
        return None;
    }
    let Some(player) = now else { return Some(tr!("debug-look")) };
    let number = player.to_string();
    Some(tr!("debug-look-at", player = number.as_str(), name = name(session, player).as_str()))
}

/// What there is to say about a player.
pub fn about(session: &Session, player: u8) -> Vec<String> {
    let m = session.running();
    let mut lines = numbers(m, player);
    let sites = m.sites(player);
    if !sites.is_empty() {
        lines.push(tr!("debug-sites", sites = sites.join(", ").as_str()));
    }
    let plans = match m.computer(player) {
        None => Vec::new(),
        Some(_) => {
            let mut plans = m.own_plans(player);
            match session.plans(player) {
                Some(more) => plans.extend(more),
                // (that of Settlers IV thinks everywhere)
                None if plans.is_empty() => plans.push(tr!("debug-plans-elsewhere")),
                None => {}
            }
            plans
        }
    };
    if !plans.is_empty() {
        lines.push(tr!("debug-plans"));
        lines.extend(plans);
    }
    lines
}

fn numbers(m: &Match, player: u8) -> Vec<String> {
    let samples = m.samples();
    let Some(s) = samples.get(usize::from(player).wrapping_sub(1)) else { return Vec::new() };
    let n = |number: Number| i64::from(s[number as usize]);
    vec![
        tr!("debug-player", land = n(Number::Land), buildings = n(Number::Buildings), settlers = n(Number::Settlers), soldiers = n(Number::Soldiers)),
        tr!("debug-player-made", goods = n(Number::Goods), gold = n(Number::Gold), beaten = n(Number::Beaten)),
    ]
}

/// What somebody comes back to who looks at another player in a match of Settlers IV.
pub struct Kept {
    player: u8,
    mil: MilView,
    sight: Option<crate::among::Sight>,
    center: [f32; 2],
}

impl Kept {
    /// Their fog goes on meanwhile.
    pub fn follower(&mut self) -> (u8, &mut MilView) {
        (self.player, &mut self.mil)
    }
}

impl Scene {
    /// Whose match this is, also while they look at another player.
    pub fn own_player(&self) -> u8 {
        self.looked.as_ref().map_or(self.player, |k| k.player)
    }

    /// The view and the fog of [`Self::own_player`].
    pub(crate) fn own_mil(&mut self) -> &mut MilView {
        match &mut self.looked {
            Some(k) => &mut k.mil,
            None => &mut self.mil,
        }
    }

    /// The player somebody looks at now.
    pub fn looks_at(&self) -> Option<u8> {
        match &self.session {
            Session::Replay(v) => v.open.then_some(v.view()),
            _ => self.looked.is_some().then_some(self.player),
        }
    }

    /// Several people at one screen have no room for this, and each other's secrets.
    pub fn may_look(&self) -> bool {
        self.company.is_empty() && may(&self.session)
    }

    /// Shows this player without fog; `None`: the own view again.
    pub fn look_at(&mut self, player: Option<u8>) {
        if let Session::Replay(v) = &mut self.session {
            v.look_at(player);
            return self.follow_view();
        }
        let player = player.filter(|p| *p != self.own_player() && self.session.running().plays(*p));
        if player.is_some() == self.looked.is_some() && player.is_none_or(|p| p == self.player) {
            return;
        }
        let Some(player) = player else { return self.look_back() };
        note(&mut self.session);
        let mut mil = MilView::new(self.session.game(), player);
        (mil.fog, mil.fog_on) = (None, false);
        let (own, before) = (self.player, std::mem::replace(&mut self.mil, mil));
        if self.looked.is_none() {
            self.looked = Some(Kept { player: own, mil: before, sight: self.sight.take(), center: self.camera.center });
        }
        self.show_as(player);
        if let Some(start) = self.game().players.get(usize::from(player) - 1).map(|p| p.start) {
            self.center_on(start);
        }
    }

    fn look_back(&mut self) {
        let Some(k) = self.looked.take() else { return };
        (self.mil, self.sight) = (k.mil, k.sight);
        // (what was to be heard then)
        self.mil.sounds.clear();
        self.show_as(k.player);
        self.leave_place();
        self.camera.center = k.center;
    }

    fn show_as(&mut self, player: u8) {
        self.player = player;
        self.clear_selection();
        self.converting.clear();
        self.ui.selected_building = None;
        self.world_version = u64::MAX;
        self.dress();
    }

    /// The panels are those of the player whose view this is.
    pub(crate) fn dress(&mut self) {
        let game = self.session.game();
        // (the people of another game have their panels on a table of their own)
        if game.is_guest(self.player) {
            return;
        }
        let dress = wusel_formats::install::find().map(|data| self.ui.of_tribe(&data, game.tribe_of(self.player), game.rules().names()));
        if let Some(Err(e)) = dress {
            log::warn!("the panels of player {}: {e:#}", self.player);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_a_turn() {
        let others = [2, 3, 7];
        let mut now = None;
        let mut seen = Vec::new();
        for _ in 0..5 {
            now = turn(&others, now, false);
            seen.push(now);
        }
        assert_eq!(seen, [Some(2), Some(3), Some(7), None, Some(2)]);
        assert_eq!(turn(&others, None, true), Some(7));
        assert_eq!(turn(&others, Some(2), true), None);
        assert_eq!(turn(&[], None, false), None);
        // somebody who does not play any more
        assert_eq!(turn(&others, Some(5), false), Some(2));
    }
}
