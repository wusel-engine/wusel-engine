// SPDX-License-Identifier: GPL-3.0-or-later

//! Everybody and everything that moves, on the card: who looks how, and which movement it is when somebody
//! does something.

use std::collections::BTreeSet;
use std::ops::Range;

use anyhow::{Context, Result};
use wusel_gpu::gpu::Gpu;
use wusel_gpu3d::crowd::Level;
use wusel_gpu3d::moving::Moves;
use wusel_gpu3d::{Figure, Moving, Place, Renderer};
use wusel_land::chance;
use wusel_model::{Bone, Clip, Model, Suit};

use crate::air::Air;
use crate::many::many;
use crate::set::{Body, On, Part, Pieces, Sets};
use wusel_gpu3d::quick::Table;
use crate::stock::{Dwelling, HOUSES, Shelf, Stock, radius};
use crate::terms::{Beast, Doing, Folk, Trade, Ware, Who};

/// Different clothes for each kind of them.
const SUITS: usize = 24;
/// Triangles of a person close by: all there are.
const FINEST: usize = 2400;
/// Of the ways to pass the time so many differ.
const IDLES: u8 = 16;

/// A movement on the card.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub clip: usize,
    /// Seconds it takes
    pub seconds: f32,
    /// Units somebody comes forward by it: feet stay where they are on the ground if it is done that fast
    pub stride: f32,
}

/// How somebody does something.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Act {
    pub motion: Motion,
    /// What is in the hand: the figure of the ware, or of the tool for it
    pub holds: Option<usize>,
    /// What flies up at the feet and when: numbers of [`Air`]
    pub puffs: Vec<(f32, usize)>,
}

/// Somebody with a job, an animal, a ship.
#[derive(Clone, Debug)]
pub struct Somebody {
    pub figure: usize,
    pub suits: Range<usize>,
    /// How high it is
    pub top: f32,
}

/// A door or the machines of a house.
#[derive(Clone, Debug)]
pub struct Works {
    pub figure: usize,
    /// The number of the clip while nothing happens
    pub still: usize,
    /// How a door opens and closes, or how machines work
    pub motions: Vec<Motion>,
}

/// What moves at a kind of house.
#[derive(Clone, Debug, Default)]
pub struct Room {
    pub door: Option<Works>,
    pub work: Option<Works>,
    /// Its animals, all of them alike, and where they stand
    pub yard: Option<(usize, Motion, Vec<([f32; 3], f32)>)>,
    /// All of it, for when it rises and when it falls in
    pub whole: usize,
    /// The same without its door and machines
    pub walls: usize,
    /// What stands there while it is being built: see [`Site`]
    pub site: Option<Site>,
    /// Smoke, fire and dust while it works: the number of [`Air`], from where, and from when to when in seconds
    pub bursts: Vec<(usize, [f32; 3], [f32; 2])>,
}

/// Something that is put together piece by piece.
#[derive(Clone, Debug)]
pub struct Site {
    pub figure: usize,
    clip: usize,
    seconds: f32,
    pieces: usize,
}

impl Site {
    /// The moment at which so much of it is done (from 0 to 1): a clip and a time in it.
    pub fn at(&self, done: f32) -> (usize, f32) {
        (self.clip, Pieces::moment(self.pieces, self.seconds, done))
    }
}

pub struct Cast {
    pub moving: Moving,
    bodies: Vec<Somebody>,
    /// The number of the bones of each, and the figures of wares for whoever has such bones
    rigs: Vec<usize>,
    held: Table<(usize, Ware), usize>,
    /// Which body everybody has
    known: Table<Who, usize>,
    /// What bodies do, with what: `None` for what they have anyway
    acts: Table<(usize, Doing, Option<Ware>), Act>,
    /// Wares in a boat or on a ship, from its place
    loads: Table<(On, Ware), usize>,
    /// For each of [`Stock::homes`]
    pub rooms: Vec<Room>,
    ships: Table<Folk, Site>,
    /// What grows, for when it moves: figures of the kinds in stock
    grown: Table<usize, usize>,
    nobody: Act,
    /// The radius of the largest person and of the largest animal
    pub largest: [f32; 2],
}

/// Bones that clips are for, and the grips on them.
struct Bones {
    all: Vec<Bone>,
    grips: Vec<usize>,
}

/// What is being collected before it goes to the card.
#[derive(Default)]
struct Making {
    figures: Vec<Figure>,
    clips: Vec<(Clip, usize, bool)>,
    bones: Vec<Bones>,
}

