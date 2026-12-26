// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers with their goods and at their work, donkeys, machines of war and ships.
//!
//! **Steps.** A settler of Settlers IV gets 32 picture pixels ahead in one walking cycle, 20
//! land pixels here; a way from point to point is 16 long. So each way has one whole cycle: the
//! feet slide a little, and the gait is never broken.

use super::table::{self, Found};
use super::{S4Look, SCALE, direction, on_point, picture_id, put, tint_from};
use crate::equals::Tribe;
use crate::s4::files::{Frames, set};
use crate::s4::number;
use crate::s4::pictures::{Paint, Picture, own_small};
use crate::s4::place::Place;
use crate::s4::play::{TICK, walk_frame};
use wusel_drawings::small::{self, Small, Ware};
use wusel_formats::defines::{self, SETTLER_JOB_PARTS_ANIMATIONS as ANIMATIONS};
use wusel_formats_s3::contents::{Action, Good, Settler};
use wusel_view_s3::look::*;

/// Walking cycles in the two steps that the view counts from 0 to 1.
pub(super) const CYCLES: f32 = 2.0;
/// Soldiers behind a window or on a roof, a little farther away than those before the house.
pub(super) const GUARD: f32 = 0.58;
/// Ships have a scale of their own.
const FERRY: f32 = 0.52;
const SHIP: f32 = 0.5;
const MACHINE: f32 = 0.55;

/// Where hands are, by direction, in picture pixels.
const HANDS: [[f32; 2]; 6] =
    [[9.0, -13.0], [7.0, -10.0], [-7.0, -10.0], [-9.0, -13.0], [-6.0, -16.0], [6.0, -16.0]];

/// What the hands do with a good.
#[derive(Debug, Clone, Copy)]
pub(super) struct Held {
    /// The good is in the picture of the settler already.
    pub(super) shown: bool,
    /// 0 upright, 1 with the hands on the ground.
    pub(super) down: f32,
}

/// An animation that shows some work.
pub(super) struct Work {
    /// The end of its name, in the order in which they are tried.
    pub(super) names: &'static [&'static str],
    /// How long the action takes, in milliseconds. The animation is played as often as fits.
    time: u32,
}

/// How often an animation of `count` pictures is played in an action.
pub(super) fn rounds(work: &Work, count: u32) -> f32 {
    (work.time as f32 / TICK / count as f32).round().max(1.0)
}

const fn work(names: &'static [&'static str], time: u32) -> Work {
    Work { names, time }
}

/// What somebody does. `None`: just stands there.
pub(super) fn work_of(kind: Settler, action: Action, good: Good) -> Option<Work> {
    use Settler as S;
    let first = action == Action::Action1;
    Some(match kind {
        S::Lumberjack => work(&["CUT_TREE"], 1000),
        S::Stonecutter => work(&["HACK"], 750),
        S::Forester => work(&["PLANT_SMALLTREE"], 3000),
        S::Farmer if first => work(&["CUT_GRAIN"], 1000),
        S::Farmer => work(&["SEED_PLANTS"], 1400),
        S::PigFarmer | S::DonkeyFarmer => work(&["FEED"], 1500),
        S::Fisherman => match action {
            Action::Action1 => work(&["THROW_ROD"], 1500),
            Action::Action2 => work(&["WORK"], 2000),
            _ => work(&["CATCH_FISH"], 1000),
        },
        S::Waterworker => work(&["GET_WATER"], 1000),
        S::Sawmiller => work(&["WORK"], 900),
        S::Melter => work(&["WORK"], 4000),
        S::Smith => work(&["WORK"], 700),
        // the cart is turned over
        S::Miner => work(&["TIP_STONE", "TIP_COAL"], 3000),
        S::Baker if good == Good::WhiteBread => work(&["WORK_DOUGH", "WORK_BREAD"], 1000),
        S::Baker => work(&["WORK_BREAD"], 1000),
        S::Winegrower | S::Brewer | S::Distiller | S::MeadBrewer => work(&["WORK_PLANT"], 4000),
        S::RiceFarmer | S::Beekeeper if good == Good::Plant => work(
            &["PLANT_SMALLAGAVE", "WORK_PLANT", "SEED_PLANTS", "WORK"],
            2200,
        ),
        S::RiceFarmer | S::Beekeeper => {
            work(&["WORK_MACHETE", "CUT_GRAIN", "WORK", "WORK_PLANT"], 2200)
        }
        S::Healer => work(&["CONJURE"], 1000),
        S::Dockworker | S::Bricklayer | S::Digger | S::MachineBuilder => work(&["WORK"], 1000),
        S::Pioneer => work(&["WORK", "SHOVEL"], 1200),
        S::Geologist if first => work(&["WORK"], 2900),
        S::Geologist => work(&["SEARCH"], 2900),
        S::Thief => work(&["STEAL"], 1000),
        S::Mage => work(&["CASTSPELL"], 1000),
        S::Alchemist => work(&["CONJURE"], 1000),
        S::BowmanL1 | S::BowmanL2 | S::BowmanL3 => work(&["SHOOT"], 1000),
        S::SwordsmanL1
        | S::SwordsmanL2
        | S::SwordsmanL3
        | S::PikemanL1
        | S::PikemanL2
        | S::PikemanL3 => work(&["FIGHT"], 1000),
        _ => return None,
    })
}

