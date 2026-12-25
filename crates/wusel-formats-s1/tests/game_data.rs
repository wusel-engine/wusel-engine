// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the real game. `WUSEL_DATA_S1` names the folder of an installation;
//! without it these tests do nothing. `cargo test --test all game_data:: --
//! --nocapture` shows the counts.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use wusel_formats_s1::{
    Archive, Game, Language, Map,
    animation::{self, PHASE_TICKS},
    archive::{Kind, kind},
    content::{self, Building, Good, Job, effect, icons, object, palette, pointer, screen},
    game::SOUNDS,
    ground,
    map::{Cell, Direction, LAST_WATER, Size},
    mission::{MISSIONS, TRAINING},
    palette::DARK,
    picture,
    save::{House, Save, Settler},
    settler::{self, look},
    sound::Music,
};

fn game() -> Option<Game> {
    let Some(folder) = std::env::var_os("WUSEL_DATA_S1") else {
        eprintln!("skipped: WUSEL_DATA_S1 is not set");
        return None;
    };
    Some(Game::open(Path::new(&folder)).unwrap())
}

fn english() -> Option<(Game, Archive)> {
    let game = game()?;
    let archive = game.archive(Language::English).unwrap();
    Some((game, archive))
}

#[test]
fn every_entry() {
    let Some(game) = game() else { return };
    for language in Language::ALL {
        let archive = game.archive(language).unwrap();
        let mut counts = BTreeMap::<String, usize>::new();
        for n in archive.numbers() {
            let kind = kind(n).unwrap_or_else(|| panic!("entry {n} is of no known kind"));
            match kind {
                Kind::Picture(kind) => assert_eq!(archive.picture(n).unwrap().kind, kind),
                Kind::Palette => drop(archive.palette(n).unwrap()),
                Kind::Animations => drop(archive.animations().unwrap()),
                Kind::Sound => assert!(!archive.sound(n - 3900).unwrap().samples.is_empty()),
                Kind::Music => assert_eq!(archive.entry(n).unwrap()[..4], *b"FORM"),
            }
            *counts.entry(format!("{kind:?}")).or_default() += 1;
        }
        eprintln!("{language:?}: {counts:?}");
        assert_eq!(archive.len(), 4000);
        assert_eq!(counts.values().sum::<usize>(), 2494);
    }
}

#[test]
fn languages_differ_only_in_pictures_with_writing() {
    let Some(game) = game() else { return };
    let [german, english, french] = Language::ALL.map(|l| game.archive(l).unwrap());
    let different = |other: &Archive| -> Vec<usize> {
        (1..=english.len()).filter(|&n| english.entry(n) != other.entry(n)).collect()
    };
    assert_eq!(different(&french), []);
    let german = different(&german);
    assert_eq!(german.len(), 19, "{german:?}");
    assert!(german.iter().all(|&n| (content::icon(0)..=content::icon(317)).contains(&n)));

    let names = Language::ALL.map(|l| game.texts(l).unwrap().by_name);
    assert_eq!(names[0].len(), 224);
    for texts in &names {
        assert!(texts.keys().eq(names[0].keys()));
        // everything can be written with the game's letters
        for c in texts.values().flat_map(|t| t.chars()).filter(|c| !" ,'".contains(*c)) {
            let (letter, shadow) = content::letter(c).unwrap_or_else(|| panic!("no letter {c:?}"));
            assert!(english.picture(letter).is_ok() && english.picture(shadow).is_ok());
        }
    }
}

