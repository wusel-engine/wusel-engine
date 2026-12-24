// SPDX-License-Identifier: GPL-3.0-or-later

//! Missions: the tables, every kind of event in small worlds, and with the game's files
//! (`WUSEL_DATA_S2`) every event of every mission.

use super::*;
use crate::campaign::{
    self, Event, Mission, MissionId, Outcome, Page, PageKind, Preset, Progress, TextFile, TextId, Trigger,
};
use crate::campaign::Trigger::{AllLand, Built, Contact, Explored, Found, Occupied, Stock};
use crate::data::{Good, Job};
use crate::ground::{Ground, Resource, ResourceKind};
use crate::nature::{Decoration, Picture};
use crate::notes::Note;
use crate::object::Kind;
use crate::settings::Exploration;
use std::collections::BTreeSet;

type B = BuildingType;

// Small worlds with scripts of their own

const fn event(id: u8, when: &'static [Trigger]) -> Event {
    Event { id, after: None, when, text: Some(id as u16 * 2), hint: false, allows: &[], task: None, wins: false }
}

/// A mission nobody finds by its number, so that only the test plays it.
fn script(events: &'static [Event]) -> Mission {
    Mission {
        id: MissionId { campaign: campaign::Campaign::Roman, number: 200 },
        name: "test",
        map: "",
        seats: &[],
        forbidden: &[B::Forester, B::Well, B::Farm],
        animals: &[],
        gate: None,
        barriers: &[],
        tent: false,
        events,
    }
}

/// The pages of the next frame.
fn turn(state: &mut State, mission: &Mission) -> Vec<Page> {
    run(state, 1);
    state.play_mission(mission);
    let page = |note| if let Note::Mission(page) = note { Some(page) } else { None };
    state.take_notes().into_iter().filter_map(page).collect()
}

fn ids(pages: &[Page]) -> Vec<u16> {
    pages.iter().map(|p| p.text.unwrap().number / 2).collect()
}

fn progress(state: &State) -> &Progress {
    state.mission.as_ref().unwrap()
}

/// As in a mission: what was seen stays visible, and nobody has seen anything before.
fn unexplored(players: usize) -> State {
    let setup = vec![PlayerSetup::human(Nation::Romans); players];
    let land = Land::S2(S2Ground::flat(Size::new(64, 40), Surface::MEADOW));
    let settings = Settings { exploration: Exploration::Classic, ..Settings::default() };
    let mut state = State::new(land, &setup, settings).unwrap();
    for p in state.world.size().points() {
        state.update_quality(p);
    }
    state
}

#[test]
fn events_follow_each_other() {
    const EVENTS: &[Event] = &[
        event(1, &[]),
        Event { after: Some(1), allows: &[B::Forester], ..event(2, &[Built(B::Woodcutter), Built(B::Quarry)]) },
        Event { after: Some(2), ..event(3, &[Built(B::Woodcutter)]) },
        event(4, &[Built(B::Quarry)]),
    ];
    let mission = script(EVENTS);
    let (mut state, hq) = one_player(40, 32);
    state.begin_mission(&mission);

    let first = turn(&mut state, &mission);
    assert_eq!(ids(&first), [1]);
    assert_eq!((first[0].kind, first[0].frame, first[0].at), (PageKind::Briefing, 1, None));
    assert_eq!(turn(&mut state, &mission), []);

    // Forbidden until the event that needs both. It need not be both at once.
    let free = right(hq, 5);
    let forester = Command::Build { building: B::Forester, at: free };
    assert_eq!(order(&mut state, forester.clone()), Err(Refused::Forbidden));
    let hut = put(&mut state, 0, B::Woodcutter, Pt::new(hq.x - 5, hq.y));
    assert_eq!(turn(&mut state, &mission), []);
    state.destroy(hut);
    assert_eq!(turn(&mut state, &mission), []);
    // A site is no building yet.
    order(&mut state, Command::Build { building: B::Quarry, at: Pt::new(hq.x - 5, hq.y - 4) }).unwrap();
    assert_eq!(turn(&mut state, &mission), []);
    put(&mut state, 0, B::Quarry, Pt::new(hq.x, hq.y + 5));
    let both = turn(&mut state, &mission);
    assert_eq!(ids(&both), [2, 4]);
    assert_eq!((both[0].kind, both[0].allows), (PageKind::Event, &[B::Forester][..]));
    assert_eq!(state.players[0].forbidden, [B::Well, B::Farm]);
    assert_eq!(order(&mut state, forester), Ok(()));

    // The third waits for a woodcutter who stands now.
    assert_eq!(turn(&mut state, &mission), []);
    put(&mut state, 0, B::Woodcutter, Pt::new(hq.x - 5, hq.y));
    assert_eq!(ids(&turn(&mut state, &mission)), [3]);
    assert_eq!(turn(&mut state, &mission), []);
    assert_eq!(progress(&state).history.iter().map(|&(id, _)| id).collect::<Vec<_>>(), [1, 2, 4, 3]);
    assert_eq!(progress(&state).outcome, Outcome::Open);
}

