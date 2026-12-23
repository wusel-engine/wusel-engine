// SPDX-License-Identifier: GPL-3.0-or-later

//! Every trade in a small world of its own: goods in, goods out after the right number of
//! frames, and what it does to the land. The checks of [`run`] go along with all of it.

use super::*;
use crate::animals::{AnimalState, Species};
use crate::appearance::Act;
use crate::commands::TempleMode;
use crate::data::{Good, Job, SIGHT_LOOKOUT_TOWER, TOOLS, Tool};
use crate::figures::worker::WorkState;
use crate::figures::{Phase, STEP_FRAMES};
use crate::ground::{Ground, Resource, ResourceKind};
use crate::nature::{Crop, FieldState, Granite, Trace, TreeState};
use crate::notes::{Message, Note};
use crate::object::Kind;
use crate::pile::PileState;
use crate::settings::{MineBehavior, MineFallback, Options, Water};
use crate::visibility::Fog;

/// A building four nodes to the right of an empty headquarters, without a road.
pub(super) fn workshop(typ: BuildingType, options: Options) -> (State, ObjId) {
    let (mut state, hq) = one_player(40, 40);
    state.settings.options = options;
    let id = put(&mut state, 0, typ, right(hq, 4));
    (state, id)
}

fn usual_options(typ: BuildingType) -> (State, ObjId) {
    workshop(typ, Options::default())
}

/// The worker is there, as if he had just come through the door.
pub(super) fn staff(state: &mut State, building: ObjId) -> ObjId {
    let (p, job) = (state.pos(building), state.building(building).typ.info().job.unwrap());
    state.job_not_wanted(0, building, false);
    let id = state.new_building_worker(job, p, 0, building);
    state.world.add_figure(p, id);
    state.player_mut(0).change_people(job, 1);
    state.usual_gets_worker(building, id);
    let figure = state.fig_mut(id);
    figure.phase = Phase::Job;
    figure.goal = None;
    state.worker_goal_reached(id);
    id
}

pub(super) fn supply(state: &mut State, building: ObjId, good: Good, count: u8) {
    let i = state.building(building).typ.info().goods.iter().position(|&g| g == good).unwrap();
    state.usual_mut(building).goods[i] += count;
    state.player_mut(0).change_goods(good, i32::from(count));
    if let Some(worker) = state.usual(building).worker {
        state.worker_got_goods(worker);
    }
}

pub(super) fn supply_all(state: &mut State, building: ObjId, count: u8) {
    for &good in state.building(building).typ.info().goods {
        supply(state, building, good, count);
    }
}

pub(super) fn at_flag(state: &State, building: ObjId) -> Vec<Good> {
    state.flag(state.flag_of(building)).wares.iter().map(|&w| state.ware(w).good).collect()
}

/// Frames until one more ware lies at the flag, and which it is.
#[track_caller]
pub(super) fn next_ware(state: &mut State, building: ObjId, max: u32) -> (u32, Good) {
    let before = at_flag(state, building).len();
    let frames = run_until(state, max, |s| at_flag(s, building).len() > before);
    (frames, *at_flag(state, building).last().unwrap())
}

/// Takes everything away from the flag, so that it does not fill up.
pub(super) fn clear_flag(state: &mut State, building: ObjId) {
    let flag = state.flag_of(building);
    for ware in std::mem::take(&mut state.flag_mut(flag).wares) {
        let good = state.ware(ware).good.counted();
        state.remove_ware_of(0, ware);
        state.player_mut(0).change_goods(good, -1);
        state.destroy(ware);
    }
}

fn state_of(state: &State, worker: ObjId) -> WorkState {
    state.worker(worker).state
}

/// All messages so far.
pub(super) fn messages(state: &State) -> Vec<Message> {
    let news = state.notes.iter();
    news.filter_map(|n| if let Note::Message { message, .. } = n { Some(message.clone()) } else { None }).collect()
}

/// How much was carried out of the doors so far.
pub(super) fn produced(state: &State, good: Good) -> usize {
    state.notes.iter().filter(|n| matches!(n, Note::Produced { good: g, .. } if g.counted() == good)).count()
}

/// The last piece of a round: to the flag, and the time for the job itself.
fn round(job: Job) -> u32 {
    let info = job.info();
    info.wait1 + info.work + info.wait2 + STEP_FRAMES
}

// Craftsmen

