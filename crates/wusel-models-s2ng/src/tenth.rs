// SPDX-License-Identifier: GPL-3.0-or-later

//! The models of the 10th Anniversary of The Settlers II from the player's own copy: Romans, Africans and
//! Chinese with all that the second game has. The only place that knows what is called how in its files.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use wusel_formats_s2ng::animals::{Animal, Donkey};
use wusel_formats_s2ng::houses::{House as Known, Look, Moves};
use wusel_formats_s2ng::people::{self, FASTER, HAND, Job, People, Skeleton, Tribe};
use wusel_formats_s2ng::ships::{Ship, Ships};
use wusel_formats_s2ng::stacks::Stacks;
use wusel_formats_s2ng::{Data, frames};
use wusel_model::{Affine, Alpha, Bone, Clip, Effect, Model, Picture, Suit};
use wusel_model::effect::Spread;

use wusel_view_3d::free::Files;
use wusel_view_3d::set::{Body, Burst, Found, Home, Move, On, Part, Pieces, Rig, Set, Thing, Yard};
use wusel_view_3d::terms::{Beast, Doing, Folk, House, Puff, Trade, Ware, Who};

use crate::{Painted, magic};

pub(crate) const FOLKS: [(Folk, Tribe); 3] = [(Folk::Roman, Tribe::Roman), (Folk::African, Tribe::African), (Folk::Chinese, Tribe::Chinese)];

const TRADES: [(Trade, &str); 30] = [
    (Trade::Carrier, "Carrier"),
    (Trade::Helper, "Helper"),
    (Trade::Builder, "Constructor"),
    (Trade::Digger, "Bulldozer"),
    (Trade::Woodcutter, "Woodcutter"),
    (Trade::Forester, "Forester"),
    (Trade::Stonemason, "Stonecutter"),
    (Trade::Fisher, "Fisher"),
    (Trade::Hunter, "Hunter"),
    (Trade::Carpenter, "Cabinetmaker"),
    (Trade::Farmer, "Farmer"),
    (Trade::Miller, "Miller"),
    (Trade::Baker, "Baker"),
    (Trade::Brewer, "Brewer"),
    (Trade::Butcher, "Slaughter"),
    (Trade::PigBreeder, "Pig Farmer"),
    (Trade::DonkeyBreeder, "DonkeyBreeder"),
    (Trade::Miner, "Miner"),
    (Trade::IronFounder, "Smelter"),
    (Trade::Minter, "Coiner"),
    (Trade::Metalworker, "Locksmith"),
    (Trade::Armorer, "Smith"),
    (Trade::Shipwright, "ShipBuilder"),
    (Trade::Geologist, "Scholar"),
    (Trade::Scout, "Explorer"),
    (Trade::Private, "Soldier"),
    (Trade::PrivateFirstClass, "Soldier1"),
    (Trade::Sergeant, "Soldier2"),
    (Trade::Officer, "Soldier3"),
    (Trade::General, "Soldier4"),
];

const WARES: [(Ware, &str); 31] = [
    (Ware::Wood, "Wood"),
    (Ware::Boards, "Plank"),
    (Ware::Stones, "Stone"),
    (Ware::Fish, "Fish"),
    (Ware::Meat, "Flesh"),
    (Ware::Bread, "Bread"),
    (Ware::Grain, "Corn"),
    (Ware::Flour, "Flour"),
    (Ware::Water, "Water"),
    (Ware::Beer, "Beer"),
    (Ware::Pig, "Pig"),
    (Ware::Coal, "Coal"),
    (Ware::IronOre, "IronOre"),
    (Ware::Iron, "Iron"),
    (Ware::Gold, "Gold"),
    (Ware::Coins, "Coin"),
    (Ware::Boat, "Boat"),
    (Ware::Sword, "Sword"),
    (Ware::Shield, "Shield"),
    (Ware::Axe, "Axe"),
    (Ware::Saw, "Saw"),
    (Ware::PickAxe, "Pickaxe"),
    (Ware::Hammer, "Hammer"),
    (Ware::Shovel, "Shovel"),
    (Ware::Crucible, "Pot"),
    (Ware::Tongs, "Gripper"),
    (Ware::RodAndLine, "Fishing Rod"),
    (Ware::Scythe, "Scythe"),
    (Ware::Cleaver, "Hatchet"),
    (Ware::RollingPin, "Rolling Pin"),
    (Ware::Bow, "Spear"),
];