/// What Settlers IV calls a good in the hands of somebody whose trade it is.
fn trade_name(name: &str, good: &'static str) -> &'static str {
    match (name, good) {
        ("W", "WATER") => "FULL_WATER",
        ("S", "IRONBAR") => "STEEL",
        ("FA", "SHEEP" | "PIG" | "GOAT" | "GOOSE") => "FULL_FOOD",
        ("BU", "SHEEP" | "PIG" | "GOAT" | "GOOSE") => "ANIMAL",
        ("SFF" | "SOM", "SUNFLOWER") => "PLANT",
        ("SOM", "SUNFLOWEROIL") => "OIL",
        ("AM", "COAL") => "FIRSTGOOD",
        ("AM", "SULFUR") => "SECONDGOOD",
        ("AM", "GUNPOWDER") => "AMMO",
        ("TH", _) => "GOOD",
        _ => good,
    }
}

/// Tools and other things that are no goods.
fn tool(kind: Settler, good: Good) -> Option<&'static str> {
    use Settler as S;
    Some(match (kind, good) {
        (S::Forester, Good::Tree) => "TREE",
        (S::Waterworker, Good::EmptyBucket) => "EMPTY_WATER",
        (S::Farmer, Good::Scythe) => "SCYTHE",
        (S::Farmer, Good::Plant) => "SEED",
        (S::Winegrower, Good::Plant) => "PLANT",
        (S::Winegrower, Good::Basket) => "EMPTYGRAPE",
        (S::PigFarmer | S::DonkeyFarmer, Good::Basket) => "FULL_FOOD",
        (S::Baker, Good::Blade) => "SHOVEL",
        (S::Baker, Good::WhiteBread) => "DOUGH",
        _ => return None,
    })
}

/// The tools of a second farmer, which every tribe has of its own.
fn farm_tool(tribe: Tribe, good: Good) -> Option<&'static str> {
    Some(match (tribe, good) {
        (Tribe::Viking, Good::Plant) => "BEEHIVE",
        (Tribe::Viking, Good::EmptyBucket) => "EMPTYHONEY",
        (Tribe::Mayan, Good::Plant) => "SMALLAGAVE",
        (Tribe::Mayan, Good::EmptyBucket) => "MACHETE",
        (Tribe::Trojan, Good::Plant) => "SMALL_PLANT",
        (Tribe::Roman, Good::Plant) => "SEED",
        _ => return None,
    })
}

impl S4Look {
    pub(super) fn animation(&self, tribe: Tribe, name: &str, direction: u32) -> Option<Frames> {
        let job = number(ANIMATIONS, name)?;
        let set = self.files().set(set::SETTLERS + tribe as u8)?;
        // Some actions exist only in one or a few directions: take the nearest.
        [0, 1, 5, 2, 4, 3].iter().find_map(|turn| set.frames(job, (direction + turn) % 6))
    }

