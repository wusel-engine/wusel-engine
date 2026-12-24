// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! The work of everyone who works in a building.
//!
//! These cycles are written down here and not in the building files, because
//! JSettlers has them as behaviour trees in its code, too.
//!
//! Those who handle fire, metal and animals are in [`super::crafts`], the healer
//! is in [`super::healer`], the dockworkers are in [`super::dockworker`].

use super::common::*;
use super::crafts;
use super::healer::healer;
use super::tree::*;
use super::worker::*;
use super::{me, me_mut};
use crate::arena::MovableId;
use crate::geo::Dir::{self, *};
use crate::ground::Crop;
use crate::kinds::Action::{Action1, Action2, Action3};
use crate::kinds::{Good, MovableKind, People, Resource};
use crate::notify::{Notice, Sound};
use crate::numbers::{CUTTING_STROKES, FELLING_STROKES, House, SAWING_STROKES};
use crate::search::Goal;
use crate::state::World;

pub(super) fn tree(kind: MovableKind) -> Node {
    use MovableKind as K;
    let work = match kind {
        K::Forester => forester(),
        K::Lumberjack => lumberjack(),
        K::Waterworker => waterworker(),
        K::Fisherman => fisherman(),
        K::Stonecutter => stonecutter(),
        K::Winegrower => winegrower(),
        K::Farmer => farmer(),
        K::RiceFarmer => rice_farmer(),
        K::Beekeeper => beekeeper(),
        K::AgaveFarmer => field_worker(Crop::Agave, Good::Agave),
        K::SunflowerFarmer => field_worker(Crop::Sunflower, Good::Sunflower),
        K::Sawmiller => sawmiller(),
        K::Miller => miller(),
        K::Slaughterer => slaughterer(),
        K::CharcoalBurner => charcoal_burner(),
        K::Brewer => brewer(),
        K::Distiller => distiller(),
        K::MeadBrewer => mead_brewer(),
        K::AgaveDistiller => cook([(Good::Water, NorthWest), (Good::Agave, NorthWest)], Good::AgaveSpirit, None),
        K::OilPresser => oil_presser(),
        K::Smith => crafts::smith(),
        K::Melter => crafts::melter(),
        K::Miner => crafts::miner(),
        K::Baker => crafts::baker(),
        K::PigFarmer => crafts::pig_farmer(),
        K::DonkeyFarmer => crafts::donkey_farmer(),
        K::Alchemist => crafts::alchemist(),
        K::Healer => healer(),
        K::Dockworker => super::dockworker::work(),
        K::PowderMaker => powder_maker(),
        K::MachineBuilder => super::machine_builder::work(),
        _ => sleep(1000),
    };
    super::worker::tree(work)
}

/// Goes out to do something. Whatever happens, the worker comes home.
pub(super) fn trip(steps: Vec<Node>) -> Node {
    seq(vec![show(), anyway(seq(steps)), enter_home()])
}

fn swing(strokes: u32, time: fn(&House) -> u32) -> Node {
    times(strokes, play_for(Action1, time_of(time)))
}

fn forester() -> Node {
    let goal = Goal::Plant(Crop::Tree);
    seq(vec![
        rest(),
        hold(Some(Good::Tree)),
        wait_until(vec![may_work(), search(Choice::Any, goal)]),
        trip(vec![follow_path(), look(NorthWest), play_for(Action1, time_of(|h| h.time)), hold(None), fulfil(goal)]),
    ])
}

fn lumberjack() -> Node {
    // half of the strokes for the tree, the rest for its branches
    let swing = |strokes| swing(strokes, |h| h.time / FELLING_STROKES);
    let goal = Goal::Harvest(Crop::Tree);
    seq(vec![
        rest(),
        wait_until(vec![may_work(), has_room(Good::Trunk), search(Choice::Nearest, goal)]),
        trip(vec![
            mark_target(seq(vec![
                follow_path(),
                select(vec![
                    seq(vec![step_to(East), look(NorthWest), swing(6), step_to(West)]),
                    seq(vec![look(NorthWest), swing(6)]),
                ]),
            ])),
            fulfil(goal),
            // cuts off the branches
            anyway(seq(vec![
                step_to(SouthEast),
                step_to(NorthEast),
                look(NorthWest),
                swing(3),
                step_to(NorthEast),
                look(NorthWest),
                swing(3),
                step_to(SouthWest),
                look(NorthWest),
                take(Good::Trunk, false),
            ])),
            hold(Some(Good::Trunk)),
            bring_out(Good::Trunk, None),
        ]),
    ])
}