/// What lies about on some maps, by the words of `wusel_view_3d::maps`.
const LYING: [(&str, &str); 11] = [
    ("gate", "lo_gate01"),
    ("wreck", "lo_wreck02"),
    ("skeleton", "lo_bones_02"),
    ("bones", "lo_bones_03"),
    ("skull", "lo_skull01"),
    ("spire", "lo_lavarock00"),
    ("peak", "lo_lavarock01"),
    ("crag", "lo_lavarock02"),
    ("agave", "lo_agave01"),
    ("seaweed", "lo_waterplant01"),
    ("shell", "lo_shell01"),
];

pub(crate) const HOUSES: [(House, &str); 32] = [
    (House::Headquarters, "Castle"),
    (House::Barracks, "Barracks"),
    (House::Guardhouse, "GuardHouse"),
    (House::Watchtower, "WatchTower"),
    (House::Fortress, "Fortress"),
    (House::LookoutTower, "Tower"),
    (House::Catapult, "Catapult"),
    (House::GraniteMine, "Stone Mine"),
    (House::CoalMine, "Coal Mine"),
    (House::IronMine, "Iron Mine"),
    (House::GoldMine, "Gold Mine"),
    (House::Woodcutter, "Lumberjack"),
    (House::Forester, "Forester"),
    (House::Quarry, "Stonepit"),
    (House::Fishery, "Fisher"),
    (House::Hunter, "Hunter"),
    (House::Well, "Spring"),
    (House::Sawmill, "Sawmill"),
    (House::Farm, "Farm"),
    (House::Mill, "Mill"),
    (House::Bakery, "Bakery"),
    (House::Brewery, "Brewery"),
    (House::PigFarm, "Piggerey"),
    (House::Slaughterhouse, "Slaughterhouse"),
    (House::DonkeyBreeding, "Donkeybreeding"),
    (House::IronSmelter, "Smeltery"),
    (House::Mint, "Mint"),
    (House::Metalworks, "Locksmith"),
    (House::Armory, "Smithy"),
    (House::Storehouse, "Depot"),
    (House::Shipyard, "Shipyard"),
    (House::Harbor, "Harbor"),
];

const BEASTS: [(Beast, &str); 3] = [(Beast::Deer, "Deer"), (Beast::Rabbit, "Rabbit"), (Beast::Elk, "Elk")];

/// Its houses look to the south-east when they stand like this.
pub(crate) const TURNED: f32 = -std::f32::consts::FRAC_PI_6;
/// Poses for each second of the files: of people, and of what moves at houses, which is slower.
const RATE: f32 = 20.0;
/// Alpha of the game's pictures below which there is a hole.
pub(crate) const HOLE: u8 = 128;
const SLOW: f32 = 12.0;

/// Half a turn: people and animals look to the north in the files, and what they have with them does, too.
const ABOUT: Affine = Affine([[-1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, -1.0, 0.0]]);
/// From the west, where the bow of a ship is in the files, to the south.
const LEFT: Affine = Affine([[0.0, 0.0, 1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [-1.0, 0.0, 0.0, 0.0]]);
/// From the north, where the cloth of a flag goes in the files, to the east: there is one wind.
const RIGHT: Affine = Affine([[0.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]]);

/// An effect it doesn't have
const FLAMES: &str = "flames";

const PEOPLE: &str = "people";
const DONKEY: &str = "donkey";
const BOAT: &str = "boat";
const SHIP: &str = "ship ";

pub(crate) fn find<T: Copy + PartialEq, U: Copy>(list: &[(T, U)], one: T) -> Option<U> {
    list.iter().find(|(name, _)| *name == one).map(|(_, there)| *there)
}

fn item(ware: Ware) -> Option<&'static str> {
    find(&WARES, ware)
}

