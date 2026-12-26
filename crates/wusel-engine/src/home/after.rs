// SPDX-License-Identifier: GPL-3.0-or-later

//! Nobody is sent away from a match that has ended for the people at this screen. After a moment
//! a small window over it asks what they want: stay, the statistics, or away. Whoever has won
//! plays on. Whoever has lost looks on: the rules take no more orders from them, and they see the
//! whole land if nobody can have a use for that who still plays with them.

use super::over::{self, Goal};
use super::window;
use crate::scene::Scene;
use crate::{Running, options, session::Session, table};
use std::time::{Duration, Instant};
use wusel_match::Match;
use wusel_match::chronicle::Number;
use wusel_menu::world::{Ended, More, Outcome};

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

/// It is over for everybody at this screen, however it went.
pub(super) fn has_ended(r: &Running) -> bool {
    verdict_here(r).is_some()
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
        }
    }
    window::follow(r);
    let since = r.after.seen.map_or(Duration::ZERO, |(_, since)| since.elapsed());
    // (a match that has just begun may look like a lost one until everybody has a house)
    let open = since >= Duration::from_secs(1) && now.is_some_and(|won| may_open(r, won));
    open_land(r, open || sees_by_cheat(r));
    // (whoever has the bar of the time open may want to go back from here)
    if since >= MOMENT && !r.after.asked && is_wanted() && !is_turning(r) {
        ask(r);
    }
}

fn is_turning(r: &Running) -> bool {
    let session = r.table.as_ref().map(|t| &t.session).or(r.scene.as_ref().map(|s| &s.session));
    session.is_some_and(|s| s.is_turning())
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
    let m = r.table.as_ref().map(|t| &t.session).or(r.scene.as_ref().map(|s| &s.session))?.running();
    let here = here(r);
    let numbers = here.first().map_or_else(String::new, |p| numbers(m, *p));
    // (who sees the whole land may see how everybody does)
    let open = may_open(r, won);
    let known = |p: u8| open || here.iter().any(|own| *own == p || m.shows_statistics(*own, p));
    let outcome = match (&r.table, &r.scene) {
        (Some(_), _) => window::outcome_for(r, known)?,
        (None, Some(sc)) => window::outcome_s4_for(r, &sc.result(), known),
        _ => return None,
    };
    Some((Ended { mission: is_mission(r), numbers }, Outcome { won: Some(won), rewatch: can_rewatch(r), ..outcome }))
}

/// How it stands while the match goes on, or at this moment of a replay.
pub(super) fn standing(r: &Running) -> Option<Outcome> {
    let session = r.table.as_ref().map(|t| &t.session).or(r.scene.as_ref().map(|s| &s.session))?;
    let (seats, title) = match (&r.table, &r.scene) {
        (Some(t), _) => (t.seats.clone(), t.title().to_string()),
        (None, Some(sc)) => (table::people(session), sc.result().title),
        _ => return None,
    };
    let m = session.running();
    let names = table::names(session, &seats);
    if let Session::Replay(v) = session {
        // (whoever watches sees everything, and is nobody in it)
        return Some(Outcome { title, rewatch: !v.is_live() && v.may_steer(), ..window::standing(m, &names, &[], true) });
    }
    let here = here(r);
    let all = Outcome { title, ..window::standing(m, &names, &here, true) };
    Some(known_of(all, |p| here.iter().any(|own| *own == p || m.shows_statistics(*own, p))))
}

/// The match is recorded, and nobody who still plays in it could be told what the recording shows.
fn can_rewatch(r: &Running) -> bool {
    let (session, recorded) = match (&r.table, &r.scene) {
        (Some(t), _) => (&t.session, t.recording().is_some()),
        (None, Some(sc)) => (&sc.session, sc.replay_rec.is_some()),
        _ => return false,
    };
    let m = session.running();
    let is_over = |p: u8| !m.plays(p) || m.computer(p).is_some() || window::ended(m, p).is_some();
    recorded && (!session.is_multiplayer() || (1..=m.players()).all(is_over))
}

/// Its recording, for the page in the menu.
pub(super) fn recording(r: &Running) -> Option<String> {
    let path = r.table.as_ref().map_or_else(|| Some(r.scene.as_ref()?.replay_rec.as_ref()?.path.clone()), table::Play::recording);
    path.filter(|_| can_rewatch(r)).map(|p| p.to_string_lossy().into_owned())
}

