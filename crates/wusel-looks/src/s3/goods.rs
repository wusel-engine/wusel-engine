// SPDX-License-Identifier: GPL-3.0-or-later

//! Goods, flags and stones that fly.

use super::{OURS, Paint, S3Look, SCALE, lay, on_node, put_own};
use crate::equals::good_s3;
use crate::look::*;
use crate::picture;
use crate::s3_for_s4::drink;
use crate::s4::goods::{AT_FLAG_SCALE, boulder, own_drawing};
use crate::s4::pictures;
use crate::s4::place::Place;
use wusel_formats_s2::content::Good;
use wusel_formats_s3::contents::{self as s3, People};
use wusel_view_s3::look::{self as three, EffectInfo, Look as _};

/// Goods are a little smaller at flags, where up to eight lie side by side.
const AT_FLAG: f32 = SCALE * 0.94;

impl S3Look {
    /// One piece of a good. `None`: Settlers III has nothing for it, and we neither.
    pub(super) fn put_ware(&self, good: Good, place: &Place, out: &mut Parts) -> Option<()> {
        if let Some(what) = own_drawing(good) {
            // Made for the scale of Settlers IV.
            let scale = place.scale / AT_FLAG * AT_FLAG_SCALE;
            let picture = pictures::own_good(what);
            put_own(picture, &Place { scale, ..*place }, out);
            return Some(());
        }
        let (what, paint) = match good {
            Good::Beer => (drink(self.peoples[0]).2, Paint::None),
            Good::WaterEmpty => (s3::Good::Water, Paint::EmptyBucket),
            _ => (good_s3(good).thing()?, Paint::None),
        };
        let mut parts = three::Parts::default();
        self.source.original.stack(what, 1, &mut parts).then(|| lay(&mut parts, place, paint, out))
    }

    pub(super) fn draw_good(&self, good: Good, place: GoodPlace, out: &mut Parts) -> Option<()> {
        match place {
            GoodPlace::Ground => {
                self.put_ware(good, &Place { scale: AT_FLAG, origin: [0.0; 2] }, out)
            }
            GoodPlace::Icon => {
                // In the middle, as large as the icons of Settlers II.
                const SIZE: f32 = 26.0;
                self.put_ware(good, &Place { scale: 1.0, origin: [0.0; 2] }, out)?;
                out.list.retain(|p| !p.shadow);
                let part = out.list.first_mut()?;
                let [left, top, right, bottom] =
                    picture::bounds(&self.image(part.picture)?)?.map(|v| v as f32);
                part.scale = (SIZE / (right - left).max(bottom - top)).min(1.0);
                let middle = [-(left + right) / 2.0, -(top + bottom) / 2.0];
                part.at(middle[0], middle[1]);
                Some(())
            }
        }
    }

    pub(super) fn draw_flag(
        &self,
        kind: FlagKind,
        people: People,
        at: Moment,
        out: &mut Parts,
    ) -> Option<()> {
        let now = three::Moment { time: at.time as u64 + at.x as u64 * 230 + at.y as u64 * 90, x: at.x, y: at.y };
        let place = |scale, y| Place { scale, origin: [0.0, y] };
        let mut flag = |scale| {
            self.ask(&place(scale, 0.0), out, |l, o| l.flag(three::FlagKind::Door, people, now, o))
        };
        match kind {
            FlagKind::Normal => flag(1.0)?,
            // Roads for donkeys: larger, held by stones.
            FlagKind::Large => {
                flag(1.25)?;
                self.ask(&place(0.42, 2.0), out, |l, o| l.stack(s3::Good::Stone, 2, o))?;
            }
            // At the shore, between reeds.
            FlagKind::Water => {
                flag(1.0)?;
                let reed = three::NatureInfo::Decoration(67);
                self.ask(&place(0.5, 2.0), out, |l, o| l.nature(&reed, now, o))?;
            }
        }
        Some(())
    }

    pub(super) fn draw_shot(&self, what: &ShotInfo, out: &mut Parts) -> Option<()> {
        match *what {
            // Our own stone, as for Settlers IV: its machines are as large.
            ShotInfo::Flying { .. } => {
                let from = out.list.len();
                boulder(what, out)?;
                out.list[from..].iter_mut().for_each(|p| p.picture.0 |= OURS);
            }
            ShotInfo::Bursting(progress) => {
                let place = Place { scale: 0.3, ..on_node() };
                self.ask(&place, out, |l, o| l.effect(EffectInfo::Collapse, progress.fraction(), o))?;
            }
        }
        Some(())
    }
}
