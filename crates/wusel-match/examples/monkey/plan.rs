// SPDX-License-Identifier: GPL-3.0-or-later

//! What is played: everything follows from the seed (and from the games installed).

use crate::dice::Rng;
use std::path::{Path, PathBuf};
use wusel_match::ai::{Cheat, Gift};
use wusel_match::setup::{Device, MapData, Setup, Wish};
use wusel_match::{Changes, GameId, Match, Rulebook, files};
use wusel_options::{Kind, OPTIONS, Scope};

pub struct Plan {
    pub text: String,
    pub game: Match,
    pub book: Rulebook,
    /// Seats of people: the monkeys'. The others belong to computer players.
    pub people: Vec<u8>,
}

/// All files below `folder` with this ending.
fn maps_in(folder: &Path, ending: &str, found: &mut Vec<PathBuf>) {
    let Ok(list) = std::fs::read_dir(folder) else { return };
    let mut list: Vec<PathBuf> = list.flatten().map(|e| e.path()).collect();
    list.sort();
    for p in list {
        // (a map of Widelands can be a folder)
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending)) {
            found.push(p);
        } else if p.is_dir() {
            maps_in(&p, ending, found);
        }
    }
}

pub fn maps(game: GameId) -> Vec<PathBuf> {
    let Some(folder) = files::folder(game) else { return Vec::new() };
    let (places, endings): (&[&str], &[&str]) = match game {
        GameId::S1 => return Vec::new(),
        GameId::S2 => (&["DATA"], &["swd", "wld"]),
        GameId::S3 => (&["Map", "MAP"], &["map"]),
        GameId::S4 => (&["Map"], &["map"]),
        GameId::Wl => (&["maps", "campaigns"], &["wmf"]),
    };
    let mut found = Vec::new();
    for place in places {
        for ending in endings {
            maps_in(&folder.join(place), ending, &mut found);
        }
    }
    found.sort();
    found.dedup();
    found
}

/// A world of the first game: any number, the smaller sizes more often.
fn world(rng: &mut Rng) -> PathBuf {
    let number = wusel_formats_s1::map::MapNumber([rng.next() as u16, rng.next() as u16, rng.next() as u16]);
    let size = 1 + rng.below(8).min(rng.below(8));
    format!("{number}-{size}.s1world").into()
}

/// A map nobody has ever seen, as the menu makes one.
fn generated(rng: &mut Rng, game: GameId, folder: &Path) -> Result<PathBuf, String> {
    use wusel_map::doc::Game;
    use wusel_mapgen::{Recipe, generate, presets, words};
    let of = match game {
        GameId::S2 => Game::S2,
        GameId::S3 => Game::S3,
        _ => Game::S4,
    };
    let seed = words(rng.next());
    let mut recipe = match rng.pick(presets::presets()) {
        Some(p) if rng.percent(50) => p.recipe(of, &seed),
        _ => Recipe::new(of, &seed),
    };
    if rng.percent(60) {
        recipe.surprise(rng.next());
    }
    // the code that people share makes the same map
    let code = recipe.code("0.0.1");
    let (again, _) = Recipe::from_text(&code).map_err(|e| format!("CHECK map code: {e}: {code}"))?;
    let map = generate(&recipe).map_err(|e| format!("CHECK generator: {e}: {code}"))?;
    if again.code("0.0.1") != code {
        return Err(format!("CHECK map code changes: {code}"));
    }
    let bytes = wusel_map::formats::for_playing(&map.doc).map_err(|e| format!("CHECK map file: {e}: {code}"))?;
    let path = folder.join(if of == Game::S2 { "generated.swd" } else { "generated.map" });
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    println!("generated: {code}");
    Ok(path)
}

/// Valid values for some options.
fn options(rng: &mut Rng) -> Vec<(String, i32)> {
    let share = [0, 10, 50, 100][rng.below(4)];
    let mut all = Vec::new();
    for o in OPTIONS.iter().filter(|o| o.scope == Scope::Rule) {
        if !rng.percent(share) {
            continue;
        }
        let value = match o.kind {
            Kind::Switch => rng.below(2) as i32,
            Kind::Choice(words) => rng.below(words.len()) as i32,
            Kind::Amount(a) if rng.percent(80) => match rng.below(4) {
                0 => a.min,
                1 => a.max,
                _ => a.min + rng.below((a.max - a.min + 1) as usize) as i32,
            },
            _ => 0,
        };
        all.push((o.key.to_owned(), o.clean(value)));
    }
    all
}

