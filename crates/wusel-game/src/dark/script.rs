//! Script functions of the Dark Tribe
//! (`DarkTribe`,`AI.DarkTribeUse…`,statistics,`MakeDark`/
//! `MakeGreen`). Registered in script_api.rs.

use super::{BOWMAN, SHAMAN, SLAVE};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::script_api::A;
use wusel_script::{Lua, Value};

fn n(x: i32) -> Vec<Value> {
    vec![Value::Num(x as f64)]
}

fn player(g: &Game, p: i32) -> Option<u8> {
    (1..=g.players.len() as i32).contains(&p).then_some(p as u8)
}

/// `DarkTribe.AddManakopter(x, y, p)`: a manakopter for p, remembered as
/// "the current manakopter".
pub(crate) fn add_manakopter(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let at = Pos::new(a.i(0), a.i(1));
    let Some(p) = player(g, a.i(2)) else {
        return n(0);
    };
    match g.create_kopter(p, at, 0) {
        Some(k) => {
            if let Some(dp) = g.dark_player(p) {
                dp.kopter = k;
            }
            g.dark.current_kopter = k;
            n(1)
        }
        None => n(0),
    }
}

/// `DarkTribe.FlyTo(x, y)`: the current manakopter flies there.
pub(crate) fn fly_to(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let k = g.dark.current_kopter;
    g.kopter_fly(k, Pos::new(a.i(0), a.i(1)));
    Vec::new()
}

/// `DarkTribe.CreateCrew(x, y)`: a bowman, a shaman and a slave for player
/// 3 (hard-coded,quirk 12) board the current manakopter.
pub(crate) fn create_crew(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (x, y) = (a.i(0), a.i(1));
    let k = g.dark.current_kopter;
    if player(g, 3).is_none() {
        return Vec::new();
    }
    let mut ids = Vec::new();
    for (stype, dx, dy) in [(BOWMAN, 0, 0), (SHAMAN, 2, 2), (SLAVE, -2, -2)] {
        let Some(c) = g.free_cell_near(Pos::new(x + dx, y + dy)) else {
            continue;
        };
        if let Some(id) = g.spawn_settler(3, stype, c) {
            if crate::military::is_unit(stype) {
                g.make_unit(id);
            }
            ids.push(id);
        }
    }
    if g.entities.get(k).is_some_and(|e| e.owner == 3) {
        g.kopter_board(3, k, &ids);
    }
    Vec::new()
}

/// `DarkTribe.LeaveMk()`: the current manakopter unloads.
pub(crate) fn leave_mk(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    let k = g.dark.current_kopter;
    g.kopter_unload(k);
    Vec::new()
}

/// `AI.DarkTribeUseShamans(p, f)` (flag 0), `…UseDarkGardeners` (1),
/// `…DbgIgnoreFighters` (2): stored for the AI.
pub(crate) fn use_shamans(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    if let Some(p) = player(g, a.i(0)) {
        g.dark_set_flag(p, 0, a.i(1) != 0);
    }
    Vec::new()
}

pub(crate) fn use_gardeners(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    if let Some(p) = player(g, a.i(0)) {
        g.dark_set_flag(p, 1, a.i(1) != 0);
    }
    Vec::new()
}

pub(crate) fn ignore_fighters(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    if let Some(p) = player(g, a.i(0)) {
        g.dark_set_flag(p, 2, a.i(1) != 0);
    }
    Vec::new()
}

/// `Statistic.MushroomFarmsDestroyed(p)`.
pub(crate) fn farms_destroyed(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let p = a.i(0);
    if !g.script.used(p) {
        return n(0);
    }
    n(g.farms_destroyed(p as u8) as i32)
}

/// `Statistic.ServantsFreed(p)`.
pub(crate) fn servants_freed(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let p = a.i(0);
    if !g.script.used(p) {
        return n(0);
    }
    n(g.servants_freed(p as u8) as i32)
}

fn make(g: &mut Game, a: &A, dark: bool) {
    let c = Pos::new(a.i(0), a.i(1));
    let r = a.i(2).clamp(0, 30) as usize;
    for e in Spiral::get().up_to(r) {
        g.set_land_dark(c.offset(e.dx as i32, e.dy as i32), dark);
    }
}

/// `Debug.MakeDark(x, y, r)` / `Debug.MakeGreen(x, y, r)` (developer
/// functions; the radius argument is our reading).
pub(crate) fn make_dark(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    make(g, a, true);
    Vec::new()
}

pub(crate) fn make_green(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    make(g, a, false);
    Vec::new()
}