#[test]
fn tables_lead_to_pictures() {
    let Some((_, archive)) = english() else { return };
    let is = |entry: usize, kind: picture::Kind| {
        let p = archive.picture(entry).unwrap();
        assert_eq!(p.kind, kind, "{entry}");
        assert!(!p.pixels.is_empty(), "{entry}");
    };
    use picture::Kind::{Shadow, Solid, Sprite};
    for good in Good::ALL {
        is(good.picture(), Sprite);
        is(good.icon(), Solid);
        is(good.chart_icon(), Solid);
    }
    Job::ALL.into_iter().filter_map(Job::icon).for_each(|n| is(n, Solid));
    for building in Building::ALL {
        for entry in building.scaffold().into_iter().chain([building.picture()]) {
            is(entry, Sprite);
            is(content::shadow(entry), Shadow);
        }
    }
    let marks = [content::SITE_CROSS, content::CORNER_STONE];
    for entry in content::MILL_PICTURES.into_iter().chain(marks) {
        is(entry, Sprite);
        is(content::shadow(entry), Shadow);
    }
    for (player, frame) in (0..4).flat_map(|p| (0..4).map(move |f| (p, f))) {
        is(content::flag(player, frame), Sprite);
        is(content::shadow(content::flag(player, frame)), Shadow);
    }
    for number in 0..=255 {
        if let Some(entry) = object::picture(number) {
            is(entry, Sprite);
            is(content::shadow(entry), Shadow);
        }
    }
    let effects = [
        (effect::DARK_SMOKE, 8),
        (effect::SMALL_FLAME, 8),
        (effect::LARGE_FLAME, 8),
        (effect::MINE_BASKET, 1),
        (effect::MINE_ROPE, 1),
        (effect::WHITE_SMOKE, 8),
        (effect::PIG, 12),
        (effect::BOAT, 8),
        (effect::GARRISON_FLAG, 16),
        (effect::FIGHT, 4),
        (effect::WAVE, 16),
        (pointer::NOTHING, 3),
        (pointer::SLOPE, 11),
        (pointer::FLAG, 4),
        (content::BORDER_POSTS, 10),
        (content::CURSOR, 1),
    ];
    for (first, count) in effects {
        (first..first + count).for_each(|n| is(n, Sprite));
    }
    let solid = [
        (screen::END, 1),
        (screen::NEWS, 14),
        (screen::CREDITS_CASTLE, 2),
        (screen::POSTS[0], 2),
        (screen::BAR, 1),
        (screen::WINDOW[0], 4),
        (screen::LAMP, 8),
        (screen::BUTTON, 25),
        (screen::PANEL, 1),
        (screen::PANEL_SHIELD, 1),
        (screen::PANEL_STRIP, 10),
        (screen::PANEL_GAP, 6),
        (screen::WOOD, 3),
        (content::icon(icons::DIGIT), 10),
        (content::icon(icons::GAME_KIND), 5),
        (content::icon(icons::FACE), 14),
        (ground::WATER_TEXTURE, 1),
        (ground::ROAD_TEXTURES, 10),
    ];
    for (first, count) in solid {
        (first..first + count).for_each(|n| is(n, Solid));
    }
}

/// A shadow darkens the colours by setting a bit.
#[test]
fn palettes() {
    let Some((_, archive)) = english() else { return };
    let game = archive.palette(palette::GAME).unwrap();
    let sum = |from: usize| -> u32 {
        game.colors[from..from + 80].iter().flatten().map(|&c| c as u32).sum()
    };
    let light = sum(DARK as usize) as f32 / sum(0) as f32;
    let alpha = wusel_formats_s1::palette::SHADOW_ALPHA as f32 / 255.0;
    assert!((light - (1.0 - alpha)).abs() < 0.01, "{light}");
    for n in [palette::END, palette::CREDITS] {
        archive.palette(n).unwrap();
    }
}

#[test]
fn animations() {
    let Some((_, archive)) = english() else { return };
    let all = archive.animations().unwrap();
    let walk = [512, 448, 384, 320, 256, 320, 512, 768, 1024];
    for direction in Direction::ALL {
        for (climb, ticks) in (-4..).zip(walk) {
            let n = animation::walking(direction, climb).unwrap();
            assert_eq!(all.ticks(n), ticks, "{direction:?} {climb}");
            let first = all.phase(n, ticks - 1).unwrap();
            assert_eq!(first.frame >> 3, direction as u8);
            // starts near the old point and ends near the new one, which has
            // the settler's position from the first tick on
            let (columns, rows) = direction.step();
            let (x, y) = ground::pixel(columns, rows, climb as u8);
            let y = if climb < 0 { rows * ground::ROW_HEIGHT - climb * ground::HEIGHT } else { y };
            let far = (first.x as i32 + x).abs().max((first.y as i32 + y).abs());
            assert!(far <= 8, "{direction:?} {climb}: {first:?}, {x} {y}");
        }
    }
    assert_eq!((all.ticks(124), all.ticks(180), all.ticks(181)), (2368, 8, 0));
    assert_eq!(all.phase(0, 512 / PHASE_TICKS * PHASE_TICKS), None);
}

