// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own figures for the people a tribe of Settlers IV does not have, see
//! [`wusel_drawings::people`]. Who has none yet is shown by somebody else of the tribe.

use super::settler::{CYCLES, GUARD, Held, rounds, work_of};
use super::{S4Look, on_point, picture_id, put};
use crate::s4::pictures::own_figure;
use crate::s4::play::walk_frame;
use wusel_drawings::pack::there;
use wusel_drawings::people::{Act, Good as Ware, Move, Person};
use wusel_formats_s3::contents::{Action, Good, Settler};
use wusel_view_s3::look::*;

/// A figure and its number in [`wusel_drawings::people::all`].
pub(super) type Figure = (u32, &'static Person);

/// Parts of the time in which a soul rises: until then the body falls, and lies there.
const FALLS: f32 = 0.6;
const LIES: f32 = 0.8;

/// What the figures call a good.
fn ware(good: Good) -> Option<Ware> {
    use Good as G;
    Some(match good {
        G::Trunk => Ware::Log,
        G::Plank => Ware::Board,
        G::Coal => Ware::Coal,
        G::Gems => Ware::Gems,
        G::Sulfur => Ware::Sulfur,
        G::Chemicals => Ware::Flasks,
        G::Metals => Ware::Metals,
        G::Gold => Ware::Gold,
        G::Iron => Ware::Iron,
        G::Meat => Ware::Meat,
        G::Stone => Ware::Stone,
        G::Wine | G::Mead | G::Keg | G::Liquor => Ware::Drink,
        G::GunPowder | G::CannonAmmo | G::BallistaAmmo | G::CatapultAmmo => Ware::Ammunition,
        G::Plant => Ware::Plant,
        G::Honey | G::Rice | G::Crop => Ware::Crop,
        _ => return None,
    })
}

/// The number of a move and its pictures.
fn act(who: &'static Person, what: Move) -> Option<(usize, &'static Act)> {
    who.acts.iter().enumerate().find(|(_, a)| a.what == what)
}

impl S4Look {
    /// The figure for somebody the tribe does not have, once its pictures are here.
    pub(super) fn figure(&self, kind: Settler) -> Option<Figure> {
        self.figures.get(kind as usize)?.filter(|_| there())
    }

    pub(super) fn draw_figure(
        &self,
        what: &SettlerInfo,
        (number, who): Figure,
        dir: u32,
        out: &mut Parts,
    ) -> Option<()> {
        let done = what.progress.clamp(0.0, 1.0);
        let good = ware(what.good);
        let carried = good.and_then(|g| act(who, Move::Carry(g)));
        let walk = carried.or_else(|| act(who, Move::Walk))?;
        // Whatever is not in the picture itself is put into the hands.
        let mut held = Held { shown: carried.is_some(), down: 0.0 };
        let mut show = |(n, act): (usize, &Act), frame: u32, held: Held| {
            let frame = frame.min(act.frames() as u32 - 1);
            self.with_ware(what, self.tribe, dir, held, own_figure(number, n, dir, frame), out);
        };
        match what.action {
            Action::Walking => {
                show(walk, walk_frame(done * CYCLES, walk.1.frames() as u32), held);
            }
            Action::BendDown | Action::RaiseUp => {
                held.down = if what.action == Action::BendDown { done } else { 1.0 - done };
                let own = good.and_then(|g| act(who, Move::Take(g)));
                let Some(bend) = own.or_else(|| act(who, Move::Stoop)) else {
                    show(walk, 0, held);
                    return Some(());
                };
                // The first half goes down with empty hands, the second one up with the good.
                let count = bend.1.frames() as u32;
                let step = (held.down * (count / 2) as f32) as u32;
                held.shown = own.is_some();
                show(bend, if held.shown { count - 1 - step } else { step }, held);
            }
            Action::Action1 | Action::Action2 | Action::Action3 => {
                let plants = act(who, Move::Plant).filter(|_| what.good == Good::Plant);
                let work = plants
                    .or_else(|| act(who, Move::Work))
                    .or_else(|| act(who, Move::Fight));
                match (work, work_of(what.kind, what.action, what.good)) {
                    (Some(work), Some(time)) => {
                        let count = work.1.frames() as u32;
                        let part = (done.min(0.9999) * rounds(&time, count)).fract();
                        held.shown = true;
                        show(work, (part * count as f32) as u32, held);
                    }
                    _ => show(walk, 0, held),
                }
            }
            _ => show(walk, 0, held),
        }
        Some(())
    }

    /// One of ours falls; for the others Settlers IV has no pictures of that.
    pub(super) fn draw_dying(&self, kind: Settler, dir: u32, progress: f32, out: &mut Parts) -> Option<()> {
        let (number, who) = self.figure(kind)?;
        let (n, falls) = act(who, Move::Die)?;
        let count = falls.frames() as u32;
        let frame = (progress / FALLS * count as f32) as u32;
        put(out, &on_point(), own_figure(number, n, dir, frame.min(count - 1)), [0.0; 2]);
        // Lies there for a moment and is gone.
        out.list.iter_mut().for_each(|p| {
            p.alpha(((1.0 - progress) / (1.0 - LIES)).min(1.0));
        });
        Some(())
    }

    /// Behind a window.
    pub(super) fn guard_figure(
        &self,
        (number, who): Figure,
        dir: u32,
        out: &mut Parts,
    ) -> Option<()> {
        let (walk, _) = act(who, Move::Walk)?;
        out.scale = GUARD;
        out.push(picture_id(own_figure(number, walk, dir, 0)));
        Some(())
    }
}