/// Which movement that is, and whose it is if not everybody has it. What is worked at the own house is that of
/// the worker's own job.
fn act(doing: Doing) -> Option<(people::Doing, Option<&'static str>)> {
    use people::Doing::*;
    Some(match doing {
        Doing::Stand => (Stand, None),
        Doing::Walk => (Walk, None),
        Doing::Pickup | Doing::Gut => (Pickup, None),
        Doing::PutDown => (PutDown, None),
        Doing::Chop => (Work(0), Some("Woodcutter")),
        Doing::Quarry => (Work(0), Some("Stonecutter")),
        Doing::Plant => (Work(0), Some("Forester")),
        Doing::Sow => (Work(1), Some("Farmer")),
        Doing::Harvest => (Work(0), Some("Farmer")),
        Doing::Fish => (Work(0), Some("Fisher")),
        Doing::Shoot => (Work(0), Some("Hunter")),
        Doing::Prospect => (Work(0), Some("Scholar")),
        Doing::Shrug => (Work(1), Some("Scholar")),
        Doing::Level => (Work(0), Some("Bulldozer")),
        Doing::Build => (Work(0), Some("Constructor")),
        Doing::BuildShip => (Work(0), Some("ShipBuilder")),
        Doing::Craft => (Work(0), None),
        // (these go by what is in the hand)
        Doing::Float | Doing::Attack => (Work(0), Some("Carrier")),
        Doing::Row | Doing::Parry => (Work(1), Some("Carrier")),
        Doing::Die => (Work(2), Some("Carrier")),
        Doing::Struck => (Hit, Some("Carrier")),
        Doing::Idle(_) | Doing::Cheer => return None,
    })
}

/// What somebody has in the hand for it, whoever it is.
fn tool(doing: Doing) -> Option<Ware> {
    Some(match doing {
        Doing::Chop => Ware::Axe,
        Doing::Quarry => Ware::PickAxe,
        Doing::Plant | Doing::Level => Ware::Shovel,
        Doing::Harvest => Ware::Scythe,
        Doing::Fish => Ware::RodAndLine,
        Doing::Shoot => Ware::Bow,
        Doing::Prospect | Doing::Shrug | Doing::Build | Doing::BuildShip => Ware::Hammer,
        Doing::Attack | Doing::Parry | Doing::Struck | Doing::Die => Ware::Sword,
        _ => return None,
    })
}

pub struct Tenth {
    data: Arc<Data>,
    people: People,
    houses: Vec<Known>,
    animals: Vec<Animal>,
    donkey: Donkey,
    ships: Ships,
    stacks: Stacks,
    folks: Vec<Folk>,
    /// Those that were wanted, by the name of the rig
    skeletons: Mutex<HashMap<String, Arc<Skeleton>>>,
}

/// Without what one sees through: marks on the ground and glass, and nothing of that moves.
fn solid(mut model: Model) -> Option<Model> {
    let blend = |m: usize| model.materials[m].alpha == Alpha::Blend;
    model.meshes.retain(|m| !m.parts.iter().any(|p| blend(p.material)));
    model.join();
    (!model.meshes.is_empty()).then_some(model)
}

/// As fast as in the game.
fn faster(mut clip: Clip) -> Clip {
    clip.seconds /= FASTER;
    clip
}

/// Until it lies on the ground. Then the earth has it at once in the 10th's files; but it is for the game to
/// say when it is gone, and somebody may still want to have it.
fn lying(mut clip: Clip) -> Clip {
    /// Units a second: what falls is faster than what sinks.
    const SINKS: f32 = 0.9;
    let steps = clip.steps();
    let heights: Vec<f32> = (0..=steps).map(|step| clip.pose(step).first().map_or(0.0, |all| all.point([0.0; 3])[1])).collect();
    let most = SINKS * clip.seconds / steps.max(1) as f32;
    let down = (1..=steps).rev().find(|s| (heights[s - 1] - heights[*s]).abs() > most).unwrap_or(0);
    let last = (down..steps).find(|s| heights[s + 1] < heights[down] - 0.03).unwrap_or(steps);
    clip.poses.truncate((last + 1) * clip.bones);
    clip.seconds *= last as f32 / steps.max(1) as f32;
    clip
}