/// How far somebody comes while a clip runs once: as far as the foot that stands goes back.
fn stride(clip: &Clip, bones: &[Bone]) -> f32 {
    let feet: Vec<usize> = (0..bones.len()).filter(|i| {
        let name = bones[*i].name.to_lowercase();
        name.contains("toe") || name.contains("foot")
    }).collect();
    let at = |step: usize| {
        let pose = clip.pose(step);
        feet.iter().map(|f| pose[*f].point([0.0; 3])).collect::<Vec<_>>()
    };
    let mut far = 0.0;
    for step in 0..clip.steps() {
        let (now, next) = (at(step), at(step + 1));
        let low = (0..feet.len()).min_by(|a, b| (now[*a][1] + next[*a][1]).total_cmp(&(now[*b][1] + next[*b][1])));
        far += low.map_or(0.0, |f| now[f][2] - next[f][2]);
    }
    far.max(0.0)
}

/// All that anybody does. There are as many ways to pass the time as one likes: only some differ.
fn doings() -> Vec<Doing> {
    use Doing::*;
    let mut all = vec![
        Stand, Walk, Pickup, PutDown, Chop, Quarry, Plant, Sow, Harvest, Fish, Shoot, Gut, Prospect, Cheer, Shrug, Level, Build, BuildShip, Craft, Float,
        Row, Attack, Parry, Struck, Die,
    ];
    all.extend((0..IDLES).map(|n| Idle(n * (255 / IDLES + 1))));
    all
}

/// Only some of the ways to pass the time differ.
fn some_idles(doing: Doing) -> Doing {
    match doing {
        Doing::Idle(which) => Doing::Idle(which - which % (255 / IDLES + 1)),
        _ => doing,
    }
}

/// Is it done differently with a ware in the hand?
fn carries(doing: Doing) -> bool {
    matches!(doing, Doing::Stand | Doing::Walk | Doing::Pickup | Doing::PutDown)
}

/// Soldiers with a weapon in the hand walk and fight as they do without: it is no load for them.
fn armed(who: Who, ware: Ware) -> bool {
    use Trade::*;
    matches!(who, Who::Person(_, Private | Sergeant | Officer | SquadLeader | Bowman | Warrior | Blowgunner | Catapultist))
        && matches!(ware, Ware::Sword | Ware::Longbow | Ware::BattleAxe | Ware::Lance | Ware::Blowgun | Ware::BackpackCatapult)
}

/// Everybody there may be in a match of these peoples, with these animals.
pub fn everybody(folks: &BTreeSet<Folk>, beasts: &[Beast]) -> Vec<Who> {
    let mut all: Vec<Who> = folks.iter().flat_map(|f| Trade::ALL.iter().map(|t| Who::Person(*f, *t))).collect();
    all.extend(folks.iter().map(|f| Who::Ship(*f)));
    all.extend(beasts.iter().map(|b| Who::Beast(*b)));
    all.extend([Who::Donkey, Who::Boat]);
    all
}