#[test]
fn land_is_seen_and_taken() {
    const EVENTS: &[Event] = &[
        event(1, &[Explored((30, 20))]),
        event(2, &[Occupied((30, 20))]),
        event(3, &[Trigger::Land(300)]),
    ];
    let mission = script(EVENTS);
    let mut state = unexplored(1);
    state.begin_mission(&mission);
    empty_headquarters(&mut state, 0, Pt::new(16, 20));
    assert_eq!(turn(&mut state, &mission), []);
    // A scout comes near.
    state.make_visible_around(Pt::new(28, 20), 3, 0);
    let seen = turn(&mut state, &mission);
    assert_eq!((ids(&seen), seen[0].at), (vec![1], Some(Pt::new(30, 20))));
    // A second building that holds land.
    empty_headquarters(&mut state, 0, Pt::new(32, 20));
    let taken = turn(&mut state, &mission);
    assert_eq!((ids(&taken), taken[0].at), (vec![2, 3], Some(Pt::new(30, 20))));
    assert!(state.players[0].statistics.current[crate::statistics::Stat::Country] >= 300);
}

#[test]
fn two_players_meet() {
    const EVENTS: &[Event] = &[event(1, &[Contact(1)]), event(2, &[Contact(2)])];
    let mission = script(EVENTS);
    let far = [Pt::new(12, 20), Pt::new(52, 20)];
    let start = |players| {
        let mut state = unexplored(players);
        state.begin_mission(&mission);
        for (player, at) in far.into_iter().enumerate() {
            empty_headquarters(&mut state, player as u8, at);
        }
        assert_eq!(turn(&mut state, &mission), []);
        state
    };
    // The human player sees the other's land.
    let mut state = start(2);
    state.make_visible(far[1], 0);
    let met = turn(&mut state, &mission);
    assert_eq!((ids(&met), met[0].at), (vec![1], Some(far[1])));
    // The other one sees his.
    let mut state = start(2);
    state.make_visible(far[0], 1);
    let met = turn(&mut state, &mission);
    assert_eq!((ids(&met), met[0].at), (vec![1], Some(far[0])));
    // The land grows to where he has been before.
    let mut state = start(3);
    let empty = Pt::new(32, 8);
    state.make_visible(empty, 0);
    assert_eq!(turn(&mut state, &mission), []);
    empty_headquarters(&mut state, 2, empty);
    assert_eq!(ids(&turn(&mut state, &mission)), [2]);
    // Two others who meet are none of his business.
    let mut state = start(3);
    empty_headquarters(&mut state, 2, Pt::new(52, 6));
    state.make_visible(far[1], 2);
    assert_eq!(turn(&mut state, &mission), []);
}

#[test]
fn goods_and_ore_are_found() {
    const EVENTS: &[Event] = &[
        event(1, &[Stock(Good::Coins, 2)]),
        event(2, &[Found(ResourceKind::Iron)]),
        event(3, &[Found(ResourceKind::Gold)]),
        // The find is not forgotten.
        Event { after: Some(1), ..event(4, &[Found(ResourceKind::Iron)]) },
    ];
    let mission = script(EVENTS);
    let (mut state, hq) = one_player(40, 32);
    state.begin_mission(&mission);
    let home = state.players[0].warehouses[0];
    state.add_to_stock(home, &[], &[(Job::Geologist, 1)]);
    let flag = state.world.next(hq, Dir::SE);
    for p in state.world.size().around(flag, 12) {
        state.world.land.set_resource(p, Resource::new(ResourceKind::Iron, 5));
    }
    assert_eq!(turn(&mut state, &mission), []);
    order(&mut state, Command::CallSpecialist { flag, job: Job::Geologist }).unwrap();
    let mut pages = Vec::new();
    for _ in 0..6000 {
        pages.extend(turn(&mut state, &mission));
    }
    assert_eq!(ids(&pages), [2]);
    let at = pages[0].at.unwrap();
    assert!(state.world.size().distance(at, flag) <= 12);

    state.add_to_stock(home, &[(Good::Coins, 1)], &[]);
    assert_eq!(turn(&mut state, &mission), []);
    state.add_to_stock(home, &[(Good::Coins, 1)], &[]);
    assert_eq!(ids(&turn(&mut state, &mission)), [1, 4]);
}

