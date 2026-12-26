// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! The work of smiths, melters, miners, bakers, alchemists and of those who
//! breed pigs and donkeys. The rest is in [`super::trades`].

use super::common::*;
use super::trades::trip;
use super::tree::*;
use super::worker::*;
use super::{Job, me, me_mut};
use crate::arena::MovableId;
use crate::building::{farm, mine};
use crate::geo::Dir::*;
use crate::geo::Pos;
use crate::kinds::Action::Action1;
use crate::kinds::{BuildingKind, Good};
use crate::numbers::FORGING_STROKES;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// What some workers have to remember between two pieces of work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Craft {
    #[default]
    Nothing,
    /// The tool or weapon a smith makes.
    Makes(Good),
    /// The place of an animal, as a number of `BuildingData::animals`.
    Animal(u8),
    /// What an alchemist still has to bring out.
    Metals { gold: u8, iron: u8 },
    /// Whom a healer called, and whom he treats.
    Patients { called: Option<MovableId>, treated: Option<MovableId> },
}

/// The work is given up. Metal that was made is not lost.
pub(super) fn give_up(w: &mut World<'_>, id: MovableId) {
    let Some(m) = w.s.movables.get_mut(id) else { return };
    let Job::Worker(worker) = &mut m.job else { return };
    if let Craft::Metals { gold, iron } = std::mem::take(&mut worker.craft) {
        let pos = m.pos;
        m.carries = None; // only a picture of the metals
        for (good, amount) in [(Good::Gold, gold), (Good::Iron, iron)] {
            for _ in 0..amount {
                w.drop_good_near(pos, good);
            }
        }
    }
}