#[test]
fn craftsmen_make_their_goods() {
    use BuildingType as B;
    let made = [
        (B::Sawmill, Good::Boards, 600),
        (B::Mill, Good::Flour, 590),
        (B::Bakery, Good::Bread, 589),
        (B::Slaughterhouse, Good::Meat, 583),
        (B::Brewery, Good::Beer, 648),
        (B::PigFarm, Good::Ham, 575),
        (B::IronSmelter, Good::Iron, 1135),
        (B::Mint, Good::Coins, 1245),
        (B::Armory, Good::Sword, 1135),
        (B::Shipyard, Good::Boat, 1375),
        (B::Winery, Good::Wine, 590),
        (B::Tannery, Good::Leather, 590),
        (B::LeatherWorks, Good::Armor, 590),
        (B::Skinner, Good::Skins, 590),
    ];
    for (typ, product, frames) in made {
        let (mut state, id) = workshop(typ, Options { wine: true, leather: true, ..Options::default() });
        supply_all(&mut state, id, 2);
        let worker = staff(&mut state, id);
        assert_eq!(round(state.fig(worker).job), frames, "{typ:?}");
        assert_eq!(next_ware(&mut state, id, 2000), (frames, product), "{typ:?}");
        let used = typ.info().goods.len();
        assert!(state.usual(id).goods[..used].iter().all(|&n| n == 1), "{typ:?} {:?}", state.usual(id).goods);
        // In and out again, and the next one the same.
        assert_eq!(next_ware(&mut state, id, 2000).0, STEP_FRAMES + frames, "{typ:?}");
        run(&mut state, 2 * STEP_FRAMES);
        let resting = if typ == B::Skinner { WorkState::Pause } else { WorkState::WaitForGoods };
        assert_eq!(state_of(&state, worker), resting, "{typ:?}");
        // The second piece of the armory is a shield.
        assert_eq!(produced(&state, product), if typ == B::Armory { 1 } else { 2 }, "{typ:?}");
        // Fresh goods wake him up.
        supply_all(&mut state, id, 1);
        assert_eq!(state_of(&state, worker), WorkState::Pause);
        next_ware(&mut state, id, 2000);
    }
}

/// Smoke rises while he works, not while he rests, waits or walks.
#[test]
fn a_building_shows_its_work() {
    let (mut state, id) = usual_options(BuildingType::Brewery);
    assert!(!state.building_look(id).unwrap().staffed);
    let worker = staff(&mut state, id);
    let look = state.building_look(id).unwrap();
    assert!(look.staffed && !look.working && look.work.is_none());
    supply_all(&mut state, id, 1);
    let info = Job::Brewer.info();
    run(&mut state, info.wait1 - 1);
    assert!(!state.building_look(id).unwrap().working);
    run(&mut state, 1);
    let look = state.building_look(id).unwrap();
    assert!(look.working);
    let work = look.work.unwrap();
    assert_eq!((work.act, work.since, work.length), (Act::Craft, state.now(), info.work));
    assert!(state.figure_look(worker).unwrap().inside);
    run(&mut state, info.work);
    let look = state.building_look(id).unwrap();
    assert!(!look.working && look.work.is_none());
    run(&mut state, info.wait2);
    let look = state.figure_look(worker).unwrap();
    assert_eq!((look.inside, look.walking, look.carries), (false, true, Some(Good::Beer)));
}

#[test]
fn a_full_flag_stops_the_work() {
    let (mut state, id) = usual_options(BuildingType::Sawmill);
    let worker = staff(&mut state, id);
    supply_all(&mut state, id, 12);
    run(&mut state, 12 * 640);
    assert_eq!(at_flag(&state, id).len(), 8);
    assert_eq!(state_of(&state, worker), WorkState::WaitForSpace);
    assert_eq!(state.usual(id).goods[0], 3);
    // He keeps the ninth and brings it as soon as there is room.
    assert_eq!(state.figure_look(worker).unwrap().carries, Some(Good::Boards));
    clear_flag(&mut state, id);
    let flag = state.flag_of(id);
    state.free_place_at_flag(id);
    run(&mut state, STEP_FRAMES);
    assert_eq!(state.flag(flag).wares.len(), 1);
}

#[test]
fn productivity_is_the_mean_of_seven_periods() {
    let (mut state, id) = usual_options(BuildingType::Mill);
    staff(&mut state, id);
    supply_all(&mut state, id, 100);
    let mut last = 0;
    for period in 1..=7 {
        run(&mut state, 400);
        clear_flag(&mut state, id);
        let productivity = state.productivity(id);
        assert!(productivity > last, "period {period}: {productivity} after {last}");
        last = productivity;
    }
    assert_eq!(last, 100);
    let at = state.pos(id);
    order(&mut state, Command::Production { at, on: false }).unwrap();
    run(&mut state, 8 * 400);
    assert_eq!(state.productivity(id), 0);
}

#[test]
fn the_armory_makes_swords_and_shields_by_turns() {
    for (half_cost, iron_left) in [(false, 2), (true, 4)] {
        let (mut state, id) = workshop(BuildingType::Armory, Options { half_cost_weapons: half_cost, ..Options::default() });
        state.players[0].nation = Nation::Vikings;
        supply_all(&mut state, id, 6);
        staff(&mut state, id);
        let made: Vec<Good> = (0..4).map(|_| next_ware(&mut state, id, 1200).1).collect();
        assert_eq!(made, [Good::Sword, Good::ShieldVikings, Good::Sword, Good::ShieldVikings]);
        assert_eq!(state.usual(id).goods[..2], [iron_left; 2]);
        assert_eq!(produced(&state, Good::ShieldRomans), 2);
    }
    // With the option a shield needs nothing more.
    let (mut state, id) = workshop(BuildingType::Armory, Options { half_cost_weapons: true, ..Options::default() });
    supply_all(&mut state, id, 1);
    staff(&mut state, id);
    assert_eq!(next_ware(&mut state, id, 1200).1, Good::Sword);
    assert_eq!(next_ware(&mut state, id, 1200).1, Good::ShieldRomans);
    run(&mut state, 2000);
    assert_eq!(at_flag(&state, id).len(), 2);
}

