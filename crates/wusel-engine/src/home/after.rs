// SPDX-License-Identifier: GPL-3.0-or-later

//! Nobody is sent away from a match that has ended for the people at this screen. After a moment
//! a small window over it asks what they want: stay, the statistics, or away. Whoever has won
//! plays on. Whoever has lost looks on: the rules take no more orders from them, and they see the
//! whole land if nobody can have a use for that who still plays with them.

use super::over::{self, Goal};
use super::window;
use crate::scene::Scene;
use crate::{Running, campaign, options, table};
use std::path::Path;
use std::time::{Duration, Instant};
use wusel_match::Match;
use wusel_match::chronicle::Number;
use wusel_menu::world::{Ended, Outcome};

/// So long the match goes on before the question: something burns, a sign says who has won.
const MOMENT: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct After {
    /// How it has ended, and when that was seen.
    seen: Option<(bool, Instant)>,
    asked: bool,
}

/// The question comes, in place of the original's sign.
pub(crate) fn is_wanted() -> bool {
    options::on("after_match")
}

/// How the match has ended for these players of one screen. Not before it is over for all of them.
pub(super) fn verdict(m: &Match, players: &[u8]) -> Option<bool> {
    let all: Vec<Option<bool>> = players.iter().filter(|p| **p > 0).map(|p| window::ended(m, *p)).collect();
    if all.contains(&Some(true)) {
        return Some(true);
    }
    (!all.is_empty() && all.iter().all(Option::is_some)).then_some(false)
}

/// Those for whom it has ended see the whole land. Of a mission that is lost it would tell too
/// much, and whoever plays with others could tell them.
pub(super) fn sees_all(m: &Match, players: &[u8], won: bool, mission: bool) -> bool {
    if won || mission {
        return won;
    }
    let plays = |p: &u8| m.plays(*p) && !players.contains(p) && !m.defeated(*p);
    !(1..=m.players()).filter(plays).any(|p| players.iter().any(|own| m.are_allies(*own, p)))
}

fn is_mission(r: &Running) -> bool {
    r.mission.is_some() || options::campaign() || r.scene.as_ref().is_some_and(|s| s.flow.info.campaign.is_some() || s.flow.info.tutorial.is_some())
}

fn players(seats: &[table::Seat]) -> Vec<u8> {
    seats.iter().filter_map(|s| s.player).collect()
}

/// The people at this screen, by player.
fn here(r: &Running) -> Vec<u8> {
    let Some(sc) = &r.scene else { return r.table.as_ref().map_or(Vec::new(), |t| players(&t.seats)) };
    let views = r.views.iter().map(|v| v.scene.player);
    let beside = r.beside.iter().flat_map(|b| players(&b.play.seats));
    std::iter::once(sc.own_player()).chain(views).chain(beside).collect()
}

fn verdict_here(r: &Running) -> Option<bool> {
    match (&r.table, &r.scene) {
        (Some(t), _) if !t.session.is_replay() => verdict(t.session.running(), &players(&t.seats)),
        (None, Some(sc)) if !sc.session.is_replay() => sc.flow.ended.as_ref().map(|e| e.won),
        _ => None,
    }
}

/// Before each frame of a match.
pub(super) fn look(r: &mut Running) {
    let now = verdict_here(r);
    match (now, r.after.seen) {
        (None, None) => return open_land(r, sees_by_cheat(r)),
        (None, _) => r.after = After::default(),
        (Some(won), Some((before, _))) if won == before => {}
        (Some(won), _) => {
            r.after = After { seen: Some((won, Instant::now())), asked: false };
            note(r, won);
        }
    }
    window::follow(r);
    let since = r.after.seen.map_or(Duration::ZERO, |(_, since)| since.elapsed());
    // (a match that has just begun may look like a lost one until everybody has a house)
    let open = since >= Duration::from_secs(1) && now.is_some_and(|won| may_open(r, won));
    open_land(r, open || sees_by_cheat(r));
    if since >= MOMENT && !r.after.asked && is_wanted() {
        ask(r);
    }
}

