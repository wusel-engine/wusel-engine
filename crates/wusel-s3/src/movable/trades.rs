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
use crate::kinds::{Good, MovableKind, Resource};
use crate::notify::{Notice, Sound};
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
        K::Sawmiller => sawmiller(),
        K::Miller => miller(),
        K::Slaughterer => slaughterer(),
        K::CharcoalBurner => charcoal_burner(),
        K::Brewer => brewer(),
        K::Distiller => distiller(),
        K::MeadBrewer => mead_brewer(),
        K::Smith => crafts::smith(),
        K::Melter => crafts::melter(),
        K::Miner => crafts::miner(),
        K::Baker => crafts::baker(),
        K::PigFarmer => crafts::pig_farmer(),
        K::DonkeyFarmer => crafts::donkey_farmer(),
        K::Alchemist => crafts::alchemist(),
        K::Healer => healer(),
        K::Dockworker => super::dockworker::work(),
        _ => sleep(1000),
    };
    super::worker::tree(work)
}

/// Goes out to do something. Whatever happens, the worker comes home.
pub(super) fn trip(steps: Vec<Node>) -> Node {
    seq(vec![show(), anyway(seq(steps)), enter_home()])
}

fn swing(times_: u32, time: u32) -> Node {
    times(times_, play(Action1, time))
}

fn forester() -> Node {
    let goal = Goal::Plant(Crop::Tree);
    seq(vec![
        sleep(4000),
        hold(Some(Good::Tree)),
        wait_until(vec![may_work(), search(Choice::Any, goal)]),
        trip(vec![follow_path(), look(NorthWest), play(Action1, 3000), hold(None), fulfil(goal)]),
    ])
}