#[test]
fn the_gate_opens() {
    const EVENTS: &[Event] = &[
        event(1, &[]),
        Event { wins: true, hint: true, allows: &[B::Well], ..event(9, &[Occupied((20, 20))]) },
        event(2, &[Occupied((28, 20))]),
    ];
    let gate = Pt::new(20, 20);
    let mission = Mission { gate: Some((20, 20)), ..script(EVENTS) };
    let mut state = unexplored(2);
    let picture = Picture { archive: 0, index: 560 };
    state.place(gate, Kind::Decoration(Decoration { picture, size: 1 }));
    let look = |state: &State| match &state.get(state.object_at(gate).unwrap()).kind {
        Kind::Decoration(gate) => gate.picture.index,
        _ => panic!("no gate"),
    };
    state.begin_mission(&mission);
    empty_headquarters(&mut state, 1, Pt::new(52, 20));
    assert_eq!(ids(&turn(&mut state, &mission)), [1]);
    assert_eq!(look(&state), 560);
    empty_headquarters(&mut state, 0, Pt::new(16, 20));
    run(&mut state, 1);
    state.take_notes();
    state.play_mission(&mission);
    let notes = state.take_notes();
    let [Note::Mission(page), Note::NodeChanged { at }, Note::Won { players }] = &notes[..] else {
        panic!("{notes:?}");
    };
    assert_eq!(*players, Players::one(0u8));
    assert_eq!((page.kind, page.at, *at), (PageKind::Won, Some(gate), gate));
    let text = |number| Some(TextId { file: TextFile::Chapter(200), number });
    assert_eq!((page.text, page.hint), (text(18), text(19)));
    assert_eq!(look(&state), 561);
    assert_eq!((progress(&state).outcome, state.decided), (Outcome::Won, true));
    // The match goes on, and what is won stays so.
    empty_headquarters(&mut state, 0, Pt::new(30, 20));
    assert_eq!(ids(&turn(&mut state, &mission)), [2]);
    state.destroy_everything(Some(0));
    assert_eq!(turn(&mut state, &mission), []);
    assert!(state.players[0].defeated);
    assert_eq!(progress(&state).outcome, Outcome::Won);
}

#[test]
fn all_land_belongs_to_one_player() {
    const EVENTS: &[Event] = &[Event { wins: true, ..event(1, &[AllLand]) }];
    let mission = script(EVENTS);
    let mut state = unexplored(3);
    state.begin_mission(&mission);
    // Nobody owns anything: nobody has won.
    assert_eq!(turn(&mut state, &mission), []);
    for (player, x) in [12, 32, 52].into_iter().enumerate() {
        empty_headquarters(&mut state, player as u8, Pt::new(x, 20));
    }
    assert_eq!(turn(&mut state, &mission), []);
    state.destroy_everything(Some(1));
    assert_eq!(turn(&mut state, &mission), []);
    state.destroy_everything(Some(2));
    assert_eq!(turn(&mut state, &mission)[0].kind, PageKind::Won);
}

#[test]
fn without_a_headquarters_the_mission_is_lost() {
    const EVENTS: &[Event] = &[event(1, &[]), Event { wins: true, ..event(2, &[AllLand]) }];
    let mission = script(EVENTS);
    let (mut state, _) = two_players(64, 32);
    state.begin_mission(&mission);
    turn(&mut state, &mission);
    state.destroy_everything(Some(0));
    let end = turn(&mut state, &mission);
    assert_eq!(end.len(), 1);
    assert_eq!((end[0].kind, end[0].text), (PageKind::Lost, None));
    assert_eq!((progress(&state).outcome, state.decided), (Outcome::Lost, true));
    // Nothing more, not even when the others lose too.
    state.destroy_everything(Some(1));
    assert_eq!(turn(&mut state, &mission), []);
    assert_eq!(progress(&state).outcome, Outcome::Lost);
}

