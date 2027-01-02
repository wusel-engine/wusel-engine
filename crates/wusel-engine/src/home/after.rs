// SPDX-License-Identifier: GPL-3.0-or-later

//! Nobody is sent away from a match that has ended for the people at this screen. After a moment
//! the window with the statistics ([`super::aside`]) tells how it went and what comes next: stay, or away. Whoever has won
//! plays on. Whoever has lost looks on: the rules take no more orders from them, and they see the
//! whole land if nobody can have a use for that who still plays with them.

use super::{aside, window};
use crate::scene::Scene;
use crate::ui::{goods, lesson_window::Way};
use crate::{Running, later, options, savegame, session::Session, table};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};
use wusel_match::{GameId, Match};
use wusel_menu::world::{Contender, Ended, More, Outcome};

/// So long the match goes on before the question: something burns, a sign says who has won.
const MOMENT: Duration = Duration::from_secs(3);
/// So long somebody may read in that window without having played on.
const READING: Duration = Duration::from_secs(180);

#[derive(Default)]
pub struct After {
    /// How it has ended, and when that was seen.
    seen: Option<(bool, Instant)>,
    /// The second of the match at which that was, or at which the window that tells it was closed.
    at: u64,
    asked: bool,
    /// They have been told that the match in the network goes on without them.
    pub(super) cut: bool,
}

/// The match is over, or another one begins: how it ended and the choice over it go with it.
pub(crate) fn forget(after: &mut After, choice: &mut crate::look_choice::Choice) {
    *after = After::default();
    choice.close();
}

/// Everything that follows from the end has been done: it was seen more than a picture ago.
pub(crate) fn is_known(after: &After) -> bool {
    after.seen.is_some_and(|(_, since)| since.elapsed() > Duration::from_millis(200))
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

/// They have won and have played on since then, for so long that it is worth a word.
pub(super) fn has_played_on(r: &Running) -> bool {
    r.after.seen.is_some_and(|(won, _)| is_played_on(won, r.after.at, second(r)))
}

fn is_played_on(won: bool, since: u64, now: u64) -> bool {
    won && now.saturating_sub(since) > savegame::SHORT
}

fn second(r: &Running) -> u64 {
    let session = r.table.as_ref().map(|t| &t.session).or(r.scene.as_ref().map(|s| &s.session));
    session.map_or(0, |s| s.live().seconds())
}

/// Before each frame of a match.
pub(super) fn look(r: &mut Running) {
    let now = verdict_here(r);
    match (now, r.after.seen) {
        (None, None) => return open_land(r, sees_by_cheat(r)),
        (None, _) => r.after = After { cut: r.after.cut, ..After::default() },
        (Some(won), Some((before, _))) if won == before => {}
        (Some(won), _) => {
            r.after = After { seen: Some((won, Instant::now())), at: second(r), asked: false, cut: r.after.cut };
        }
    }
    window::follow(r);
    let since = r.after.seen.map_or(Duration::ZERO, |(_, since)| since.elapsed());
    // (who still waits for the window or reads in it how it went has not played on; but it can be moved aside, too)
    if since < MOMENT || since < READING && r.asides.has_ended() && !has_played_on(r) {
        r.after.at = second(r);
    }
    // (a match that has just begun may look like a lost one until everybody has a house)
    let open = since >= Duration::from_secs(1) && now.is_some_and(|won| may_open(r, won));
    open_land(r, open || sees_by_cheat(r));
    // (whoever looks at what is over already sees another moment of it)
    // (the window of a lesson asks that itself)
    let told = r.scene.as_ref().is_some_and(|s| s.ui.lesson_tells_the_end());
    if since >= MOMENT && !r.after.asked && is_wanted() && !is_back(r) && !told {
        ask(r);
    }
}

fn is_back(r: &Running) -> bool {
    let session = r.table.as_ref().map(|t| &t.session).or(r.scene.as_ref().map(|s| &s.session));
    session.is_some_and(|s| s.is_back())
}

fn may_open(r: &Running, won: bool) -> bool {
    let (session, four) = match (&r.table, &r.scene) {
        (Some(t), _) => (&t.session, false),
        (None, Some(sc)) => (&sc.session, true),
        _ => return false,
    };
    // (the beaten of a secret match see the others 15 minutes later: [`later`])
    if session.is_closed() {
        return false;
    }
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

fn sees_by_cheat(r: &Running) -> bool {
    r.table.as_ref().is_some_and(table::Play::sees_by_cheat)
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
    r.after.asked = true;
    // (their own sign of it is no longer needed)
    stay(r);
    if !r.asides.has_ended() {
        aside::stand(r, aside::first(r));
    }
    true
}

/// How it stands, or how it went for the people here.
pub(super) fn now(r: &Running) -> Option<aside::Stand> {
    let (ended, outcome) = match told(r) {
        Some((ended, outcome)) => (Some(ended), outcome),
        None => (None, standing(r)?),
    };
    let views = r.scene.iter().chain(r.views.iter().map(|v| &v.scene));
    Some((ended, with_goods(outcome, views)))
}

/// With the goods of Settlers IV: each view has counted its own. Those of others are nobody's business, but a replay
/// tells of everybody.
pub(super) fn with_goods<'a>(mut o: Outcome, views: impl Iterator<Item = &'a Scene>) -> Outcome {
    let of = |sc: &'a Scene| {
        let m = sc.session.running();
        let known: Vec<u8> = match sc.session.is_replay() {
            true => o.players.iter().map(|p| p.number).collect(),
            false => vec![sc.own_player()],
        };
        let ours = |p: &u8| m.plays(*p) && m.game_of(*p) == GameId::S4;
        m.s4().map(|g| sc.ui.goods_told(g, &known.into_iter().filter(ours).collect::<Vec<_>>()))
    };
    // (of a replay one view is enough)
    let one = |n: usize, sc: &Scene| n == 0 || !sc.session.is_replay();
    if let Some(goods) = goods::together(views.enumerate().filter(|(n, sc)| one(*n, sc)).filter_map(|(_, sc)| of(sc)))
        && !o.groups.is_empty()
    {
        o.groups.insert(1, goods);
    }
    o
}

