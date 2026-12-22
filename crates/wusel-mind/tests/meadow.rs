// SPDX-License-Identifier: GPL-3.0-or-later

//! A mind in another game: Settlers II on a small meadow made here, with the simplest eyes and
//! hands that can build. It shows that nothing in a mind belongs to one game, and what a new
//! game has to bring.

use std::cell::RefCell;
use wusel_mind::mind::{Aims, Event, Eyes, Hands, Mind, Wish};
use wusel_mind::recipe::Recipe;
use wusel_mind::words::{Act, Ask, Thing, Two, Why};
use wusel_s2::State;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType, Nation};
use wusel_s2::geometry::{Dir, Pt, Size};
use wusel_s2::ground::{Land, S2Ground, Surface};
use wusel_s2::settings::{PlayerSetup, Settings};

const HQ: Pt = Pt { x: 10, y: 24 };
const FRAMES_A_SECOND: u32 = 20;

/// One long road through the headquarters' land with a house at every flag, built at both ends
/// by turns.
struct Street {
    state: State,
    ends: [(Pt, Dir); 2],
}

impl Street {
    fn new() -> Street {
        let land = Land::S2(S2Ground::flat(Size { w: 64, h: 48 }, Surface::MEADOW));
        let mut state = State::new(land, &[PlayerSetup::human(Nation::Romans)], Settings::default()).unwrap();
        state.start(&[Some(HQ)]).unwrap();
        let door = state.world.next(HQ, Dir::SE);
        Street { state, ends: [(door, Dir::E), (door, Dir::W)] }
    }

    fn count(&self, typ: BuildingType) -> usize {
        let (done, sites) = self.state.count_buildings(0, typ);
        done + sites
    }

    fn build(&mut self, building: BuildingType) -> Result<(), Why> {
        let (from, dir) = self.ends[0];
        let end = (0..3).fold(from, |p, _| self.state.world.next(p, dir));
        let at = self.state.world.next(end, Dir::NW);
        // the rules decide, as for a person
        self.state.command(0, &Command::Build { building, at }).map_err(|_| Why::NoPlace)?;
        let road = Command::BuildRoad { from, route: vec![dir; 3], boats: false };
        self.state.command(0, &road).map_err(|_| Why::NoPlace)?;
        self.ends[0].0 = end;
        self.ends.swap(0, 1);
        Ok(())
    }
}

struct Look<'a>(&'a RefCell<Street>);

impl Eyes for Look<'_> {
    fn answer(&mut self, ask: Ask, of: Option<&'static Thing>) -> Option<i64> {
        let street = self.0.borrow();
        let state = &street.state;
        match (ask, of.map(|t| t.s2)) {
            (Ask::Buildings, Some(Two::Building(b))) => Some(state.count_buildings(0, b).0 as i64),
            (Ask::Stock, Some(Two::Good(g))) => Some(state.warehouse(state.warehouse_at(HQ)?).goods(g).into()),
            _ => None,
        }
    }
}

struct Work<'a> {
    street: &'a RefCell<Street>,
    aims: Aims,
    full: Option<&'static Thing>,
}

impl Hands for Work<'_> {
    fn aim(&mut self, aims: &Aims) {
        self.aims = aims.clone();
    }

    fn act(&mut self, wish: &Wish) -> Result<(), Why> {
        match wish.act {
            Act::Expand => self.street.borrow_mut().build(BuildingType::Barracks),
            _ => Err(Why::NotHere),
        }
    }

    fn has_no_place(&self, building: &'static Thing) -> bool {
        self.full == Some(building)
    }
}

impl Work<'_> {
    /// One house after the other, the most important first.
    fn work(&mut self) {
        let mut street = self.street.borrow_mut();
        for &(thing, n) in &self.aims.wants {
            let Two::Building(b) = thing.s2 else { continue };
            if street.count(b) < usize::from(n) {
                self.full = street.build(b).is_err().then_some(thing);
                return;
            }
        }
    }
}

const RECIPE: &str = r#"{
    "id": "mind-street", "name": "Street", "games": ["s2"],
    "plan": [
        { "key": 1, "want": [{ "what": "woodcutter", "count": 2 }] },
        { "key": 2, "want": [{ "what": "forester", "count": 1 }] }
    ],
    "rules": [
        { "when": [{ "ask": "buildings", "of": "forester", "is": "min", "than": 1 }],
          "then": [{ "do": "expand" }], "times": 1 },
        { "when": [{ "ask": "mana", "is": "min", "than": 0 }], "then": [{ "do": "expand" }] }
    ]
}"#;

fn play(minutes: u32) -> (Vec<(u32, Event)>, u64, [usize; 3]) {
    let (recipe, problems) = Recipe::read(RECIPE).unwrap();
    // it says itself what this game does not have
    assert_eq!(problems.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["mana"]);
    let street = RefCell::new(Street::new());
    let mut mind = Mind::new(&recipe, 3, 7, 0);
    let mut hands = Work { street: &street, aims: Aims::default(), full: None };
    let mut log = Vec::new();
    for second in 0..minutes * 60 {
        if mind.think(second, &mut Look(&street), &mut hands) {
            hands.work();
        }
        log.extend(mind.take_log());
        (0..FRAMES_A_SECOND).for_each(|_| street.borrow_mut().state.step());
    }
    let s = street.borrow();
    let houses = [BuildingType::Woodcutter, BuildingType::Forester, BuildingType::Barracks].map(|b| s.count(b));
    (log, s.state.hash(), houses)
}

#[test]
fn the_same_mind_plays_settlers_ii() {
    let (log, hash, houses) = play(20);
    assert_eq!(houses, [2, 1, 1], "{log:?}");
    let of = |e: Event| log.iter().find(|l| l.1 == e).map(|l| l.0);
    let (first, second, rule) = (of(Event::Stage(0)), of(Event::Stage(1)), of(Event::Rule(0)));
    // the second stage waits for the houses of the first, the rule for the forester
    assert!(first < second && second < rule && rule.is_some(), "{log:?}");
    assert_eq!(of(Event::Rule(1)), None, "nobody has mana here");
    assert_eq!((hash, houses), { let again = play(20); (again.1, again.2) }, "and the same again");
}
