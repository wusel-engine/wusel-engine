//! Guards [`wusel_game::SAVE_FORMAT`]: the layout of everything a savegame
//! stores is traced and compared with the stored schema of the current
//! format (`layouts/<SAVE_FORMAT>.json`, see `save_layout.rs`), which is
//! what lets later versions convert these saves.
//!
//! When it fails, a serialized type changed. Raise `SAVE_FORMAT`, run
//! `WUSEL_WRITE_LAYOUT=1 cargo test -p wusel-game --test save_format` to write
//! the new schema, and add it at the top of `save_layout::LAYOUTS`. Old
//! saves are then converted: new fields get zero values (0, false, empty,
//! None, the first variant), removed ones are dropped. Add renamed fields
//! and variants to `save_layout::RENAMES`, and a fix-up after the
//! conversion (`wusel_net::lockstep::game_from_save`) where zero is wrong.
//!
//! `WUSEL_SAVE_FIXTURE=1` keeps this version's game state (it holds data of
//! the game's maps, so it never goes into the repository) in the folder
//! `WUSEL_SAVE_FIXTURES` (default `.state/save-fixtures`); do that for every
//! release. `old_releases_load` in `crates/wusel-engine/src/savegame.rs`
//! loads them all.

use serde_reflection::{ContainerFormat, Registry, Tracer, TracerConfig};
use wusel_game::save_layout;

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
        wusel_game::animals::AState,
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
    let reg = t.registry_unchecked();
    for (name, c) in &reg {
        if let ContainerFormat::Enum(vs) = c {
            let complete = vs.keys().copied().eq(0..vs.len() as u32);
            assert!(complete, "enum {name} is not fully traced: add it to enums! in {}", file!());
        }
    }
    reg
}

#[test]
fn save_format_matches_layout() {
    let reg = trace();
    if std::env::var_os("WUSEL_WRITE_LAYOUT").is_some() {
        let path = format!(
            "{}/layouts/{}.json",
            env!("CARGO_MANIFEST_DIR"),
            wusel_game::SAVE_FORMAT
        );
        std::fs::write(&path, serde_json::to_string(&reg).unwrap()).unwrap();
        eprintln!("wrote {path}");
    }
    let stored = save_layout::registry(save_layout::current());
    let diff = save_layout::diff(&stored, &reg);
    assert!(
        diff.is_empty(),
        "the savegame layout changed ({}): raise wusel_game::SAVE_FORMAT and store the new \
         layout (see the top of {})",
        diff.join(", "),
        file!()
    );
}

/// The stored schema decodes and re-encodes a real game byte for byte, so
/// it describes what bincode writes.
#[test]
fn layout_codec_roundtrip() {
    let Some(d) = wusel_formats::install::find() else {
        return;
    };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&d, false).unwrap());
    let reg = save_layout::registry(save_layout::current());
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
        let back = save_layout::convert(&body, &reg, &reg).unwrap();
        assert!(back == body, "{map}: re-encoded state differs");
    }
}

/// Every format a release ever wrote keeps its layout, so its saves still load.
#[test]
fn every_format_has_a_layout() {
    for f in 2..=wusel_game::SAVE_FORMAT {
        assert!(
            save_layout::LAYOUTS.iter().any(|l| l.format == f),
            "save format {f} has no stored layout: old savegames of it would no longer load"
        );
    }
    let mut seen = std::collections::BTreeSet::new();
    for l in save_layout::LAYOUTS.iter().filter(|l| l.format != 0) {
        assert!(seen.insert(l.format), "save format {} is stored twice", l.format);
    }
}
