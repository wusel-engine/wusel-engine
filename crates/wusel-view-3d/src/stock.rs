// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything that stands or lies about on the card: houses, trees and rocks, flags, stones at a border,
//! wares on their heaps, ruins. What none of the sets has isn't there, and nobody has to care.

use std::collections::BTreeSet;
use std::sync::Arc;

use anyhow::Result;
use wusel_gpu::gpu::Gpu;
use wusel_gpu3d::crowd::{Kind, Level};
use wusel_gpu3d::{Loaded, Place, Renderer};
use wusel_model::{Mesh, Model, coarser};

use crate::many::many;
use wusel_gpu3d::quick::Table;
use crate::set::{Found, Home, On, Sets, Thing};
use crate::terms::{Folk, House, Ware};

/// So many soldiers a flag can tell of.
pub const SOLDIERS: usize = 5;
/// So many pixels has half of a thing that is only drawn as a picture of it (which has 48 dots for all, on a phone 32).
const STAMPS: f32 = 25.0;
/// The same for houses: there are fewer of them, and one looks at them longer.
pub const HOUSES: f32 = 15.0;
/// So many pixels the radius of a tree has at most when a trunk of the next coarser look will do.
const TRUNKS: [f32; 2] = [600.0, 120.0];
/// And of anything without holes for each triangle: with less of them its corners would be seen.
const CORNERS: f32 = 0.7;
/// The same for what lies about only here and there: it can stay finer for longer. (Of thin things that
/// belong to it, a handle for example, a coarser level leaves only splinters.)
const RARE: f32 = CORNERS / 3.0;

/// So many pixels has the radius of a house at most when a coarser look will do, where things are made coarser at all
/// ([`wusel_gpu3d::Care::coarse`]). Its shadow has that look already from three times as near.
const FAR: f32 = 16.0;

/// Models and the kinds of things they are, before the crowd gets them.
#[derive(Default)]
pub struct Shelf {
    pub models: Vec<Arc<Loaded>>,
    pub kinds: Vec<Kind>,
}

/// How far anything of it is from its place.
pub fn radius(model: &Model) -> f32 {
    let far = |p: [f32; 3]| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    model.meshes.iter().flat_map(|m| &m.vertices).map(|v| far(v.place)).fold(0.0, f32::max)
}

/// What the board is called that says that somebody has stopped the work of a house.
const STOP: &str = "stopsign";

/// Where a variant stands among the others: numbers go by what they are worth (2 before 10), names come after them.
fn rank(variant: &str) -> (u32, &str) {
    (variant.parse().unwrap_or(u32::MAX), variant)
}

/// So many pixels the radius of a thing has at most when that look is good enough.
fn level(name: &str) -> (f32, u8) {
    match name {
        "near" => (f32::MAX, 0),
        "mid" => (240.0, 1),
        _ => (80.0, 2),
    }
}

/// The next coarser look of a mesh, with a third of its triangles; none if that is not worth it.
fn less(mesh: &Mesh) -> Option<Mesh> {
    let count = |m: &Mesh| m.indices.len() / 3;
    let next = (count(mesh) >= 48).then(|| coarser(mesh, count(mesh) / 3))?;
    (count(&next) * 2 <= count(mesh)).then_some(next)
}

/// A model on the card and the kinds of things it has, before they have numbers.
struct Ready {
    loaded: Loaded,
    kinds: Vec<Kind>,
}

impl Ready {
    /// One thing, whatever its meshes are. `corners`: [`CORNERS`] or [`RARE`]; `stamps`: see [`Kind`].
    fn one(gpu: &Gpu, renderer: &Renderer, mut model: Model, corners: f32, stamps: f32) -> Ready {
        model.join();
        let mut levels = vec![Level { leaves: 0, solid: 0, most: f32::MAX, away: 0 }];
        while let Some(next) = model.meshes.last().and_then(less) {
            let mesh = model.meshes.len();
            levels.push(Level { leaves: mesh, solid: mesh, most: corners * (next.indices.len() / 3) as f32, away: 0 });
            model.meshes.push(next);
        }
        let kind = Kind { model: 0, levels, painted: 0, radius: radius(&model), least: 1.0, stamps };
        Ready { loaded: renderer.load(gpu, &model), kinds: vec![kind] }
    }

