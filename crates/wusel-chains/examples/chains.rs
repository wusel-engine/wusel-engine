// SPDX-License-Identifier: GPL-3.0-or-later

//! Prints the houses and chains of a tribe, to check them against the game:
//! `chains s4 0`, `chains s3 5`, `chains s2 2`, `chains s1`, `chains wl 0`.
//! `chains` alone prints the strands of all tribes.

use wusel_chains::{Economy, Item, Recipe, Strand};
use wusel_match::{GameId, Rulebook, files};

fn item(i: &Item) -> String {
    match i {
        Item::Good(n) => n.trim_start_matches("GOOD_").to_lowercase(),
        Item::Unit(n) => format!("<{}>", n.trim_start_matches("SETTLER_").trim_start_matches("VEHICLE_").to_lowercase()),
        Item::Nature(n) => format!("[{}]", n.word()),
        Item::Mana => "MANA".into(),
    }
}

fn recipe(r: &Recipe) -> String {
    let need = |n: &wusel_chains::Need| {
        let any: Vec<String> = n.any.iter().map(|(i, lasts)| if *lasts > 1 { format!("{} (for {lasts})", item(i)) } else { item(i) }).collect();
        format!("{} {}", n.count, any.join(" or "))
    };
    let made = |y: &wusel_chains::Yield| {
        let chance = if y.chance < 100 { format!(" ({} %)", y.chance) } else { String::new() };
        format!("{} {}{chance}", y.count, item(&y.item))
    };
    let needs: Vec<String> = r.needs.iter().map(need).collect();
    let makes: Vec<String> = r.makes.iter().map(made).collect();
    let side = if r.side { ", also here" } else { "" };
    format!("{} => {}  [{:?}, {:.1} s{side}]", needs.join(" + "), makes.join(if r.choice { " | " } else { " + " }), r.how, r.time as f32 / 1000.0)
}

fn strand(e: &Economy, s: &Strand) -> String {
    let step = |s: &wusel_chains::Step| {
        let name = e.houses[s.house].name.trim_start_matches("BUILDING_");
        let name = if s.short { format!("({name})") } else { name.to_owned() };
        s.hands.as_ref().map_or(name.clone(), |i| format!("{name} -{}> ", item(i)))
    };
    s.iter().map(step).collect()
}

fn print(title: &str, e: &Economy, houses: bool) {
    println!("\n=== {title}: {} houses", e.houses.len());
    for h in e.houses.iter().filter(|_| houses) {
        let crew: Vec<String> = h.crew.iter().map(|w| format!("{}x{} {:?}", w.count, w.name, w.tools)).collect();
        println!("{}: {:?} {:?} {} fields, cost {:?}, {} {:?}", h.name, h.ground, h.size, h.fields, h.cost, crew.join(", "), h.facts);
        h.recipes.iter().for_each(|r| println!("    {}", recipe(r)));
    }
    for c in &e.chains {
        println!("{:?}", c.topic);
        c.strands.iter().for_each(|s| println!("    {}", strand(e, s)));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rules = files::folder(GameId::S4).map(|f| wusel_game::rules::Rules::load(&f, false).expect("the rules of Settlers IV"));
    let wl = files::widelands().ok().map(|w| w.data.clone());
    let book = Rulebook { s4: rules.map(Into::into), wl };
    let wanted = |game: &str, tribe: &str| args.is_empty() || args[0] == game && args.get(1).is_none_or(|t| t == tribe);
    for tribe in wusel_chains::tribes(&book) {
        let game = format!("{:?}", tribe.game).to_lowercase();
        if wanted(&game, &tribe.number.to_string()) {
            let e = wusel_chains::usual(&book, tribe).expect("an economy");
            print(&format!("{game} {}", tribe.number), &e, !args.is_empty());
        }
    }
}
