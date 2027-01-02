// SPDX-License-Identifier: GPL-3.0-or-later

//! The land as the picture in 3D was told of it, and what has changed there since.

use crate::eyes::nature;
use std::time::{Duration, Instant};
use wusel_formats_s3::contents::Landscape;
use wusel_s3::kinds::MAX_RESOURCE;
use wusel_s3::objects::Object;
use wusel_s3::state::State;
use wusel_view_3d::fourth::{Changed, Fields};
use wusel_view_3d::third::{self, Thing};
use wusel_view_s3::look::{Crop, CropPhase, NatureInfo, TreePhase};
use wusel_view_s3::scene::{EXPLORED, Land, SceneData, VISIBLE};

/// The land is compared no more often than this: more of it would be painted anew than anybody sees.
const PAUSE: Duration = Duration::from_millis(100);
/// Milliseconds of the match after which what grows is looked at again.
const GROWS: u32 = 250;

/// One entry for each node in all lists, row by row.
#[derive(Clone)]
pub(crate) struct Ground {
    /// Columns and rows
    pub size: (u16, u16),
    heights: Vec<u8>,
    landscape: Vec<Landscape>,
    owner: Vec<u8>,
    fog: Vec<u8>,
    /// Whose border post is there: the player's number from 1 on, or 0
    borders: Vec<u8>,
    objects: Vec<(u16, u8)>,
    /// Whose borders have posts
    posts: Vec<bool>,
    /// The land's own number for what was compared last, and when that was
    version: u64,
    compared: Instant,
    /// When things on the land were looked at, in milliseconds of the match
    looked: u32,
    /// What nobody was told of yet
    changed: Changed,
}

impl Ground {
    pub fn new(state: &State, scene: &SceneData) -> Ground {
        let land = &scene.land;
        let count = land.heights.len();
        let mut ground = Ground {
            size: (land.width as u16, land.height as u16),
            heights: land.heights.clone(),
            landscape: land.landscape.clone(),
            owner: land.owner.clone(),
            fog: land.fog.clone(),
            borders: vec![0; count],
            objects: Vec::new(),
            posts: scene.players.iter().map(|p| p.posts).collect(),
            version: land.version,
            compared: Instant::now(),
            looked: state.now,
            changed: Changed::default(),
        };
        (0..land.height as i32).for_each(|y| ground.stand(land, y));
        ground.objects = ground.things(state);
        ground.changed = Changed::default();
        ground
    }

    /// Takes in what is different now.
    pub fn look(&mut self, state: &State, scene: &SceneData) {
        let now = Instant::now();
        if now - self.compared < PAUSE {
            return;
        }
        let land = &scene.land;
        let posts = scene.players.iter().map(|p| p.posts);
        let other = !posts.clone().eq(self.posts.iter().copied());
        if land.version != self.version || other {
            self.posts = posts.collect();
            self.compare(land, other);
            (self.version, self.compared) = (land.version, now);
        }
        if state.now.abs_diff(self.looked) >= GROWS {
            let things = self.things(state);
            let differ = things.iter().zip(&self.objects).enumerate().filter(|(_, (new, old))| new != old);
            self.changed.objects.extend(differ.map(|(i, _)| i as u32));
            self.objects = things;
            (self.looked, self.compared) = (state.now, now);
        }
    }

    /// What has changed since the last time somebody asked.
    pub fn changed(&mut self) -> Changed {
        std::mem::take(&mut self.changed)
    }

    fn compare(&mut self, land: &Land, all: bool) {
        /// Takes over what is different in a row, and says where that is.
        fn take<T: Copy + PartialEq>(own: &mut [T], new: &[T], first: usize, mut differs: impl FnMut(u32, T, T)) -> bool {
            if own == new {
                return false;
            }
            for (i, (own, new)) in own.iter_mut().zip(new).enumerate() {
                if own != new {
                    differs((first + i) as u32, std::mem::replace(own, *new), *new);
                }
            }
            true
        }
        let (wide, high) = (usize::from(self.size.0), usize::from(self.size.1));
        if land.heights.len() != self.heights.len() {
            return;
        }
        let mut owners = vec![all; high];
        for (y, owners) in owners.iter_mut().enumerate() {
            let (first, row) = (y * wide, y * wide..(y + 1) * wide);
            let changed = &mut self.changed;
            take(&mut self.heights[row.clone()], &land.heights[row.clone()], first, |i, _, _| changed.heights.push(i));
            *owners |= take(&mut self.landscape[row.clone()], &land.landscape[row.clone()], first, |i, _, _| changed.grounds.push(i));
            *owners |= take(&mut self.owner[row.clone()], &land.owner[row.clone()], first, |_, _, _| {});
            if self.fog.len() == land.fog.len() && !self.fog.is_empty() {
                take(&mut self.fog[row.clone()], &land.fog[row], first, |i, was, is| {
                    if step(was) != step(is) {
                        changed.fog.push(i);
                    }
                    // (posts are only seen where somebody is)
                    if (was >= VISIBLE) != (is >= VISIBLE) {
                        changed.borders.push(i);
                    }
                });
            }
        }
        if self.fog.len() != land.fog.len() {
            // (somebody sees everything now, or does not any more)
            self.fog.clone_from(&land.fog);
            let every = 0..self.heights.len() as u32;
            self.changed.fog.extend(every.clone());
            self.changed.borders.extend(every);
        }
        // (whether a post stands somewhere goes by the rows above and below as well)
        for y in 0..high {
            if owners[y.saturating_sub(1)..(y + 2).min(high)].contains(&true) {
                self.stand(land, y as i32);
            }
        }
    }