    /// Something that grows or lies about: its meshes are called `<variant>.<level>` ([`crate::set::Set::thing`]).
    /// Has a kind for each variant, in the order of their numbers.
    fn grown(gpu: &Gpu, renderer: &Renderer, mut model: Model) -> Ready {
        // (a tree that falls moves)
        model.stiff();
        if !model.meshes.iter().any(|m| m.name.contains('.')) {
            return Ready::one(gpu, renderer, model, RARE, STAMPS);
        }
        let holes = |mesh: usize| model.meshes[mesh].parts.iter().any(|p| model.materials[p.material].alpha != wusel_model::Alpha::Solid);
        let mut variants: std::collections::BTreeMap<(u32, &str), Vec<Level>> = Default::default();
        for (mesh, of) in model.meshes.iter().enumerate() {
            let (variant, name) = of.name.split_once('.').unwrap_or((&of.name, "near"));
            let (mut most, away) = level(name);
            if away > 0 && !holes(mesh) {
                most = most.min(CORNERS * (of.indices.len() / 3) as f32);
            }
            variants.entry(rank(variant)).or_default().push(Level { leaves: mesh, solid: mesh, most, away });
        }
        let radius = radius(&model);
        let kinds = variants.into_values().map(|mut levels| {
            levels.sort_by(|a, b| b.most.total_cmp(&a.most));
            // The next coarser trunk will do long before the leaves have to be coarser
            if let [near, mid, far] = levels[..]
                && holes(near.leaves)
            {
                levels.insert(2, Level { solid: far.solid, most: TRUNKS[1], ..mid });
                levels.insert(1, Level { solid: mid.solid, most: TRUNKS[0], ..near });
            }
            Kind { model: 0, painted: levels[0].leaves, levels, radius, least: 1.5, stamps: STAMPS }
        });
        Ready { kinds: kinds.collect(), loaded: renderer.load(gpu, &model) }
    }

    /// All of a house moves when it rises and when it falls in, so it hangs on a bone. A card with little time gets a
    /// coarser look of it for far away; one with enough shows every house as it is until it is a small picture.
    fn house(gpu: &Gpu, renderer: &Renderer, home: &mut Home, alive: bool) -> Ready {
        home.model.stiff();
        let mesh = usize::from(!alive);
        let mut levels = vec![Level { leaves: mesh, solid: mesh, most: f32::MAX, away: 0 }];
        // (behind all others: whoever knows its meshes knows them by their numbers)
        let all = home.model.meshes.len();
        if renderer.care.coarse > 1.0
            && let Some(next) = home.model.meshes.get(mesh).and_then(less)
        {
            levels.push(Level { leaves: all, solid: all, most: FAR.min(CORNERS * (next.indices.len() / 3) as f32), away: 0 });
            home.model.meshes.push(next);
        }
        let kind = Kind { model: 0, levels, painted: 1, radius: radius(&home.model), least: 1.0, stamps: HOUSES };
        let loaded = renderer.load(gpu, &home.model);
        // (the card has them now, and they are large)
        home.model.pictures = Vec::new();
        home.model.meshes.truncate(all);
        Ready { loaded, kinds: vec![kind] }
    }
}

impl Shelf {
    /// Gives the number of its first kind.
    fn put(&mut self, Ready { loaded, kinds }: Ready) -> usize {
        let model = self.models.len();
        self.models.push(Arc::new(loaded));
        self.kinds.extend(kinds.into_iter().map(|kind| Kind { model, ..kind }));
        self.kinds.iter().rposition(|k| k.model != model).map_or(0, |last| last + 1)
    }
}

/// A ware as it lies on a heap.
#[derive(Clone, Copy)]
struct Lying {
    kind: usize,
    /// The lowest and the highest corner of it
    ends: [[f32; 3]; 2],
    /// Which one it looks like, and from which set
    shown: (usize, Ware),
}

/// A kind of house on the card.
pub struct Dwelling {
    /// What it was asked for as; the model may be another one that stands in for it
    pub folk: Folk,
    pub house: House,
    /// What the model really is
    pub shown: House,
    pub home: Home,
    pub loaded: Arc<Loaded>,
    /// In the crowd
    pub kind: usize,
}

