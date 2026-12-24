// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own figures for people and vehicles of Settlers IV that a people of Settlers III does not
//! have: hunters, gardeners, the fighters of only one tribe, trade carts, warships.

use super::{DEEDS, Deed, Moment};
use wusel_drawings::people::{Act, Good, Job, Move, Person, Tribe, person};
use wusel_formats::defines::{GOODS, SETTLER_JOB_PARTS_ANIMATIONS, SETTLER_TYPES};
use wusel_formats::own;
use wusel_formats_s3::contents::People;

/// One picture of a figure.
#[derive(Clone, Copy)]
pub struct Shot {
    pub tribe: Tribe,
    pub act: &'static Act,
    pub row: usize,
    pub frame: usize,
}

/// Among whose people our figures for a people stand.
pub fn tribe(people: People) -> Tribe {
    match people {
        People::Roman => Tribe::S3Romans,
        People::Egyptian => Tribe::S3Egyptians,
        People::Asian => Tribe::S3Asians,
        People::Amazon => Tribe::S3Amazons,
    }
}

/// The figure for a settler by his name in Settlers IV, as `SETTLER_HUNTER`.
fn job(name: &str) -> Option<Job> {
    let rank = |of: &str| name.strip_prefix(of)?.parse().ok().map(Job::Special);
    Some(match name.strip_prefix("SETTLER_")? {
        "HUNTER" => Job::Hunter,
        "CHARCOALMAKER" => Job::Charburner,
        "AMMOMAKER" => Job::AmmunitionMaker,
        "VEHICLEMAKER" => Job::VehicleMaker,
        "BEEKEEPER" | "AGAVEFARMER" | "SUNFLOWERFARMER" => Job::Grower,
        "SABOTEUR" => Job::Saboteur,
        "GARDENER" => Job::Gardener,
        "SQUADLEADER" => Job::Leader,
        "TEMPLE_SERVANT" => Job::TempleServant,
        _ => {
            let tribes = [
                "MEDIC_", "AXEWARRIOR_", "BLOWGUNWARRIOR_", "BACKPACKCATAPULTIST_",
                "SLINGER_", "FIRELANCER_", "NETTHROWER_", "STANDARDBEARER_",
            ];
            return tribes.iter().find_map(|t| rank(&format!("SETTLER_{t}")));
        }
    })
}

/// Who has been drawn for a settler, by his name in Settlers IV, or for `trade cart` and `warship`.
pub(super) fn drawn(name: &str, people: People) -> Option<&'static Person> {
    let job = match name {
        "trade cart" => Job::TradeCart,
        "warship" => Job::Warship,
        _ => job(name)?,
    };
    person(job, tribe(people))
}

/// What our figures carry, by the names of the goods and of the things in the animations.
fn good(name: &str) -> Option<Good> {
    Some(match name.trim_start_matches("GOOD_") {
        "LOG" => Good::Log,
        "BOARD" => Good::Board,
        "COAL" | "FIRSTGOOD" => Good::Coal,
        "SULFUR" | "SECONDGOOD" => Good::Sulfur,
        "GOLDBAR" | "GOLDORE" => Good::Gold,
        "IRONBAR" | "IRONORE" | "THIRDGOOD" | "STEEL" => Good::Iron,
        "MEAT" | "ANIMAL" => Good::Meat,
        "STONE" => Good::Stone,
        "WINE" | "MEAD" | "TEQUILA" | "SUNFLOWEROIL" | "OIL" | "BEER" | "LIQUOR" => Good::Drink,
        "AMMO" | "GUNPOWDER" | "EXPLOSIVEARROW" | "BOLT" => Good::Ammunition,
        "TREE" | "SEED" | "PLANT" | "SMALL_PLANT" | "SMALLAGAVE" => Good::Plant,
        "HONEY" | "AGAVE" | "SUNFLOWER" | "GRAPE" | "RICE" | "FULL_FOOD" => Good::Crop,
        _ => return None,
    })
}

/// A settler with an animation of Settlers IV, seen in direction `dir`. `None`: Settlers III has
/// somebody for this, or nobody has drawn him yet.
pub fn settler(stype: u16, anim: u16, carrying: u8, dir: u8, people: People, at: Moment) -> Option<Shot> {
    let who = drawn(own::name(SETTLER_TYPES, own::SETTLER_TYPES, i32::from(stype))?, people)?;
    let deed = DEEDS.get(anim as usize).copied().flatten().unwrap_or(Deed::Walk(""));
    let held = |name: &str| match name {
        "" => own::name(GOODS, own::GOODS, i32::from(carrying)).and_then(good),
        _ => good(name),
    };
    let works = at.works && !at.moving;
    let (act, frame) = match deed {
        Deed::Take(name) if works => {
            let with = held(name).and_then(|g| who.act(Move::Take(g)));
            let skins = || (name == "ANIMAL").then(|| who.act(Move::Skin)).flatten();
            match with.or_else(skins).or_else(|| who.act(Move::Stoop)) {
                Some(act) => (act, through(act, if at.down { 1.0 - at.done } else { at.done })),
                None => walking(who.walk(held(name))?, at),
            }
        }
        Deed::Work(..) | Deed::As(..) if works => {
            let name = SETTLER_JOB_PARTS_ANIMATIONS.get(anim as usize).map_or("", |a| a.1);
            let first = match name.rsplit('_').next().unwrap_or("") {
                "HEAL" => Move::Heal,
                "FIGHT" | "STONE" => Move::Fight,
                "PLANT" | "SMALLAGAVE" => Move::Plant,
                _ => Move::Work,
            };
            let mut ways = [first, Move::Work, Move::Fight, Move::Plant].into_iter();
            match ways.find_map(|m| who.act(m)) {
                Some(act) => (act, through(act, at.done)),
                None => walking(who.walk(None)?, at),
            }
        }
        Deed::Walk(name) => walking(who.walk(held(name))?, at),
        _ => walking(who.walk(None)?, at),
    };
    Some(Shot { tribe: who.tribe, act, row: dir as usize % 6, frame })
}