fn waterworker() -> Node {
    seq(vec![
        rest(),
        wait_until(vec![may_work(), has_room(Good::Water), search(Choice::Any, Goal::River)]),
        hold(Some(Good::EmptyBucket)),
        trip(vec![
            follow_path(),
            look_at(Goal::River),
            play_for(Action1, time_of(|h| h.time)),
            hold(Some(Good::Water)),
            bring_out(Good::Water, None),
        ]),
    ])
}

fn look_at(goal: Goal) -> Node {
    look_to(move |w, id| w.direction_of(goal, me(w, id).pos))
}

fn fisherman() -> Node {
    seq(vec![
        rest(),
        wait_until(vec![may_work(), has_room(Good::Fish), search(Choice::Any, Goal::Shore)]),
        hold(None),
        trip(vec![
            follow_path(),
            look_at(Goal::Shore),
            play_for(Action1, time_of(|h| h.time)),
            select(vec![
                test(|w, id| {
                    let m = me(w, id);
                    let at = m.pos.step(m.dir);
                    let caught = if w.s.options.agreed.endless_fish {
                        matches!(w.g.resource(at), (Resource::Fish, 1..))
                    } else {
                        w.g.take_resource(at, Resource::Fish)
                    };
                    if let Some(b) = state(w, id).building.and_then(|b| w.s.buildings.get_mut(b)) {
                        b.note_catch(caught);
                    }
                    caught
                }),
                seq(vec![play(Action2, 2000), fail()]),
            ]),
            play(Action3, 1000),
            hold(Some(Good::Fish)),
            bring_out(Good::Fish, Some(SouthWest)),
        ]),
    ])
}

fn stonecutter() -> Node {
    let goal = Goal::Harvest(Crop::Stone);
    seq(vec![
        rest(),
        wait_until(vec![may_work(), has_room(Good::Stone), search(Choice::Nearest, goal)]),
        hold(None),
        trip(vec![
            mark_target(seq(vec![follow_path(), look(SouthWest), swing(CUTTING_STROKES, |h| h.time / CUTTING_STROKES)])),
            fulfil(goal),
            take(Good::Stone, false),
            bring_out(Good::Stone, None),
        ]),
    ])
}

/// Farmers harvest what is ripe, or plant something new, and rest.
fn grow(crop: Crop, product: Good, harvest: Vec<Node>, plant: Vec<Node>) -> Node {
    seq(vec![
        wait_until(vec![may_work()]),
        anyway(seq(vec![
            select(vec![
                seq(vec![
                    has_room(product),
                    search_quietly(Choice::Nearest, Goal::Harvest(crop)),
                    anyway(seq(harvest)),
                ]),
                seq(vec![search_quietly(Choice::Nearest, Goal::Plant(crop)), anyway(seq(plant))]),
                nothing_found(1000),
            ]),
            enter_home(),
            rest(),
        ])),
    ])
}

/// Goes to the place, does the work, and then it is planted or harvested.
fn work_at(goal: Goal, work: Vec<Node>) -> Node {
    let mut steps = vec![follow_path()];
    steps.extend(work);
    seq(vec![mark_target(seq(steps)), fulfil(goal)])
}

/// The same work into four directions.
fn all_around(dirs: [Dir; 4], action: crate::kinds::Action, time: fn(&House) -> u32) -> Vec<Node> {
    dirs.into_iter().flat_map(|d| [look(d), play_for(action, time_of(time))]).collect()
}

