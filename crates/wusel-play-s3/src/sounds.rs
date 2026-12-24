// SPDX-License-Identifier: GPL-3.0-or-later

//! What is to be heard on the map, from what is seen: for
//! `wusel_sound::speaker::Speaker::update`.

use crate::shared::Shared;
use std::collections::HashSet;
use wusel_formats_s3::contents::{Building, Landscape};
use wusel_s3::magic::Spell;
use wusel_s3::notify::{Notice, Sound};
use wusel_s3::geo::Pos;
use wusel_s3::kinds::MovableKind;
use wusel_sound::ear::{self, Nature};
use wusel_sound::s3::{Doing, Event};
use wusel_sound::speaker::{Heard, What};
use wusel_view_s3::grid::Visible;
use wusel_view_s3::look::{NatureInfo, TreePhase};
use wusel_view_s3::scene::{SceneData, VISIBLE, is_water};

/// Milliseconds of the game until the landscape of a view is counted again.
const NATURE: u32 = 700;
/// Added to the numbers of buildings, which count from 0 like those of
/// settlers,
const HOUSE: u64 = 1 << 32;
/// and to those of things that happen once.
const ONCE: u64 = 1 << 33;

/// Everything for one call of `Speaker::update`.
#[derive(Clone, Debug, Default)]
pub struct Listening {
    pub views: Vec<ear::View>,
    pub heard: Vec<Heard>,
}

/// What one seat hears.
#[derive(Default)]
pub struct Listened {
    pub heard: Vec<Heard>,
    pub nature: Nature,
    counted: Option<u32>,
}

impl Listened {
    /// After the scene was filled for the seat's view.
    pub fn listen(&mut self, shared: &Shared, scene: &SceneData, visible: &Visible, now: u32) {
        self.heard.clear();
        let heights = scene.land.heights();
        for s in &scene.settlers {
            if let Some((after, number)) = shared.sound4(s) {
                let at = heights.place(s.x as i32, s.y as i32);
                let what = What::S4 { after: (after * 1000.0) as u16, number };
                self.heard.push(Heard { world: 0, who: s.id as u64, at, what, progress: s.progress });
                continue;
            }
            let doing = Doing::Settler(s.kind, s.action);
            if doing.sound().is_some() || doing.pauses().is_some() {
                let at = heights.place(s.x as i32, s.y as i32);
                let what = What::S3(doing);
                self.heard.push(Heard { world: 0, who: s.id as u64, at, what, progress: s.progress });
            }
        }
        for b in scene.buildings.iter().filter(|b| b.kind == Building::Mill && b.working) {
            let at = heights.place(b.x as i32, b.y as i32);
            let who = HOUSE + b.id as u64;
            self.heard.push(Heard { world: 0, who, at, what: What::S3(Doing::Mill), progress: 0.0 });
        }
        if self.counted.is_none_or(|at| !(at..at.saturating_add(NATURE)).contains(&now)) {
            self.counted = Some(now);
            self.nature = nature(scene, visible);
        }
    }
}

/// What of the landscape is in the view. Every ninth point is enough.
fn nature(scene: &SceneData, visible: &Visible) -> Nature {
    use Landscape::*;
    let land = &scene.land;
    let (mut points, mut water, mut desert, mut mountain, mut river) = (0u32, 0u32, 0u32, 0u32, 0u32);
    for y in visible.rows().step_by(3) {
        for x in visible.columns(y).step_by(3) {
            if land.fog(x, y) < VISIBLE {
                continue;
            }
            let Some(l) = land.landscape(x, y) else { continue };
            points += 1;
            match l {
                _ if is_water(l) => water += 1,
                Desert | Desertborder | Desertborderouter => desert += 1,
                Mountain | Mountainborder => mountain += 1,
                River1 | River2 | River3 | River4 => river += 1,
                _ => {}
            }
        }
    }
    let part = |n: u32| n as f32 / points.max(1) as f32;
    let count = |is: fn(&NatureInfo) -> bool| scene.nature.iter().filter(|n| is(&n.what)).count() as u32;
    Nature {
        points: points * 9,
        trees: count(|n| matches!(n, NatureInfo::Tree { phase: TreePhase::Grown, .. })),
        hives: count(|n| matches!(n, NatureInfo::Hive { .. })),
        water: part(water),
        desert: part(desert),
        mountain: part(mountain),
        river: part(river),
    }
}

/// The sound of something the rules called out, and where it is heard.
pub fn event(notice: &Notice) -> Option<(Pos, Event)> {
    Some(match *notice {
        Notice::BuildingGone { at, .. } => (at, Event::BuildingCollapses),
        // Whoever dies in a fight; the others leave without a word.
        Notice::MovableDied { at, by: Some(_), .. } => (at, Event::SettlerDies),
        Notice::Sound { sound: Sound::Slaughter, at } => (at, Event::Slaughter),
        Notice::Sound { sound: Sound::Fires(machine), at } => (at, shot(machine)?),
        Notice::SpellCast { spell, at, .. } => (at, spell_event(spell)?),
        _ => return None,
    })
}

fn shot(machine: MovableKind) -> Option<Event> {
    Some(match machine {
        MovableKind::Catapult | MovableKind::StoneThrower => Event::Catapult,
        MovableKind::Ballista | MovableKind::ArrowThrower => Event::Ballista,
        MovableKind::Cannon | MovableKind::PowderThrower => Event::Cannon,
        MovableKind::Gong | MovableKind::ThorsHammer => Event::Gong,
        _ => return None,
    })
}

fn spell_event(spell: Spell) -> Option<Event> {
    [Event::Convert, Event::Gift, Event::Curse, Event::Eyes]
        .into_iter()
        .find(|e| Some(e.sound().number) == spell.sound())
}

/// Puts together what all seats hear: everybody only once.
pub fn together<'a>(
    seats: impl Iterator<Item = &'a Listened>,
    events: impl Iterator<Item = (u64, [f32; 2], Event)>,
) -> Vec<Heard> {
    let mut known = HashSet::new();
    let all = seats.flat_map(|s| &s.heard).copied();
    let mut heard: Vec<Heard> = all.filter(|h| known.insert(h.who)).collect();
    let once = |(n, at, e)| Heard { world: 0, who: ONCE + n, at, what: What::S3Event(e), progress: 0.0 };
    heard.extend(events.map(once));
    heard
}