/// A trade cart or a warship. `loaded`: something lies on it; `steps`: part of its way to the next
/// point if it moves; `shot`: how far it is with a shot; `built`: 1 when it is ready.
pub fn vehicle(name: &str, people: People, dir: u8, loaded: bool, steps: Option<f32>, shot: Option<f32>, built: f32) -> Option<Shot> {
    let who = drawn(name, people)?;
    let at = Moment { moving: steps.is_some(), steps: steps.unwrap_or(0.0), done: 0.0, works: false, down: false };
    let row = dir as usize % 6;
    let way = who.act(Move::Loaded).filter(|_| loaded).or_else(|| who.act(Move::Walk))?;
    let (act, frame) = match (shot, who.act(Move::Fight), who.act(Move::Built)) {
        (_, _, Some(site)) if built < 1.0 => (site, 0),
        (Some(done), Some(fight), _) => (fight, through(fight, done)),
        _ => walking(way, at),
    };
    Some(Shot { tribe: who.tribe, act, row: row % act.rows(), frame })
}

/// Somebody who only stands there, for the panels.
pub fn standing(name: &str, people: People) -> Option<Shot> {
    let who = drawn(name, people)?;
    Some(Shot { tribe: who.tribe, act: who.act(Move::Walk)?, row: 2, frame: 0 })
}

/// Somebody who falls and stays there; `done` from 0 to 1. `None`: he is not one of ours, or has no such pictures.
pub fn dying(stype: u16, dir: u8, people: People, done: f32) -> Option<Shot> {
    let who = drawn(own::name(SETTLER_TYPES, own::SETTLER_TYPES, i32::from(stype))?, people)?;
    let act = who.act(Move::Die)?;
    Some(Shot { tribe: who.tribe, act, row: dir as usize % 6, frame: through(act, done) })
}

/// The first picture stands, the others are two steps.
fn walking(act: &'static Act, at: Moment) -> (&'static Act, usize) {
    let steps = act.frames().saturating_sub(1);
    let step = (at.steps.clamp(0.0, 0.999) * steps as f32) as usize;
    (act, if at.moving && steps > 0 { 1 + step } else { 0 })
}

fn through(act: &Act, done: f32) -> usize {
    (done.clamp(0.0, 0.999) * act.frames() as f32) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_that_only_settlers_iv_knows_has_a_figure_of_ours() {
        assert_eq!(job("SETTLER_HUNTER"), Some(Job::Hunter));
        assert_eq!(job("SETTLER_AXEWARRIOR_02"), Some(Job::Special(2)));
        assert_eq!(job("SETTLER_SLINGER_03"), Some(Job::Special(3)));
        assert_eq!(job("SETTLER_BUILDER"), None);
        assert_eq!(good("GOOD_MEAT"), Some(Good::Meat));
    }

    /// Special fighters and squad leaders of all levels fall with every people.
    #[test]
    fn fighters_of_ours_fall() {
        for &people in People::ALL {
            let falls = |t: &&(i32, &str)| dying(t.0 as u16, 2, people, 1.0).is_some_and(|s| s.frame + 1 == s.act.frames());
            let names: Vec<_> = SETTLER_TYPES.iter().filter(falls).map(|t| t.1).collect();
            assert_eq!(names.len(), 4 * 3 + 1, "{people:?}: {names:?}");
            // those of the tribes of Settlers III, too
            assert_eq!(own::SETTLER_TYPES.iter().filter(falls).count(), 4 * 3, "{people:?}");
        }
    }

    #[test]
    fn every_drawn_figure_is_used_with_every_animation() {
        let at = Moment { moving: false, steps: 0.0, done: 0.99, works: true, down: false };
        for &people in People::ALL {
            for &(n, name) in SETTLER_TYPES.iter().chain(own::SETTLER_TYPES).filter(|t| drawn(t.1, people).is_some()) {
                for anim in 0..SETTLER_JOB_PARTS_ANIMATIONS.len() {
                    let shot = settler(n as u16, anim as u16, 0, 5, people, at);
                    let shot = shot.unwrap_or_else(|| panic!("{people:?} {name} {anim}"));
                    assert!(shot.row < shot.act.rows() && shot.frame < shot.act.frames(), "{people:?} {name} {anim}");
                }
            }
        }
    }
}