fn part(moves: Moves) -> Part {
    Part { mesh: moves.mesh, bones: moves.bones, clips: moves.clips.into_iter().map(faster).collect() }
}

/// The middle of a door's lower edge; or of the house, if the door is somewhere above.
fn entry(look: &Look) -> [f32; 3] {
    let Some(door) = &look.door else { return [0.0; 3] };
    let places = || look.model.meshes[door.mesh].vertices.iter().map(|v| v.place);
    let low = places().map(|p| p[1]).fold(f32::MAX, f32::min);
    if low >= 2.0 {
        return [0.0; 3];
    }
    let middle = |i: usize| {
        let along = || places().filter(|p| p[1] < low + 0.5).map(|p| p[i]);
        (along().fold(f32::MAX, f32::min) + along().fold(f32::MIN, f32::max)) / 2.0
    };
    [middle(0), low, middle(2)]
}

impl Tenth {
    /// From the folder of the game.
    pub fn open(folder: impl AsRef<Path>) -> Result<Tenth> {
        Tenth::new(Arc::new(Data::open(folder)?))
    }

    pub fn new(data: Arc<Data>) -> Result<Tenth> {
        let people = People::read(&data)?;
        let houses = Known::all(&data)?.into_iter().filter(|h| data.has(&h.mesh)).collect::<Vec<_>>();
        // (a people that has no carriers isn't there)
        let there = |tribe| people.job(tribe, "Carrier").is_some_and(|job| data.has(&job.meshes[0]));
        let folks = FOLKS.iter().filter(|(_, tribe)| there(*tribe)).map(|(folk, _)| *folk).collect();
        Ok(Tenth {
            houses,
            animals: Animal::all(&data)?,
            donkey: Donkey::read(&data)?,
            ships: Ships::read(&data)?,
            stacks: Stacks::read(&data)?,
            folks,
            skeletons: Default::default(),
            people,
            data,
        })
    }

    pub fn data(&self) -> &Arc<Data> {
        &self.data
    }

    /// Our own houses for its peoples, from `files`. It is asked for them after this one.
    pub fn painted(&self, files: Files) -> Painted {
        Painted::new(self.data.clone(), files, self.houses.clone())
    }

    fn job(&self, folk: Folk, trade: Trade) -> Option<&Job> {
        self.people.job(find(&FOLKS, folk)?, find(&TRADES, trade)?)
    }

    /// By the name of the people and that of the job, as [`Body::model`] has them.
    fn named(&self, model: &str) -> Option<&Job> {
        let (tribe, name) = model.split_once(' ')?;
        self.people.jobs.iter().find(|j| j.tribe.name() == tribe && j.name == name)
    }

    fn animal(&self, name: &str) -> Option<&Animal> {
        self.animals.iter().find(|a| a.name.eq_ignore_ascii_case(name))
    }

    fn ship(&self, tribe: &str) -> Option<&Ship> {
        self.ships.all.iter().find(|s| s.tribe.name() == tribe)
    }

    fn skeleton(&self, rig: &str) -> Result<Arc<Skeleton>> {
        if let Some(there) = self.skeletons.lock().unwrap().get(rig) {
            return Ok(there.clone());
        }
        let data = &self.data;
        let skeleton = match rig {
            PEOPLE => Skeleton::of_people(data, &self.people)?,
            DONKEY => Skeleton::read(data, &self.donkey.model, self.donkey.scale)?,
            _ => match (rig.strip_prefix(SHIP).and_then(|tribe| self.ship(tribe)), self.animal(rig)) {
                (Some(ship), _) => Skeleton::of_ship(data, &ship.model, ship.scale)?,
                (_, Some(animal)) => Skeleton::read(data, &animal.model, animal.scale)?,
                _ => anyhow::bail!("nobody has the bones of {rig}"),
            },
        };
        let skeleton = Arc::new(skeleton);
        self.skeletons.lock().unwrap().insert(rig.to_owned(), skeleton.clone());
        Ok(skeleton)
    }