fn winegrower() -> Node {
    let harvest = vec![
        hold(Some(Good::Basket)),
        show(),
        work_at(Goal::Harvest(Crop::Wine), vec![look(NorthWest), take(Good::Basket, false)]),
        enter_home(),
        sleep_for(time_of(|h| h.time)),
        hold(Some(Good::Wine)),
        show(),
        bring_out(Good::Wine, Some(NorthEast)),
    ];
    let plant = vec![
        hold(Some(Good::Plant)),
        show(),
        work_at(Goal::Plant(Crop::Wine), vec![look(SouthWest), play_for(Action1, time_of(|h| h.plant_time))]),
        hold(None),
    ];
    grow(Crop::Wine, Good::Wine, harvest, plant)
}

fn farmer() -> Node {
    let harvest = vec![
        show(),
        hold(Some(Good::Scythe)),
        work_at(
            Goal::Harvest(Crop::Corn),
            all_around([SouthWest, NorthWest, NorthEast, SouthEast], Action1, |h| h.time / 4),
        ),
        look(NorthEast),
        hold(None),
        take(Good::Crop, false),
        bring_out(Good::Crop, Some(NorthEast)),
    ];
    let plant = vec![
        show(),
        hold(Some(Good::Plant)),
        work_at(Goal::Plant(Crop::Corn), all_around([NorthEast, SouthEast, SouthWest, NorthWest], Action2, |h| h.plant_time / 4)),
        hold(None),
    ];
    grow(Crop::Corn, Good::Crop, harvest, plant)
}

fn rice_farmer() -> Node {
    field_worker(Crop::Rice, Good::Rice)
}

fn field_worker(crop: Crop, product: Good) -> Node {
    let harvest = vec![
        hold(None),
        show(),
        work_at(Goal::Harvest(crop), vec![hold(Some(product)), play_for(Action1, time_of(|h| h.time))]),
        bring_out(product, None),
    ];
    let plant = vec![
        hold(Some(Good::Plant)),
        show(),
        work_at(Goal::Plant(crop), vec![look(NorthWest), play_for(Action1, time_of(|h| h.plant_time))]),
        hold(None),
    ];
    grow(crop, product, harvest, plant)
}

/// Carries flowers in and brings the oil out.
fn oil_presser() -> Node {
    seq(vec![
        rest(),
        wait_until(vec![may_work(), has(Good::Sunflower), has_room(Good::SunflowerOil)]),
        trip(vec![
            get(Good::Sunflower, None),
            enter_home(),
            hold(None),
            sleep_for(time_of(|h| h.time)),
            hold(Some(Good::SunflowerOil)),
            show(),
            bring_out(Good::SunflowerOil, None),
        ]),
    ])
}

fn beekeeper() -> Node {
    let harvest = vec![
        show(),
        hold(Some(Good::EmptyBucket)),
        work_at(Goal::Harvest(Crop::Hive), vec![play_for(Action1, time_of(|h| h.time)), hold(Some(Good::Honey))]),
        bring_out(Good::Honey, None),
    ];
    let plant = vec![
        show(),
        hold(Some(Good::Plant)),
        work_at(Goal::Plant(Crop::Hive), vec![play_for(Action1, time_of(|h| h.plant_time))]),
        hold(None),
    ];
    grow(Crop::Hive, Good::Honey, harvest, plant)
}

fn sawmiller() -> Node {
    seq(vec![
        rest(),
        wait_until(vec![may_work(), has(Good::Trunk), has_room(Good::Plank)]),
        hold(None),
        trip(vec![
            get(Good::Trunk, Some(NorthEast)),
            go_to_stand(|b| b.data().saw),
            swing(SAWING_STROKES, |h| h.time / SAWING_STROKES),
            hold(Some(Good::Plank)),
            bring_out(Good::Plank, Some(NorthEast)),
        ]),
    ])
}

/// The miller comes out only now and then and looks to one side or the other.
fn look_up() -> Node {
    look_to(|w, id| Some(if me(w, id).dir == NorthWest || w.s.rng.chance(1, 2) { NorthWest } else { NorthEast }))
}

fn miller() -> Node {
    let ready = || seq(vec![may_work(), has(Good::Crop), has_room(Good::Flour)]);
    seq(vec![
        wait_until(vec![ready()]),
        // stays outside as long as there is something to do
        trip(vec![forever(seq(vec![
            ready(),
            go_to_input(Good::Crop),
            look_up(),
            take(Good::Crop, true),
            enter_home(),
            sleep(1000),
            busy(true),
            sleep_for(time_of(|h| h.time)),
            busy(false),
            sleep(1000),
            hold(Some(Good::Flour)),
            show(),
            go_to_output(Good::Flour),
            look_up(),
            product_done(Good::Flour),
            put_down(Good::Flour),
        ]))]),
    ])
}

