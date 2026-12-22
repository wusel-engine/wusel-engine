// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Caravans. Player 1 trades with player 0, his ally; player 2 is an enemy.

use super::*;
use crate::buildings::warehouse::Item;
use crate::data::{Good, Job};
use crate::notes::{Message, Note};
use crate::object::Kind;
use crate::settings::StartWares;

const HQS: [Pt; 3] = [Pt { x: 10, y: 8 }, Pt { x: 30, y: 8 }, Pt { x: 20, y: 24 }];
const BOARDS: Item = Item::Good(Good::Boards);
const WOODCUTTER: Item = Item::Job(Job::Woodcutter);

fn world() -> State {
    let mut state = meadow(40, 32, 3);
    for (player, team) in [1, 1, 2].into_iter().enumerate() {
        state.players[player].team = Some(team);
    }
    state.start_pacts();
    assert!(state.is_ally(1, 0) && !state.is_ally(1, 2));
    empty_headquarters(&mut state, 0, HQS[0]);
    state.new_headquarters(HQS[1], 1, StartWares::Normal);
    empty_headquarters(&mut state, 2, HQS[2]);
    state.settings.options.trade = true;
    state
}

fn headquarters(state: &State, player: usize) -> ObjId {
    state.warehouse_at(HQS[player]).unwrap()
}

fn send(state: &mut State, to: Pt, item: Item, count: u32) -> Result<(), Refused> {
    let answer = state.command(1, &Command::Trade { to, item, count });
    assert!(state.check().is_empty(), "{:?}", state.check());
    answer
}

/// Woodcutters, donkeys, boards and saws of a player.
fn counts(state: &State, player: usize) -> [u32; 4] {
    let w = state.warehouse(headquarters(state, player));
    [w.people(Job::Woodcutter), w.people(Job::PackDonkey), w.goods(Good::Boards), w.goods(Good::Saw)]
}

fn helpers(state: &State, player: usize) -> u32 {
    state.warehouse(headquarters(state, player)).people(Job::Helper)
}

/// Lets everybody out: one after the other, 30 frames each at most.
#[track_caller]
fn go_out(state: &mut State, count: u32) {
    let (hq, before) = (headquarters(state, 1), counts(state, 1));
    run_until(state, 30 * (count + 1), |s| s.building(hq).garrison.leaving.is_empty());
    assert_eq!(counts(state, 1), before);
    let w = state.warehouse(hq);
    for job in [Job::Helper, Job::Woodcutter, Job::PackDonkey] {
        assert_eq!(w.visual.people[job], w.people(job), "{job:?}");
    }
    for good in [Good::Boards, Good::Saw] {
        assert_eq!(w.visual.goods[good], w.goods(good), "{good:?}");
    }
}

/// Frames until a caravan has arrived.
fn journey(state: &State) -> u32 {
    20 * (state.world.size().distance(HQS[1], HQS[0]) + 2)
}

fn traders(state: &State) -> usize {
    state.objects().filter(|&(id, _)| state.trader(id).is_some()).count()
}

fn caravans(state: &mut State) -> Vec<Message> {
    let notes = state.take_notes().into_iter();
    notes
        .filter_map(|note| match note {
            Note::Message { player: 0, message: message @ Message::Caravan { .. }, .. } => Some(message),
            _ => None,
        })
        .collect()
}