#[test]
fn tools_come_by_order_and_priority() {
    let (mut state, id) = workshop(BuildingType::Metalworks, Options { tool_ordering: true, ..Options::default() });
    supply_all(&mut state, id, 6);
    let mut priorities = [0; TOOLS];
    priorities[Tool::Scythe as usize] = 3;
    let mut orders = [0; TOOLS];
    orders[Tool::Saw as usize] = 2;
    order(&mut state, Command::Tools { priorities, orders }).unwrap();
    staff(&mut state, id);
    let made: Vec<Good> = (0..4).map(|_| next_ware(&mut state, id, 1300).1).collect();
    assert_eq!(made, [Good::Saw, Good::Saw, Good::Scythe, Good::Scythe]);
    assert_eq!(state.player(0).tools_ordered, [0; TOOLS]);
    let done = messages(&state).into_iter().filter(|m| *m == Message::ToolsFinished).count();
    assert_eq!(done, 1);
}

/// All priorities at zero: a random tool, or none with the option.
#[test]
fn metalworks_without_wishes() {
    let nothing = Command::Tools { priorities: [0; TOOLS], orders: [0; TOOLS] };
    let (mut state, id) = usual_options(BuildingType::Metalworks);
    order(&mut state, nothing.clone()).unwrap();
    supply_all(&mut state, id, 4);
    staff(&mut state, id);
    assert!(next_ware(&mut state, id, 1300).1.is_tool());

    let (mut state, id) = workshop(BuildingType::Metalworks, Options { idle_metalworks: true, ..Options::default() });
    order(&mut state, nothing).unwrap();
    supply_all(&mut state, id, 4);
    let worker = staff(&mut state, id);
    run(&mut state, 3000);
    assert_eq!(state_of(&state, worker), WorkState::WaitForGoods);
    let mut priorities = [0; TOOLS];
    priorities[Tool::Bow as usize] = 1;
    order(&mut state, Command::Tools { priorities, orders: [0; TOOLS] }).unwrap();
    assert_eq!(next_ware(&mut state, id, 1300), (1275, Good::Bow));
}

#[test]
fn donkeys_leave_the_stable() {
    let (mut state, id) = usual_options(BuildingType::DonkeyBreeder);
    let hq = state.players[0].hq.unwrap();
    let (home, flag) = (state.warehouse_at(hq).unwrap(), state.flag_place(id));
    let door = state.world.next(hq, Dir::SE);
    road(&mut state, door, Dir::E, 4).unwrap();
    supply_all(&mut state, id, 1);
    staff(&mut state, id);
    let info = Job::DonkeyBreeder.info();
    let born = info.wait1 + info.work + info.wait2;
    run(&mut state, born - 1);
    assert_eq!(state.player(0).stock.people[Job::PackDonkey], 0);
    run(&mut state, 1);
    assert_eq!(state.player(0).stock.people[Job::PackDonkey], 1);
    // The road is not busy, so it goes into the store.
    let frames = run_until(&mut state, 1000, |s| s.warehouse(home).people(Job::PackDonkey) == 1);
    assert_eq!(frames, STEP_FRAMES * 6);
    assert!(state.flag(state.flag_at(flag).unwrap()).wares.is_empty());
}

#[test]
fn the_temple_gives_what_was_chosen() {
    let options = Options { wine: true, ..Options::default() };
    for (mode, good) in [
        (TempleMode::IronOre, Good::IronOre),
        (TempleMode::Coal, Good::Coal),
        (TempleMode::Stones, Good::Stones),
    ] {
        let (mut state, id) = workshop(BuildingType::Temple, options.clone());
        let at = state.pos(id);
        order(&mut state, Command::TempleMode { at, mode }).unwrap();
        supply_all(&mut state, id, 1);
        staff(&mut state, id);
        assert_eq!(next_ware(&mut state, id, 700), (590, good));
        assert_eq!(state.usual(id).goods, [0; 3]);
    }
}

// Mines and wells

fn put_resource(state: &mut State, p: Pt, kind: ResourceKind, amount: u8) {
    state.world.land.set_resource(p, Resource::new(kind, amount));
}

fn mine(behavior: MineBehavior, more: Options) -> (State, ObjId) {
    let (mut state, id) = workshop(BuildingType::IronMine, Options { mines: [behavior; 4], ..more });
    let p = state.pos(id);
    let (west, east) = (state.world.next(p, Dir::W), state.world.next(p, Dir::E));
    put_resource(&mut state, west, ResourceKind::Iron, 2);
    put_resource(&mut state, east, ResourceKind::Coal, 5);
    (state, id)
}