impl Cast {
    /// Everybody who is asked for, with all they may hold and do; and what moves at the houses in stock, whose
    /// models are on the `shelf`.
    pub fn new(gpu: &Gpu, renderer: &Renderer, sets: &Sets, all: &[Who], (stock, shelf, air): (&Stock, &Shelf, Option<&Air>)) -> Result<Cast> {
        let mut making = Making::default();
        let (mut suits, mut dyed): (Vec<Suit>, Table<(usize, String), Range<usize>>) = Default::default();
        let (mut bodies, mut known) = (Vec::new(), Table::default());
        // Those that differ: who that is, which set, and the numbers of the rig's bones and whether it has a grip
        let mut there: Table<(usize, Body), usize> = Table::default();
        let mut rigs: Table<(usize, String), (usize, bool)> = Table::default();
        let mut like: Vec<(Who, usize, (usize, bool), Body)> = Vec::new();
        for who in all {
            let Some((set, shown, body)) = sets.body(*who) else {
                log::info!("nobody has a model of {who:?}");
                continue;
            };
            if let Some(body) = there.get(&(set, body.clone())) {
                known.insert(*who, *body);
                continue;
            }
            let of = sets.get(set);
            let rig = match rigs.get(&(set, body.rig.clone())) {
                Some(rig) => *rig,
                None => {
                    let rig = of.rig(&body.rig).with_context(|| body.rig.clone())?;
                    making.bones.push(Bones { all: rig.bones, grips: rig.grip.into_iter().collect() });
                    let rig = (making.bones.len() - 1, rig.grip.is_some());
                    rigs.insert((set, body.rig.clone()), rig);
                    rig
                }
            };
            let suits = match &body.suits {
                None => 0..1,
                Some(name) => {
                    let key = (set, name.clone());
                    if !dyed.contains_key(&key) {
                        // (the same ones whoever else is there)
                        let mut dice = name.bytes().fold(0u32, |sum, b| sum.wrapping_mul(31).wrapping_add(b.into()));
                        let first = suits.len();
                        for _ in 0..SUITS {
                            suits.push(of.suit(name, &mut |many| {
                                dice = dice.wrapping_add(1);
                                ((chance(dice) * many as f32) as usize).min(many - 1)
                            })?);
                        }
                        dyed.insert(key.clone(), first..suits.len());
                    }
                    dyed[&key].clone()
                }
            };
            // (they are the first figures)
            known.insert(*who, bodies.len());
            there.insert((set, body.clone()), bodies.len());
            bodies.push(Somebody { figure: bodies.len(), suits, top: 0.0 });
            like.push((shown, set, rig, body));
        }
        let figures = many(&like, |(_, set, _, body)| {
            let model = sets.get(*set).model(body).with_context(|| body.model.clone())?;
            anyhow::Ok((Figure::new(gpu, renderer, &model, FINEST), model.bounds().map_or(0.0, |[_, high]| high[1])))
        })?;
        for ((figure, top), body) in figures.into_iter().zip(&mut bodies) {
            body.top = top;
            making.figures.push(figure);
        }

        // What is carried: in a hand, on a back. It has the number after all bones, whichever rig that is
        let mut held: Table<(usize, Ware), usize> = Table::default();
        let packs = |who: &Who| matches!(who, Who::Beast(beast) if beast.packs());
        let hands = like.iter().filter(|l| l.2.1).map(|(who, _, rig, _)| (rig.0, *who == Who::Donkey || packs(who))).collect::<BTreeSet<_>>();
        for (on, wanted) in [(On::Hand, false), (On::Back, true)] {
            let hands: Vec<usize> = hands.iter().filter(|h| h.1 == wanted).map(|h| h.0).collect();
            if hands.is_empty() {
                continue;
            }
            let wares: Vec<_> = sets.wares(on, stock.wide)?.into_iter().collect();
            for hand in hands {
                let numbers = making.wares(gpu, renderer, &wares, making.bones[hand].all.len())?;
                held.extend(numbers.map(|(ware, figure)| ((hand, ware), figure)));
            }
        }
        let mut loads = Table::default();
        for on in [On::Boat, On::Deck] {
            let wares: Vec<_> = sets.wares(on, stock.wide)?.into_iter().collect();
            loads.extend(making.wares(gpu, renderer, &wares, 0)?.map(|(ware, figure)| ((on, ware), figure)));
            for ware in Ware::ALL {
                if let Some(figure) = ware.chain().find_map(|w| loads.get(&(on, w))).copied() {
                    loads.insert((on, *ware), figure);
                }
            }
        }

        // All that they do
        let mut ways = Vec::new();
        for (body, (who, set, (rig, _), Body { rig: name, .. })) in like.iter().enumerate() {
            let of = sets.get(*set);
            for doing in doings() {
                let loaded = carries(doing) && (packs(who) || !matches!(who, Who::Beast(_) | Who::Ship(_) | Who::Machine(_)));
                // (what only Widelands has is carried as what is like it)
                let wares = Ware::ALL.iter().filter(|ware| !ware.of_widelands() && (loaded || armed(*who, **ware))).map(|w| Some(*w));
                for ware in wares.chain([None]) {
                    let holds = ware.or_else(|| of.tool(*who, doing));
                    let load = holds.filter(|ware| !armed(*who, *ware));
                    let Some(way) = doing.chain().find_map(|doing| of.moves(*who, doing, load)) else { continue };
                    let holds = holds.and_then(|h| h.chain().find_map(|w| held.get(&(*rig, w))).copied());
                    ways.push(((body, doing, ware), (*rig, *set, name), way, holds));
                }
            }
        }
        // (many do the same)
        let mut clips: Vec<_> = ways.iter().map(|(_, (rig, set, name), way, _)| (*rig, &way.clip[..], way.round, *set, &name[..])).collect();
        clips.sort_unstable();
        clips.dedup_by_key(|clip| (clip.0, clip.1, clip.2));
        let read = many(&clips, |(_, clip, round, set, name)| sets.get(*set).clip(name, clip, *round).with_context(|| clip.to_string()))?;
        let motions: Table<(usize, &str, bool), Motion> =
            clips.iter().zip(read).map(|((rig, name, round, ..), clip)| ((*rig, *name, *round), making.motion(clip, *rig, *round))).collect();
        let acts: Table<_, _> = ways.iter().map(|(what, (rig, ..), way, holds)| {
            let puffs = way.puffs.iter().filter_map(|(at, name)| Some((*at, air?.number(name)?))).collect();
            (*what, Act { motion: motions[&(*rig, &way.clip[..], way.round)], holds: *holds, puffs })
        }).collect();
        let more = many(&stock.homes, |Dwelling { home, .. }| {
            let figure = |model, finest| Figure::new(gpu, renderer, model, finest);
            anyhow::Ok([home.yard.as_ref().map(|yard| figure(&yard.model, FINEST)), home.frame.as_ref().map(|frame| figure(&frame.model, usize::MAX))])
        })?;
        let rooms = stock.homes.iter().zip(more).map(|(home, more)| making.room(home, more, air)).collect();
        let grown = stock.all_nature().map(|kind| {
            let of = &shelf.kinds[kind];
            (kind, making.figure(Figure::of(&shelf.models[of.model], of.levels.clone(), of.radius)))
        }).collect();
        let mut ships = Table::default();
        for who in all {
            if let Who::Ship(folk) = who
                && let Some(site) = sets.ship_site(*folk)?
            {
                let figure = Figure::new(gpu, renderer, &site.model, usize::MAX);
                ships.insert(*folk, making.site(figure, &site));
            }
        }
        let moves: Vec<Moves> = making.clips.iter().map(|(clip, of, round)| {
            let Bones { all, grips } = &making.bones[*of];
            Moves { clip, bones: all, grips, round: *round }
        }).collect();
        log::info!(
            "{} bodies, {} figures, {} movements, {:.0} s of them, {} suits, {} things to do",
            bodies.len(), making.figures.len(), moves.len(), moves.iter().map(|m| m.clip.seconds).sum::<f32>(), suits.len(), acts.len()
        );
        let moving = Moving::new(gpu, renderer, making.figures, &moves, &suits);
        let mut largest = [0.0f32; 2];
        for (who, body) in &known {
            let kind = match who {
                Who::Person(..) => 0,
                Who::Donkey | Who::Beast(_) => 1,
                _ => continue,
            };
            largest[kind] = largest[kind].max(moving.radius(bodies[*body].figure));
        }
        let rigs = like.iter().map(|(_, _, (rig, _), _)| *rig).collect();
        Ok(Cast { moving, bodies, rigs, held, known, acts, loads, rooms, ships, grown, nobody: Act::default(), largest })
    }