#[test]
fn goods_for_an_ally() {
    let mut state = world();
    let before = [helpers(&state, 1), 0];
    let start = counts(&state, 1);
    state.settings.options.trade = false;
    assert_eq!(send(&mut state, HQS[0], BOARDS, 2), Err(Refused::Forbidden));
    state.settings.options.trade = true;
    for (to, count, answer) in [
        (HQS[1], 2, Refused::Player),
        (HQS[2], 2, Refused::Player),
        (HQS[0], 0, Refused::Value),
        (right(HQS[0], 1), 2, Refused::NothingThere),
    ] {
        assert_eq!(send(&mut state, to, BOARDS, count), Err(answer));
    }
    assert_eq!(counts(&state, 1), start);

    send(&mut state, HQS[0], BOARDS, 2).unwrap();
    let [woodcutters, donkeys, boards, saws] = start;
    assert_eq!(counts(&state, 1), [woodcutters, donkeys - 2, boards - 2, saws]);
    assert_eq!(helpers(&state, 1), before[0] - 1);
    go_out(&mut state, 2);
    // A leader who looks like a scout, and the donkeys with a board each.
    let looks: Vec<_> = state
        .objects()
        .filter(|&(id, _)| state.trader(id).is_some())
        .map(|(id, _)| state.figure_look(id).unwrap())
        .map(|look| (look.job, look.leads, look.carries))
        .collect();
    let donkey = (Job::PackDonkey, false, Some(Good::Boards));
    assert_eq!(looks, [(Job::Helper, true, None), donkey, donkey]);

    let frames = journey(&state);
    run(&mut state, frames);
    assert_eq!(counts(&state, 0), [0, 2, 2, 0]);
    // More are born meanwhile.
    assert!(helpers(&state, 0) > frames / 170, "{}", helpers(&state, 0));
    assert_eq!(traders(&state), 0);
    assert_eq!(caravans(&mut state), [Message::Caravan { from: 1, item: BOARDS, count: 2 }]);
}

#[test]
fn people_for_an_ally() {
    let mut state = world();
    let [woodcutters, donkeys, boards, saws] = counts(&state, 1);
    let before = helpers(&state, 1);
    assert_eq!(send(&mut state, HQS[0], WOODCUTTER, 0), Err(Refused::Value));
    send(&mut state, HQS[0], WOODCUTTER, 2).unwrap();
    assert_eq!(counts(&state, 1), [woodcutters - 2, donkeys, boards, saws]);
    assert_eq!(helpers(&state, 1), before - 1);
    go_out(&mut state, 2);
    let frames = journey(&state);
    run(&mut state, frames);
    assert_eq!(counts(&state, 0), [2, 0, 0, 0]);
    assert!(helpers(&state, 0) > frames / 170);
    assert_eq!(caravans(&mut state), [Message::Caravan { from: 1, item: WOODCUTTER, count: 2 }]);
    // Once more with goods.
    send(&mut state, HQS[0], BOARDS, 2).unwrap();
    go_out(&mut state, 2);
    run(&mut state, frames);
    assert_eq!(caravans(&mut state), [Message::Caravan { from: 1, item: BOARDS, count: 2 }]);
}

/// Whoever wants more than there is gets what there is.
#[test]
fn more_than_there_is() {
    let mut state = world();
    let [woodcutters, donkeys, boards, saws] = counts(&state, 1);
    assert!(saws < donkeys && donkeys < boards);
    let first = helpers(&state, 1);
    send(&mut state, HQS[0], Item::Good(Good::Saw), saws * 2).unwrap();
    assert_eq!(counts(&state, 1), [woodcutters, donkeys - saws, boards, 0]);
    // Every board needs a donkey.
    let donkeys = donkeys - saws;
    send(&mut state, HQS[0], BOARDS, boards).unwrap();
    assert_eq!(counts(&state, 1), [woodcutters, 0, boards - donkeys, 0]);
    send(&mut state, HQS[0], WOODCUTTER, woodcutters * 2).unwrap();
    assert_eq!(counts(&state, 1), [0, 0, boards - donkeys, 0]);
    assert_eq!(helpers(&state, 1), first - 3);
    assert_eq!(send(&mut state, HQS[0], WOODCUTTER, 1), Err(Refused::NobodyFree));
    go_out(&mut state, 20);
    let frames = journey(&state) + 30 * 20;
    run(&mut state, frames);
    assert_eq!(counts(&state, 0), [woodcutters, saws + donkeys, donkeys, saws]);
    assert_eq!(caravans(&mut state).len(), 3);
}