#[test]
fn a_mine_digs_until_nothing_is_left() {
    let (mut state, id) = mine(MineBehavior::Default, Options::default());
    let place = state.world.next(state.pos(id), Dir::W);
    supply(&mut state, id, Good::Fish, 2);
    supply(&mut state, id, Good::Bread, 3);
    let worker = staff(&mut state, id);
    assert_eq!(next_ware(&mut state, id, 1300), (1166, Good::IronOre));
    // He eats what there is most of.
    assert_eq!(state.usual(id).goods, [2, 0, 2]);
    assert_eq!(state.world.land.resource(place).amount, 1);
    next_ware(&mut state, id, 1300);
    assert_eq!(state.usual(id).goods, [1, 0, 2]);
    assert_eq!(state.world.land.resource(place).amount, 0);
    run(&mut state, 3000);
    assert_eq!(at_flag(&state, id).len(), 2);
    assert_eq!(state.usual(id).goods, [1, 0, 2]);
    assert_eq!(state_of(&state, worker), WorkState::WaitForGoods);
    assert_eq!(state.productivity(id), 0);
    // The player hears of it once.
    supply(&mut state, id, Good::Fish, 1);
    run(&mut state, 1000);
    let end = Message::Exhausted(BuildingType::IronMine);
    assert_eq!(messages(&state).into_iter().filter(|m| *m == end).count(), 1);
}

#[test]
fn mines_that_never_end() {
    for behavior in [MineBehavior::Inexhaustible, MineBehavior::WorksEverywhere, MineBehavior::SlowExhaustion] {
        let options = Options { mine_fallback: MineFallback::LowerGrade, ..Options::default() };
        let (mut state, id) = mine(behavior, options);
        if behavior == MineBehavior::WorksEverywhere {
            let place = state.world.next(state.pos(id), Dir::W);
            put_resource(&mut state, place, ResourceKind::Nothing, 0);
        }
        supply_all(&mut state, id, 40);
        staff(&mut state, id);
        let mut made = Vec::new();
        for _ in 0..60 {
            made.push(next_ware(&mut state, id, 1300).1);
            clear_flag(&mut state, id);
        }
        let ore = made.iter().filter(|&&g| g == Good::IronOre).count();
        if behavior == MineBehavior::SlowExhaustion {
            // One or two of twenty units are left: a tenth of the usual, and coal instead.
            assert!((1..15).contains(&ore), "{ore}");
            assert!(made.iter().all(|&g| g == Good::IronOre || g == Good::Coal));
            assert_eq!(state.productivity(id), 5);
        } else {
            assert_eq!(ore, 60);
            assert_eq!(state.productivity(id), 100);
        }
    }
}

#[test]
fn wells_and_water() {
    for (water, buckets) in [(Water::Inexhaustible, 3), (Water::Exhaustible, 2)] {
        let (mut state, id) = workshop(BuildingType::Well, Options { water, ..Options::default() });
        let p = state.pos(id);
        put_resource(&mut state, p, ResourceKind::Water, 2);
        staff(&mut state, id);
        assert_eq!(next_ware(&mut state, id, 700), (600, Good::Water));
        run(&mut state, 1400);
        assert_eq!(at_flag(&state, id).len(), buckets);
        let dry = messages(&state).contains(&Message::Exhausted(BuildingType::Well));
        assert_eq!(dry, water == Water::Exhaustible);
    }
}

#[test]
fn exhausted_buildings_can_come_down_by_themselves() {
    let options = Options { water: Water::Exhaustible, demolish_exhausted: true, ..Options::default() };
    let (mut state, id) = workshop(BuildingType::Well, options);
    let p = state.pos(id);
    put_resource(&mut state, p, ResourceKind::Water, 1);
    let worker = staff(&mut state, id);
    run(&mut state, 600);
    assert!(state.exists(id));
    run(&mut state, 40);
    assert!(!state.exists(id));
    assert!(matches!(state.get(state.object_at(p).unwrap()).kind, Kind::Fire(_)));
    assert_eq!(state.fig(worker).phase, Phase::Wander);
}

// Outside

/// A node a few steps to the right of the building's flag.
fn beside(state: &State, building: ObjId, steps: u16) -> Pt {
    right(state.flag_place(building), steps)
}

/// Out of the door, there, back.
fn trip(job: Job, steps: u32) -> u32 {
    let info = job.info();
    info.wait1 + STEP_FRAMES + steps * STEP_FRAMES + info.work + steps * STEP_FRAMES
}

#[test]
fn woodcutters_fell_grown_trees() {
    let (mut state, id) = usual_options(BuildingType::Woodcutter);
    let place = beside(&state, id, 3);
    let tree = state.plant_tree(place, 0, 3);
    let (young, pineapple) = (beside(&state, id, 5), state.world.next(place, Dir::SW));
    state.plant_tree(young, 0, 2);
    // Pineapples give no wood.
    state.plant_tree(pineapple, 5, 3);
    let worker = staff(&mut state, id);
    run(&mut state, Job::Woodcutter.info().wait1 + 1);
    assert!(state.world.reserved(place));
    let there = run_until(&mut state, 200, |s| state_of(s, worker) == WorkState::Working);
    assert_eq!(there, 4 * STEP_FRAMES - 1);
    let look = state.figure_look(worker).unwrap();
    assert_eq!((look.inside, look.doing.unwrap().act, look.doing.unwrap().length), (false, Act::Chop, 148));
    assert!(state.building_look(id).unwrap().working && state.building_look(id).unwrap().work.is_none());
    // The tree lies when he goes away with the wood.
    run(&mut state, 147);
    assert!(matches!(&state.get(tree).kind, Kind::Tree(t) if t.state == TreeState::Fallen));
    run(&mut state, 1);
    assert_eq!(state.figure_look(worker).unwrap().carries, Some(Good::Wood));
    let stump = state.object_at(place).unwrap();
    assert!(matches!(&state.get(stump).kind, Kind::Fading(f) if f.trace == Trace::Stump));
    assert!(!state.world.reserved(place));
    assert_eq!(next_ware(&mut state, id, 200), (3 * STEP_FRAMES, Good::Wood));
    assert_eq!(state.now(), trip(Job::Woodcutter, 3));
    // Nothing more to fell.
    run(&mut state, 1000);
    assert!(state.notes.contains(&Note::NothingToDo { player: 0, at: state.pos(id), building: id }));
    assert!(state.notes.contains(&Note::TreeFelled { player: 0, at: place }));
    assert_eq!(at_flag(&state, id).len(), 1);
}