#[test]
fn a_saved_mission_goes_on_the_same() {
    const EVENTS: &[Event] = &[
        event(1, &[]),
        event(2, &[Built(B::Woodcutter), Built(B::Quarry)]),
        event(3, &[Contact(1), Found(ResourceKind::Coal)]),
    ];
    let mission = script(EVENTS);
    let (mut state, [hq, other]) = two_players(64, 32);
    state.begin_mission(&mission);
    let before = state.hash();
    turn(&mut state, &mission);
    put(&mut state, 0, B::Quarry, Pt::new(hq.x, hq.y + 5));
    state.mission_found(0, ResourceKind::Coal, hq);
    turn(&mut state, &mission);
    let mut loaded = State::load(&state.save().unwrap()).unwrap();
    assert_ne!(before, state.hash());
    assert_eq!((progress(&loaded), loaded.hash()), (progress(&state), state.hash()));
    for state in [&mut state, &mut loaded] {
        put(state, 0, B::Woodcutter, Pt::new(hq.x - 5, hq.y));
        state.make_visible(other, 0);
        assert_eq!(ids(&turn(state, &mission)), [2, 3]);
    }
    assert_eq!(loaded.hash(), state.hash());
    // What has happened is part of the hash.
    let hash = state.hash();
    state.mission.as_mut().unwrap().history.pop();
    assert_ne!(state.hash(), hash);
}

// The tables

#[test]
fn the_tables_are_sound() {
    assert_eq!(campaign::missions().count(), 19);
    for mission in campaign::missions() {
        let name = format!("{:?}", mission.id);
        assert!(std::ptr::eq(mission.id.mission().unwrap(), mission), "{name}");
        assert!(std::ptr::eq(campaign::find(mission.id.campaign.name(), mission.name).unwrap(), mission), "{name}");
        let events = mission.events;
        let ids: BTreeSet<u8> = events.iter().map(|e| e.id).collect();
        assert_eq!(ids.len(), events.len(), "{name}: every number once");
        assert_eq!(events.iter().filter(|e| e.wins).count(), 1, "{name}: one goal");
        let mut allowed = Vec::new();
        for (i, event) in events.iter().enumerate() {
            assert!(event.when.len() <= 8, "{name}: a bit each");
            assert!(event.after.is_none_or(|id| events[..i].iter().any(|e| e.id == id)), "{name}: {event:?}");
            assert!(event.text.is_some() || !event.hint, "{name}: {event:?}");
            let asked = |n| events[..i].iter().any(|e| e.hint && e.text == Some(n - 1));
            assert!(event.task.is_none_or(asked), "{name}: nobody asks for {event:?}");
            for when in event.when {
                match *when {
                    Contact(player) => assert!((1..mission.seats.len()).contains(&usize::from(player)), "{name}"),
                    Occupied(at) if event.wins => assert_eq!(mission.gate, Some(at), "{name}"),
                    _ => {}
                }
            }
            allowed.extend(event.allows);
        }
        for typ in &allowed {
            assert!(mission.forbidden.contains(typ), "{name}: {typ:?} was allowed before");
            assert_eq!(allowed.iter().filter(|t| *t == typ).count(), 1, "{name}: {typ:?} twice");
        }
        assert!(!mission.forbidden.contains(&B::Headquarters), "{name}");
        for (i, seat) in mission.seats.iter().enumerate() {
            let good = |&f: &u8| usize::from(f) != i && usize::from(f) < mission.seats.len();
            assert!(seat.friends.iter().all(good), "{name}");
            assert_eq!(i == 0, seat.character == campaign::Character::Octavius, "{name}");
        }
    }
    assert!(campaign::find("s2:roman", "11").is_none());
}

// With the game's files

pub(super) fn roots() -> Vec<std::path::PathBuf> {
    let Some(var) = std::env::var_os("WUSEL_DATA_S2") else {
        eprintln!("skipped: WUSEL_DATA_S2 is not set");
        return Vec::new();
    };
    std::env::split_paths(&var).collect()
}