    fn object(&self, name: &str) -> Result<Model> {
        self.data.look(name).with_context(|| name.to_owned())
    }
}

impl Set for Tenth {
    fn name(&self) -> &str {
        "The Settlers II - 10th Anniversary"
    }

    fn folks(&self) -> &[Folk] {
        &self.folks
    }

    fn body(&self, who: Who) -> Option<Body> {
        let body = |rig: String, model: String| Body { rig, model, suits: None };
        Some(match who {
            Who::Person(folk, trade) => {
                let job = self.job(folk, trade)?;
                Body { rig: PEOPLE.into(), model: format!("{} {}", job.tribe.name(), job.name), suits: Some(job.colours.clone()) }
            }
            Who::Beast(beast) => {
                let name = &self.animal(find(&BEASTS, beast)?)?.name;
                body(name.clone(), name.clone())
            }
            Who::Donkey => body(DONKEY.into(), DONKEY.into()),
            Who::Boat => body(BOAT.into(), BOAT.into()),
            Who::Machine(_) => return None,
            Who::Ship(folk) => {
                let name = format!("{SHIP}{}", self.ship(find(&FOLKS, folk)?.name())?.tribe.name());
                body(name.clone(), name)
            }
        })
    }

    fn moves(&self, who: Who, doing: Doing, holds: Option<Ware>) -> Option<Move> {
        let plain = |file: &str| Move { clip: file.to_owned(), round: doing.round(), puffs: Vec::new() };
        let held = holds.and_then(|ware| ware.chain().find_map(item));
        match who {
            Who::Person(folk, trade) => {
                if let Doing::Idle(which) = doing {
                    return self.people.idle((f32::from(which) + 0.5) / 256.0).map(plain);
                }
                let (act, job) = act(doing)?;
                let own = self.job(folk, trade)?;
                let job = job.map_or(Some(own), |name| self.people.job(own.tribe, name))?;
                let held = match doing {
                    Doing::Float | Doing::Row => Some("Boat"),
                    Doing::Attack | Doing::Parry | Doing::Struck | Doing::Die => Some("Sword"),
                    _ => held,
                };
                let puffs = self.people.dust(act, job, held).iter().map(|(at, name)| (at / FASTER, name.to_lowercase()));
                Some(Move { puffs: puffs.collect(), ..plain(self.people.moves(act, job, held)?) })
            }
            Who::Beast(beast) => {
                let animal = self.animal(find(&BEASTS, beast)?)?;
                Some(plain(match doing {
                    Doing::Stand => &animal.stands,
                    Doing::Walk => &animal.walks,
                    Doing::Die => &animal.dies,
                    _ => return None,
                }))
            }
            Who::Donkey => self.donkey.moves(act(doing)?.0, held).map(plain),
            Who::Boat | Who::Machine(_) => None,
            Who::Ship(folk) => {
                let ship = self.ship(find(&FOLKS, folk)?.name())?;
                match doing {
                    Doing::Stand => Some(plain(&ship.stands)),
                    Doing::Walk => Some(plain(&ship.sails)),
                    _ => None,
                }
            }
        }
    }

    fn tool(&self, who: Who, doing: Doing) -> Option<Ware> {
        let Who::Person(_, trade) = who else { return None };
        match doing {
            Doing::Stand | Doing::Walk | Doing::Idle(_) | Doing::Craft => {
                let tool = people::tool(find(&TRADES, trade)?)?;
                WARES.iter().find(|(_, name)| *name == tool).map(|(ware, _)| *ware)
            }
            _ => tool(doing),
        }
    }