/// The menu of Settlers IV writes a mission down when it shows the result; whoever plays on may
/// never come there.
fn note(r: &Running, won: bool) {
    let mission = r.scene.as_ref().and_then(|s| s.flow.info.campaign);
    if let Some((id, i)) = mission.filter(|_| won && !window::wanted())
        && let Some(map) = campaign::by_id(id).and_then(|c| c.maps.get(i).map(|m| m.to_string()))
    {
        campaign::Progress::record_win(Path::new(&map));
    }
}

fn may_open(r: &Running, won: bool) -> bool {
    let (session, four) = match (&r.table, &r.scene) {
        (Some(t), _) => (&t.session, false),
        (None, Some(sc)) => (&sc.session, true),
        _ => return false,
    };
    let m = session.running();
    // (a scenario of Widelands goes on after it is won)
    if m.wl().and_then(|g| g.script.as_ref()).is_some_and(|s| s.campaign) {
        return false;
    }
    let all = sees_all(m, &here(r), won, is_mission(r));
    // as the original does it
    let original = four && (won || session.is_multiplayer());
    all && (is_wanted() || original)
}

/// Somebody at a table has the cheat that shows the whole map. (The scene of Settlers IV follows it
/// itself.)
fn sees_by_cheat(r: &Running) -> bool {
    let sees = |t: &table::Play| {
        let c = t.session.running().cheats();
        t.seats.iter().filter_map(|s| s.player).any(|p| c.sees_all(p))
    };
    r.table.as_ref().is_some_and(sees)
}

fn open_land(r: &mut Running, on: bool) {
    if let Some(t) = r.table.as_mut() {
        return t.show_all(&r.gpu, None, on);
    }
    let Some(sc) = r.scene.as_mut() else { return };
    if let Some(b) = r.beside.as_mut() {
        b.play.show_all(&r.gpu, Some(sc.session.running()), on);
    }
    if on {
        std::iter::once(sc).chain(r.views.iter_mut().map(|v| &mut v.scene)).for_each(reveal);
    }
}

/// (Not the other way: scripts and cheats lift the fog as well.)
pub(super) fn reveal(sc: &mut Scene) {
    if let Some(fog) = sc.own_mil().fog.as_mut() {
        fog.set_reveal(true);
    }
}

/// The question, if there is one for this match. It can be asked again.
pub(crate) fn ask(r: &mut Running) -> bool {
    if !is_wanted() || verdict_here(r).is_none() {
        return false;
    }
    if over::ask(r, Goal::After) {
        r.after.asked = true;
    }
    true
}

/// What the question and the statistics tell.
pub(super) fn told(r: &Running) -> Option<(Ended, Outcome)> {
    let won = verdict_here(r)?;
    let outcome = match (&r.table, &r.scene) {
        (Some(_), _) => window::outcome(r)?,
        (None, Some(sc)) => window::outcome_s4(r, &sc.result()),
        _ => return None,
    };
    let m = r.table.as_ref().map(|t| &t.session).or(r.scene.as_ref().map(|s| &s.session))?.running();
    let here = here(r);
    let numbers = here.first().map_or_else(String::new, |p| numbers(m, *p));
    let outcome = Outcome { won: Some(won), ..outcome };
    // (who sees the whole land may see how everybody does)
    let known = |p: u8| may_open(r, won) || here.iter().any(|own| *own == p || m.shows_statistics(*own, p));
    Some((Ended { mission: is_mission(r), numbers }, known_of(outcome, known)))
}

/// Only what these players' numbers are.
fn known_of(mut o: Outcome, known: impl Fn(u8) -> bool) -> Outcome {
    o.tables.iter_mut().for_each(|t| t.rows.retain(|row| known(row.0)));
    o.courses.iter_mut().for_each(|c| c.lines.retain(|l| known(l.who.0)));
    o.courses.retain(|c| !c.lines.is_empty());
    o
}

pub(super) fn numbers(m: &Match, player: u8) -> String {
    let samples = m.samples();
    let Some(s) = samples.get(usize::from(player).wrapping_sub(1)) else { return String::new() };
    let of = |n: Number| s[n as usize];
    let all = [(Number::Land, tr!("flow-stat-land")), (Number::Buildings, tr!("flow-stat-buildings")), (Number::Beaten, tr!("flow-stat-beaten"))];
    all.map(|(n, name)| format!("{name}: {}", of(n))).join(" · ")
}