/// Only what these players' numbers are; who else is in it is no secret.
pub(crate) fn known_of(mut o: Outcome, known: impl Fn(u8) -> bool) -> Outcome {
    // (the number of a team tells something about everybody in it)
    let team = |p: u8| o.players.iter().find(|c| c.number == p).map_or(0, |c| c.team);
    let secret: Vec<u8> = o.players.iter().filter(|c| c.team > 0 && !known(c.number)).map(|c| c.team).collect();
    let told = |p: u8| known(p) && !secret.contains(&team(p));
    if let Some(g) = &mut o.goal {
        g.1.retain(|v| told(v.0));
    }
    for c in &mut o.courses {
        c.lines.retain(|l| known(l.who.0));
        let gone = match &mut c.more {
            More::Nothing => false,
            // (a share tells how much the others have)
            More::Course(x) if x.shares => x.lines.iter().any(|l| !known(l.who.0)),
            More::Course(x) => {
                x.lines.retain(|l| known(l.who.0));
                x.lines.is_empty()
            }
            More::Table(t) => {
                t.rows.retain(|r| known(r.0));
                t.rows.is_empty()
            }
        };
        if gone {
            c.more = More::Nothing;
        }
    }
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
    use std::collections::{BTreeMap, BTreeSet};
    use wusel_menu::world::{Contender, Course, Line};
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
        let line = |p: u8| Line { who: who(p), points: vec![(0, 1)] };
        let all = Outcome {
            players: [1, 2, 3].map(|number| Contender { number, ..Contender::default() }).into(),
            goal: Some(("points".into(), vec![(1, "7".into()), (2, "9".into())])),
            courses: vec![Course { name: "land".into(), lines: vec![line(1), line(2)], ..Course::default() }, Course { name: "gold".into(), lines: vec![line(2)], ..Course::default() }],
            ..Outcome::default()
        };
        let own = known_of(all.clone(), |p| p == 1);
        assert_eq!(own.players.len(), 3, "who else is in the match can be seen on the map");
        assert_eq!(own.goal, Some(("points".into(), vec![(1, "7".into())])));
        assert_eq!(own.courses, [Course { name: "land".into(), lines: vec![line(1)], ..Course::default() }]);
        assert_eq!(known_of(all.clone(), |_| true), all);
        // the same of a match
        let m = match_of(false, &[]);
        let whose = |seen: &dyn Fn(u8) -> bool| {
            let o = known_of(window::standing(&m, &BTreeMap::new(), &[1], true), seen);
            assert!(!o.courses.is_empty());
            // (everybody's part of the land tells what the others have)
            let parts = o.courses.iter().any(|c| matches!(&c.more, More::Course(x) if x.shares));
            let more = o.courses.iter().filter_map(|c| if let More::Course(x) = &c.more { Some(x) } else { None });
            (more.flat_map(|x| x.lines.iter().map(|l| l.who.0)).chain(o.courses.iter().flat_map(|c| c.lines.iter().map(|l| l.who.0))).collect::<BTreeSet<u8>>(), parts)
        };
        assert_eq!(whose(&|p| p == 1), (BTreeSet::from([1]), false));
        assert_eq!(whose(&|_| true), (BTreeSet::from([1, 2, 3]), true));
    }

    /// The page after a match tells who played with whom and who lasted longest; the teams and their
    /// order must not depend on the numbers of the players.
    #[test]
    fn the_winners_come_first_and_teams_stay_together() {
        let names = std::collections::BTreeMap::new();
        let of = |teams: bool, beaten: &[usize], running: bool| {
            let o = window::standing(&match_of(teams, beaten), &names, &[1], running);
            o.players.iter().map(|p| (p.number, p.team, p.won, p.out)).collect::<Vec<_>>()
        };
        assert_eq!(of(true, &[1, 2], false), [(3, 0, true, None), (1, 1, false, Some(0)), (2, 1, false, Some(0))]);
        assert_eq!(of(true, &[3], false).iter().map(|p| (p.0, p.1, p.2)).collect::<Vec<_>>(), [(1, 1, true), (2, 1, true), (3, 0, false)]);
        assert_eq!(of(false, &[1], true).iter().map(|p| (p.0, p.1, p.2)).collect::<Vec<_>>(), [(1, 0, false), (2, 0, false), (3, 0, false)]);
        let o = window::standing(&match_of(false, &[]), &names, &[2], true);
        assert!(o.running && o.decided.is_none() && o.players[1].here && !o.players[0].here);
        assert!(o.courses.iter().all(|c| c.lines.len() == 3 && c.lines.iter().all(|l| !l.points.is_empty())));
        assert!(!o.courses.iter().any(|c| c.name.is_empty()) && o.courses.len() >= 2, "{:?}", o.courses);
    }
}