/// What a match needs of all there is.
#[derive(Default)]
pub struct Wanted {
    /// Whose ruins there may be
    pub folks: BTreeSet<Folk>,
    pub houses: BTreeSet<(Folk, House)>,
    /// What moves at houses is drawn by itself ([`crate::cast`]), so it isn't there a second time
    pub alive: bool,
    /// Whether there are the wares that only Widelands has
    pub wide: bool,
}

/// The numbers of the kinds.
pub struct Stock {
    sets: Arc<Sets>,
    /// See [`Wanted::wide`]
    pub(crate) wide: bool,
    /// At a road
    flag: Option<usize>,
    /// Beside the door of a house where the player has stopped the work
    stop: Option<usize>,
    /// What shows how far a country goes, on land and on the sea
    border: [Option<usize>; 2],
    /// In front of houses with so many soldiers
    soldiers: [Option<usize>; SOLDIERS + 1],
    /// And how near a strange country is: far, less, near
    near: [Option<usize>; 3],
    signs: Table<(Found, u8), usize>,
    bones: Vec<usize>,
    wares: Table<Ware, Lying>,
    /// What is left of a small, a middle-sized and a large house
    ruins: Table<Folk, [Option<usize>; 3]>,
    nature: Table<&'static str, Vec<usize>>,
    /// All names that somebody has asked for, also those that nobody has a model of
    asked: BTreeSet<&'static str>,
    pub homes: Vec<Dwelling>,
    /// Their numbers
    known: Table<(Folk, House), usize>,
}

/// Something that is there: the number of its kind, and where.
pub type Put = (usize, Place);

impl Stock {
    pub fn new(gpu: &Gpu, renderer: &Renderer, sets: &Arc<Sets>, wanted: &Wanted, shelf: &mut Shelf) -> Result<Stock> {
        const FOUND: [Found; 8] = [Found::Nothing, Found::Water, Found::Stones, Found::Coal, Found::Iron, Found::Gold, Found::Sulfur, Found::Gems];
        let much = |found| if matches!(found, Found::Nothing | Found::Water) { 1 } else { 3 };
        let mut all = vec![(Thing::Flag, 0.0), (Thing::Border, 0.0), (Thing::Buoy, 0.0)];
        all.extend((0..=SOLDIERS as u8).map(|many| (Thing::Soldiers(many), 0.0)));
        all.extend((0..3).map(|near| (Thing::Near(near), 0.0)));
        all.extend(FOUND.iter().flat_map(|found| (0..much(*found)).map(|much| (Thing::Sign(*found, much), 0.0))));
        all.extend((0..5).map(|which| (Thing::Bones(which), STAMPS)));
        all.extend(wanted.folks.iter().flat_map(|folk| (0..3).map(|size| (Thing::Ruin(*folk, size), STAMPS))));
        let ready = many(&all, |(thing, stamps)| -> Result<_> {
            Ok(sets.thing(*thing)?.map(|(_, model)| Ready::one(gpu, renderer, model, CORNERS, *stamps)))
        })?;
        let stop = sets.thing(Thing::Named(STOP))?.map(|(_, model)| shelf.put(Ready::grown(gpu, renderer, model)));
        let there: Table<Thing, usize> = all.iter().zip(ready).filter_map(|((thing, _), ready)| Some((*thing, shelf.put(ready?)))).collect();
        let one = |thing| there.get(&thing).copied();

        let lying: Vec<_> = sets.wares(On::Ground, wanted.wide)?.into_iter().filter_map(|(ware, (set, model))| Some((ware, set, model.bounds()?, model))).collect();
        let ready = many(&lying, |(.., model)| Ok::<_, anyhow::Error>(Ready::one(gpu, renderer, model.clone(), CORNERS, 0.0)))?;
        let mut wares: Table<Ware, Lying> = Table::default();
        for ((ware, set, ends, _), ready) in lying.into_iter().zip(ready) {
            wares.insert(ware, Lying { kind: shelf.put(ready), ends, shown: (set, ware) });
        }
        for ware in Ware::ALL {
            if let Some(like) = ware.chain().find_map(|w| wares.get(&w)).copied() {
                wares.insert(*ware, like);
            }
        }
        let mut stock = Stock {
            flag: one(Thing::Flag),
            stop,
            border: [one(Thing::Border), one(Thing::Buoy)],
            soldiers: std::array::from_fn(|many| one(Thing::Soldiers(many as u8))),
            near: [0, 1, 2].map(|near| one(Thing::Near(near))),
            signs: there.iter().filter_map(|(thing, kind)| if let Thing::Sign(found, much) = thing { Some(((*found, *much), *kind)) } else { None }).collect(),
            bones: (0..5).filter_map(|which| one(Thing::Bones(which))).collect(),
            ruins: wanted.folks.iter().map(|folk| (*folk, [0, 1, 2].map(|size| one(Thing::Ruin(*folk, size))))).collect(),
            wares,
            nature: Table::default(),
            asked: BTreeSet::new(),
            sets: sets.clone(),
            wide: wanted.wide,
            homes: Vec::new(),
            known: Table::default(),
        };
        let houses: Vec<(Folk, House)> = wanted.houses.iter().copied().collect();
        let ready = many(&houses, |(folk, house)| -> Result<_> {
            let Some((_, shown, mut home)) = sets.house(*folk, *house)? else { return Ok(None) };
            Ok(Some((Ready::house(gpu, renderer, &mut home, wanted.alive), shown, home)))
        })?;
        for ((folk, house), ready) in houses.into_iter().zip(ready) {
            let Some((ready, shown, home)) = ready else {
                log::warn!("nobody has a model of {}", house.name());
                continue;
            };
            let kind = shelf.put(ready);
            stock.known.insert((folk, house), stock.homes.len());
            stock.homes.push(Dwelling { folk, house, shown, home, loaded: shelf.models[shelf.kinds[kind].model].clone(), kind });
        }
        Ok(stock)
    }