    fn rig(&self, name: &str) -> Result<Rig> {
        if name == BOAT {
            return Ok(Rig { bones: vec![Bone::default()], grip: None });
        }
        let skeleton = self.skeleton(name)?;
        let grip = match name {
            PEOPLE => skeleton.bone(HAND),
            DONKEY => skeleton.bone(&self.donkey.back),
            _ => None,
        };
        Ok(Rig { bones: skeleton.bones.clone(), grip })
    }

    fn model(&self, body: &Body) -> Result<Model> {
        let data = &self.data;
        let model = match (&body.rig[..], self.named(&body.model)) {
            (PEOPLE, Some(job)) => return Ok(self.skeleton(PEOPLE)?.person(data, job)?.swap_remove(0)),
            (BOAT, _) => {
                let mut boat = self.object(self.people.item("Boat").context("no boat")?)?;
                boat.moved(&Affine::place([0.25, 0.0, 0.2]).of(&ABOUT));
                boat.hang(0);
                boat
            }
            (DONKEY, _) => self.skeleton(DONKEY)?.model(data, &self.donkey.meshes[0], None)?,
            (rig, _) => {
                let mesh = rig.strip_prefix(SHIP).and_then(|tribe| Some(&self.ship(tribe)?.mesh)).or_else(|| Some(&self.animal(rig)?.mesh));
                self.skeleton(rig)?.model(data, mesh.context("no such animal")?, None)?
            }
        };
        solid(model).with_context(|| format!("nothing is there of {}", body.model))
    }

    fn suit(&self, name: &str, choose: &mut dyn FnMut(usize) -> usize) -> Result<Suit> {
        Ok(self.people.suit(name, choose))
    }

    fn clip(&self, rig: &str, name: &str, round: bool) -> Result<Clip> {
        let clip = faster(self.skeleton(rig)?.clip(&self.data, name, RATE, round).with_context(|| name.to_owned())?);
        Ok(if self.animals.iter().any(|a| a.dies == name) { lying(clip) } else { clip })
    }

    fn house(&self, folk: Folk, house: House) -> Result<Option<Home>> {
        let data = &self.data;
        let (Some(tribe), Some(name)) = (find(&FOLKS, folk), find(&HOUSES, house)) else { return Ok(None) };
        let Some(known) = self.houses.iter().find(|h| h.tribe == tribe && h.name == name) else { return Ok(None) };
        let look = known.look(data, SLOW)?;
        let burst = |(burst, from): &(wusel_formats_s2ng::houses::Burst, [f32; 3])| Burst {
            effect: burst.effect.to_lowercase(),
            from: *from,
            begins: burst.from / FASTER,
            ends: burst.long.map(|long| (burst.from + long) / FASTER),
        };
        let yard = |of: &wusel_formats_s2ng::houses::Yard| -> Result<Yard> {
            let skeleton = Skeleton::read(data, &of.model, 1.0)?;
            // (the animals were turned about)
            let stand = |on: &Affine| {
                let on = on.of(&ABOUT);
                (on.point([0.0; 3]), on.0[2][0].atan2(on.0[0][0]))
            };
            Ok(Yard {
                model: solid(skeleton.model(data, &of.mesh, of.picture.as_deref())?).context("an animal of nothing")?,
                clip: faster(skeleton.clip(data, &of.clip, RATE, true)?),
                stands: look.yard.iter().map(stand).collect(),
                rig: Rig { bones: skeleton.bones, grip: None },
            })
        };
        let frame = |file: &String| frames::of_house(data, file).map(|(model, clip)| Pieces { model, clip });
        Ok(Some(Home {
            entry: entry(&look),
            bursts: look.bursts.iter().map(burst).collect(),
            yard: known.yard.as_ref().map(yard).transpose()?,
            frame: known.frame.as_ref().map(frame).transpose()?,
            ends: look.ends,
            flags: Vec::new(),
            turn: TURNED,
            model: look.model,
            door: look.door.map(part),
            work: look.work.map(part),
        }))
    }