/// A good that depends on the building or on what the worker makes.
type Which = fn(&World<'_>, MovableId) -> Option<Good>;

fn has_the(good: Which) -> Node {
    test(move |w, id| good(w, id).is_some_and(|g| is_supplied(w, id, g)))
}

/// As [`has_room`].
fn has_room_for(good: Which) -> Node {
    test(move |w, id| {
        let Some(good) = good(w, id) else { return false };
        output(w, id, good).is_some_and(|p| is_open(w, id, p)) && !has_enough(w, id, good)
    })
}

/// As [`has_place`].
fn has_place_for(good: Which) -> Node {
    test(move |w, id| good(w, id).and_then(|g| output(w, id, g)).is_some_and(|p| is_open(w, id, p)))
}

fn go_to_output_of(good: Which) -> Node {
    go_to(move |w, id| output(w, id, good(w, id)?))
}

/// Puts a finished product down where the worker stands.
fn put_down_product(good: Which) -> Node {
    crouch(act(move |w, id| {
        let Some(good) = good(w, id) else { return };
        let m = me_mut(w, id);
        let (pos, player) = (m.pos, m.player as usize);
        m.carries = None;
        for _ in 0..pieces_out(w, id) {
            if w.drop_good(pos, good) || w.drop_good_near(pos, good).is_some() {
                w.s.players[player].statistics.produced[good.index()] += 1;
            }
        }
    }))
}

// --- metal ---

pub(super) fn melter() -> Node {
    let ore: Which = |w, id| Some(home(w, id)?.data().melt_input?.good);
    let metal: Which = |w, id| Some(home(w, id)?.data().melt_output?.good);
    let time = time_of(|h| h.time);
    let ready = move || vec![may_work(), has(Good::Coal), has_the(ore), has_room_for(metal)];
    let pour = || seq(vec![go_to_stand_if(|b| Some(b.data().melt_input?.stand)), crouch(hold(None))]);
    let burn = move |burns: bool| {
        act(move |w, id| {
            let time = if burns { time(w, id) } else { 0 };
            if let Some(building) = state(w, id).building {
                w.smoke(building, time);
            }
        })
    };
    let fire = seq(vec![
        busy(true),
        burn(true),
        play_for(Action1, time),
        burn(false),
        busy(false),
    ]);
    seq(vec![
        wait_until(ready()),
        // stays outside as long as there is something to do
        trip(vec![forever(seq(vec![
            seq(ready()),
            go_to(move |w, id| input(w, id, ore(w, id)?)),
            look(NorthWest),
            take_what(ore, true),
            pour(),
            get(Good::Coal, Some(NorthWest)),
            pour(),
            go_to_stand_if(|b| Some(b.data().melt_output?.stand)),
            after(put_out_fire, fire),
            take_what(metal, false),
            go_to_output_of(metal),
            look(NorthEast),
            put_down_product(metal),
        ]))]),
    ])
}

/// Whatever happens to the melter, nothing burns without one.
fn put_out_fire(w: &mut World<'_>, id: MovableId) {
    let Some(Job::Worker(Worker { building: Some(building), .. })) = w.s.movables.get(id).map(|m| &m.job) else {
        return;
    };
    let building = *building;
    if let Some(b) = w.s.buildings.get_mut(building)
        && std::mem::replace(&mut b.busy, false)
    {
        w.smoke(building, 0);
    }
}

pub(super) fn smith() -> Node {
    let drop_place = |w: &World<'_>, id| home(w, id).map(|b| b.pos.plus(b.data().smith_drop));
    // nearly half of the time the iron is in the fire
    let melting = time_of(|h| h.time * 6 / 13);
    seq(vec![
        rest(),
        wait_until(vec![
            may_work(),
            has(Good::Coal),
            has(Good::Iron),
            test(move |w, id| drop_place(w, id).is_some_and(|p| is_open(w, id, p))),
            // the last, because an order is used up by it
            test(choose_product),
        ]),
        trip(vec![
            put_into_oven(Good::Coal, NorthWest),
            put_into_oven(Good::Iron, NorthEast),
            smoke(melting),
            sleep_for(melting),
            no_smoke(),
            take(Good::Iron, false),
            go_to_stand(|b| b.data().anvil),
            hold(None),
            times(FORGING_STROKES, play_for(Action1, time_of(|h| (h.time - h.time * 6 / 13) / FORGING_STROKES))),
            go_to(drop_place),
            look(NorthEast),
            put_down_product(|w, id| match state(w, id).craft {
                Craft::Makes(good) => Some(good),
                _ => None,
            }),
            act(|w, id| state_mut(w, id).craft = Craft::Nothing),
        ]),
    ])
}

/// Toolsmiths make ordered tools first, then those carriers wait for to take
/// up a profession, then what the player's shares say.
fn choose_product(w: &mut World<'_>, id: MovableId) -> bool {
    let Some(b) = home(w, id) else { return false };
    let (kind, door) = (b.kind, b.door());
    let good = if kind == BuildingKind::Toolsmith {
        let ordered = w.partition_mut(door).and_then(|p| p.settings.production.next_ordered_tool());
        ordered.or_else(|| w.next_missing_tool(door)).or_else(|| {
            let lacks = Good::TOOLS.map(|tool| (tool, !w.has_enough(door, tool)));
            let lacks = |tool| lacks.iter().any(|&(good, lacks)| good == tool && lacks);
            let home = w.partition_at(door);
            let production = &w.s.economy.partitions.get(home)?.settings.production;
            production.next_tool_by_share(&mut w.s.rng, lacks)
        })
    } else {
        let home = w.partition_at(door);
        let player = b.player;
        // (counted only if there is a limit)
        let limit = w.s.numbers.weapon_stock;
        let weapons = w.s.players.get(player as usize).map_or(Good::WEAPONS, |p| p.people.weapons());
        let lacks = weapons.map(|good| {
            let of_use = w.s.players.get(player as usize).is_none_or(|p| p.weapon_is_of_use(good));
            (good, of_use && (limit == 0 || w.weapons_around(player, good) < limit) && !w.has_enough(door, good))
        });
        let lacks = |weapon| lacks.iter().any(|&(good, lacks)| good == weapon && lacks);
        let partition = w.s.economy.partitions.get_mut(home);
        partition.and_then(|p| p.settings.production.next_weapon(&mut w.s.rng, lacks))
    };
    state_mut(w, id).craft = good.map_or(Craft::Nothing, Craft::Makes);
    good.is_some()
}

pub(super) fn miner() -> Node {
    let mined: Which = |w, id| Some(home(w, id)?.kind.mined()?.1);
    let go_out = move || {
        seq(vec![
            show(),
            go_to_output_of(mined),
            look_to(|w, id| Some(home(w, id)?.data().mine_work.as_ref()?.drop_dir)),
        ])
    };
    seq(vec![
        rest(),
        wait_until(vec![
            may_work(),
            has_room_for(mined),
            // the last, because it eats
            test(|w, id| state(w, id).building.is_some_and(|b| mine::eat(w, b))),
        ]),
        anyway(select(vec![
            seq(vec![
                test(|w, id| state(w, id).building.is_some_and(|b| mine::dig(w, b))),
                act(move |w, id| me_mut(w, id).carries = mined(w, id)),
                anyway(seq(vec![go_out(), put_down_product(mined)])),
            ]),
            // nothing but rubble
            seq(vec![hold(Some(Good::Basket)), go_out(), play(Action1, 3000)]),
        ])),
        enter_home(),
    ])
}

// --- food ---

pub(super) fn baker() -> Node {
    seq(vec![
        rest(),
        wait_until(vec![may_work(), has(Good::Flour), has(Good::Water), has_room(Good::Bread)]),
        trip(vec![
            hold(None),
            get(Good::Flour, Some(NorthWest)),
            enter_home(),
            sleep(1000),
            hold(None),
            show(),
            get(Good::Water, Some(NorthEast)),
            enter_home(),
            sleep(3000),
            hold(Some(Good::WhiteBread)),
            show(),
            go_to_stand(|b| b.data().oven),
            play(Action1, 1000),
            hold(Some(Good::Blade)),
            smoke(time_of(|h| h.time)),
            sleep_for(time_of(|h| h.time)),
            hold(Some(Good::Bread)),
            no_smoke(),
            play(Action1, 1000),
            bring_out(Good::Bread, Some(NorthWest)),
            hold(Some(Good::Blade)),
        ]),
    ])
}

// --- animals ---

/// The place of the animal the farmer chose.
fn chosen_place(w: &World<'_>, id: MovableId) -> Option<Pos> {
    let Craft::Animal(place) = state(w, id).craft else { return None };
    let b = home(w, id)?;
    Some(b.pos.plus(*b.data().animals.get(place as usize)?))
}

fn choose_animal(find: impl Fn(&World<'_>, crate::arena::BuildingId) -> Option<u8> + Send + Sync + 'static) -> Node {
    test(move |w, id| {
        let place = state(w, id).building.and_then(|b| find(w, b));
        if let Some(place) = place {
            state_mut(w, id).craft = Craft::Animal(place);
        }
        place.is_some()
    })
}

/// Does something with the chosen animal.
fn with_animal(f: impl Fn(&mut World<'_>, crate::arena::BuildingId, u8) + Send + Sync + 'static) -> Node {
    act(move |w, id| {
        let Worker { building: Some(building), craft: Craft::Animal(place), .. } = *state(w, id) else { return };
        f(w, building, place);
    })
}

pub(super) fn pig_farmer() -> Node {
    let grown_pig = || seq(vec![has_room(Good::Pig), choose_animal(|w, id| farm::grown_pig(w.s, id))]);
    let place_for_a_pig =
        || seq(vec![has(Good::Crop), has(Good::Water), choose_animal(|w, id| farm::free_place(w.s, id))]);
    let bring_out_a_pig = vec![
        go_to(chosen_place),
        look(NorthEast),
        crouch(seq(vec![hold(Some(Good::Pig)), with_animal(farm::take_pig)])),
        bring_out(Good::Pig, Some(NorthWest)),
    ];
    let raise_a_pig = vec![
        look(SouthEast),
        get(Good::Crop, Some(NorthWest)),
        enter_home(),
        sleep(1000),
        hold(None),
        look(SouthEast),
        show(),
        get(Good::Water, Some(NorthEast)),
        enter_home(),
        sleep(1000),
        show(),
        hold(Some(Good::Basket)),
        with_animal(farm::put_pig),
        go_to(chosen_place),
        look(SouthEast),
        go_to(|w, id| home(w, id).map(|b| b.pos.plus(b.data().pig_feed))),
        look(NorthEast),
        play(Action1, 2000),
    ];
    seq(vec![
        rest(),
        wait_until(vec![may_work(), select(vec![grown_pig(), place_for_a_pig()])]),
        show(),
        hold(None),
        anyway(select(vec![
            seq(vec![grown_pig(), anyway(seq(bring_out_a_pig))]),
            seq(vec![place_for_a_pig(), anyway(seq(raise_a_pig))]),
        ])),
        enter_home(),
    ])
}

pub(super) fn donkey_farmer() -> Node {
    let feed_at = |number: usize| {
        seq(vec![go_to_stand_if(move |b| b.data().donkey_feed.get(number).copied()), play(Action1, 900)])
    };
    seq(vec![
        rest(),
        wait_until(vec![may_work(), has(Good::Crop), has(Good::Water)]),
        trip(vec![
            hold(None),
            get(Good::Crop, Some(NorthWest)),
            enter_home(),
            hold(None),
            sleep_for(time_of(|h| h.time / 2)),
            show(),
            get(Good::Water, Some(NorthWest)),
            enter_home(),
            hold(Some(Good::Basket)),
            sleep_for(time_of(|h| h.time / 2)),
            wait_until(vec![
                may_work(),
                test(|w, id| state(w, id).building.is_some_and(|b| farm::feed_donkey(w, b))),
            ]),
            show(),
            feed_at(0),
            feed_at(1),
        ]),
    ])
}

// --- magic ---

pub(super) fn alchemist() -> Node {
    /// The metal that is brought out next.
    fn next_metal(w: &World<'_>, id: MovableId) -> Option<Good> {
        match state(w, id).craft {
            Craft::Metals { iron: 1.., .. } => Some(Good::Iron),
            Craft::Metals { gold: 1.., .. } => Some(Good::Gold),
            _ => None,
        }
    }
    let show_metals = || {
        act(|w, id| {
            me_mut(w, id).carries = match state(w, id).craft {
                Craft::Metals { iron: 1.., gold: 1.. } => Some(Good::Metals),
                _ => next_metal(w, id),
            }
        })
    };
    seq(vec![
        rest(),
        wait_until(vec![may_work(), has(Good::Gems), has(Good::Sulfur)]),
        trip(vec![
            hold(None),
            put_into_oven(Good::Sulfur, SouthWest),
            put_into_oven(Good::Gems, SouthWest),
            enter_home(),
            sleep_for(time_of(|h| h.time)),
            show(),
            hold(Some(Good::Chemicals)),
            go_to_stand(|b| b.data().oven),
            play(Action1, 1000),
            act(make_metals),
            hold(None),
            crouch(show_metals()),
            repeat(
                |w, id| next_metal(w, id).is_some(),
                seq(vec![
                    select(vec![
                        has_place_for(next_metal),
                        seq(vec![enter_home(), wait_until(vec![has_place_for(next_metal)]), show()]),
                    ]),
                    go_to_output_of(next_metal),
                    crouch(seq(vec![act(put_down_metal), show_metals()])),
                ]),
            ),
        ]),
    ])
}

/// Usually up to five pieces, each of them gold or iron; two on average.
fn make_metals(w: &mut World<'_>, id: MovableId) {
    let (most, chance) = (w.s.numbers.metals, w.s.numbers.metal_chance);
    let Some(gives) = home(w, id).map(|b| &b.data().gives) else { return };
    // something is left only when the way out was closed the last time
    let (mut gold, mut iron) = match state(w, id).craft {
        Craft::Metals { gold, iron } => (gold, iron),
        _ => (0, 0),
    };
    for _ in 0..most {
        if gives.is_empty() || !w.s.rng.chance(chance, 100) {
            continue;
        }
        match gives[w.s.rng.below(gives.len() as u32) as usize].good {
            Some(Good::Gold) => gold = gold.saturating_add(1),
            Some(Good::Iron) => iron = iron.saturating_add(1),
            _ => {}
        }
    }
    state_mut(w, id).craft = Craft::Metals { gold, iron };
}

/// Puts down all of one metal, as long as there is room.
fn put_down_metal(w: &mut World<'_>, id: MovableId) {
    let Craft::Metals { mut gold, mut iron } = state(w, id).craft else { return };
    let (good, amount) = if iron > 0 { (Good::Iron, &mut iron) } else { (Good::Gold, &mut gold) };
    let (pos, player) = (me(w, id).pos, me(w, id).player as usize);
    while *amount > 0 && w.drop_good(pos, good) {
        *amount -= 1;
        w.s.players[player].statistics.produced[good.index()] += 1;
    }
    state_mut(w, id).craft = Craft::Metals { gold, iron };
}
