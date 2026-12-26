//! Guards [`wusel_game::SAVE_FORMAT`]: the layout of everything a savegame
//! stores is traced and compared with the stored schema of the current
//! format (`layouts/<SAVE_FORMAT>.json`, see `save_layout.rs`), which is
//! what lets later versions convert these saves.
//!
//! When it fails, a serialized type changed. Raise `SAVE_FORMAT`, run
//! `WUSEL_WRITE_LAYOUT=1 cargo test -p wusel-game --test save_format` to write
//! the new schema, and add it at the top of `save_layout::HISTORY`. Old
//! saves are then converted: new fields get zero values (0, false, empty,
//! None, the first variant), removed ones are dropped. Add renamed fields
//! and variants to its `renames`, and a fix-up after the
//! conversion (`wusel_net::lockstep::game_from_save`) where zero is wrong.
//!
//! `WUSEL_SAVE_FIXTURE=1` keeps this version's game state (it holds data of
//! the game's maps, so it never goes into the repository) in the folder
//! `WUSEL_SAVE_FIXTURES` (default `.state/save-fixtures`); do that for every
//! release. `old_releases_load` in `crates/wusel-engine/src/savegame.rs`
//! loads them all.

use serde_reflection::{Registry, Tracer, TracerConfig};
use wusel_game::save_layout::HISTORY;
use wusel_layout::check;

/// Every enum in the game state. The tracer explores an enum behind a
/// `Vec` or `Option` only once, so each one is traced on its own; the test
/// names any enum missing here.
fn trace() -> Registry {
    let mut t = Tracer::new(TracerConfig::default());
    macro_rules! enums {
        ($($t:ty),* $(,)?) => { $( t.trace_simple_type::<$t>().unwrap(); )* };
    }
    enums!(
        wusel_game::ai::eco::Entry,
        wusel_game::ai::eco::Goal,
        wusel_game::ai::tribe::GroupKind,
        wusel_game::ai::tribe::GroupOrder,
        wusel_game::ai::tribe::Raid,
        wusel_game::animals::AState,
        wusel_game::dark::FarmPhase,
        wusel_game::dark::ShamanSpell,
        wusel_game::dark::Task,
        wusel_game::entity::Activity,
        wusel_game::entity::Kind,
        wusel_game::entity::PileRole,
        wusel_game::entity::RoleState,
        wusel_game::game::Command,
        wusel_game::game::PriorityMove,
        wusel_game::magic::FutureKind,
        wusel_game::military::Mode,
        wusel_game::military::TowerOp,
        wusel_game::screen::News,
        wusel_game::screen::Question,
        wusel_game::script::ScriptOutput,
        wusel_game::specialists::Phase,
        wusel_game::trade::Courier,
        wusel_game::vehicle::Order,
        wusel_game::walk::State,
        wusel_game::world::Edge,
        wusel_script::value::Value,
        wusel_script::value::Obj,
    );
    t.trace_simple_type::<wusel_game::game::Game>().unwrap();
    check::complete(t.registry_unchecked())
}

#[test]
fn save_format_matches_layout() {
    check::matches(&HISTORY, &trace(), concat!(env!("CARGO_MANIFEST_DIR"), "/layouts"), 2);
}

/// The stored schema decodes and re-encodes a real game byte for byte, so
/// it describes what bincode writes.
#[test]
fn layout_codec_roundtrip() {
    let Some(d) = wusel_formats::install::find() else {
        return;
    };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&d, false).unwrap());
    let reg = HISTORY.current().registry();
    for map in ["Map/Campaign/roman01.map", "Map/Campaign/dark01.map", "Map/Campaign/AO_trojan01.map"] {
        let Ok(m) = wusel_formats::map::MapFile::open(&d.join(map)) else { continue };
        let mut g = wusel_game::game::Game::from_map(&m, rules.clone()).unwrap();
        for _ in 0..3000 {
            g.step(&[]);
        }
        let body = bincode::serialize(&g).unwrap();
        if std::env::var_os("WUSEL_SAVE_FIXTURE").is_some() {
            // this release's state for the conversion test of later versions
            let dir = std::env::var("WUSEL_SAVE_FIXTURES")
                .unwrap_or_else(|_| format!("{}/../../.state/save-fixtures", env!("CARGO_MANIFEST_DIR")));
            std::fs::create_dir_all(&dir).unwrap();
            let stem = std::path::Path::new(map).file_stem().unwrap().to_string_lossy();
            let name = format!("{}-f{}-{stem}.bin", env!("CARGO_PKG_VERSION"), wusel_game::SAVE_FORMAT);
            std::fs::write(format!("{dir}/{name}"), &body).unwrap();
        }
        let back = HISTORY.convert(&body, &reg, &reg).unwrap();
        assert!(back == body, "{map}: re-encoded state differs");
    }
}

/// A house that was stopped still is after loading, and goes on when it is told to.
#[test]
fn a_stopped_house_stays_stopped() {
    use wusel_game::game::{Command, Game};
    let Some(d) = wusel_formats::install::find() else {
        return;
    };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&d, false).unwrap());
    let m = wusel_formats::map::MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
    let mut g = Game::from_map(&m, rules.clone()).unwrap();
    let mill = rules.names().g("BUILDING_SAWMILL") as u16;
    let start = g.players[0].start;
    let mut near = wusel_game::grid::Spiral::get().up_to(40).iter().map(|e| start.offset(e.dx as i32, e.dy as i32));
    let at = near.find(|&p| g.check_build(1, mill, p).is_some()).unwrap();
    let id = g.place_finished_building(1, mill, at).unwrap();
    let log = wusel_game::ids::good::LOG;
    g.drop_goods(start, log, 16);
    g.step(&[(1, Command::SetWorking { id, on: false })]);
    let mut again: Game = bincode::deserialize(&bincode::serialize(&g).unwrap()).unwrap();
    again.rebuild_derived(rules);
    let working = |g: &Game| g.entities.building(id).unwrap().working;
    let asks = |g: &Game| g.requests[usize::from(log)].contains(&id);
    assert!(!working(&again));
    for _ in 0..600 {
        again.step(&[]);
        assert!(!working(&again) && !asks(&again), "it stands still");
    }
    again.step(&[(1, Command::SetWorking { id, on: true })]);
    let asked = (0..600).any(|_| {
        again.step(&[]);
        asks(&again)
    });
    assert!(working(&again) && asked, "it orders logs again");
}

/// Matches of releases that did not know these rules go on as they were: a blow always counted,
/// and whoever had lost could still give orders.
#[test]
fn old_matches_keep_their_rules() {
    let Some(d) = wusel_formats::install::find() else {
        return;
    };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&d, false).unwrap());
    let m = wusel_formats::map::MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
    let g = wusel_game::game::Game::from_map(&m, rules).unwrap();
    let after = |from: u32| {
        let mut g = g.clone();
        wusel_game::save_layout::upgrade(&mut g, from);
        (g.tweaks.blow_counts, g.tweaks.beaten_command)
    };
    assert_eq!(after(9), (true, true));
    assert_eq!(after(10), (false, false));
}