    fn ware(&self, ware: Ware, on: On) -> Result<Option<Model>> {
        if let Ware::Cargo | Ware::Expedition = ware {
            let file = if ware == Ware::Cargo { &self.ships.freight } else { &self.ships.expedition };
            let Some(file) = file.as_ref().filter(|_| on == On::Deck) else { return Ok(None) };
            let mut model = self.object(file)?;
            model.moved(&LEFT);
            return Ok(solid(model));
        }
        let Some(name) = item(ware) else { return Ok(None) };
        let Some(own) = self.people.item(name) else { return Ok(None) };
        let mut model = self.object(match on {
            On::Back => self.donkey.pack(name).unwrap_or(own),
            On::Deck => return Ok(None),
            _ => own,
        })?;
        if on == On::Boat {
            let (s, c) = 10f32.to_radians().sin_cos();
            model.moved(&Affine([[c, 0.0, s, 0.5], [0.0, 1.0, 0.0, 0.0], [-s, 0.0, c, 0.4]]).of(&ABOUT));
        }
        Ok(solid(model))
    }

    fn heap(&self, ware: Ware, number: usize, heap: usize, ends: [[f32; 3]; 2]) -> ([f32; 3], f32) {
        self.stacks.place(item(ware).unwrap_or_default(), number, heap, ends)
    }

    fn thing(&self, thing: Thing) -> Result<Option<Model>> {
        let there = |name: &str| if self.data.has(name) { self.object(name).map(Some) } else { Ok(None) };
        Ok(match thing {
            Thing::Flag => {
                let mut flag = self.object("map/objects/flag.gr2")?;
                flag.moved(&RIGHT);
                Some(flag)
            }
            Thing::Border => Some(self.object("map/objects/limes.gr2")?),
            Thing::Buoy => Some(self.object("map/objects/buoy.gr2")?),
            Thing::Soldiers(many) => {
                let mut flag = self.object("buildings/militaryflag1.gr2")?;
                // Its meshes have numbers: the pole and what hangs there for each one
                flag.meshes.retain(|m| m.name.parse::<u8>().is_ok_and(|n| n <= many));
                flag.moved(&RIGHT);
                Some(flag)
            }
            Thing::Near(near) => {
                let mut flag = self.object("buildings/militaryflag2.gr2")?;
                // One picture has all three below each other
                flag.meshes.iter_mut().flat_map(|m| &mut m.vertices).for_each(|v| v.uv[1] += f32::from(near.min(2)) / 3.0);
                flag.moved(&RIGHT);
                Some(flag)
            }
            Thing::Ruin(folk, size) => {
                let name = ["RuinSmall01", "RuinMedium01", "RuinLarge01"][usize::from(size.min(2))];
                let of = |h: &&Known| Some(h.tribe) == find(&FOLKS, folk) && h.name == name;
                let Some(ruin) = self.houses.iter().find(of) else { return Ok(None) };
                let mut model = Look::still(&self.data, &ruin.mesh)?.model;
                model.meshes.truncate(1);
                Some(model)
            }
            Thing::Sign(found, much) => {
                let name = match found {
                    Found::Nothing => "",
                    Found::Water => "water",
                    Found::Stones => "stone",
                    Found::Coal => "coal",
                    Found::Iron => "iron",
                    Found::Gold => "gold",
                    Found::Sulfur | Found::Gems => return Ok(None),
                };
                let much = if matches!(found, Found::Nothing | Found::Water) { 0 } else { much.min(2) };
                let mut sign = there(&format!("map/objects/rs_rsign{name}0{}.gr2", much + 1))?;
                // (there they look to the east; so one can read them as in the old games)
                let (s, c) = 50f32.to_radians().sin_cos();
                sign.iter_mut().for_each(|sign| sign.moved(&Affine([[c, 0.0, -s, 0.0], [0.0, 1.0, 0.0, 0.0], [s, 0.0, c, 0.0]])));
                sign
            }
            Thing::Bones(4..) => there("map/objects/lo_skull01.gr2")?,
            Thing::Bones(which) => there(&format!("map/objects/lo_bones_0{which}.gr2"))?,
            // (a gate through which one can go is full of light)
            Thing::Named("opengate") => {
                let (Some(mut gate), Some(mut light)) = (there("map/objects/lo_gate01.gr2")?, there("map/objects/lo_gate_water.gr2")?) else { return Ok(None) };
                for material in &mut light.materials {
                    (material.colour, material.glow, material.alpha) = ([0.35, 0.7, 1.0, 0.75], [0.12, 0.38, 0.62], Alpha::Blend);
                }
                gate.with(light);
                gate.join();
                Some(gate)
            }
            Thing::Named("boat") => {
                let Some(name) = self.people.item("Boat") else { return Ok(None) };
                let mut boat = self.object(name)?;
                boat.moved(&ABOUT);
                Some(boat)
            }
            Thing::Named(name) => match find(&LYING, name) {
                Some(file) => there(&format!("map/objects/{file}.gr2"))?,
                None => None,
            },
        })
    }

