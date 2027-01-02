// SPDX-License-Identifier: GPL-3.0-or-later

//! What The Settlers IV asks for in 3D. Without a model it would be a hole in somebody's match, and the view says so
//! only in its log.

use std::collections::BTreeSet;
use wusel_models_s2ng::Tenth;
use wusel_view_3d::fourth::{machines, names, words};
use wusel_view_3d::free::Files;
use wusel_view_3d::set::{On, Thing};
use wusel_view_3d::terms::{Folk, House, Ware, Who};
use wusel_view_3d::view::Sources;

#[test]
fn everything_of_the_fourth_game_has_a_model() {
    let folders = ["WUSEL_DATA_S2NG", "WUSEL_DATA", "WUSEL_DATA_3D"].map(std::env::var_os);
    let [Some(tenth), Some(fourth), Some(free)] = folders else { return };
    let files = Files::folder(free);
    let tenth = Tenth::open(tenth).unwrap();
    let ours = tenth.painted(files.clone());
    let sets = Sources::new(vec![Box::new(tenth), Box::new(ours)], std::path::Path::new(&fourth), files).sets;
    let mut without = Vec::new();
    for name in names(0..5, 1..=290) {
        if sets.thing(Thing::Named(name)).unwrap().is_none() {
            without.push(name.to_string());
        }
    }
    let folks: Vec<Folk> = (0..5).map(words::folk).collect();
    let beasts = words::beasts().into_iter().map(Who::Beast);
    without.extend(beasts.chain(machines(&folks).into_iter().map(Who::Machine)).filter(|who| sets.body(*who).is_none()).map(|who| format!("{who:?}")));
    let played = [Folk::Roman, Folk::African, Folk::Chinese];
    let mut similar = BTreeSet::new();
    for folk in played {
        for kind in 1..=66 {
            let Some(trade) = words::trade(kind) else { continue };
            if sets.body(Who::Person(folk, trade)).is_none() {
                without.push(format!("{folk:?} {trade:?}"));
            }
        }
        for house in words::houses() {
            match sets.house(folk, house).unwrap() {
                // (the castle is the headquarters of these peoples)
                Some((_, shown, _)) if shown != house && (house, shown) != (House::Castle, House::Headquarters) => _ = similar.insert((folk, house, shown)),
                Some(_) => {}
                None => without.push(format!("{folk:?} {house:?}")),
            }
        }
        without.extend(sets.ship_site(folk).unwrap().is_none().then(|| format!("ship of {folk:?} being built")));
    }
    for on in [On::Ground, On::Back] {
        let there = sets.wares(on, false).unwrap();
        let goods: BTreeSet<Ware> = (1..=42).filter_map(words::ware).collect();
        without.extend(goods.iter().filter(|w| !there.contains_key(w)).map(|w| format!("{w:?} {on:?}")));
    }
    assert!(without.is_empty(), "no model: {without:#?}");
    assert!(similar.is_empty(), "shown by another house: {similar:#?}");
}