fn changes(rng: &mut Rng, game: GameId, book: &Rulebook) -> Changes {
    let mut all = Changes::default();
    let share = [2, 10, 100][rng.below(3)];
    for s in &wusel_match::stats::stats(game, book) {
        if rng.percent(share) {
            let value = match rng.below(4) {
                0 => s.min,
                1 => s.max,
                _ => s.min + (rng.next() % (i64::from(s.max) - i64::from(s.min) + 1).max(1) as u64) as i32,
            };
            all.set(s, value);
        }
    }
    all
}

/// Codes people share say the same afterwards.
fn preset_code(options: &[(String, i32)], changes: &[(GameId, Changes)]) -> Result<(), String> {
    let mut p = wusel_options::Preset::own("Monkey \u{202e}ä", 1);
    for (key, v) in options {
        p.set(wusel_options::find(key).ok_or("an option without a name")?, *v);
    }
    for (game, c) in changes {
        p.set_numbers((*game).into(), c.clone());
    }
    let text = p.to_text("0.0.1");
    let (again, report) = wusel_options::text::from_text(&text).map_err(|e| format!("CHECK preset code: {e}: {text}"))?;
    let same = OPTIONS.iter().filter(|o| o.in_presets()).all(|o| p.value(o) == again.value(o))
        && changes.iter().all(|(g, c)| again.numbers((*g).into()) == c);
    if same && report.unknown.is_empty() { Ok(()) } else { Err(format!("CHECK preset code changes: {report:?} {text}")) }
}

