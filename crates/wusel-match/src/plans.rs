// SPDX-License-Identifier: GPL-3.0-or-later

//! What a player is about to do, for whoever looks for a fault: the building sites, and the plans
//! of the computer player of Settlers IV, who is a part of the rules. (The others tell theirs
//! themselves, see [`crate::ai::Brain::plans`].) All in the words of the rules.

use crate::{GameId, Match, S2, S3, Wl};
use std::collections::BTreeMap;
use std::fmt::Write;
use wusel_formats::{defines, own};
use wusel_game::ai::{PlayerAi, eco, mil, tribe::Raid};
use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_game::grid::Pos;

/// Of each kind of building so many places are told, and of a list so many things.
const PLACES: usize = 4;
const MOST: usize = 12;

/// Where something is, in the coordinates of the game's own rules.
type At = (i32, i32);

/// `SAWMILL 2 (12, 14) (30, 9)`, by name.
fn listed(all: impl IntoIterator<Item = (String, At)>) -> Vec<String> {
    let mut kinds: BTreeMap<String, Vec<At>> = BTreeMap::new();
    for (name, at) in all {
        kinds.entry(name).or_default().push(at);
    }
    let line = |(name, places): (String, Vec<At>)| {
        let mut s = format!("{name} {}", places.len());
        for (x, y) in places.iter().take(PLACES) {
            _ = write!(s, " ({x}, {y})");
        }
        if places.len() > PLACES {
            s.push_str(" …");
        }
        s
    };
    kinds.into_iter().map(line).collect()
}

fn short(name: Option<&str>, prefix: &str, number: impl std::fmt::Display) -> String {
    name.map_or_else(|| number.to_string(), |n| n.trim_start_matches(prefix).to_owned())
}

/// Of Settlers IV.
fn building(btype: u16) -> String {
    short(own::name(defines::BUILDING_TYPES, own::BUILDING_TYPES, btype.into()), "BUILDING_", btype)
}

fn good(id: u8) -> String {
    short(defines::name(defines::GOODS, id.into()), "GOOD_", id)
}

fn at(p: Pos) -> String {
    format!("({}, {})", p.x, p.y)
}

/// The middle of a square of the computer player's map.
fn square((x, y): (i32, i32)) -> String {
    let middle = |n: i32| n * wusel_game::ai::SQ + wusel_game::ai::SQ / 2;
    at(Pos::new(middle(x), middle(y)))
}

impl Match {
    /// The building sites of a player: kind, how many of them, and where the first ones are.
    pub fn sites(&self, player: u8) -> Vec<String> {
        let me = player.wrapping_sub(1);
        match self.game_of(player) {
            GameId::S4 => self.s4().map(|g| listed(of_s4(g, player))),
            GameId::S1 | GameId::S2 => self.s2().map(|g| listed(of_s2(g, me))),
            GameId::S3 => self.s3().map(|g| listed(of_s3(g, me))),
            GameId::Wl => self.wl().map(|g| listed(of_wl(g, player))),
        }
        .unwrap_or_default()
    }

    /// What the computer player of Settlers IV has on its mind, one line each. Nothing for others.
    pub fn own_plans(&self, player: u8) -> Vec<String> {
        let Some(g) = self.s4() else { return Vec::new() };
        let Some(ai) = g.ai.players.get(usize::from(player).wrapping_sub(1)).filter(|ai| ai.level > 0) else { return Vec::new() };
        let mut lines = vec![format!("base {}", at(ai.base))];
        if let Some(eco) = &ai.eco {
            economy(eco, &mut lines);
        }
        if let Some(steer) = ai.steer.as_ref().filter(|s| !s.wants.is_empty()) {
            let wants: Vec<String> = steer.wants.iter().take(MOST).map(|w| format!("{} {}", building(w.0), w.1)).collect();
            lines.push(format!("shall have: {}", wants.join(", ")));
        }
        if let Some(mil) = &ai.mil {
            army(g, mil, &mut lines);
        }
        dark(ai, &mut lines);
        lines
    }
}

fn of_s4(g: &Game, player: u8) -> impl Iterator<Item = (String, At)> + '_ {
    g.entities.iter().filter(move |e| e.alive && e.owner == player).filter_map(|e| match &e.kind {
        Kind::Building(b) if b.site.is_some() => Some((building(b.btype), (e.pos.x, e.pos.y))),
        _ => None,
    })
}

fn of_s2(g: &S2, player: u8) -> impl Iterator<Item = (String, At)> + '_ {
    use wusel_s2::object::Kind;
    g.objects().filter_map(move |(id, o)| match &o.kind {
        Kind::Site(s) if s.node.player == player => {
            let p = g.pos(id);
            Some((format!("{:?}", s.typ), (p.x.into(), p.y.into())))
        }
        _ => None,
    })
}