/// Everybody has all pictures that their animations ask for.
#[test]
fn settlers() {
    let Some((_, archive)) = english() else { return };
    let animations = archive.animations().unwrap();
    let mut used = BTreeSet::new();
    let mut check = |name: u8, frame: u8| {
        let parts = settler::parts(name, frame).unwrap_or_else(|| panic!("{name:x} {frame:x}"));
        for player in 0..4 {
            settler::figure(&archive, parts, player)
                .unwrap_or_else(|e| panic!("look {name:x} frame {frame:x}: {e}"));
        }
        used.extend([Some(parts.body), Some(parts.arms), parts.head].into_iter().flatten());
    };
    let with = |good| [settler::carrier_with(good), settler::sailor_with(good)];
    let loads = Good::ALL.into_iter().flat_map(with);
    let walkers = [
        look::CARRIER, look::SAILOR, look::SAILOR_IN_BOAT, look::DIGGER, look::BUILDER,
        look::LUMBERJACK, look::LUMBERJACK_TRUNK, look::SAWMILLER, look::SAWMILLER_PLANKS,
        look::FORESTER, look::STONECUTTER, look::STONECUTTER_STONE, look::MINER,
        look::MINER_GOLD_ORE, look::MINER_IRON_ORE, look::MINER_COAL, look::MINER_STONE,
        look::SMELTER, look::SMELTER_GOLD, look::SMELTER_STEEL, look::GEOLOGIST, look::FISHER,
        look::FISHER_FISH, look::PIG_FARMER, look::PIG_FARMER_PIG, look::BUTCHER,
        look::BUTCHER_MEAT, look::FARMER, look::FARMER_WHEAT, look::MILLER, look::MILLER_FLOUR,
        look::BAKER, look::BAKER_BREAD, look::BOAT_BUILDER, look::BOAT_BUILDER_BOAT,
        look::WEAPON_SMITH, look::WEAPON_SMITH_SHIELD, look::WEAPON_SMITH_SWORD, look::TOOLMAKER,
    ];
    let walkers = walkers.into_iter().chain(loads).chain(look::TOOLMAKER_TOOL).chain(look::KNIGHT);
    for name in walkers {
        (0..0x30).for_each(|frame| check(name, frame));
    }
    let workers = [
        (look::SAWMILLER_WORKS, 124..=124),
        (look::SMELTER_WORKS, 129..=130),
        (look::BUTCHER_WORKS, 140..=140),
        (look::KNIGHT_DIES, 169..=178),
    ];
    let attackers = look::KNIGHT_ATTACKS.map(|l| (l, 147..=156));
    let defenders = look::KNIGHT_DEFENDS.map(|l| (l, 157..=166));
    for (name, numbers) in workers.into_iter().chain(attackers).chain(defenders) {
        for phase in numbers.flat_map(|n| &animations.sequences[n]) {
            check(name, phase.frame);
        }
    }
    eprintln!("{} pictures of settlers used", used.len());
}

#[test]
fn sounds_and_music() {
    let Some((game, archive)) = english() else { return };
    for n in SOUNDS {
        let (file, copy) = (game.sound(n).unwrap().samples, archive.sound(n).unwrap().samples);
        let lost = if n == 62 { 15 } else { 3 };
        assert!(copy.len() <= file.len(), "sound {n}");
        assert!(copy.iter().zip(&file).all(|(c, f)| *c == f & !lost), "sound {n}");
        // the archive leaves out only silence
        assert!(file[copy.len()..].iter().all(|f| f & !lost == 128), "sound {n}");
    }
    for music in Music::ALL {
        assert!(game.music(music).unwrap().len() > 1000);
    }
}

#[test]
fn drawn_worlds_have_no_gaps() {
    let Some((_, archive)) = english() else { return };
    let missions = MISSIONS.iter().map(|m| m.map).chain(TRAINING);
    let mut covered = 0;
    for number in missions {
        let map = Map::generate(number, Size::MISSION);
        for corner in [(0, 0), (1000, 700), (-500, 2500)] {
            let picture = ground::draw(&archive, &map, corner, (640, 400)).unwrap();
            let gaps = picture.pixels.iter().filter(|p| p.is_none()).count();
            assert_eq!(gaps, 0, "{number} at {corner:?}");
            covered += picture.pixels.len();
        }
    }
    eprintln!("{covered} pixels drawn");
}