/// They stay: the sign of Settlers IV is no longer needed.
pub(super) fn stay(r: &mut Running) {
    for sc in r.scene.iter_mut().chain(r.views.iter_mut().map(|v| &mut v.scene)) {
        sc.ui.script.banner = None;
    }
}

/// They go to the menu. After a mission what comes next is there; the numbers of a match they
/// have seen.
pub(super) fn leave(r: &mut Running) {
    let mission = is_mission(r);
    if let Some(sc) = r.scene.as_mut() {
        // (at the next frame, `game_housekeeping`)
        (sc.flow.exit, sc.flow.told) = (true, !mission);
        return;
    }
    let outcome = mission.then(|| window::outcome(r)).flatten();
    if let Some(t) = r.table.as_mut() {
        t.session.leave_ranked();
    }
    let table = r.table.take();
    super::leave::begin(r, super::leave::Old { table, ..Default::default() }, None, outcome);
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_menu::world::{Course, Line, Score};
    use wusel_s2::settings::{Control, PlayerSetup, Settings};
    use wusel_s2::{State, data::Nation, geometry::{Pt, Size}, ground::{Land, S2Ground, Surface}};

    /// Three of them; the first two in one team, or everybody for themselves.
    fn match_of(teams: bool, beaten: &[usize]) -> Match {
        let land = S2Ground::flat(Size::new(96, 96), Surface::MEADOW);
        let of = |team: u8| PlayerSetup::new(Control::Human, Nation::Romans, teams.then_some(team));
        let settings = Settings { locked_teams: teams, ..Settings::default() };
        let mut state = State::new(Land::S2(land), &[of(0), of(0), of(1)], settings).unwrap();
        state.start(&[Some(Pt::new(16, 16)), Some(Pt::new(48, 48)), Some(Pt::new(80, 16))]).unwrap();
        beaten.iter().for_each(|p| state.players[p - 1].defeated = true);
        state.into()
    }

    #[test]
    fn it_ends_for_everybody_at_the_screen_together() {
        let alone = match_of(false, &[2]);
        assert_eq!([&[1][..], &[2], &[1, 2], &[2, 1], &[]].map(|p| verdict(&alone, p)), [None, Some(false), None, None, None]);
        let over = match_of(false, &[2, 3]);
        assert_eq!([&[1][..], &[2], &[2, 1], &[2, 3]].map(|p| verdict(&over, p)), [Some(true), Some(false), Some(true), Some(false)]);
        let teams = match_of(true, &[3]);
        assert_eq!([&[1][..], &[2], &[3]].map(|p| verdict(&teams, p)), [Some(true), Some(true), Some(false)]);
        assert_eq!(verdict(&match_of(true, &[1]), &[1]), Some(false));
    }

    #[test]
    fn nobody_can_help_those_who_still_play() {
        let alone = match_of(false, &[1]);
        assert!(sees_all(&alone, &[1], false, false));
        assert!(!sees_all(&alone, &[1], false, true), "a mission can be tried again");
        let teams = match_of(true, &[1]);
        assert!(!sees_all(&teams, &[1], false, false), "the friend would know everything");
        assert!(sees_all(&match_of(true, &[1, 2]), &[1], false, false));
        assert!(sees_all(&match_of(true, &[3]), &[1], true, true));
    }

    #[test]
    fn the_numbers_of_others_stay_theirs() {
        let who = |p: u8| (p, format!("player {p}"), p);
        let row = |p: u8| (p, format!("player {p}"), p, vec!["1".to_string()]);
        let line = |p: u8| Line { who: who(p), points: vec![(0, 1)] };
        let all = Outcome {
            tables: vec![Score { rows: vec![row(1), row(2), row(3)], ..Score::default() }],
            courses: vec![Course { name: "land".into(), lines: vec![line(1), line(2)] }, Course { name: "gold".into(), lines: vec![line(2)] }],
            ..Outcome::default()
        };
        let own = known_of(all.clone(), |p| p == 1);
        assert_eq!(own.tables[0].rows, [row(1)]);
        assert_eq!(own.courses, [Course { name: "land".into(), lines: vec![line(1)] }]);
        assert_eq!(known_of(all.clone(), |_| true), all);
    }
}