fn of_s3(g: &S3, player: u8) -> impl Iterator<Item = (String, At)> + '_ {
    let site = |b: &wusel_s3::building::Building| (format!("{:?}", b.kind), (b.pos.x.into(), b.pos.y.into()));
    g.buildings.iter().filter(move |b| b.player == player && !b.is_finished()).map(site)
}

fn of_wl(g: &Wl, player: u8) -> impl Iterator<Item = (String, At)> + '_ {
    g.things().filter(move |(_, t)| t.owner == player).filter_map(|(id, _)| {
        let b = g.as_building(id)?;
        let into = b.construction()?.becomes;
        Some((g.data.buildings[into.index()].object.name.clone(), (b.at.x.into(), b.at.y.into())))
    })
}

fn economy(eco: &eco::EcoAi, lines: &mut Vec<String>) {
    use eco::{Entry, Goal};
    if eco.alert != 0 {
        lines.push(format!("alarm: only {}", building(eco.alert)));
    }
    if let Some(job) = &eco.job {
        let step = job.step.min(job.steps.len());
        let next: Vec<String> = job.steps[step..].iter().take(MOST).map(|b| building(*b)).collect();
        let near = job.target.map(|p| format!(" near {}", at(p))).unwrap_or_default();
        lines.push(format!("looks for places{near}: {}", next.join(", ")));
    }
    let wish = |goal: &Goal| match goal {
        Goal::Chain { good: g, .. } => format!("all for {}", good(*g)),
        Goal::Near { btype, at: p } => format!("{} near {}", building(*btype), at(*p)),
        Goal::Weakest { good: g } => format!("more {}", good(*g)),
        Goal::Tower { target, .. } => format!("a tower towards {}", at(*target)),
    };
    let wishes: Vec<String> = eco.requests.iter().take(MOST).map(|r| wish(&r.goal)).collect();
    if !wishes.is_empty() {
        lines.push(format!("then: {}", wishes.join(", ")));
    }
    let mut planned = Vec::new();
    for (_, e) in &eco.entries {
        match e {
            // (those that are placed are among the sites)
            Entry::Site(s) if s.state < 4 => planned.push((building(s.btype), (s.pos.x, s.pos.y))),
            Entry::Expand(e) => {
                let aim = e.aim.map(square).unwrap_or_else(|| "anywhere".into());
                lines.push(format!("wants more land: {aim}"));
            }
            _ => {}
        }
    }
    if !planned.is_empty() {
        lines.push(format!("planned: {}", listed(planned).join(", ")));
    }
    if !eco.no_place.is_empty() {
        let kinds: Vec<String> = eco.no_place.iter().take(MOST).map(|n| building(n.0)).collect();
        lines.push(format!("no place for: {}", kinds.join(", ")));
    }
}

fn army(g: &Game, mil: &mil::MilAi, lines: &mut Vec<String>) {
    let squads = |kind: u8| {
        let all = mil.squads.iter().filter(|s| s.kind == kind);
        all.fold((0, 0), |(n, men), s| (n + 1, men + s.members.len()))
    };
    let [home, defence, attack] = [mil::sk::HOME, mil::sk::DEFENCE, mil::sk::ATTACK].map(squads);
    let of = |(n, men): (usize, usize)| format!("{n} ({men} men)");
    lines.push(format!("squads: at home {}, defence {}, attack {}", of(home), of(defence), of(attack)));
    let what = ["none", "sneaks up", "on the way", "fights"];
    let state = what.get(usize::from(mil.attack.state)).copied().unwrap_or("?");
    let target = (mil.attack.state > 0).then(|| {
        let owner = g.entities.get(mil.attack.target).map_or(0, |e| e.owner);
        format!(", player {owner} at {}", at(mil.attack.target_pos))
    });
    lines.push(format!("attack: {state}{}, chance {}, {} so far", target.unwrap_or_default(), mil.attack.chance, mil.attacks));
    if !mil.occupation.is_empty() {
        lines.push(format!("{} men on the way into towers", mil.occupation.len()));
    }
}

fn dark(ai: &PlayerAi, lines: &mut Vec<String>) {
    if let Some(t) = &ai.tribe {
        lines.push(format!("{} groups, {} places to turn dark, {} dark squares", t.groups.len(), t.places.len(), t.dark_squares));
        let target = if t.raid == Raid::Idle { String::new() } else { format!(" at {}, {} groups", at(t.target), t.strength) };
        lines.push(format!("attack: {:?}{target}", t.raid));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites_are_counted_by_kind() {
        let all = [("B", 1), ("A", 2), ("B", 3), ("B", 4), ("B", 5), ("B", 6)].map(|(n, x)| (n.to_owned(), (x, 0)));
        assert_eq!(listed(all), ["A 1 (2, 0)", "B 5 (1, 0) (3, 0) (4, 0) (5, 0) …"]);
        assert_eq!((building(1), good(200)), ("WOODCUTTERHUT".into(), "200".into()));
    }
}