    pub(super) fn draw_settler(&self, what: &SettlerInfo, out: &mut Parts) -> Option<()> {
        let dir = direction(what.direction);
        match what.kind {
            Settler::Donkey | Settler::WhiteflaggedDonkey => return self.donkey(what, dir, out),
            Settler::Ferry | Settler::CargoShip => return None,
            kind if kind.is_machine() => return self.machine(what, dir, out),
            _ => {}
        }
        if let Some(own) = self.figure(what.kind) {
            return self.draw_figure(what, own, dir, out);
        }
        let Found { name, tribe, .. } = table::settler(what.kind, self.tribe);
        let once = |frames: Frames, part: f32| {
            ((part * frames.count as f32) as u32).min(frames.count - 1)
        };
        let done = what.progress.clamp(0.0, 1.0);
        let (frames, frame) = match what.action {
            Action::NoAction => return self.walk(what, name, tribe, dir, None, out),
            Action::Walking => return self.walk(what, name, tribe, dir, Some(done), out),
            // Down to the ground and up again. Whoever has something in the hands bends with it.
            Action::BendDown | Action::RaiseUp => {
                let down = if what.action == Action::BendDown { done } else { 1.0 - done };
                return self.bend(what, name, tribe, dir, down, out);
            }
            Action::Homeless1
            | Action::Homeless2
            | Action::Homeless3
            | Action::Homeless4
            | Action::HomelessIdle => {
                let idle = match what.action {
                    Action::Homeless1 => "C_IDLE1",
                    Action::Homeless2 => "C_IDLE2",
                    Action::Homeless3 => "C_IDLE3",
                    Action::Homeless4 => "C_STRIKE1",
                    _ => "C_STRIKE2",
                };
                let frames = self.animation(self.tribe, idle, dir)?;
                (frames, once(frames, done))
            }
            Action::Action1 | Action::Action2 | Action::Action3 => {
                let Some(w) = work_of(what.kind, what.action, what.good) else {
                    return self.walk(what, name, tribe, dir, None, out);
                };
                let found = w.names.iter().find_map(|n| {
                    self.animation(tribe, &format!("{name}_{n}"), dir)
                });
                let Some(frames) = found else {
                    return self.walk(what, name, tribe, dir, None, out);
                };
                (frames, once(frames, (done.min(0.9999) * rounds(&w, frames.count)).fract()))
            }
        };
        let picture = Picture::new(set::SETTLERS + tribe as u8, frames.first + frame);
        put(out, &on_point(), picture, [0.0; 2]);
        Some(())
    }

    /// There is a drawing of our own of what he carries, to be laid on his picture. The miners
    /// bring gems in a cart of their own.
    fn is_laid_on(&self, good: Good, name: &str) -> bool {
        self.ware(good).is_some_and(|w| name == "C" || w != Ware::Gems)
    }

    /// Somebody with something in the hands, if there are such pictures.
    fn loaded(&self, what: &SettlerInfo, name: &str, tribe: Tribe, dir: u32) -> Option<Frames> {
        if self.is_laid_on(what.good, name) {
            return None;
        }
        let second = matches!(what.kind, Settler::RiceFarmer | Settler::Beekeeper);
        let tool = tool(what.kind, what.good)
            .or_else(|| farm_tool(tribe, what.good).filter(|_| second));
        let good = match tool {
            Some(tool) => tool,
            None => trade_name(name, table::good(what.good, tribe)?),
        };
        let job = number(ANIMATIONS, &format!("{name}_WALK_{good}"))?;
        self.files().set(set::SETTLERS + tribe as u8)?.frames(job, dir)
    }