/// What the statistics tell in the end.
fn told(r: &Running) -> Option<(Ended, Outcome)> {
    let won = verdict_here(r)?;
    let m = r.table.as_ref().map(|t| &t.session).or(r.scene.as_ref().map(|s| &s.session))?.running();
    let here = here(r);
    // (who sees the whole land may see how everybody does)
    // (alone there is nobody left who could be told)
    let alone = !r.table.as_ref().map(|t| &t.session).or(r.scene.as_ref().map(|s| &s.session))?.is_multiplayer();
    let open = alone || may_open(r, won);
    let known = |p: u8| open || here.iter().any(|own| m.may_compare(*own, p, alone));
    let outcome = match (&r.table, &r.scene) {
        (Some(_), _) => window::outcome_for(r, known)?,
        (None, Some(sc)) => window::outcome_s4_for(r, &sc.result(), known),
        _ => return None,
    };
    let later = recorded(r).and_then(|(session, recorded)| later::offer(session, &here, recorded));
    Some((Ended { mission: is_mission(r) }, Outcome { won: Some(won), rewatch: can_rewatch(r), later, ..outcome }))
}

/// How it stands while the match goes on, or at this moment of a replay.
fn standing(r: &Running) -> Option<Outcome> {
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
        return Some(Outcome { title, rewatch: !v.is_live() && v.may_steer(), ..window::with_figures(m, window::standing(m, &names, &[], true)) });
    }
    let here = here(r);
    let all = Outcome { title, ..window::with_figures(m, window::standing(m, &names, &here, true)) };
    // (where it has ended for all of a team it is no secret any more)
    let ours = |p: &u8| here.iter().any(|own| own == p || m.are_allies(*own, *p));
    let over = || (1..=m.players()).filter(|p| m.plays(*p) && ours(p)).all(|p| window::ended(m, p).is_some());
    // (but of a secret match nobody hears more until it is over for all)
    let (over, alone) = (!session.is_closed() && over(), !session.is_multiplayer());
    let known = |p: u8| over || here.iter().any(|own| m.may_compare(*own, p, alone));
    Some(if r.scene.is_some() { known_of_s4(all, known) } else { known_of(all, known) })
}