/// Makes a condition come true, whatever it takes.
fn force(state: &mut State, when: Trigger) {
    match when {
        Built(typ) => {
            let size = state.world.size();
            let hq = state.players[0].hq.unwrap();
            let free = |s: &State, p: Pt| {
                let around = std::iter::once(p).chain(size.neighbours(p));
                around.into_iter().all(|q| {
                    s.world.owner(q) == 1 && !s.world.on_road(q) && s.object_at(q).is_none_or(|id| {
                        matches!(s.get(id).kind, Kind::Tree(_) | Kind::Granite(_))
                    })
                })
            };
            let at = size.around(hq, 8).find(|&p| free(state, p)).expect("a free place");
            put(state, 0, typ, at);
        }
        Occupied(at) => {
            state.world.set_owner(at.into(), 1);
        }
        Explored(at) => state.make_visible(at.into(), 0),
        Contact(player) => {
            let there = state.players[usize::from(player)].hq.unwrap();
            state.make_visible(there, 0);
        }
        Trigger::Land(size) => state.change_stat(0, crate::statistics::Stat::Country, size as i32),
        Stock(good, count) => {
            let home = state.players[0].warehouses[0];
            state.add_to_stock(home, &[(good, count)], &[]);
        }
        Found(kind) => state.mission_found(0, kind, Pt::new(1, 1)),
        AllLand => {
            for player in 1..state.players.len() as u8 {
                state.destroy_everything(Some(player));
            }
        }
    }
}

/// Every event of every mission happens when its conditions come true, and not before. At the
/// end the mission is won and every building that is ever allowed can be built.
#[test]
fn every_goal_can_be_reached() {
    for mission in campaign::missions() {
        let name = format!("{:?}", mission.id);
        let paths = roots().into_iter().map(|root| wusel_formats_s2::resolve(&root, mission.map));
        let Some(path) = paths.into_iter().find(|p| p.is_file()) else { continue };
        let map = wusel_formats_s2::Map::open(&path).unwrap();
        let mut state = campaign::start(&map, mission, Preset::Vanilla, 1).unwrap();
        let step = |state: &mut State| {
            state.step();
            let page = |note| if let Note::Mission(page) = note { Some(page) } else { None };
            state.take_notes().into_iter().filter_map(page).collect::<Vec<_>>()
        };
        let first = step(&mut state);
        assert_eq!(first.len(), usize::from(mission.gate.is_some()), "{name}: {first:?}");
        for event in mission.events.iter().filter(|e| !e.when.is_empty()) {
            assert!(!progress(&state).has_happened(event.id), "{name}: {event:?} has happened already");
            for (i, &when) in event.when.iter().enumerate() {
                force(&mut state, when);
                let pages = step(&mut state);
                if i + 1 < event.when.len() {
                    assert_eq!(pages, [], "{name}: {event:?}");
                    let goals = state.mission_goals();
                    let goal = goals.iter().find(|g| g.parts.iter().map(|p| &p.0).eq(event.when)).unwrap();
                    assert_eq!(goal.parts.iter().filter(|(_, done)| *done).count(), i + 1, "{name}");
                } else {
                    // Another event may wait for the same.
                    assert!(progress(&state).has_happened(event.id), "{name}: {event:?}");
                    let page = pages.iter().find(|p| p.text.map(|t| t.number) == event.text).unwrap();
                    assert_eq!(page.allows, event.allows, "{name}");
                    assert_eq!(page.hint.is_some(), event.hint, "{name}");
                }
            }
        }
        assert_eq!(progress(&state).outcome, Outcome::Won, "{name}");
        assert_eq!(state.diary().len(), mission.events.len(), "{name}");
        let goals = state.mission_goals();
        assert!(goals.last().unwrap().main && goals.iter().all(|g| g.done), "{name}: {goals:?}");
        let allowed: Vec<_> = mission.events.iter().flat_map(|e| e.allows).collect();
        for typ in mission.forbidden {
            let open = allowed.contains(&typ);
            assert_eq!(state.players[0].forbidden.contains(typ), !open, "{name}: {typ:?}");
        }
        if let Some(gate) = mission.gate {
            let id = state.object_at(gate.into()).unwrap_or_else(|| panic!("{name}: no gate"));
            let Kind::Decoration(gate) = &state.get(id).kind else { panic!("{name}: no gate") };
            assert_eq!(gate.picture, Picture { archive: 0, index: 561 }, "{name}");
        }
    }
}
