// SPDX-License-Identifier: GPL-3.0-or-later

//! A settlement in 3D with the models of the 10th Anniversary (`WUSEL_DATA_S2NG`), the painted ground of
//! The Settlers IV (`WUSEL_DATA`) and the free pictures and plants (`WUSEL_DATA_3D`).

use crate::common::*;
use crate::solid::{differs, hold, options, points_right, sharpest, solid_of, turn};
use crate::table::settlement;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use wusel_input::key::Key;
use wusel_models_s2ng::Tenth;
use wusel_play_s2::{Detail, Solid};
use wusel_view_3d::free::Files;
use wusel_view_3d::view::Sources;

pub fn sources() -> Option<Arc<Sources>> {
    let [tenth, free] = ["WUSEL_DATA_S2NG", "WUSEL_DATA_3D"].map(std::env::var_os);
    let tenth = Tenth::open(tenth?).expect("the game's files");
    let files = Files::folder(free?);
    let houses = tenth.painted(files.clone());
    Some(Sources::new(vec![Box::new(tenth), Box::new(houses)], &folder4()?, files).into())
}

#[test]
fn a_settlement_with_everything_on_it() {
    let Some(sources) = sources() else { return };
    let Some(mut desk) = solid_of(sources, settlement(9000), &[Some(0)], (1600, 1000)) else { return };
    desk.wait(1.0);
    desk.draw("tenth-first");
    points_right(&mut desk, "from above");
    // Building help, names and how far they are
    desk.key(Key::Space);
    desk.hold_key(Key::KeyC, true);
    desk.hold_key(Key::KeyC, false);
    desk.hold_key(Key::KeyS, true);
    desk.hold_key(Key::KeyS, false);
    desk.wait(0.5);
    desk.draw("tenth-marks");
    turn(&mut desk, (160.0, 60.0));
    desk.wait(0.2);
    desk.draw("tenth-turned");
    points_right(&mut desk, "turned");
    turn(&mut desk, (160.0, 160.0));
    desk.wait(0.2);
    desk.draw("tenth-steep");
    turn(&mut desk, (-320.0, -460.0));
    desk.wait(0.2);
    desk.draw("tenth-low");

    // On foot they stand before the headquarters, and do not get into it
    let home = desk.table.place(0).eye.center;
    desk.hold_key(Key::KeyW, true);
    desk.hold_key(Key::KeyW, false);
    desk.wait(1.5);
    let far = |desk: &Desk, from: [f32; 2]| {
        let at = desk.table.place(0).eye.center;
        // (rows of the flat picture are half as high as columns are wide)
        (at[0] - from[0]).hypot((at[1] - from[1]) * 2.0) / 56.0
    };
    let begins = far(&desk, home);
    assert!((0.7..4.0).contains(&begins), "{begins} fields from it");
    desk.draw("tenth-walks");
    let from = desk.table.place(0).eye.center;
    hold(&mut desk, Key::ArrowUp, 3.0);
    let wall = desk.table.place(0).eye.center;
    hold(&mut desk, Key::ArrowUp, 2.0);
    assert_eq!(desk.table.place(0).eye.center, wall, "the wall lets one through");
    assert!(from[1] > wall[1] && wall[1] > home[1], "from {from:?} to {wall:?}, the house is at {home:?}");
    desk.draw("tenth-wall");
    // To where there is room for houses
    turn(&mut desk, (628.0, 40.0));
    hold(&mut desk, Key::ArrowUp, 7.0);
    desk.draw("tenth-meadow");
    desk.table.set_options(&desk.gpu, options(false));
    desk.wait(0.5);
    assert_eq!(desk.table.solid(), Solid::Off);
    desk.draw("tenth-flat");
}

/// As in the flat picture one gets at a flag or a mark through the house before it, and else at the house.
#[test]
fn flags_behind_houses_are_pointed_at() {
    let Some(sources) = sources() else { return };
    let state = settlement(9000);
    let homes: Vec<_> = state.world.size().points().filter(|p| state.building_at(*p).is_some()).collect();
    let flags: Vec<_> = state.world.size().points().filter(|p| state.flag_at(*p).is_some()).collect();
    let Some(mut desk) = solid_of(sources, state, &[Some(0)], (1600, 1000)) else { return };
    // From the north all houses stand before their flags
    turn(&mut desk, (628.0, 0.0));
    desk.wait(0.2);
    desk.draw("tenth-north");
    let inside = |(x, y): (f32, f32)| (60.0..1540.0).contains(&x) && (60.0..900.0).contains(&y);
    let node = |desk: &mut Desk, at| {
        desk.mouse(at);
        let there = desk.table.place(0).node(desk.table.shared());
        (there.x, there.y)
    };
    let seen: Vec<_> = flags.iter().map(|p| (*p, desk.at_node(0, *p))).filter(|(_, at)| inside(*at)).collect();
    assert!(seen.len() > 5, "{} flags", seen.len());
    for (p, at) in seen {
        assert_eq!(node(&mut desk, at), (p.x, p.y), "a flag");
    }
    // Their roofs are still theirs, if nothing is there behind them
    let roofs: Vec<_> = homes.iter().map(|p| (*p, desk.at_node(0, *p))).filter(|(_, at)| inside(*at)).collect();
    let mut many = 0;
    for (p, (x, y)) in &roofs {
        many += usize::from(node(&mut desk, (*x, *y - 40.0)) == (p.x, p.y));
    }
    let all = roofs.len();
    assert!(all > 3 && many * 2 > all, "{many} of {all} roofs");
}

/// There can be more or less to be seen without all of it being loaded again, if what is there is fine enough. Then it
/// looks as if it had been loaded like that.
#[test]
fn coarser_ones_need_not_be_loaded_again() {
    let (Some(sources), Some(gpu), Some(folder)) = (sources(), gpu(), folders().into_iter().next()) else { return };
    let look = |levels: [usize; 3]| {
        let mut desk = Desk::new(gpu.clone(), folder.clone(), settlement(9000), &[Some(0)], options(true), (1200, 800));
        let (asked, sources) = (Arc::new(AtomicUsize::new(0)), sources.clone());
        let count = asked.clone();
        desk.table.set_solid(Some(Arc::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
            Ok(sources.clone())
        })));
        levels.map(|level| {
            desk.table.set_solid_detail(Detail { wanted: Some(level), known: None, memory: 0 });
            desk.table.finish_solid(&desk.gpu, &desk.state);
            assert_eq!(desk.table.solid(), Solid::On);
            (sharpest(&mut desk, &format!("tenth-{}-{level}", levels[0])), asked.load(Ordering::Relaxed))
        })
    };
    let [fine, less, again] = look([0, 2, 0]);
    let [coarse, least, back] = look([2, 3, 2]);
    assert_eq!([&fine, &less, &again, &coarse, &least, &back].map(|p| p.1), [1; 6], "it was loaded again");
    for (what, a, b) in [("as it was", &fine, &again), ("coarser", &less, &coarse), ("coarser and back", &back, &coarse)] {
        let other = differs(&a.0, &b.0);
        assert!(other < 0.03, "{what}: {other} are others");
    }
    assert_eq!(look([1, 0, 1]).map(|p| p.1), [1, 2, 2], "finer ones are");
}
