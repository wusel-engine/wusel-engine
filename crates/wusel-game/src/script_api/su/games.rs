// SPDX-License-Identifier: GPL-3.0-or-later
// Names, arguments and answers: the script library of the Settlers United plugin, MIT,
// Copyright (c) 2021 Settlers United.

//! `SU.Game`, `SU.Time`, `SU.Effects`, `SU.dbg`: players and teams, beds, messages and signals.

use super::*;
use crate::ids::house;
use crate::script::Told;

/// Ticks of a second, as the game counts its time.
const SECOND: u32 = 14;

// ---------------------------------------------------------------- beds

/// Beds in the player's finished houses.
fn in_houses(g: &Game, p: i32) -> i32 {
    let of = |e: &crate::entity::Entity| {
        let Kind::Building(x) = &e.kind else { return 0 };
        let info = g.building_info(e.tribe, x.btype).filter(|i| x.site.is_none() && i.house_kind == house::RESIDENCE);
        info.map_or(0, |i| i.dummy.max(0))
    };
    g.entities.of(p as u8).filter(|e| e.alive && i32::from(e.owner) == p).map(of).sum()
}

fn all_beds(g: &Game, p: i32) -> i32 {
    g.players[p as usize - 1].beds.min(i32::MAX as u32) as i32
}

/// The beds without houses are never less than none.
fn keep_beds(g: &mut Game, p: i32, from_start: i32) {
    let all = in_houses(g, p).saturating_add(from_start.max(0));
    g.players[p as usize - 1].beds = all as u32;
}

pub(super) fn more_beds(g: &mut Game, p: i32, more: i32) {
    let now = (all_beds(g, p) - in_houses(g, p)).max(0);
    keep_beds(g, p, now.saturating_add(more));
}

/// `AddBeds(player, amount)`: beds as from the beginning, without a house; fewer with a minus.
pub(super) fn add_beds(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    if is_player(g, a.i(0)) {
        more_beds(g, a.i(0), a.i(1));
    }
    none()
}

pub(super) fn set_beds(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    if is_player(g, a.i(0)) {
        keep_beds(g, a.i(0), a.i(1));
    }
    none()
}

/// `GetBeds(player, which = 0)`: 0 all, 1 from the beginning, 2 those in houses.
pub(super) fn beds(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let p = a.i(0);
    if !is_player(g, p) {
        return n(-1);
    }
    let (all, houses) = (all_beds(g, p), in_houses(g, p));
    n(match a.opt(1, 0) {
        0 => all,
        1 => (all - houses).max(0),
        2 => houses.min(all),
        _ => -1,
    })
}

// ---------------------------------------------------------------- the match

/// The map's name without its folder and ending.
pub(super) fn map_name(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    let name = g.script.setup.script_name.rsplit(['/', '\\']).next().unwrap_or_default();
    vec![Value::str(name.rsplit_once('.').map_or(name, |n| n.0))]
}

fn plays(g: &Game, p: i32) -> bool {
    is_player(g, p) && g.script.used(p)
}

/// The highest number of a team.
pub(super) fn teams(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    n((1..=g.players.len() as i32).filter(|&p| plays(g, p)).map(|p| g.alliance(p as u8).into()).max().unwrap_or(0))
}

fn members(g: &Game, team: i32) -> Vec<u8> {
    (1..=g.players.len() as u8).filter(|&p| plays(g, p.into()) && i32::from(g.alliance(p)) == team).collect()
}

/// `GetPlayersOfTeam(list, team)`
pub(super) fn players_of_team(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    let (into, k) = a.list();
    let all = members(g, a.i(k));
    listed(l, into, all.into_iter().map(u32::from))
}

pub(super) fn team(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(if plays(g, a.i(0)) { g.alliance(a.i(0) as u8).into() } else { 0 })
}

pub(super) fn start(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let at = is_player(g, a.i(0)).then(|| g.players[a.i(0) as usize - 1].start);
    at.map_or_else(|| both(-1, -1), |at| both(at.x, at.y))
}

pub(super) fn max_selection(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    n(g.max_group().min(10_000) as i32)
}