/// `Err` with "CHECK" in front is a fault, all else only means that this cannot be played.
pub fn plan(rng: &mut Rng, wanted: Option<&str>, net: bool, folder: &Path) -> Result<Plan, String> {
    let kinds: &[&str] = &["s1", "s2", "s2", "s3", "s3", "s4", "s4", "mixed", "mixed", "wl", "wl"];
    let kind = wanted.unwrap_or(kinds[rng.below(kinds.len())]);
    let game = match kind {
        "s1" => GameId::S1,
        "s2" => GameId::S2,
        "s3" => GameId::S3,
        "mixed" if rng.percent(25) && files::folder(GameId::S3).is_some() => GameId::S3,
        "s4" | "mixed" => GameId::S4,
        // (its tribes play on the maps of Settlers II, too)
        "wl" if rng.percent(35) && files::folder(GameId::S2).is_some() => GameId::S2,
        "wl" => GameId::Wl,
        "wl-on-s2" => GameId::S2,
        _ => return Err(format!("no game {kind}")),
    };
    let mut book = Rulebook::default();
    if game == GameId::S4 || kind == "mixed" {
        let folder = files::folder(GameId::S4).ok_or("no Settlers IV")?;
        let rules = wusel_game::rules::Rules::load(&folder, rng.percent(50)).map_err(|e| e.to_string())?;
        book = std::sync::Arc::new(rules).into();
    }
    let rules = if kind.starts_with("wl") { GameId::Wl } else { game };
    let mut mission = None;
    let path = match game {
        GameId::S1 if net || rng.percent(75) => world(rng),
        GameId::S2 | GameId::S3 | GameId::S4 if rng.percent(25) => generated(rng, game, folder)?,
        _ if !net && kind != "mixed" && rules != GameId::Wl && rng.percent(35) => {
            let all = wusel_catalog::campaigns::of(game, files::folder(game).as_deref(), Default::default());
            let campaign = rng.pick(&all).ok_or("no campaigns")?;
            let m = rng.pick(&campaign.missions).ok_or("no missions")?;
            let path = m.map.path.as_ref().ok_or("a mission without a map")?.to_owned();
            mission = Some((campaign.id.clone(), m.id.clone()));
            path
        }
        GameId::S1 => world(rng),
        _ => rng.pick(&maps(game)).ok_or("no maps")?.clone(),
    };
    let map = MapData::open(game, &path)?;
    let mut s = Setup::for_map(&map, "Monkeys", "Host", files::installed())?;
    if !s.set_rules(rules) {
        return Err(format!("CHECK {rules:?} does not play on {}", path.display()));
    }
    let mut text = format!("{kind} {}", path.display());
    s.set_shared(true);
    let mut people = Vec::new();
    if let Some((campaign, name)) = &mission {
        s.apply(0, Wish::Join { local: 0, name: "Monkey".into(), device: Device::Mouse });
        s.set_mission(&map, campaign, name, rng.below(2) as u8)?;
        text += &format!(" mission {campaign}/{name}");
        people.push(1);
    } else {
        s.goods = 1 + rng.below(3) as u8;
        // the map several times: more players than any map has
        if rng.percent(20) && s.repeat.size.0.max(s.repeat.size.1) <= 256 {
            s.set_repeat(1 + rng.below(4) as u16, 1 + rng.below(3) as u16, rng.percent(50));
            text += &format!(" {} x {}", s.repeat.across, s.repeat.down);
        }
        let most = [1, 2, 4, 32, 250][rng.below(5)];
        for player in 1..=s.places.len() as u8 {
            if usize::from(player) > most && rng.percent(90) {
                s.set_closed(player, true);
                continue;
            }
            if kind == "mixed" && rng.percent(60) {
                let all: Vec<_> = s.all_tribes(player).into_iter().filter(|t| t.game != game).collect();
                if let Some(p) = s.place_mut(player).filter(|p| !p.fixed) {
                    p.tribe = rng.pick(&all).copied();
                }
            }
            if rng.percent(if net && people.len() < 4 { 25 } else { 85 }) {
                let mut all = s.computers(player);
                if let Some(tribe) = s.place(player).and_then(|p| p.tribe) {
                    all.retain(|c| wusel_match::ai::find(c).is_some_and(|a| a.about().plays(tribe)));
                }
                if let Some(mut c) = rng.pick(&all).cloned() {
                    for cheat in Cheat::ALL {
                        if rng.percent(15) {
                            c.set_cheat(cheat, true);
                            let gift = Gift { cheat, amount: 1 + rng.below(200) as u16, seconds: 30 + rng.below(100) as u16 };
                            c.set_gift(gift.limited());
                        }
                    }
                    if !c.is_possible() {
                        return Err(format!("CHECK a computer player that cannot be: {c:?}"));
                    }
                    s.set_computer(player, Some(c));
                }
            } else if people.len() < 12 {
                let local = people.len() as u8;
                s.apply(0, Wish::Join { local, name: format!("Monkey {local}"), device: Device::Mouse });
                s.apply(0, Wish::Sit { local, place: Some(player) });
                people.push(player);
            }
            if let Some(p) = s.place_mut(player)
                && rng.percent(40)
            {
                p.team = rng.below(4) as u8;
            }
        }
        s.options = options(rng);
        if rng.percent(25) {
            let games: &[GameId] = match kind {
                "s1" => &[GameId::S1, GameId::S2],
                "mixed" => &[GameId::S2, GameId::S3, GameId::S4],
                _ => &[rules],
            };
            let all: Vec<(GameId, Changes)> = games.iter().map(|&g| (g, changes(rng, g, &book))).collect();
            preset_code(&s.options, &all)?;
            for (g, c) in all {
                text += &format!(" {} numbers changed", c.0.len());
                s.set_changes(g, c);
            }
        } else {
            preset_code(&s.options, &[])?;
        }
    }
    if net && people.len() < 2 {
        return Err("too few people for a network".into());
    }
    s.draw_tribes(&[], rng.next());
    text += &format!(" goods {} options {:?} places", s.goods, s.options);
    for (n, p) in (1u8..).zip(&s.places).filter(|(_, p)| !p.closed) {
        let who = p.computer.as_ref().map_or("people".into(), |c| format!("{} {} {:?}", c.ai, c.level, c.cheats));
        let tribe = p.tribe.map_or("any".into(), |t| format!("{:?}/{}", t.game, t.number));
        text += &format!(" [{n} {tribe} team {} {who}]", p.team);
    }
    let seed = rng.next();
    println!("{text}");
    let map = if s.repeat.is_once() { map } else { map.repeated(&s.repeat)? };
    let game = s.begin(&map, Some(&path), &book, seed)?;
    Ok(Plan { text, game, book, people })
}