/// The saved games' worlds are those that the generator makes, apart from
/// what the players did.
#[test]
fn saved_games() {
    let Some((game, _)) = english() else { return };
    let names = game.saves().unwrap();
    eprintln!("{names:?}");
    for (slot, height_changes) in [(0, 186), (1, 146)] {
        assert!(names[slot].is_some());
        let save = game.save(slot).unwrap();
        let fresh = Map::generate(save.map_number, save.map.size);
        assert_eq!(fresh.size.number(), 6);
        let pairs = || fresh.cells.iter().zip(&save.map.cells);
        let count = |test: fn(&Cell, &Cell) -> bool| pairs().filter(|(a, b)| test(a, b)).count();
        assert_eq!(count(|a, b| (a.up, a.down) != (b.up, b.down)), 0);
        assert_eq!(count(|a, b| a.height != b.height), height_changes);

        // land without a flag or building next to it: at most mined out
        let built = |c: &Cell| (object::FLAG..=object::CASTLE).contains(&c.object);
        let mut minerals = [0; 3];
        let mut fixed_objects = [0; 2];
        for (cell, (a, b)) in pairs().enumerate() {
            let near = [(0, 0), (-1, 0)].map(|p| &save.map.cells[save.map.size.moved(cell, p)]);
            let is_land = a.up > LAST_WATER && a.down > LAST_WATER;
            if is_land && !near.into_iter().any(built) {
                minerals[match (a.mineral == b.mineral, a.amount == b.amount) {
                    (true, true) => 0,
                    (_, false) if a.amount > b.amount => 1,
                    _ => 2,
                }] += 1;
            }
            // nobody plants or cuts these
            if matches!(a.object, 24..=31 | 80..=82 | 86..=92) {
                fixed_objects[(a.object != b.object) as usize] += 1;
            }
        }
        eprintln!("slot {slot}: minerals same, less, other: {minerals:?}");
        eprintln!("slot {slot}: objects same, other: {fixed_objects:?}");
        assert!(minerals[1] + minerals[2] < 150, "{minerals:?}");
        assert!(fixed_objects[1] * 20 < fixed_objects[0]);

        check_records(&save);
    }
    assert!(game.save(5).is_err());
}

fn check_records(save: &Save) {
    let size = save.map.size;
    assert_eq!(save.land.len(), size.cells());
    // every flag and building is on the map once, and at its place
    let mut flags = BTreeSet::new();
    for (cell, (land, c)) in save.land.iter().zip(&save.map.cells).enumerate() {
        let Some(n) = land.record else { continue };
        if c.object == object::FLAG {
            let flag = save.flags[n as usize].as_ref().unwrap();
            let door = &save.map.cells[size.neighbor(cell, Direction::UpLeft)];
            let has_house = (object::SMALL_BUILDING..=object::CASTLE).contains(&door.object);
            let door = (has_house as u8) << Direction::UpLeft as u8;
            assert_eq!((flag.roads | door, Some(flag.player)), (land.roads, land.owner));
            assert!(flags.insert(n));
        } else {
            let house = save.buildings[n as usize].as_ref().unwrap();
            assert_eq!((house.cell, Some(house.player)), (cell, land.owner));
            assert_eq!(house.kind == Building::Castle, c.object == object::CASTLE);
            // the house's flag is down right
            let flag = &save.land[size.neighbor(cell, Direction::DownRight)];
            assert_eq!(flag.record, Some(house.flag));
        }
    }
    assert_eq!(flags.len(), save.flags.iter().flatten().count());
    let houses: Vec<_> = save.buildings.iter().flatten().collect();
    for h in &houses {
        assert!(save.land[h.cell].record.is_some());
    }
    for (i, player) in save.players.iter().enumerate() {
        let finished: u16 = player.finished.iter().sum();
        let own = |h: &&&House| h.player as usize == i && h.kind != Building::Castle;
        assert_eq!(houses.iter().filter(own).filter(|h| h.finished).count(), finished as usize);
        let interval = (60 - save.parties[i].growth as u16) * 50;
        assert_eq!(player.settler_interval, interval);
        assert!(player.has_castle && player.plays && player.is_computer == (i != 0));
        for order in [player.transport_order, player.evacuation_order] {
            let all: BTreeSet<u8> = order.into_iter().collect();
            assert!(all.into_iter().eq(1..=26));
        }
    }
    // whoever is at work does what the job is
    for s in save.settlers.iter().flatten() {
        let job = match s.animation {
            102..=109 => Job::Builder,
            116..=120 => Job::Lumberjack,
            123 => Job::Stonecutter,
            124 => Job::Sawmiller,
            125..=128 => Job::Miner,
            129 | 130 => Job::Smelter,
            131..=134 => Job::Fisher,
            135 | 136 => Job::Farmer,
            139 => Job::PigFarmer,
            143 => Job::WeaponSmith,
            _ => continue,
        };
        assert_eq!(s.job, job, "{s:?}");
    }
    // one for each castle and stock
    let storekeepers = |s: &&Settler| s.job == Job::Storekeeper;
    let storekeepers = save.settlers.iter().flatten().filter(storekeepers).count();
    assert_eq!(storekeepers, save.stocks.iter().flatten().count());
    let walking = |s: &&Settler| save.land[s.cell].settler != 0;
    let on_map = save.settlers.iter().flatten().filter(walking).count();
    eprintln!(
        "{} settlers ({on_map} at a cell with one), {} flags, {} buildings, {} stocks, {:?}",
        save.settlers.iter().flatten().count(),
        flags.len(),
        houses.len(),
        save.stocks.iter().flatten().count(),
        save.password,
    );
}