/// The match of the people here, and whether it is recorded.
fn recorded(r: &Running) -> Option<(&Session, bool)> {
    match (&r.table, &r.scene) {
        (Some(t), _) => Some((&t.session, t.recording().is_some())),
        (None, Some(sc)) => Some((&sc.session, sc.replay_rec.is_some())),
        _ => None,
    }
}

/// The match is recorded, and nobody who still plays in it could be told what the recording shows.
fn can_rewatch(r: &Running) -> bool {
    let Some((session, recorded)) = recorded(r) else { return false };
    let m = session.running();
    let is_over = |p: u8| !m.plays(p) || m.computer(p).is_some() || window::ended(m, p).is_some();
    recorded && !session.is_closed() && (!session.is_multiplayer() || (1..=m.players()).all(is_over))
}

/// Its recording, for the page in the menu.
pub(super) fn recording(r: &Running) -> Option<String> {
    let path = r.table.as_ref().map_or_else(|| Some(r.scene.as_ref()?.replay_rec.as_ref()?.path.clone()), table::Play::recording);
    path.filter(|_| can_rewatch(r)).map(|p| p.to_string_lossy().into_owned())
}

/// The same in Settlers IV, where our own interface always tells how the opponents do as a team.
pub(crate) fn known_of_s4(o: Outcome, known: impl Fn(u8) -> bool) -> Outcome {
    let o = if crate::flat::is_ours() { with_teams(o, &known) } else { o };
    known_of(o, known)
}

/// What the players of a team have together, for every team of which nobody's numbers are known. That must not tell
/// of one of them alone: there is nothing where somebody knows a part of it, or where fewer than two of them still
/// play and have such a number (not every game in a match has all of them). (Whoever plays alone is in no team.)
fn with_teams(mut o: Outcome, known: &impl Fn(u8) -> bool) -> Outcome {
    let mut teams: BTreeMap<u8, Vec<&Contender>> = BTreeMap::new();
    for c in o.players.iter().filter(|c| c.team > 0) {
        teams.entry(c.team).or_default().push(c);
    }
    teams.retain(|_, t| !t.iter().any(|c| known(c.number)) && t.iter().filter(|c| c.out.is_none()).count() > 1);
    // (with whether each still plays)
    let teams: Vec<(u8, BTreeMap<u8, bool>)> = teams.into_iter().map(|(t, all)| (t, all.iter().map(|c| (c.number, c.out.is_none())).collect())).collect();
    for f in o.groups.iter_mut().flat_map(|g| &mut g.all) {
        let of = |(t, players): &(u8, BTreeMap<u8, bool>)| {
            let all: Vec<&[(u32, u32)]> = f.lines.iter().filter(|l| players.contains_key(&l.0)).map(|l| &l.1[..]).collect();
            let playing = f.lines.iter().filter(|l| players.get(&l.0) == Some(&true)).count();
            (playing > 1).then(|| (*t, together(&all, f.percent)))
        };
        f.teams = teams.iter().filter_map(of).collect();
    }
    o
}

/// Several courses as one: their sum, or in percent the average.
fn together(all: &[&[(u32, u32)]], percent: bool) -> Vec<(u32, u32)> {
    let times: BTreeSet<u32> = all.iter().flat_map(|l| l.iter().map(|p| p.0)).collect();
    let then = |second: u32| {
        let known: Vec<u64> = all.iter().filter_map(|l| Some(l[l.partition_point(|p| p.0 <= second).checked_sub(1)?].1.into())).collect();
        let n = if percent { known.len().max(1) as u64 } else { 1 };
        (second, ((known.iter().sum::<u64>() + n / 2) / n).min(u32::MAX.into()) as u32)
    };
    times.into_iter().map(then).collect()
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
    for g in &mut o.groups {
        g.all.iter_mut().for_each(|f| f.lines.retain(|l| known(l.0)));
        g.all.retain(|f| !f.lines.is_empty());
    }
    o.groups.retain(|g| !g.all.is_empty());
    o.secret = o.players.iter().any(|p| !known(p.number));
    o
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
    leave_table(r, outcome);
}