    /// Walks, or stands if there is no `progress`.
    fn walk(
        &self,
        what: &SettlerInfo,
        name: &str,
        tribe: Tribe,
        dir: u32,
        progress: Option<f32>,
        out: &mut Parts,
    ) -> Option<()> {
        let loaded = self.loaded(what, name, tribe, dir);
        let frames = match loaded {
            Some(f) => f,
            None => self.animation(tribe, &format!("{name}_WALK"), dir)?,
        };
        let frame = progress.map_or(0, |p| walk_frame(p * CYCLES, frames.count));
        let held = Held { shown: loaded.is_some(), down: 0.0 };
        let body = Picture::new(set::SETTLERS + tribe as u8, frames.first + frame);
        self.with_ware(what, tribe, dir, held, body, out);
        Some(())
    }

    /// `down`: 0 upright, 1 with the hands on the ground.
    ///
    /// In its first half an animation goes down with empty hands, in the second one up with
    /// what lay there: so whoever puts something down goes through the second half backwards.
    fn bend(
        &self,
        what: &SettlerInfo,
        name: &str,
        tribe: Tribe,
        dir: u32,
        down: f32,
        out: &mut Parts,
    ) -> Option<()> {
        let set = self.files().set(set::SETTLERS + tribe as u8)?;
        let good = table::good(what.good, tribe).filter(|_| !self.is_laid_on(what.good, name));
        let good = good.map(|good| trade_name(name, good));
        let own = good.and_then(|good| {
            set.frames(number(ANIMATIONS, &format!("{name}_PICKUP_{good}"))?, dir)
        });
        let any = || {
            // The trades know only their own goods, but everybody can bend.
            let begin = if name == "C" { "C_DOWN".to_string() } else { format!("{name}_PICKUP") };
            let all = ANIMATIONS.iter().filter(|(_, n)| n.starts_with(&begin));
            all.filter_map(|&(job, _)| set.frames(u32::try_from(job).ok()?, dir)).next()
        };
        let Some(frames) = own.or_else(any) else {
            return self.walk(what, name, tribe, dir, None, out);
        };
        let step = ((down * (frames.count / 2) as f32) as u32).min(frames.count / 2);
        let frame = if own.is_some() { frames.count - 1 - step } else { step };
        let held = Held { shown: own.is_some(), down };
        let frame = frames.first + frame.min(frames.count - 1);
        let body = Picture::new(set::SETTLERS + tribe as u8, frame);
        self.with_ware(what, tribe, dir, held, body, out);
        Some(())
    }

    /// The body, and what it carries if that is not in its picture: behind the body if the
    /// settler shows us the back.
    pub(super) fn with_ware(
        &self,
        what: &SettlerInfo,
        tribe: Tribe,
        dir: u32,
        Held { shown, down }: Held,
        body: Picture,
        out: &mut Parts,
    ) {
        let place = on_point();
        let bucket = what.good == Good::EmptyBucket;
        // Tools stay invisible where there are no pictures of them.
        let carries = !shown && !bucket && !matches!(what.good, Good::Blade | Good::Scythe);
        // Our own lie on the back until the hands take them.
        let ours = self.ware(what.good).filter(|_| carries);
        let back = ours.and_then(|w| small::find(Small::Carried(w))).filter(|_| down < 0.4);
        let theirs = || Some(self.pile(table::good(what.good, tribe)?, 1)?.paint(table::paint(what.good)));
        let ware = self.own_pile(what.good, 1).or_else(theirs).filter(|_| carries && back.is_none());
        let [x, y] = HANDS[dir as usize];
        // Small, or it would hide the settler.
        let hands = place.at(x * (1.0 + down * 0.5), y * (1.0 - down * 0.8));
        let held = Place { scale: SCALE * 0.72, origin: hands };
        let paint = table::paint(what.good);
        let behind = matches!(dir, 4 | 5);
        let hold = |out: &mut Parts| {
            if let Some(ware) = ware {
                out.scale = held.scale;
                out.push(picture_id(ware)).at = held.origin;
            }
        };
        if behind {
            hold(out);
        }
        put(out, &place, if shown { body.paint(paint) } else { body }, [0.0; 2]);
        if !behind {
            hold(out);
        }
        if let Some((sheet, _)) = back {
            out.scale = place.scale;
            let bent = place.at(x * down, 16.0 * down);
            out.push(picture_id(own_small(sheet, dir, 0))).at = bent;
        }
    }