#[test]
fn foresters_plant_woods() {
    let (mut state, id) = usual_options(BuildingType::Forester);
    staff(&mut state, id);
    run(&mut state, 20_000);
    let center = state.pos(id);
    let trees: Vec<Pt> =
        state.objects().filter(|(_, o)| matches!(o.kind, Kind::Tree(_))).map(|(_, o)| o.pos).collect();
    assert!((20..70).contains(&trees.len()), "{} trees", trees.len());
    assert!(trees.iter().all(|&p| state.world.size().distance(p, center) <= 6));
    assert!(state.objects().any(|(_, o)| matches!(&o.kind, Kind::Tree(t) if t.size == 3)));
    assert!(at_flag(&state, id).is_empty());
}

#[test]
fn stonemasons_hew_the_rock_away() {
    let (mut state, id) = usual_options(BuildingType::Quarry);
    let place = beside(&state, id, 2);
    state.place(place, Kind::Granite(Granite { kind: 0, size: 1 }));
    staff(&mut state, id);
    assert_eq!(next_ware(&mut state, id, 1200), (trip(Job::Stonemason, 2), Good::Stones));
    assert!(state.object_at(place).is_some());
    next_ware(&mut state, id, 1200);
    assert!(state.object_at(place).is_none());
    assert!(!messages(&state).contains(&Message::Exhausted(BuildingType::Quarry)));
    run(&mut state, 1000);
    assert!(messages(&state).contains(&Message::Exhausted(BuildingType::Quarry)));
}

#[test]
fn fishers_and_their_luck() {
    for (endless, amount) in [(false, 3), (true, 3)] {
        let (mut state, id) = workshop(BuildingType::Fishery, Options { endless_fish: endless, ..Options::default() });
        let water = beside(&state, id, 3);
        put_resource(&mut state, water, ResourceKind::Fish, amount);
        let worker = staff(&mut state, id);
        let mut casts = 0;
        while casts < 12 && !state.usual(id).exhausted {
            run_until(&mut state, 3000, |s| state_of(s, worker) == WorkState::Working || s.usual(id).exhausted);
            if state.usual(id).exhausted {
                break;
            }
            casts += 1;
            let (look, p) = (state.figure_look(worker).unwrap(), state.pos(worker));
            assert_eq!(state.world.next(p, look.dir), water, "he looks at the fish");
            let Act::Fish { caught } = look.doing.unwrap().act else { panic!("{look:?}") };
            run(&mut state, 129);
            assert_eq!(state.figure_look(worker).unwrap().carries.is_some(), caught);
            clear_flag(&mut state, id);
        }
        let caught = produced(&state, Good::Fish);
        run(&mut state, 1000);
        if endless {
            assert_eq!(casts, 12);
            // 70 percent.
            assert!((5..=12).contains(&caught), "{caught} of {casts}");
            assert_eq!(state.world.land.resource(water).amount, amount);
        } else {
            assert_eq!(state.world.land.resource(water).amount, 0);
            assert!(messages(&state).contains(&Message::Exhausted(BuildingType::Fishery)));
            assert_eq!(produced(&state, Good::Fish), 3);
        }
    }
}

#[test]
fn farmers_sow_and_reap() {
    let (mut state, id) = usual_options(BuildingType::Farm);
    let worker = staff(&mut state, id);
    run_until(&mut state, 300, |s| state_of(s, worker) == WorkState::Working);
    assert_eq!(state.figure_look(worker).unwrap().doing.unwrap().act, Act::Sow);
    let field = state.pos(worker);
    run(&mut state, 117);
    assert!(matches!(&state.get(state.object_at(field).unwrap()).kind, Kind::Field(f) if f.crop == Crop::Corn));
    let (frames, good) = next_ware(&mut state, id, 6000);
    assert_eq!(good, Good::Grain);
    // Not before the first field is ripe.
    assert!((3300..4200).contains(&frames), "{frames}");
    assert!(state.objects().any(|(_, o)| matches!(&o.kind, Kind::Fading(f) if f.trace == Trace::CutCorn)));
    for (_, object) in state.objects() {
        if let Kind::Field(_) = object.kind {
            assert!(state.world.size().distance(object.pos, state.pos(id)) <= 2);
        }
    }
    run(&mut state, 20_000);
    assert!(produced(&state, Good::Grain) >= 8);
}