fn slaughterer() -> Node {
    seq(vec![
        rest(),
        wait_until(vec![may_work(), has(Good::Pig), has_room(Good::Meat)]),
        trip(vec![
            get(Good::Pig, Some(NorthEast)),
            enter_home(),
            sleep(1000),
            sound(Sound::Slaughter),
            sleep_for(time_of(|h| h.time)),
            hold(Some(Good::Meat)),
            show(),
            bring_out(Good::Meat, Some(NorthWest)),
        ]),
    ])
}

fn sound(sound: Sound) -> Node {
    act(move |w: &mut World<'_>, id: MovableId| {
        let at = me_mut(w, id).pos;
        w.notify(Notice::Sound { sound, at });
    })
}

/// Five planks for one coal, as in the game's manual; JSettlers takes four.
/// The Vikings burn trunks.
fn charcoal_burner() -> Node {
    let fetch = |good| {
        seq(vec![
            wait_until(vec![may_work(), has(good)]),
            hold(None),
            show(),
            get(good, Some(East)),
            enter_home(),
            sleep(500),
        ])
    };
    let burns_logs = |w: &World<'_>, id| w.s.players[me(w, id).player as usize].people == People::Viking;
    seq(vec![
        rest(),
        anyway(seq(vec![
            wait_until(vec![may_work(), has_room(Good::Coal)]),
            times_by(move |w, id| if burns_logs(w, id) { w.s.numbers.charcoal_logs } else { 0 }, fetch(Good::Trunk)),
            times_by(move |w, id| if burns_logs(w, id) { 0 } else { w.s.numbers.charcoal_boards }, fetch(Good::Plank)),
            sleep(500),
            smoke(time_of(|h| h.time + 500)),
            sleep_for(time_of(|h| h.time)),
            play(Action1, 500),
            no_smoke(),
            hold(Some(Good::Coal)),
            wait_until(vec![may_work(), has_place(Good::Coal)]),
            show(),
            bring_out(Good::Coal, Some(SouthWest)),
        ])),
        enter_home(),
    ])
}

/// Brings two goods to the oven and waits inside.
fn cook(goods: [(Good, Dir); 2], product: Good, dir: Option<Dir>) -> Node {
    let [(first, first_dir), (second, second_dir)] = goods;
    seq(vec![
        rest(),
        wait_until(vec![may_work(), has(first), has(second), has_room(product)]),
        hold(None),
        trip(vec![
            put_into_oven(first, first_dir),
            put_into_oven(second, second_dir),
            enter_home(),
            sleep_for(time_of(|h| h.time)),
            hold(Some(product)),
            show(),
            bring_out(product, dir),
        ]),
    ])
}

fn brewer() -> Node {
    cook([(Good::Water, NorthEast), (Good::Crop, NorthEast)], Good::Keg, Some(NorthWest))
}

/// Carries coal and sulfur in and mixes them. JSettlers has no such trade.
fn powder_maker() -> Node {
    let bring_in = |good| seq(vec![show(), get(good, None), enter_home(), hold(None), sleep(500)]);
    seq(vec![
        rest(),
        wait_until(vec![may_work(), has(Good::Coal), has(Good::Sulfur), has_room(Good::GunPowder)]),
        hold(None),
        trip(vec![
            bring_in(Good::Coal),
            bring_in(Good::Sulfur),
            sleep_for(time_of(|h| h.time)),
            hold(Some(Good::GunPowder)),
            show(),
            bring_out(Good::GunPowder, None),
        ]),
    ])
}

fn distiller() -> Node {
    cook([(Good::Coal, NorthWest), (Good::Rice, NorthWest)], Good::Liquor, Some(NorthEast))
}

fn mead_brewer() -> Node {
    cook([(Good::Water, NorthWest), (Good::Honey, NorthEast)], Good::Mead, None)
}
