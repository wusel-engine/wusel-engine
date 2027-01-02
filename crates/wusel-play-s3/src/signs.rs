// SPDX-License-Identifier: GPL-3.0-or-later

//! Signs over the own houses that stand still or are served first, see [`wusel_players::signs`].

use crate::answers::Answers;
use crate::names;
use crate::seat::{Around, Place};
use crate::solid::marks::Seen;
use std::sync::Arc;
use wusel_formats_s3::picture::Picture;
use wusel_players::signs::{self, AT_ONCE, ROOM, Sign, Watch, Which};
use wusel_s3::arena::BuildingId;
use wusel_s3::building::tower::{Place as Post, Tower};
use wusel_s3::building::{Building, Part};
use wusel_s3::building::status::Idle;
use wusel_s3::data::BuildingData;
use wusel_s3::kinds::{Good, Priority};
use wusel_ui_s3::game::Good as Shown;
use wusel_ui_s3::geom::rect;
use wusel_ui_s3::paint::Painter;

/// The middle of a sign is so far above a house's point, in land pixels.
const ABOVE: f32 = 26.0;

/// Which one, and how many pixels wide.
pub type Key = (Sign, u32);

fn number(good: Good) -> u8 {
    names::good(good) as u8
}

fn lacks(t: &Tower) -> Option<Sign> {
    if t.places.iter().all(|p| p.soldier().is_none()) {
        return Some(Sign::NoSoldier);
    }
    t.places.iter().any(|p| matches!(p, Post::Wanted(_))).then_some(Sign::MoreSoldiers)
}

/// The food after which the miners of such a mine get most done.
fn favourite(house: &BuildingData) -> Option<Good> {
    house.mine_work.as_ref()?.foods.first().copied()
}

fn reason(answers: &Answers, b: &Building) -> Option<Sign> {
    if b.priority == Priority::Stopped {
        return Some(Sign::Stopped);
    }
    if let Part::Tower(t) = &b.part {
        return lacks(t).filter(|_| b.is_finished());
    }
    match answers.state.read()?.why_idle(b.id)? {
        Idle::Stopped => Some(Sign::Stopped),
        Idle::NoWorker { tool: Some(tool), .. } => Some(Sign::NoTool(number(tool))),
        // (otherwise somebody will come)
        Idle::NoWorker { .. } => (!answers.has_carrier(b)).then_some(Sign::NoWorker),
        Idle::NoGoods(goods) => goods.first().map(|g| Sign::Missing(number(*g))),
        // (what the miners like best: they get far more done after it)
        Idle::Hungry(goods) => favourite(b.data()).or(goods.first().copied()).map(|g| Sign::Missing(number(g))),
        Idle::NoRoom(_) | Idle::Enough(_) => Some(Sign::Full),
        Idle::NothingFound => Some(Sign::Nothing),
        Idle::NoOrders => Some(Sign::NoOrders),
        // nothing is wrong
        Idle::Growing | Idle::NoPatients => None,
    }
}

/// Where a house's sign has its middle, in pixels of the view.
fn middle(seen: &Seen, b: &Building) -> Option<[f32; 2]> {
    let (x, y) = b.pos.xy();
    seen.above(x, y, ABOVE).map(|(at, _)| at)
}

/// Looks at some of the houses in view.
pub fn look(place: &Place, a: Around, mut watch: Watch<BuildingId>) -> Watch<BuildingId> {
    let which = a.shared.options.house_signs.or_all(place.all_signs);
    let player = place.me.player(a.state).filter(|_| which != Which::None && !a.shared.bare);
    let (Some(player), Some(_)) = (player, signs::side(place.me.eye.zoom, 1.0)) else {
        watch.clear();
        return watch;
    };
    let (width, height) = (place.area.w as f32, place.area.h as f32);
    let land = place.seen(a.shared);
    let in_view = |b: &&Building| {
        middle(&land, b).is_some_and(|[x, y]| (0.0..width).contains(&x) && (0.0..height).contains(&y))
    };
    let seen: Vec<BuildingId> = a.state.buildings.iter().filter(|b| b.player == player).filter(in_view).map(|b| b.id).collect();
    let answers = place.me.answers(a.shared, a.state);
    watch.look(&seen, AT_ONCE, |id| {
        let b = a.state.buildings.get(id)?;
        which.of(reason(&answers, b), b.priority == Priority::High)
    });
    watch
}

pub fn draw(place: &Place, a: Around, p: &mut Painter) {
    let scale = place.ui.scale() as f32;
    let Some(side) = signs::side(place.me.eye.zoom, scale) else { return };
    let answers = place.me.answers(a.shared, a.state);
    let seen = place.seen(a.shared);
    for (id, sign) in place.signs.iter() {
        let Some(b) = a.state.buildings.get(id) else { continue };
        let Some([x, y]) = middle(&seen, b) else { continue };
        let wide = side as f32 / scale;
        let area = rect((x / scale - wide / 2.0) as i32, (y / scale - wide / 2.0) as i32, wide.round() as i32, wide.round() as i32);
        // (all that show a good are alike without it)
        let key = match sign {
            Sign::NoTool(_) => Sign::NoTool(0),
            Sign::Missing(_) => Sign::Missing(0),
            s => s,
        };
        let make = || Arc::new(Picture { width: side, height: side, offset_x: 0, offset_y: 0, rgba: key.picture(side) });
        p.picture(a.shared.signs.borrow_mut().entry((key, side)).or_insert_with(make).clone(), area);
        if let Some(good) = sign.good().and_then(|n| Shown::ALL.get(usize::from(n))) {
            let room = (wide * ROOM) as i32;
            let inner = rect(area.x + (area.w - room) / 2, area.y + (area.h - room) / 2, room, room);
            p.fitted(place.ui.good_picture(&answers, *good), inner, [255; 4]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_s3::data::building;
    use wusel_s3::kinds::{BuildingKind, People};

    #[test]
    fn a_hungry_mine_asks_for_its_favourite() {
        let mines = [(BuildingKind::GoldMine, Good::Fish), (BuildingKind::IronMine, Good::Meat), (BuildingKind::CoalMine, Good::Bread)];
        for people in [People::Roman, People::Egyptian, People::Asian, People::Amazon] {
            for (kind, food) in mines {
                assert_eq!(favourite(building(people, kind).unwrap()), Some(food), "{people:?} {kind:?}");
            }
        }
    }
}