    /// The number of somebody's body, if any set has something for them.
    pub fn body(&self, who: Who) -> Option<usize> {
        self.known.get(&who).copied()
    }

    pub fn somebody(&self, body: usize) -> &Somebody {
        &self.bodies[body]
    }

    pub fn bodies(&self) -> usize {
        self.bodies.len()
    }

    /// How that body does something. What it holds only matters where it is carried, or if it is a weapon.
    pub fn act(&self, body: usize, doing: Doing, holds: Option<Ware>) -> &Act {
        let doing = some_idles(doing);
        self.with(body, doing, holds).or_else(|| self.acts.get(&(body, doing, None))).unwrap_or(&self.nobody)
    }

    /// The same, if it matters there what it holds.
    fn with(&self, body: usize, doing: Doing, holds: Option<Ware>) -> Option<&Act> {
        let like = holds?.chain().find(|ware| !ware.of_widelands())?;
        self.acts.get(&(body, doing, Some(like)))
    }

    /// The figure of what that body has in its hand or on its back while it does something. `tool`: what it works with
    /// if that is not what [`Self::act`] says.
    pub fn holds(&self, body: usize, doing: Doing, holds: Option<Ware>, tool: Option<Ware>) -> Option<usize> {
        let figure = |ware: Ware| ware.chain().find_map(|ware| self.held.get(&(self.rigs[body], ware)).copied());
        match self.with(body, some_idles(doing), holds) {
            Some(act) => holds.and_then(figure).or(act.holds),
            None => self.act(body, doing, None).holds.map(|usual| tool.and_then(figure).unwrap_or(usual)),
        }
    }