#[test]
fn vines_need_wood_and_water() {
    let (mut state, id) = workshop(BuildingType::Vineyard, Options { wine: true, ..Options::default() });
    let worker = staff(&mut state, id);
    run(&mut state, 2000);
    assert_eq!(state.objects().filter(|(_, o)| matches!(o.kind, Kind::Field(_))).count(), 0);
    supply_all(&mut state, id, 1);
    run_until(&mut state, 1000, |s| state_of(s, worker) == WorkState::Working);
    assert_eq!(state.usual(id).goods, [0; 3]);
    assert_eq!(state.figure_look(worker).unwrap().doing.unwrap().act, Act::PlantVine);
    let (_, good) = next_ware(&mut state, id, 6000);
    assert_eq!(good, Good::Grapes);
}

#[test]
fn a_charburner_builds_a_pile() {
    let (mut state, id) = workshop(BuildingType::Charburner, Options { charburner: true, ..Options::default() });
    supply_all(&mut state, id, 20);
    staff(&mut state, id);
    let state_of_pile = |s: &State, wanted: PileState| {
        s.objects().any(|(_, o)| matches!(&o.kind, Kind::Pile(p) if p.state == wanted))
    };
    run_until(&mut state, 1000, |s| state_of_pile(s, PileState::Wood));
    run_until(&mut state, 8000, |s| state_of_pile(s, PileState::Smoldering));
    // Eleven visits after the first, one wood and one grain each.
    assert!(state.usual(id).goods[..2].iter().all(|&n| n <= 8), "{:?}", state.usual(id).goods);
    let smoldering = run_until(&mut state, 5000, |s| state_of_pile(s, PileState::RemoveCover));
    assert_eq!(smoldering, 3000);
    let (_, good) = next_ware(&mut state, id, 8000);
    assert_eq!(good, Good::Coal);
    for _ in 0..5 {
        next_ware(&mut state, id, 8000);
    }
    assert!(state.objects().any(|(_, o)| matches!(&o.kind, Kind::Fading(f) if f.trace == Trace::Ashes)));
}

// Animals

fn animals(state: &State) -> usize {
    state.objects().filter(|(_, o)| matches!(o.kind, Kind::Animal(_))).count()
}

#[test]
fn hunters_bring_meat() {
    let (mut state, id) = usual_options(BuildingType::Hunter);
    let worker = staff(&mut state, id);
    for round in 0..5 {
        let p = beside(&state, id, 6 + round);
        state.spawn_animal(p, Species::Deer);
        let mut acts = Vec::new();
        let mut frames = 0;
        while at_flag(&state, id).len() == usize::from(round) {
            run(&mut state, 1);
            frames += 1;
            assert!(frames < 6000, "round {round}: {:?} {acts:?}", state_of(&state, worker));
            if let Some(doing) = state.figure_look(worker).unwrap().doing
                && acts.last() != Some(&doing.act)
            {
                acts.push(doing.act);
            }
        }
        acts.retain(|&a| a != Act::Aim);
        assert_eq!(acts, [Act::Shoot, Act::Gut], "round {round}");
        assert_eq!(animals(&state), 0);
    }
    assert!(at_flag(&state, id).iter().all(|&g| g == Good::Meat));
}

/// The animal goes home alive when the hunter loses his hut on the way.
#[test]
fn an_animal_is_free_again() {
    let (mut state, id) = usual_options(BuildingType::Hunter);
    staff(&mut state, id);
    let p = beside(&state, id, 9);
    let animal = state.spawn_animal(p, Species::Fox);
    run(&mut state, 301);
    assert!(!state.can_be_hunted(animal));
    let at = state.pos(id);
    order(&mut state, Command::DestroyBuilding { at }).unwrap();
    assert!(state.can_be_hunted(animal));
    run(&mut state, 2000);
}

#[test]
fn a_skinner_takes_what_hunters_leave() {
    let options = Options { leather: true, ..Options::default() };
    let (mut state, id) = workshop(BuildingType::Skinner, options);
    let worker = staff(&mut state, id);
    let p = beside(&state, id, 2);
    let animal = state.spawn_animal(p, Species::Stag);
    run(&mut state, 60);
    // Shot by somebody who does not come for it.
    state.stop_walk_timer(animal);
    if state.walk(animal).moving {
        state.finish_step(animal);
    }
    state.shoot_animal(animal);
    assert_eq!(state.animal(animal).state, AnimalState::Dead);
    let (_, good) = next_ware(&mut state, id, 600);
    assert_eq!(good, Good::Skins);
    assert_eq!(animals(&state), 0);
    assert_eq!(state_of(&state, worker), WorkState::EnterBuilding);
}

// Interrupted