/// `KillPlayerEntities(player, loses = 0, buildings = 0, people = 0, goods = 0)`: buildings 1 as
/// if pulled down, 2 burn; people 1 who can be chosen, 2 everybody.
pub(super) fn kill_player(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let p = a.i(0);
    if !is_player(g, p) {
        return none();
    }
    let (houses, people) = (a.opt(2, 0), a.opt(3, 0));
    if houses > 0 {
        for id in things::all_of(g, p as u8, things::BUILDING) {
            buildings::fell(g, id, houses, people > 0);
        }
    }
    if people > 0 {
        for id in things::all_of(g, p as u8, things::MOVING) {
            let can_be_chosen =
                |s: &crate::entity::Settler| crate::military::is_unit(s.stype) || crate::specialists::is_specialist(s.stype);
            if people > 1 || g.entities.settler(id).is_none_or(can_be_chosen) {
                things::vanish(g, id);
            }
        }
    }
    if a.opt(4, 0) != 0 {
        for id in things::all_of(g, p as u8, things::PILES) {
            things::vanish(g, id);
        }
    }
    if a.opt(1, 0) != 0 {
        g.mark_player_lost(p);
    }
    none()
}

// ---------------------------------------------------------------- messages and signals

/// (text, icon = 8, seconds = 120, x, y) from argument `k` on, for `to` (nobody named: everybody).
fn say(g: &mut Game, a: &A, k: usize, to: &[u8], place: Option<(i32, i32)>) {
    let Some(text) = a.s(k) else { return };
    let place = if a.is_num(k + 3) && a.is_num(k + 4) { Some((a.i(k + 3), a.i(k + 4))) } else { place };
    let told = Told { text, icon: a.opt(k + 1, 8), seconds: a.opt(k + 2, 120), place, to: to.to_vec() };
    g.script.outbox.push(ScriptOutput::Message(told));
}

/// `ShowTextMessage(text, icon = 8, seconds = 120, x, y)`
pub(super) fn message(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    say(g, a, 0, &[], None);
    none()
}

/// A place is shown to somebody; from argument `k` on stand either how long (twice: on the land
/// and on the small map) and a message, or the message alone.
fn point(g: &mut Game, a: &A, k: usize, to: &[u8]) -> Vec<Value> {
    let place = (a.i(0), a.i(1));
    if !valid_xy(g, place.0, place.1) {
        return none();
    }
    let seconds = a.opt(k, 15);
    g.script.outbox.push(ScriptOutput::Point { x: place.0, y: place.1, seconds, to: to.to_vec() });
    // (a text that is a number is a text here)
    let is_text = matches!(a.v(k), Value::Str(_));
    say(g, a, if is_text { k } else { k + 2 }, to, Some(place));
    none()
}

/// `Ping(x, y, seconds = 15, seconds on the small map, text, icon, seconds, x, y)` or
/// `Ping(x, y, text, icon, seconds, x, y)`
pub(super) fn ping(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    point(g, a, 2, &[])
}

pub(super) fn ping_player(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    if is_player(g, a.i(2)) { point(g, a, 3, &[a.i(2) as u8]) } else { none() }
}

fn point_team(g: &mut Game, a: &A, team: i32) -> Vec<Value> {
    let to = members(g, team);
    if to.is_empty() { none() } else { point(g, a, 3, &to) }
}

pub(super) fn ping_team(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    point_team(g, a, a.i(2))
}

pub(super) fn ping_team_of_player(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    if !is_player(g, a.i(2)) {
        return none();
    }
    let team = g.alliance(a.i(2) as u8);
    point_team(g, a, team.into())
}

/// `AddEffect(effect, x, y, delay, duration = 14, sound = none, heard everywhere = 0)`
pub(super) fn effect(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    let sound = a.opt(5, -1);
    if a.opt(6, 0) != 0 {
        play_sound(g, l, &A(&[Value::Num(sound.into())]));
    }
    let sound = if a.opt(6, 0) != 0 { -1 } else { sound };
    add_effect(g, l, &A(&[a.v(0), Value::Num(sound.into()), a.v(1), a.v(2), a.v(3)]))
}

pub(super) fn trace(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    if let Some(t) = a.s(0) {
        log::info!("script: {t}");
    }
    none()
}

// ---------------------------------------------------------------- time

fn now(g: &Game) -> i32 {
    (g.tick / SECOND) as i32
}

/// Whole ones, or with what is left if the first argument is not 0.
fn parts(a: &A, seconds: i32, of: i32) -> Vec<Value> {
    if a.opt(0, 0) != 0 { vec![Value::Num(f64::from(seconds) / f64::from(of))] } else { n(seconds / of) }
}

pub(super) fn clock_hours(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    parts(a, now(g), 3600)
}

/// Of this hour.
pub(super) fn clock_minutes(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    parts(a, now(g) % 3600, 60)
}

/// Of this minute.
pub(super) fn clock_seconds(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    n(now(g) % 60)
}

pub(super) fn hours(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    parts(a, now(g), 3600)
}

pub(super) fn minutes(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    parts(a, now(g), 60)
}

pub(super) fn seconds(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    n(now(g))
}

pub(super) fn ticks(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    n(g.tick as i32)
}