    /// A ware in a boat or on a ship.
    pub fn load(&self, on: On, ware: Ware) -> Option<usize> {
        self.loads.get(&(on, ware)).copied()
    }

    /// The figure of something that grows, by its number in the crowd: a tree that falls.
    pub fn grown(&self, kind: usize) -> Option<usize> {
        self.grown.get(&kind).copied()
    }

    /// A ship that is being built.
    pub fn ship_site(&self, folk: Folk) -> Option<&Site> {
        self.ships.get(&folk)
    }
}

impl Making {
    /// `of`: the number of its bones here.
    fn motion(&mut self, clip: Clip, of: usize, round: bool) -> Motion {
        let motion = Motion { clip: self.clips.len() + 1, seconds: clip.seconds, stride: stride(&clip, &self.bones[of].all) };
        self.clips.push((clip, of, round));
        motion
    }

    /// Bones of something that holds nothing.
    fn bare(&mut self, bones: &[Bone]) -> usize {
        self.bones.push(Bones { all: bones.to_vec(), grips: Vec::new() });
        self.bones.len() - 1
    }

    fn figure(&mut self, figure: Figure) -> usize {
        self.figures.push(figure);
        self.figures.len() - 1
    }

    /// A part of a house.
    fn part(&mut self, Dwelling { home, loaded, .. }: &Dwelling, part: &Part) -> Works {
        let of = self.bare(&part.bones);
        let figure = self.figure(Figure::part(&home.model, loaded, part.mesh, &part.bones, (1, HOUSES)));
        let mut motions: Vec<Motion> = part.clips.iter().map(|clip| self.motion(clip.clone(), of, false)).collect();
        let still = motions.remove(0).clip;
        Works { figure, still, motions }
    }

    /// What can be carried, for whatever has so many bones: which figure each of them is.
    fn wares(&mut self, gpu: &Gpu, renderer: &Renderer, wares: &[(Ware, (usize, Model))], bones: usize) -> Result<impl Iterator<Item = (Ware, usize)>> {
        let first = self.figures.len();
        self.figures.extend(many(wares, |(_, (_, model))| {
            let mut model = model.clone();
            model.hang(bones as u8);
            anyhow::Ok(Figure::new(gpu, renderer, &model, FINEST))
        })?);
        Ok(wares.iter().map(|w| w.0).zip(first..))
    }

    /// `figure`: that of its model.
    fn site(&mut self, figure: Figure, Pieces { model, clip }: &Pieces) -> Site {
        let of = self.bare(&model.bones);
        let clip_number = self.motion(clip.clone(), of, false).clip;
        Site { figure: self.figure(figure), clip: clip_number, seconds: clip.seconds, pieces: clip.steps() }
    }

    /// With the figures of its animals and of its frame.
    fn room(&mut self, of: &Dwelling, [animal, frame]: [Option<Figure>; 2], air: Option<&Air>) -> Room {
        let home = &of.home;
        let door = home.door.as_ref().map(|part| self.part(of, part));
        let work = home.work.as_ref().map(|part| self.part(of, part));
        // To the end of the movement, if nothing else is told
        let end = work.as_ref().and_then(|w| w.motions.first()).map_or(f32::MAX, |m| m.seconds);
        let bursts = home.bursts.iter().filter_map(|burst| Some((air?.number(&burst.effect)?, burst.from, [burst.begins, burst.ends.unwrap_or(end).min(end)])));
        let all = |mesh| vec![Level { leaves: mesh, solid: mesh, most: f32::MAX, away: 0 }];
        Room {
            bursts: bursts.collect(),
            yard: home.yard.as_ref().zip(animal).map(|(yard, animal)| {
                let bones = self.bare(&yard.rig.bones);
                let figure = self.figure(animal);
                (figure, self.motion(yard.clip.clone(), bones, true), yard.stands.clone())
            }),
            whole: self.figure(Figure::of(&of.loaded, all(1), radius(&home.model))),
            walls: self.figure(Figure::of(&of.loaded, all(0), radius(&home.model))),
            site: frame.zip(home.frame.as_ref()).map(|(figure, frame)| self.site(figure, frame)),
            door,
            work,
        }
    }
}

/// Where something of a house is in the world, that stands there turned like that beside it.
pub fn beside(house: &Place, (at, turn): ([f32; 3], f32)) -> Place {
    Place::new(house.on(at), house.turn + turn, house.size)
}