/// They play it once more. The menu has nothing to tell about what they have seen, it only begins the match.
pub(super) fn again(r: &mut Running) {
    r.onward = Some(Way::Again);
    match r.scene.as_mut() {
        Some(sc) => (sc.flow.exit, sc.flow.told) = (true, true),
        None => leave_table(r, None),
    }
}

fn leave_table(r: &mut Running, outcome: Option<Outcome>) {
    if let Some(t) = r.table.as_mut() {
        t.session.leave_ranked();
    }
    super::saving::let_go(r);
    let table = r.table.take();
    super::leave::begin(r, super::leave::Old { table, ..Default::default() }, None, outcome);
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn who_plays_on_after_a_victory_has_something_to_lose() {
        assert!(!is_played_on(true, 1000, 1000 + savegame::SHORT) && is_played_on(true, 1000, 1001 + savegame::SHORT));
        assert!(!is_played_on(false, 1000, 9000), "who has lost only looks on");
        assert!(!is_played_on(true, 1000, 10), "another match");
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

    /// Opponents who keep their numbers to themselves are seen as a team, and that never tells of one alone.
    #[test]
    fn opponents_are_seen_as_a_whole() {
        use wusel_menu::world::{Figure, Figures};
        let who = |number: u8, team: u8, out: Option<u32>| Contender { number, team, out, ..Contender::default() };
        let f = Figure { key: "land", lines: (1..=5).map(|p| (p, vec![(0, 1), (60 * u32::from(p), 10)])).collect(), ..Figure::default() };
        let all = |out: Option<u32>| Outcome {
            players: vec![who(1, 1, None), who(2, 1, None), who(3, 2, None), who(4, 2, out), who(5, 0, None)],
            groups: vec![Figures { all: vec![f.clone()], ..Figures::default() }],
            ..Outcome::default()
        };
        let seen = |out: Option<u32>, known: &[u8]| {
            let o = known_of(with_teams(all(out), &|p| known.contains(&p)), |p| known.contains(&p));
            let f = &o.groups[0].all[0];
            (f.lines.iter().map(|l| l.0).collect::<Vec<_>>(), f.teams.clone())
        };
        let both = vec![(2, vec![(0, 2), (180, 11), (240, 20)])];
        assert_eq!(seen(None, &[1, 2]), (vec![1, 2], both.clone()));
        // (with the own friend one could take his from the sum; whoever plays alone is no team)
        assert_eq!(seen(None, &[1]), (vec![1], both));
        assert_eq!(seen(None, &[1, 3]), (vec![1, 3], vec![]));
        assert_eq!(seen(Some(200), &[1, 2]), (vec![1, 2], vec![]), "the number of the one who is left");
        assert_eq!(seen(None, &[1, 2, 3, 4, 5]), (vec![1, 2, 3, 4, 5], vec![]));
        assert_eq!(together(&[&[(0, 20)], &[(60, 41)]], true), [(0, 20), (60, 31)]);
        // (the other one plays another game, which has no such number)
        let mut mixed = all(None);
        mixed.groups[0].all[0].lines.retain(|l| l.0 != 4);
        assert!(with_teams(mixed, &|p| p < 3).groups[0].all[0].teams.is_empty(), "the number of the only one who has it");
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

    /// Everywhere the same is asked: whoever plays alone may compare himself with everybody, whatever was agreed,
    /// and in the network only those whom it was agreed for.
    #[test]
    fn alone_there_are_no_secrets() {
        use wusel_s2::settings::Comparison;
        let of = |statistics: Comparison| {
            let mut state = match_of(true, &[]).s2().unwrap().clone();
            state.settings.options.statistics = statistics;
            let m = Match::from(state);
            [1, 2, 3].map(|other| [m.may_compare(1, other, true), m.may_compare(1, other, false)])
        };
        assert_eq!(of(Comparison::Allies), [[true, true], [true, true], [true, false]]);
        assert_eq!(of(Comparison::Nobody), [[true, true], [true, false], [true, false]]);
        assert_eq!(of(Comparison::Everybody), [[true, true]; 3]);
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