/// The house goes at any moment of the work: nothing stays reserved, nobody is forgotten.
fn burns_at_any_time(trades: &[BuildingType]) {
    use BuildingType as B;
    let options = Options { wine: true, leather: true, charburner: true, ..Options::default() };
    for &typ in trades {
        for moment in (0..1500).step_by(37) {
            let (mut state, id) = workshop(typ, options.clone());
            for steps in 2..4 {
                let p = beside(&state, id, 2 * steps);
                match typ {
                    B::Woodcutter => _ = state.plant_tree(p, 1, 3),
                    B::Quarry => _ = state.place(p, Kind::Granite(Granite { kind: 0, size: 0 })),
                    B::Fishery => put_resource(&mut state, p, ResourceKind::Fish, 1),
                    B::Hunter => _ = state.spawn_animal(p, Species::Deer),
                    B::Farm => {
                        let field = state.sow_field(p, Crop::Corn);
                        let Kind::Field(field) = &mut state.get_mut(field).kind else { panic!() };
                        (field.size, field.state) = (3, FieldState::Ripe);
                    }
                    _ => {}
                }
            }
            if !typ.info().goods.is_empty() {
                supply_all(&mut state, id, 1);
            }
            staff(&mut state, id);
            for _ in 0..moment {
                state.step();
            }
            assert_eq!(state.check(), Vec::<String>::new(), "{typ:?} {moment}");
            let at = state.pos(id);
            order(&mut state, Command::DestroyBuilding { at }).unwrap();
            assert_eq!(state.check(), Vec::<String>::new(), "{typ:?} {moment}");
            for _ in 0..300 {
                state.step();
            }
            assert_eq!(state.check(), Vec::<String>::new(), "{typ:?} {moment}");
        }
    }
}

#[test]
fn houses_in_the_woods_burn() {
    burns_at_any_time(&[BuildingType::Woodcutter, BuildingType::Forester, BuildingType::Quarry]);
}

#[test]
fn houses_of_hunters_and_fishers_burn() {
    burns_at_any_time(&[BuildingType::Hunter, BuildingType::Skinner, BuildingType::Fishery]);
}

#[test]
fn farms_burn() {
    burns_at_any_time(&[BuildingType::Farm, BuildingType::Vineyard, BuildingType::Charburner]);
}

#[test]
fn workshops_burn() {
    use BuildingType as B;
    burns_at_any_time(&[B::Sawmill, B::DonkeyBreeder, B::LookoutTower, B::Metalworks]);
}

// At flags

/// A headquarters with people, a flag on the end of a road.
fn outpost(job: Job, options: Options) -> (State, Pt, ObjId) {
    let (mut state, hq) = one_player(64, 64);
    state.settings.options = options;
    let home = state.warehouse_at(hq).unwrap();
    state.add_to_stock(home, &[], &[(job, 1), (Job::Helper, 5)]);
    let door = state.world.next(hq, Dir::SE);
    road(&mut state, door, Dir::E, 5).unwrap();
    (state, right(door, 5), home)
}

fn signs(state: &State) -> Vec<(Pt, Resource)> {
    let sign = |o: &crate::object::Object| if let Kind::Sign(_, r) = &o.kind { Some((o.pos, *r)) } else { None };
    state.objects().filter_map(|(_, o)| sign(o)).collect()
}

#[test]
fn geologists_put_up_signs() {
    let (mut state, flag, home) = outpost(Job::Geologist, Options::default());
    let size = state.world.size();
    for p in std::iter::once(flag).chain(size.around(flag, 12)) {
        let kind = if p.x >= flag.x { ResourceKind::Coal } else { ResourceKind::Fish };
        put_resource(&mut state, p, kind, 1 + (p.x % 10) as u8);
    }
    order(&mut state, Command::CallSpecialist { flag, job: Job::Geologist }).unwrap();
    run_until(&mut state, 1000, |s| s.warehouse(home).people(Job::Geologist) == 0);
    let geologist = state.players[0].flag_workers[0];
    let mut acts = [0; 2];
    let mut last = None;
    let frames = 12_000;
    for _ in 0..frames {
        run(&mut state, 1);
        let act = state.figure_look(geologist).and_then(|l| l.doing).map(|d| d.act);
        if act != last {
            acts[0] += u32::from(act == Some(Act::Dig));
            acts[1] += u32::from(act == Some(Act::Cheer));
            last = act;
        }
        if state.warehouse(home).people(Job::Geologist) == 1 {
            break;
        }
    }
    assert_eq!(state.warehouse(home).people(Job::Geologist), 1, "he comes home");
    let signs = signs(&state);
    assert_eq!((acts[0], signs.len()), (15, 15));
    let found = signs.iter().filter(|(_, r)| r.amount > 0).count();
    assert_eq!(acts[1] as usize, found);
    for (p, resource) in signs {
        let under = state.world.land.resource(p);
        let expected = if under.kind == ResourceKind::Coal { under } else { Resource::NOTHING };
        assert_eq!(resource, expected);
    }
    let news = messages(&state);
    let coal = news.iter().filter(|m| **m == Message::Found(ResourceKind::Coal)).count();
    assert_eq!(coal, usize::from(found > 0));
    assert!(state.players[0].flag_workers.is_empty());
}

#[test]
fn a_geologist_loses_his_flag_at_any_time() {
    for moment in (100..2500).step_by(83) {
        let (mut state, flag, _) = outpost(Job::Geologist, Options::default());
        order(&mut state, Command::CallSpecialist { flag, job: Job::Geologist }).unwrap();
        for _ in 0..moment {
            state.step();
        }
        order(&mut state, Command::DestroyFlag { at: flag }).unwrap();
        run(&mut state, 400);
        assert!(state.players[0].flag_workers.is_empty());
    }
}