    /// Puts up the posts of a row, and takes them away.
    fn stand(&mut self, land: &Land, y: i32) {
        for x in 0..land.width as i32 {
            let owner = land.owner(x, y);
            let has = self.posts.get(usize::from(owner)).is_some_and(|posts| *posts) && land.is_border(x, y);
            let border = if has { owner + 1 } else { 0 };
            let i = y as usize * land.width as usize + x as usize;
            if std::mem::replace(&mut self.borders[i], border) != border {
                self.changed.borders.push(i as u32);
            }
        }
    }

    /// What grows, lies and stands on the land, wherever that is: the picture itself leaves out what nobody knows.
    fn things(&self, state: &State) -> Vec<(u16, u8)> {
        let count = self.heights.len();
        // (if there is more than one: the one that matters more)
        let mut things = vec![((0, 0), 0u8); count];
        let mut put = |i: usize, (thing, rank): (Thing, u8)| {
            if let Some(there) = things.get_mut(i).filter(|t| t.1 < rank) {
                *there = (thing.told(), rank);
            }
        };
        let wide = usize::from(self.size.0);
        for (p, n) in state.land().into_iter().flat_map(|land| land.all_nature()) {
            let (x, y) = p.xy();
            if let Some(found) = nature(p, n, state.now).and_then(thing) {
                put(y as usize * wide + x as usize, found);
            }
        }
        for (i, object) in state.objects.things.iter() {
            if let Object::Sign { resource, amount } = *object
                && self.fog.get(i).is_none_or(|fog| *fog >= VISIBLE)
            {
                let much = amount as f32 / MAX_RESOURCE as f32;
                put(i, (Thing::Sign(crate::names::resource(resource), much), 3));
            }
        }
        things.into_iter().map(|t| t.0).collect()
    }
}

/// How the picture counts what can be seen.
fn step(fog: u8) -> u8 {
    match fog {
        VISIBLE.. => 0,
        EXPLORED.. => 3,
        _ => 7,
    }
}

/// How something is told, and how much it matters beside others at the same place.
fn thing(what: NatureInfo) -> Option<(Thing, u8)> {
    Some(match what {
        NatureInfo::Tree { kind, phase } => match phase {
            TreePhase::Grown => (Thing::Tree(kind, 1.0), 7),
            TreePhase::Growing(far) => (Thing::Tree(kind, far), 7),
            TreePhase::Burning => (Thing::Burning(kind), 7),
            TreePhase::Dead(over) => (Thing::Felled(kind, over), 1),
        },
        NatureInfo::Stone { left } => (Thing::Stone(left), 6),
        NatureInfo::Crop { crop, phase } => {
            let far = match phase {
                CropPhase::Growing(far) => Some(far),
                CropPhase::Ripe => Some(1.0),
                CropPhase::Harvested => None,
            };
            let thing = match crop {
                Crop::Corn => Thing::Corn(far),
                Crop::Rice => Thing::Rice(far),
                Crop::Wine => Thing::Wine(far),
            };
            (thing, 5)
        }
        NatureInfo::Hive { .. } => (Thing::Hive, 4),
        NatureInfo::Sign { found, amount } => (Thing::Sign(found, amount), 3),
        NatureInfo::Decoration(number) => (Thing::Lying(number), 2),
        // (these move, or are part of the sea)
        NatureInfo::Waves | NatureInfo::Fish | NatureInfo::Pig | NatureInfo::Donkey => return None,
    })
}

impl Fields for Ground {
    fn height(&self, node: usize) -> u8 {
        self.heights[node]
    }

    fn ground(&self, node: usize) -> (u8, bool) {
        (third::ground(self.landscape[node]), false)
    }

    fn object(&self, node: usize) -> (u16, u8) {
        self.objects[node]
    }

    fn fog(&self, node: usize) -> u8 {
        self.fog.get(node).map_or(0, |fog| step(*fog))
    }

    fn border(&self, node: usize) -> u8 {
        if self.fog(node) == 0 { self.borders[node] } else { 0 }
    }
}
