// SPDX-License-Identifier: GPL-3.0-or-later

//! How large a building of Settlers III is on the site of one of Settlers IV, and where it stands.
//!
//! A point of the land is 16 x 9 pixels in Settlers III and 24 x 12 in Settlers IV, and its people
//! are smaller in the same measure: everything is enlarged by [`SCALE`], so that people and doors
//! fit each other as in Settlers III. Only a building that would stand far beyond its site is smaller.

use super::own_door;
use wusel_formats::gamedata::BuildingInfo as Plan;
use wusel_formats::gfx::GfxFile;
use wusel_view_s3::grid;
use wusel_view_s3::look::{BuildingInfo, Look, Moment, Own, Parts, Stage};

/// Pixels of Settlers IV for one of Settlers III.
pub const SCALE: f32 = 1.5;
/// How much smaller than that a building may become to fit its site.
const SMALLER: f32 = 0.85;
/// So much wider than its site it may be: there is a way around it.
const WIDER: f32 = 1.25;
/// Ornaments have no doors: they may be larger than people think, too.
const LARGER: f32 = 1.25;
/// Pixels from a point of the land to the next one, and from row to row.
const POINT: [f32; 2] = [24.0, 12.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub scale: f32,
    /// Where its point goes, in pixels from the point of the other one.
    pub at: [f32; 2],
}

/// Left, top, right, bottom.
pub type Bounds = [f32; 4];

/// `plan` and `gfx`: of the building of Settlers IV and its tribe.
pub fn fit(look: &dyn Look, what: &BuildingInfo, btype: u16, plan: &Plan, gfx: &GfxFile) -> Option<Fit> {
    let (dx, dy) = (plan.door.0 as f32, plan.door.1 as f32);
    let door = [(dx - dy / 2.0) * POINT[0], dy * POINT[1]];
    let sizes = if matches!(what.own, Some(Own::Ornament(_))) { [1.0, LARGER] } else { [WIDER, 1.0] };
    Some(fitted(ours(gfx, btype)?, door, theirs(look, what)?, door_of(what), sizes))
}

/// What a finished building of Settlers III covers without its shadow.
pub fn theirs(look: &dyn Look, what: &BuildingInfo) -> Option<Bounds> {
    let what = BuildingInfo { stage: Stage::Finished, working: false, metal: None, ..*what };
    let mut parts = Parts::default();
    if !look.building(&what, Moment::default(), &mut parts) {
        return None;
    }
    let all = parts.list.iter().filter(|p| !p.shadow).filter_map(|p| {
        let image = look.image(p.picture)?;
        let b = bounds(image.width, &image.rgba, |p| p[3] > 0)?;
        let [x, y] = [0, 1].map(|i| p.at[i] - image.origin[i] as f32 * p.scale);
        Some([b[0] * p.scale + x, b[1] * p.scale + y, b[2] * p.scale + x, b[3] * p.scale + y])
    });
    all.reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}

/// The door of a building of Settlers III in its pixels.
fn door_of(what: &BuildingInfo) -> Option<[f32; 2]> {
    use wusel_s3::{data, kinds};
    if let Some(door) = what.own.and_then(|own| own_door(own, what.people)) {
        return Some(door);
    }
    let kind = kinds::BuildingKind::from_name(what.kind.name())?;
    let people = kinds::People::from_name(what.people.name())?;
    let (x, y) = data::building(people, kind)?.door;
    Some(grid::to_land(x as f32, y as f32, 0.0))
}

/// What a finished building of Settlers IV covers without its shadow.
pub fn ours(gfx: &GfxFile, btype: u16) -> Option<Bounds> {
    let layers = gfx.building_layers(btype as usize)?;
    let image = gfx.image_for(gfx.layer_frames(layers.start + 1)?.0, 0).ok()?;
    let k = if image.half_scale() { 0.5 } else { 1.0 };
    // (its shadow is black with half the alpha)
    let b = bounds(image.width, &image.rgba, |p| p[3] == 255)?;
    let (x, y) = (-image.left as f32, -image.top as f32);
    Some([(b[0] + x) * k, (b[1] + y) * k, (b[2] + x) * k, (b[3] + y) * k])
}

fn bounds(width: u32, rgba: &[u8], covers: impl Fn(&[u8]) -> bool) -> Option<Bounds> {
    let mut b: Option<[u32; 4]> = None;
    for (i, _) in rgba.chunks_exact(4).enumerate().filter(|(_, p)| covers(p)) {
        let (x, y) = (i as u32 % width, i as u32 / width);
        let [l, t, r, d] = b.unwrap_or([x, y, x, y]);
        b = Some([l.min(x), t.min(y), r.max(x), d.max(y)]);
    }
    b.map(|[l, t, r, d]| [l as f32, t as f32, r as f32 + 1.0, d as f32 + 1.0])
}

/// Door on door, but never far beside its site. It may be `wider` than the building that stood
/// there, and `largest` is the most that it is enlarged beyond [`SCALE`].
fn fitted(ours: Bounds, door: [f32; 2], theirs: Bounds, their_door: Option<[f32; 2]>, [wider, largest]: [f32; 2]) -> Fit {
    let width = |b: Bounds| b[2] - b[0];
    let wanted = width(ours) * wider / (width(theirs) * SCALE).max(1.0);
    let scale = SCALE * wanted.clamp(SMALLER, largest);
    // where its middle and its foot would lie on those of the other one
    let middle = (ours[0] + ours[2]) / 2.0 - (theirs[0] + theirs[2]) / 2.0 * scale;
    let foot = ours[3] - theirs[3] * scale;
    let near = |wanted: f32, center: f32, play: f32| wanted.clamp(center - play, center + play);
    let at = match their_door {
        Some(d) => [near(door[0] - d[0] * scale, middle, POINT[0]), near(door[1] - d[1] * scale, foot, POINT[1])],
        None => [middle, foot],
    };
    Fit { scale, at: at.map(f32::round) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_building_covers_the_site() {
        // as wide as it should be: door on door
        let ours = [-60.0, -100.0, 60.0, 20.0];
        let theirs = [-40.0, -70.0, 40.0, 10.0];
        let house = [WIDER, 1.0];
        let fit = fitted(ours, [12.0, 12.0], theirs, Some([6.0, 6.0]), house);
        assert_eq!(fit, Fit { scale: 1.5, at: [3.0, 3.0] });
        // a small house on a large site stays small, and near the middle
        let small = [-10.0, -20.0, 10.0, 0.0];
        let fit = fitted(ours, [500.0, 12.0], small, Some([0.0; 2]), house);
        assert_eq!((fit.scale, fit.at[0]), (SCALE, POINT[0]));
        assert_eq!(fitted(ours, [500.0, 12.0], small, None, [1.0, LARGER]).scale, SCALE * LARGER);
        // a large one on a small site
        assert_eq!(fitted(ours, [0.0; 2], theirs.map(|v| v * 1.4), None, house).scale, SCALE * (WIDER / 1.4));
        assert_eq!(fitted(ours, [0.0; 2], theirs.map(|v| v * 4.0), None, house).scale, SCALE * SMALLER);
        assert_eq!(fitted(ours, [0.0; 2], theirs, None, house).at, [0.0, 5.0]);
    }
}
