// SPDX-License-Identifier: GPL-3.0-or-later

//! Lists what stands for Widelands' buildings, people and wares in the pictures of Settlers II:
//! `stand-ins <data folder>`. Whoever draws something new finds here what is missing. Where there is
//! a drawing of ours, the rest is for looks without it, and for people at work outside.

use anyhow::{Context, Result};
use wusel_drawings::wares::Ware;
use wusel_formats_wl::{Files, Options, load};
use wusel_view_wl::second::equals::{self, Equal, Heap, Who};

fn main() -> Result<()> {
    let folder = std::env::args().nth(1).context("stand-ins <data folder>")?;
    let mut files = Files::new();
    files.mount("", folder.as_ref())?;
    let data = load(&files, &[], &Options::default())?;
    let split = |name: &str| {
        let parts = name.split_once('_').filter(|(tribe, _)| data.tribes.iter().any(|t| t.name == *tribe));
        parts.map(|(a, b)| (a.to_string(), b.to_string()))
    };
    let mut counts = [[0; 4]; 3];
    let mut count = |of: usize, how: usize| counts[of][how] += 1;

    println!("### Buildings\n\n| Tribe | Building | Size | Looks like | With | Our drawing | Why |\n|---|---|---|---|---|---|---|");
    for t in &data.tribes {
        for b in &data.buildings {
            let Some((tribe, name)) = split(&b.object.name).filter(|s| s.0 == t.name) else { continue };
            let Some(size) = b.size else { continue };
            let equal = equals::building(&tribe, &name);
            let Some(house) = equal.thing() else {
                count(0, 2);
                println!("| {tribe} | {name} | {size:?} | Widelands' own picture | | | {} |", equal.why());
                continue;
            };
            if matches!(equal, Equal::Same(_)) {
                count(0, 0);
                continue;
            }
            count(0, if house.own.is_some() { 3 } else { 1 });
            let heap = match house.heap {
                Heap::Nothing => String::new(),
                Heap::Ware(name) => name.replace('_', " "),
                Heap::Dug(name) => format!("{}, pick", name.replace('_', " ")),
                Heap::Good(good) => format!("{good:?}"),
            };
            // (taken as soon as there is one in the manner of the people)
            let own = house.own.map(|own| format!("{own:?}")).unwrap_or_default();
            println!("| {tribe} | {name} | {size:?} | {:?} | {heap} | {own} | {} |", house.like, equal.why());
        }
    }

    println!("\n### People\n\n| Worker | Tribes | Looks like | Our drawing | Why |\n|---|---|---|---|---|");
    let mut done: Vec<String> = Vec::new();
    for w in &data.workers {
        let Some((_, name)) = split(&w.object.name) else { continue };
        if done.contains(&name) {
            continue;
        }
        let tribes = data.workers.iter().filter_map(|w| split(&w.object.name)).filter(|s| s.1 == name).map(|s| s.0);
        let tribes: Vec<String> = tribes.collect();
        let equal = equals::worker(&name);
        done.push(name.clone());
        let who = match equal.thing() {
            Some(Who::Worker(job)) => format!("{job:?}"),
            Some(other) => format!("{other:?}"),
            None => "Widelands' own picture".into(),
        };
        match equal {
            Equal::Same(_) => count(1, 0),
            _ => {
                let own = equals::clothes(&name).map(|c| format!("{c:?}"));
                count(1, if own.is_some() { 3 } else { 1 + usize::from(who.starts_with("Widelands")) });
                println!("| {name} | {} | {who} | {} | {} |", tribes.join(", "), own.unwrap_or_default(), equal.why());
            }
        }
    }

    println!("\n### On the land\n");
    let mut own: Vec<(&str, Vec<&str>)> = Vec::new();
    for i in &data.immovables {
        let equal = equals::immovable(&i.object.name);
        if equal.thing().is_none() {
            match own.iter_mut().find(|(why, _)| *why == equal.why()) {
                Some((_, names)) => names.push(&i.object.name),
                None => own.push((equal.why(), vec![&i.object.name])),
            }
        }
    }
    for (why, names) in own {
        println!("Widelands' own picture ({why}): {}\n", names.join(", "));
    }

    println!("### Wares\n\n| Ware | Looks like | Why |\n|---|---|---|");
    for w in &data.wares {
        let equal = equals::ware(&w.object.name);
        match (equal, equal.thing()) {
            (Equal::Same(_), _) => count(2, 0),
            (_, Some(good)) => {
                count(2, 1);
                println!("| {} | {good:?} | {} |", w.object.name, equal.why());
            }
            (_, None) if Ware::of_widelands(&w.object.name).is_some() => {
                count(2, 3);
                println!("| {} | our drawing | {} |", w.object.name, equal.why());
            }
            (_, None) => {
                count(2, 2);
                println!("| {} | Widelands' own picture | {} |", w.object.name, equal.why());
            }
        }
    }
    for (what, [same, near, none, drawn]) in ["buildings", "people", "wares"].into_iter().zip(counts) {
        println!("\n{what}: {same} the same, {drawn} drawn by us, {near} with a stand-in, {none} with Widelands' own picture");
    }
    Ok(())
}