#[test]
fn scouts_see_new_land() {
    let (mut state, flag, home) = outpost(Job::Scout, Options::default());
    let seen = |s: &State| s.world.size().points().filter(|&p| *s.fog_with_allies(p, 0) != Fog::Unseen).count();
    let before = seen(&state);
    order(&mut state, Command::CallSpecialist { flag, job: Job::Scout }).unwrap();
    run_until(&mut state, 1000, |s| s.warehouse(home).people(Job::Scout) == 0);
    let frames = run_until(&mut state, 6000, |s| s.warehouse(home).people(Job::Scout) == 1);
    assert!(frames > 80 * STEP_FRAMES, "{frames}");
    assert!(seen(&state) > before + 60, "{before} then {}", seen(&state));
}

#[test]
fn a_lookout_tower_sees_far() {
    let (mut state, id) = usual_options(BuildingType::LookoutTower);
    let p = state.pos(id);
    let far = right(p, 18);
    assert!(!state.sees(far, 0));
    staff(&mut state, id);
    assert!(state.sees(far, 0));
    assert_eq!(state.world.size().distance(p, far), 18);
    const { assert!(SIGHT_LOOKOUT_TOWER >= 18) };
    assert!(messages(&state).contains(&Message::TowerOccupied));
    order(&mut state, Command::DestroyBuilding { at: p }).unwrap();
    run(&mut state, 10);
    assert!(!state.sees(far, 0));
}

/// Production is switched off: he finishes what he has begun and rests.
#[test]
fn work_can_be_stopped() {
    let (mut state, id) = usual_options(BuildingType::Forester);
    let worker = staff(&mut state, id);
    let at = state.pos(id);
    run(&mut state, 310);
    order(&mut state, Command::Production { at, on: false }).unwrap();
    run(&mut state, 2000);
    assert_eq!(state_of(&state, worker), WorkState::WaitForGoods);
    let trees = |s: &State| s.objects().filter(|(_, o)| matches!(o.kind, Kind::Tree(_))).count();
    assert_eq!(trees(&state), 1);
    order(&mut state, Command::Production { at, on: true }).unwrap();
    run(&mut state, 1000);
    assert!(trees(&state) >= 2);
}

// Changed numbers

fn set_numbers(state: &mut State, list: &[(&str, i32)]) {
    let known = crate::numbers::stats();
    for (name, value) in list {
        assert!(known.iter().any(|s| s.name == *name && (s.min..=s.max).contains(value)), "{name} = {value}");
    }
    state.set_numbers(&wusel_stats::Changes(list.iter().map(|&(name, value)| (name.to_owned(), value)).collect()));
}

#[test]
fn changed_work_takes_and_gives_what_the_numbers_say() {
    let (mut state, id) = usual_options(BuildingType::Sawmill);
    let numbers =
        [("sawmill.input.wood", 2), ("sawmill.output", 3), ("sawmill.pause", 500), ("sawmill.time", 1000), ("carpenter.step", 200)];
    set_numbers(&mut state, &numbers);
    supply_all(&mut state, id, 1);
    let worker = staff(&mut state, id);
    assert_eq!(state_of(&state, worker), WorkState::WaitForGoods, "one piece is not enough");
    supply_all(&mut state, id, 4);
    // Pause, work, rest and the step to the flag.
    assert_eq!(next_ware(&mut state, id, 200), (10 + 20 + 5 + 4, Good::Boards));
    assert_eq!(at_flag(&state, id).len(), 3);
    assert_eq!(state.usual(id).goods[0], 3);
    // The next three fit, of those after them two; he keeps the last one.
    next_ware(&mut state, id, 200);
    assert_eq!((at_flag(&state, id).len(), state.usual(id).goods[0]), (6, 1));
    supply_all(&mut state, id, 1);
    run(&mut state, 200);
    assert_eq!((at_flag(&state, id).len(), state.usual(id).goods[0]), (8, 0));
    assert_eq!(state_of(&state, worker), WorkState::WaitForSpace);
    let saved = State::load(&state.save().unwrap()).unwrap();
    assert_eq!(saved.worker(worker).brought, 2);
}

#[test]
fn work_without_goods_orders_none() {
    let (mut state, id) = usual_options(BuildingType::Bakery);
    set_numbers(&mut state, &[("bakery.input.water", 0)]);
    staff(&mut state, id);
    assert_eq!(state.goods_wanted_by(id, Good::Water).missing, 0);
    assert_eq!(state.goods_wanted_by(id, Good::Flour).missing, 6);
    supply(&mut state, id, Good::Flour, 1);
    assert_eq!(next_ware(&mut state, id, 2000).1, Good::Bread);
}

#[test]
fn miners_eat_what_the_numbers_say() {
    let (mut state, id) = usual_options(BuildingType::CoalMine);
    set_numbers(&mut state, &[("coalmine.input.food", 2), ("coalmine.output", 2)]);
    state.world.land.set_resource(state.pos(id), Resource::new(ResourceKind::Coal, 5));
    supply_all(&mut state, id, 1);
    let worker = staff(&mut state, id);
    assert_eq!(state_of(&state, worker), WorkState::WaitForGoods, "one of each is not two of one");
    supply(&mut state, id, Good::Meat, 1);
    next_ware(&mut state, id, 2000);
    assert_eq!(at_flag(&state, id), [Good::Coal, Good::Coal]);
    assert_eq!(state.usual(id).goods, [1, 0, 1]);
}