    /// What grows and lies about, by the names of it. Those that are there stay as they are.
    pub fn sow(&mut self, gpu: &Gpu, renderer: &Renderer, names: impl IntoIterator<Item = &'static str>, shelf: &mut Shelf) -> Result<()> {
        let names: BTreeSet<_> = names.into_iter().filter(|name| !self.nature.contains_key(name)).collect();
        let names: Vec<_> = names.into_iter().collect();
        self.asked.extend(&names);
        let ready = many(&names, |name| -> Result<_> {
            Ok(self.sets.thing(Thing::Named(name))?.map(|(_, model)| Ready::grown(gpu, renderer, model)))
        })?;
        for (name, ready) in names.into_iter().zip(ready) {
            match ready {
                Some(ready) => {
                    let first = shelf.put(ready);
                    self.nature.insert(name, (first..shelf.kinds.len()).collect());
                }
                None => log::warn!("nobody has a model of {name}"),
            }
        }
        Ok(())
    }

    /// The number of a house in [`Stock::homes`].
    pub fn home(&self, folk: Folk, house: House) -> Option<usize> {
        self.known.get(&(folk, house)).copied()
    }

    /// All that differ a little of something that grows or lies about.
    pub fn nature(&self, name: &str) -> &[usize] {
        self.nature.get(name).map_or(&[], |kinds| kinds)
    }

    /// Has nobody asked for this one while everything was loaded?
    pub fn missing(&self, name: &str) -> bool {
        !self.asked.contains(name)
    }

    pub(crate) fn all_nature(&self) -> impl Iterator<Item = usize> {
        self.nature.values().flatten().copied()
    }

    pub fn flag(&self, at: [f32; 3], owner: [u8; 3]) -> Option<Put> {
        Some((self.flag?, Place::new(at, 0.0, 1.0).owned(owner)))
    }

    /// The flags that a house flies.
    pub fn flies(&self, home: usize, house: &Place, owner: [u8; 3]) -> impl Iterator<Item = Put> {
        let flags = self.flag.iter().flat_map(move |kind| self.homes[home].home.flags.iter().map(move |flag| (*kind, flag)));
        flags.map(move |(kind, (at, size))| (kind, Place::new(house.on(*at), house.turn, size * house.size).owned(owner)))
    }

    pub(crate) fn has_board(&self) -> bool {
        self.stop.is_some()
    }