#[test]
fn the_nearest_warehouse_sends_first() {
    let mut state = world();
    // The land has no edges, so the way over the east is shorter.
    let store = put(&mut state, 1, BuildingType::Storehouse, right(HQS[1], 2));
    let hq = headquarters(&state, 1);
    state.add_to_stock(store, &[], &[(Job::Woodcutter, 2), (Job::Helper, 1)]);
    let people = |s: &State| [store, hq].map(|w| s.warehouse(w).people(Job::Woodcutter));
    assert_eq!(people(&state), [2, 8]);
    send(&mut state, HQS[0], WOODCUTTER, 1).unwrap();
    run_until(&mut state, 60, |s| [store, hq].iter().all(|&w| s.building(w).garrison.leaving.is_empty()));
    assert_eq!(people(&state), [1, 8]);
    // Nobody is left there to lead a caravan.
    send(&mut state, HQS[0], WOODCUTTER, 1).unwrap();
    assert_eq!(people(&state), [1, 7]);
    // Two caravans, because one warehouse does not have enough.
    state.add_to_stock(store, &[], &[(Job::Helper, 1)]);
    send(&mut state, HQS[0], WOODCUTTER, 5).unwrap();
    assert_eq!(people(&state), [0, 3]);
}

fn conquer(state: &mut State, points: impl Iterator<Item = Pt>) {
    for p in points {
        state.world.set_owner(p, 3);
    }
}

/// Frames without the checks: land changes its owner here as it cannot in a match.
fn run_blindly(state: &mut State, frames: u32) {
    for _ in 0..frames {
        state.step();
    }
}

#[test]
fn enemies_block_the_way() {
    let mut state = world();
    let start = counts(&state, 1);
    let first = helpers(&state, 1);
    send(&mut state, HQS[0], BOARDS, 2).unwrap();
    go_out(&mut state, 2);
    run(&mut state, 40);
    send(&mut state, HQS[0], WOODCUTTER, 2).unwrap();
    let size = state.world.size();
    conquer(&mut state, size.rings(HQS[1], 10).filter(|&(_, r)| r >= 8).map(|(p, _)| p));
    let before = counts(&state, 1);
    assert_eq!(state.command(1, &Command::Trade { to: HQS[0], item: BOARDS, count: 2 }), Err(Refused::Route));
    assert_eq!(counts(&state, 1), before);
    // The same way back.
    run_blindly(&mut state, 40 + 20 * 8);
    assert_eq!(counts(&state, 1), start);
    assert!(helpers(&state, 1) + 6 >= first);
    assert_eq!(traders(&state), 0);
}

#[test]
fn caravans_without_any_way_are_lost() {
    let mut state = world();
    send(&mut state, HQS[0], BOARDS, 2).unwrap();
    send(&mut state, HQS[0], WOODCUTTER, 2).unwrap();
    go_out(&mut state, 4);
    run(&mut state, 40);
    let before = counts(&state, 1);
    assert_eq!(traders(&state), 6);
    let size = state.world.size();
    conquer(&mut state, size.points());
    run_blindly(&mut state, 50);
    assert_eq!(counts(&state, 1), before);
    assert_eq!(traders(&state), 0);
    assert!(state.objects().any(|(_, o)| matches!(o.kind, Kind::Skeleton(_))));
}

/// The headquarters where the caravan comes from, or the warehouse it goes to, is destroyed.
#[test]
fn warehouses_burn_on_the_way() {
    for (burning, frames) in [(0, 0), (0, 150), (1, 0), (1, 15), (1, 150)] {
        let mut state = world();
        // So that nobody has lost the game.
        for (player, at) in [(0, HQS[0]), (1, right(HQS[1], 0))] {
            put(&mut state, player, BuildingType::Storehouse, Pt::new(at.x, at.y + 4));
        }
        send(&mut state, HQS[0], BOARDS, 3).unwrap();
        run(&mut state, frames);
        state.destroy_at(HQS[burning]);
        assert!(state.check().is_empty(), "{burning}, {frames}: {:?}", state.check());
        run(&mut state, 1500);
        assert_eq!(traders(&state), 0, "{burning}, {frames}");
        let arrived = burning == 1 && frames == 150;
        assert_eq!(caravans(&mut state).len(), usize::from(arrived), "{burning}, {frames}");
    }
}