    /// A soldier behind a window; only the direction is known.
    pub(super) fn draw_guard(&self, kind: Settler, right: bool, out: &mut Parts) -> Option<()> {
        let dir = if right { 1 } else { 2 };
        if let Some(own) = self.figure(kind) {
            return self.guard_figure(own, dir, out);
        }
        let Found { name, tribe, .. } = table::settler(kind, self.tribe);
        let frames = self.animation(tribe, &format!("{name}_WALK"), dir)?;
        out.scale = GUARD;
        out.push(picture_id(Picture::new(set::SETTLERS + tribe as u8, frames.first)));
        Some(())
    }

    fn donkey(&self, what: &SettlerInfo, dir: u32, out: &mut Parts) -> Option<()> {
        let empty = what.good == Good::NoMaterial;
        let name = if empty { "DONKEY_WALK_EMPTYBASKET" } else { "DONKEY_WALK_FULLBASKET" };
        let frames = self.animation(self.tribe, name, dir)?;
        let frame = match what.action {
            Action::Walking => walk_frame(what.progress * CYCLES, frames.count),
            _ => 0,
        };
        let picture = Picture::new(set::SETTLERS + self.tribe as u8, frames.first + frame);
        put(out, &on_point(), picture, [0.0; 2]);
        if what.kind == Settler::WhiteflaggedDonkey {
            // Trades with others: a white flag on its back.
            let f = self.object("OBJECT_FLAG01_OBJECT")?;
            let flag = Picture::new(set::OBJECTS, f.first).paint(Paint::PlayerFlag);
            let back = Place { scale: 0.7, origin: [0.0, -17.0] };
            put(out, &back, flag, [0.0; 2]).player_color([255; 3]);
            let last = out.list.len() - 2;
            out.list.remove(last);
        }
        Some(())
    }

    fn vehicle(&self, name: &str, dir: u32, part: f32) -> Option<Picture> {
        let number_of_set = set::VEHICLES + self.tribe as u8;
        let job = number(defines::VEHICLE_GFX_JOBS, name)?;
        let f = self.files().set(number_of_set)?.frames(job, dir)?;
        let frame = ((part.fract() * f.count as f32) as u32).min(f.count - 1);
        Some(Picture::new(number_of_set, f.first + frame))
    }

    fn machine(&self, what: &SettlerInfo, dir: u32, out: &mut Parts) -> Option<()> {
        let done = what.progress.clamp(0.0, 0.9999);
        let picture = match what.action {
            Action::Action1 | Action::Action2 | Action::Action3 => {
                self.vehicle("VEHICLE_WARMACHINE_FIRE", dir, done)?
            }
            Action::Walking => self.vehicle("VEHICLE_WARMACHINE_MOVE", dir, done * CYCLES)?,
            _ => self.vehicle("VEHICLE_WARMACHINE_MOVE", dir, 0.0)?,
        };
        put(out, &Place { scale: MACHINE, origin: [0.0; 2] }, picture, [0.0; 2]);
        Some(())
    }

    /// The ships of Settlers IV are one picture: it is the hull, and the load stands on it.
    pub(super) fn draw_ship(
        &self,
        what: &ShipInfo,
        layer: ShipLayer,
        out: &mut Parts,
    ) -> Option<()> {
        if layer != ShipLayer::Hull {
            return Some(());
        }
        let dir = direction(what.direction);
        let Found { name, .. } = table::settler(what.kind, self.tribe);
        let place = ship_place(what.kind);
        if what.sailing
            && let Some(wave) = self.vehicle(&format!("{name}_BOWWAVE"), dir, 0.0)
        {
            put(out, &place, wave, [0.0; 2]);
        }
        put(out, &place, self.vehicle(&format!("{name}_MOVE"), dir, 0.0)?, [0.0; 2]);
        Some(())
    }