    /// The board beside the door of a house whose work the player has stopped, if any set has one.
    pub fn stopped(&self, home: usize, house: &Place) -> Option<Put> {
        /// From the middle of the door to its right, and before it
        const ASIDE: [f32; 2] = [1.9, 0.5];
        let [x, y, z] = self.homes[home].home.entry;
        // (not all doors are down on the ground, and those are in the middle of the house)
        let z = if z > 0.0 { z } else { self.homes[home].home.ends[1][2] };
        Some((self.stop?, Place::new(house.on([x + ASIDE[0], y, z + ASIDE[1]]), house.turn, 1.0)))
    }

    pub fn border(&self, at: [f32; 3], size: f32, sea: bool, owner: [u8; 3]) -> Option<Put> {
        Some((self.border[usize::from(sea)]?, Place::new(at, 0.0, size).owned(owner)))
    }

    /// What a geologist has found, and how much of it from 0 to 2.
    pub fn sign(&self, found: Found, much: u8) -> Option<usize> {
        (0..=much).rev().find_map(|much| self.signs.get(&(found, much)).copied())
    }

    /// What is left of an animal.
    pub fn bones(&self, which: usize) -> Option<usize> {
        self.bones.get(which % self.bones.len().max(1)).copied()
    }

    /// The flags beside the door of a house, whose box has these ends: how many soldiers are in there, and
    /// how near a strange country is (0 far, 2 near), if that is known.
    pub fn soldiers(&self, house: &Place, [low, high]: [[f32; 3]; 2], many: usize, near: Option<usize>, owner: [u8; 3]) -> impl Iterator<Item = Put> {
        let beside = |side: f32| {
            let [x, z] = [0, 2].map(|i| (low[i] + high[i]) / 2.0);
            house.on([x + side * 0.33 * (high[0] - low[0]), 0.0, z + 0.55 * (high[2] - low[2])])
        };
        let one = |kind: Option<usize>, side| Some((kind?, Place::new(beside(side), house.turn, house.size).owned(owner)));
        let near = near.and_then(|n| one(self.near[n.min(2)], -1.0));
        [one(self.soldiers[many.min(SOLDIERS)], 1.0), near].into_iter().flatten()
    }

    /// A ware beside a flag: which one of its heap, and which heap. `ground` is how high it is somewhere.
    pub fn ware(&self, ware: Ware, (number, heap): (usize, usize), [x, z]: [f32; 2], ground: impl Fn(f32, f32) -> f32) -> Option<Put> {
        let Lying { kind, ends: [low, high], shown: (set, ware) } = self.wares.get(&ware)?;
        let ([right, up, south], turn) = self.sets.get(*set).heap(*ware, number, heap, [*low, *high]);
        let mut place = Place::new([x + right, 0.0, z + south], turn, 1.0);
        // On a slope one end is a bit in the air, or something flat would be gone
        let corners = [[low[0], low[2]], [low[0], high[2]], [high[0], low[2]], [high[0], high[2]]];
        let highest = corners.map(|[x, z]| place.on([x, 0.0, z])).into_iter().map(|[x, _, z]| ground(x, z)).fold(f32::MIN, f32::max);
        place.at[1] = up + (ground(place.at[0], place.at[2]) + highest) / 2.0;
        Some((*kind, place))
    }

    /// A ware as it lies there, and the lowest and the highest corner of it: for heaps that are not those beside a
    /// flag.
    pub fn lying(&self, ware: Ware) -> Option<(usize, [[f32; 3]; 2])> {
        self.wares.get(&ware).map(|lying| (lying.kind, lying.ends))
    }

    /// What is left of a house that has fallen in, `size` from 0 to 2.
    pub fn ruin(&self, folk: Folk, house: &Place, size: usize) -> Option<Put> {
        Some((self.ruins.get(&folk)?[size.min(2)]?, Place::new(house.at, house.turn, 1.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tenth_variant_comes_after_the_second() {
        // Else a pile of wood would turn into coal in between
        let mut names = ["10", "old", "2", "0", "19", "big", "9"];
        names.sort_by_key(|name| rank(name));
        assert_eq!(names, ["0", "2", "9", "10", "19", "big", "old"]);
    }
}