    fn ship_site(&self, folk: Folk) -> Result<Option<Pieces>> {
        let Some(ship) = find(&FOLKS, folk).and_then(|tribe| self.ship(tribe.name())) else { return Ok(None) };
        let (model, clip) = frames::of_ship(&self.data, &ship.frame, ship.scale)?;
        Ok(Some(Pieces { model, clip }))
    }

    fn effects(&self) -> Result<Option<(Arc<Picture>, Vec<Effect>)>> {
        let mut all = self.data.effects().iter().map(|name| self.data.effect(name)).collect::<Result<Vec<_>, _>>()?;
        // Its own water is calmer and darker: on ours one wouldn't see them
        let wakes = [Puff::ShipWake, Puff::BoatWake].map(|w| self.puff(w));
        all.iter_mut().filter(|e| wakes.contains(&Some(&e.name))).for_each(|e| e.colour.middle[3] *= 2.5);
        // Its dust of a spade is fifty grey stones, some as large as two men, and hides who digs. Ours is a little
        // of its smoke that has the colour of earth
        let smoke = all.iter().find(|e| e.name == "smoke").map(|e| e.picture);
        if let (Some(dust), Some(smoke)) = (all.iter_mut().find(|e| e.name == "stonedust"), smoke) {
            (dust.picture, dust.many) = (smoke, 16);
            (dust.size, dust.life) = (Spread { middle: 1.3, off: 0.5 }, Spread { middle: 1.4, off: 0.5 });
            dust.speed = Spread { middle: [0.0, 0.5, 0.0], off: [0.9, 0.3, 0.9] };
            dust.colour = Spread { middle: [0.86, 0.7, 0.5, 0.4], off: [0.06, 0.05, 0.04, 0.1] };
        }
        // Its houses never burn
        all.push(Effect::flames(FLAMES));
        // ... and it knows no magic
        all.extend(smoke.map(magic::effects).unwrap_or_default());
        Ok(Some((self.data.puffs(&all)?, all)))
    }

    fn rest(&self) {
        self.data.forget();
    }

    fn puff(&self, puff: Puff) -> Option<&str> {
        Some(match puff {
            Puff::Collapse => "demolitiondust",
            Puff::Flames => FLAMES,
            Puff::Reek => "blacksmoke",
            Puff::ShipWake => "shipfx",
            Puff::BoatWake => "boatfx",
            Puff::Smoulder => "whitesmoke",
            Puff::Shot => "boulderfly",
            Puff::Hit => "boulderhit",
            Puff::Asleep => "sleep",
            Puff::Stopped => "sleep_productionoff",
            Puff::NoSoldiers => "sleep_nosoldier",
            Puff::NoCoins => "sleep_nocoin",
            Puff::NoSoldiersNoCoins => "sleep_nosoldierandcoin",
            other => other.name(),
        })
    }
}