    pub(super) fn draw_ship_site(
        &self,
        what: &ShipInfo,
        progress: f32,
        out: &mut Parts,
    ) -> Option<()> {
        let Found { name, .. } = table::settler(what.kind, self.tribe);
        let ship = self.vehicle(&format!("{name}_MOVE"), direction(what.direction), 0.0)?;
        // The keel is there from the beginning.
        self.grow(&ship_place(what.kind), ship, 0.12 + progress.clamp(0.0, 1.0) * 0.88, out);
        if progress < 1.0 {
            let from = out.list.len() - 1;
            let bare = 200 + (55.0 * progress.max(0.0)) as u8;
            tint_from(out, from, [bare, bare, bare]);
        }
        Some(())
    }
}

/// The open part of the deck lies behind the mast.
pub(super) fn deck(kind: Settler) -> Deck {
    let mut deck = Deck::of_three(kind);
    if kind != Settler::Ferry {
        deck.height = 9.0;
        deck.seats[..3].copy_from_slice(&[(-0.3, 0.0), (-1.4, 0.0), (0.9, 0.0)]);
    }
    deck
}

fn ship_place(kind: Settler) -> Place {
    let scale = if kind == Settler::Ferry { FERRY } else { SHIP };
    Place { scale, origin: [0.0; 2] }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACTIONS: [Action; 3] = [Action::Action1, Action::Action2, Action::Action3];

    #[test]
    fn all_work_has_pictures() {
        for tribe in [Tribe::Roman, Tribe::Viking, Tribe::Mayan, Tribe::Trojan] {
            for &kind in Settler::ALL {
                let Found { name, .. } = table::settler(kind, tribe);
                for action in ACTIONS {
                    for good in [Good::NoMaterial, Good::Plant, Good::WhiteBread] {
                        let Some(work) = work_of(kind, action, good) else { continue };
                        let there = |n: &&str| {
                            defines::value(ANIMATIONS, &format!("{name}_{n}")).is_some()
                        };
                        // Only vintners work on plants, the others cook inside.
                        let cooks = matches!(name, "MM" | "TM" | "SOM");
                        assert!(cooks || work.names.iter().any(there), "{name} {kind:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn trades_have_names_for_their_goods() {
        let there = |name: &str| defines::value(ANIMATIONS, name).is_some();
        for (kind, good, tribe) in [
            (Settler::Waterworker, Good::Water, Tribe::Roman),
            (Settler::Smith, Good::Iron, Tribe::Roman),
            (Settler::Slaughterer, Good::Pig, Tribe::Mayan),
            (Settler::Slaughterer, Good::Meat, Tribe::Mayan),
            (Settler::Melter, Good::Goldore, Tribe::Viking),
            (Settler::PowderMaker, Good::Coal, Tribe::Mayan),
            (Settler::PowderMaker, Good::GunPowder, Tribe::Mayan),
            (Settler::RiceFarmer, Good::Rice, Tribe::Mayan),
            (Settler::Beekeeper, Good::Honey, Tribe::Viking),
            (Settler::RiceFarmer, Good::Rice, Tribe::Trojan),
            (Settler::Bearer, Good::Pig, Tribe::Trojan),
            (Settler::Bearer, Good::Liquor, Tribe::Mayan),
        ] {
            let Found { name, .. } = table::settler(kind, tribe);
            let good = trade_name(name, table::good(good, tribe).unwrap());
            assert!(there(&format!("{name}_WALK_{good}")), "{name}_WALK_{good}");
        }
        for (kind, good) in [
            (Settler::Forester, Good::Tree),
            (Settler::Waterworker, Good::EmptyBucket),
            (Settler::Farmer, Good::Scythe),
            (Settler::Farmer, Good::Plant),
            (Settler::Winegrower, Good::Basket),
            (Settler::PigFarmer, Good::Basket),
            (Settler::Baker, Good::Blade),
            (Settler::Baker, Good::WhiteBread),
        ] {
            let Found { name, .. } = table::settler(kind, Tribe::Roman);
            let tool = tool(kind, good).unwrap();
            assert!(there(&format!("{name}_WALK_{tool}")), "{name}_WALK_{tool}");
        }
    }
}
