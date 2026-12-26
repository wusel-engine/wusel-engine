// SPDX-License-Identifier: GPL-3.0-or-later

//! The goal of a match and how far everybody is, in a few short lines that the
//! interfaces of Settlers III and IV show in a corner. The rules are in
//! [`wusel_match::race`].

use crate::replay::clock;
use std::collections::BTreeMap;
use wusel_match::Match;
use wusel_match::race::{Goal, MINUTES, Race, Team};

/// The words of the menu's option.
pub fn title(goal: Goal) -> String {
    match goal {
        Goal::Usual => tr!("opt-goal-usual"),
        Goal::TerritorialLord => tr!("opt-goal-territorial-lord"),
        Goal::TerritorialTime => tr!("opt-goal-territorial-time"),
        Goal::Collectors => tr!("opt-goal-collectors"),
        Goal::MostSettlers => tr!("opt-goal-most-settlers"),
        Goal::LastSoldier => tr!("opt-goal-last-soldier"),
    }
}

/// The time until it is decided, as the option has it.
fn time(minutes: u16) -> String {
    let at = MINUTES.iter().position(|m| *m == minutes).and_then(|at| i32::try_from(at).ok());
    let named = at.zip(crate::options::find("goal_time")).map(|(at, o)| crate::options::label(o, at));
    named.unwrap_or_else(|| clock(u64::from(minutes) * 60))
}

/// Its rule in a sentence or two.
pub fn about(race: &Race) -> String {
    let time = time(race.minutes);
    match race.goal {
        Goal::Usual => tr!("opt-goal-usual-help"),
        Goal::TerritorialLord => tr!("opt-goal-territorial-lord-help"),
        Goal::TerritorialTime => tr!("opt-goal-territorial-time-help", time = time.as_str()),
        Goal::Collectors => tr!("opt-goal-collectors-help", time = time.as_str()),
        Goal::MostSettlers => tr!("opt-goal-most-settlers-help", time = time.as_str()),
        Goal::LastSoldier => tr!("opt-goal-last-soldier-help"),
    }
}

/// What is counted for it, as a word for a column.
pub fn counted(goal: Goal) -> String {
    match goal {
        Goal::Usual | Goal::TerritorialLord | Goal::TerritorialTime => tr!("flow-stat-land"),
        Goal::Collectors => tr!("ui-goal-points"),
        Goal::MostSettlers => tr!("flow-stat-settlers"),
        Goal::LastSoldier => tr!("flow-stat-soldiers"),
    }
}

/// How far a team is.
pub fn number(race: &Race, team: &Team) -> String {
    if race.goal.is_about_land() { format!("{} %", race.percent(team)) } else { team.number.to_string() }
}

/// How somebody is called whose name nobody knows: computer players.
pub fn name(m: &Match, names: &BTreeMap<u8, String>, player: u8) -> String {
    match m.computer(player) {
        Some(c) => crate::computers::name(&c),
        None => names.get(&player).filter(|n| !n.trim().is_empty()).cloned().unwrap_or_else(|| tr!("net-player", player = u32::from(player))),
    }
}

/// What to show to `me` (`None`: somebody who only watches): the goal and the
/// time that is left, the two best and the own team (without the others, if their
/// statistics are hidden), and what will happen soon.
/// Then what the scripts of the match show. Nothing for a match with the usual goal.
pub fn lines(m: &Match, me: Option<u8>, names: &BTreeMap<u8, String>) -> Vec<String> {
    let mut all = of_race(m, me, names);
    all.extend(crate::told::lines(m, me, names));
    all
}

fn of_race(m: &Match, me: Option<u8>, names: &BTreeMap<u8, String>) -> Vec<String> {
    let Some(race) = m.race() else { return Vec::new() };
    let now = m.race_time();
    let of = |players: &[u8]| {
        let mut all: Vec<String> = players.iter().take(2).map(|p| name(m, names, *p)).collect();
        if players.len() > 2 {
            all.push(format!("+{}", players.len() - 2));
        }
        all.join(", ")
    };
    let mut out = vec![match race.left(now) {
        Some(left) => format!("{} – {}", title(race.goal), clock(left.into())),
        None => title(race.goal),
    }];
    if !race.winners.is_empty() {
        out.push(tr!("ui-goal-won", name = of(&race.winners).as_str()));
    }
    let own = |t: &Team| me.is_some_and(|me| t.players.contains(&me));
    // (some matches keep the numbers of others secret until the end, and with them the places)
    let is_open = |t: &Team| me.is_none_or(|me| t.players.iter().all(|p| m.shows_statistics(me, *p)));
    let all_open = race.teams.iter().all(is_open);
    for (n, t) in (1..).zip(&race.teams).filter(|(n, t)| if all_open { *n <= 2 || own(t) } else { is_open(t) }) {
        let place = if all_open { format!("{n}. ") } else { String::new() };
        out.push(format!("{place}{}: {}", of(&t.players), number(race, t)));
    }
    if let Some((t, left)) = race.holder(now) {
        out.push(tr!("ui-goal-holds", name = of(&t.players).as_str(), time = clock(left.into()).as_str()));
    }
    if let Some(left) = me.and_then(|p| race.homeless(p, now)) {
        out.push(tr!("ui-goal-homeless", time = clock(left.into()).as_str()));
    }
    out
}