fn lumberjack() -> Node {
    let goal = Goal::Harvest(Crop::Tree);
    seq(vec![
        sleep(3000),
        wait_until(vec![may_work(), has_room(Good::Trunk), search(Choice::Nearest, goal)]),
        trip(vec![
            mark_target(seq(vec![
                follow_path(),
                select(vec![
                    seq(vec![step_to(East), look(NorthWest), swing(6, 1000), step_to(West)]),
                    seq(vec![look(NorthWest), swing(6, 1000)]),
                ]),
            ])),
            fulfil(goal),
            // cuts off the branches
            anyway(seq(vec![
                step_to(SouthEast),
                step_to(NorthEast),
                look(NorthWest),
                swing(3, 1000),
                step_to(NorthEast),
                look(NorthWest),
                swing(3, 1000),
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
        sleep(3000),
        wait_until(vec![may_work(), has_room(Good::Water), search(Choice::Any, Goal::River)]),
        hold(Some(Good::EmptyBucket)),
        trip(vec![
            follow_path(),
            look_at(Goal::River),
            play(Action1, 1000),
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
        sleep(3000),
        wait_until(vec![may_work(), has_room(Good::Fish), search(Choice::Any, Goal::Shore)]),
        hold(None),
        trip(vec![
            follow_path(),
            look_at(Goal::Shore),
            play(Action1, 1500),
            select(vec![
                test(|w, id| {
                    let m = me(w, id);
                    w.g.take_resource(m.pos.step(m.dir), Resource::Fish)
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
        sleep(3000),
        wait_until(vec![may_work(), has_room(Good::Stone), search(Choice::Nearest, goal)]),
        hold(None),
        trip(vec![
            mark_target(seq(vec![follow_path(), look(SouthWest), swing(6, 750)])),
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
            sleep(8000),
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
fn all_around(dirs: [Dir; 4], action: crate::kinds::Action, time: u32) -> Vec<Node> {
    dirs.into_iter().flat_map(|d| [look(d), play(action, time)]).collect()
}

fn winegrower() -> Node {
    let harvest = vec![
        hold(Some(Good::Basket)),
        show(),
        work_at(Goal::Harvest(Crop::Wine), vec![look(NorthWest), take(Good::Basket, false)]),
        enter_home(),
        sleep(3000),
        hold(Some(Good::Wine)),
        show(),
        bring_out(Good::Wine, Some(NorthEast)),
    ];
    let plant = vec![
        hold(Some(Good::Plant)),
        show(),
        work_at(Goal::Plant(Crop::Wine), vec![look(SouthWest), play(Action1, 4000)]),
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
            all_around([SouthWest, NorthWest, NorthEast, SouthEast], Action1, 1000),
        ),
        look(NorthEast),
        hold(None),
        take(Good::Crop, false),
        bring_out(Good::Crop, Some(NorthEast)),
    ];
    let plant = vec![
        show(),
        hold(Some(Good::Plant)),
        work_at(Goal::Plant(Crop::Corn), all_around([NorthEast, SouthEast, SouthWest, NorthWest], Action2, 1400)),
        hold(None),
    ];
    grow(Crop::Corn, Good::Crop, harvest, plant)
}

fn rice_farmer() -> Node {
    let harvest = vec![
        hold(None),
        show(),
        work_at(Goal::Harvest(Crop::Rice), vec![hold(Some(Good::Rice)), play(Action1, 3000)]),
        bring_out(Good::Rice, None),
    ];
    let plant = vec![
        hold(Some(Good::Plant)),
        show(),
        work_at(Goal::Plant(Crop::Rice), vec![look(NorthWest), play(Action1, 3000)]),
        hold(None),
    ];
    grow(Crop::Rice, Good::Rice, harvest, plant)
}

fn beekeeper() -> Node {
    let harvest = vec![
        show(),
        hold(Some(Good::EmptyBucket)),
        work_at(Goal::Harvest(Crop::Hive), vec![play(Action1, 1400), hold(Some(Good::Honey))]),
        bring_out(Good::Honey, None),
    ];
    let plant = vec![
        show(),
        hold(Some(Good::Plant)),
        work_at(Goal::Plant(Crop::Hive), vec![play(Action1, 1400)]),
        hold(None),
    ];
    grow(Crop::Hive, Good::Honey, harvest, plant)
}

fn sawmiller() -> Node {
    seq(vec![
        sleep(1000),
        wait_until(vec![may_work(), has(Good::Trunk), has_room(Good::Plank)]),
        hold(None),
        trip(vec![
            get(Good::Trunk, Some(NorthEast)),
            go_to_stand(|b| b.data().saw),
            swing(5, 900),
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
            sleep(5000),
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
        sleep(4000),
        wait_until(vec![may_work(), has(Good::Pig), has_room(Good::Meat)]),
        trip(vec![
            get(Good::Pig, Some(NorthEast)),
            enter_home(),
            sleep(1000),
            sound(Sound::Slaughter),
            sleep(4700),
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
fn charcoal_burner() -> Node {
    let ready = || wait_until(vec![may_work(), has_room(Good::Coal)]);
    let fetch = seq(vec![
        wait_until(vec![may_work(), has(Good::Plank)]),
        hold(None),
        show(),
        get(Good::Plank, Some(East)),
        enter_home(),
        sleep(500),
    ]);
    seq(vec![
        sleep(1000),
        anyway(seq(vec![
            ready(),
            times(5, fetch),
            sleep(500),
            smoke(5500),
            sleep(5000),
            play(Action1, 500),
            smoke(0),
            hold(Some(Good::Coal)),
            ready(),
            show(),
            bring_out(Good::Coal, Some(SouthWest)),
        ])),
        enter_home(),
    ])
}

/// Brings two goods to the oven and waits inside.
fn cook(pause: u32, goods: [(Good, Dir); 2], time: u32, product: Good, dir: Option<Dir>) -> Node {
    let [(first, first_dir), (second, second_dir)] = goods;
    seq(vec![
        sleep(pause),
        wait_until(vec![may_work(), has(first), has(second), has_room(product)]),
        hold(None),
        trip(vec![
            put_into_oven(first, first_dir),
            put_into_oven(second, second_dir),
            enter_home(),
            sleep(time),
            hold(Some(product)),
            show(),
            bring_out(product, dir),
        ]),
    ])
}

fn brewer() -> Node {
    cook(1000, [(Good::Water, NorthEast), (Good::Crop, NorthEast)], 5000, Good::Keg, Some(NorthWest))
}

fn distiller() -> Node {
    cook(3000, [(Good::Coal, NorthWest), (Good::Rice, NorthWest)], 5000, Good::Liquor, Some(NorthEast))
}

fn mead_brewer() -> Node {
    cook(3000, [(Good::Water, NorthWest), (Good::Honey, NorthEast)], 3000, Good::Mead, None)
}
