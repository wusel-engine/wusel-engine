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
//! `tools/publish.sh` keeps a game state of every release in
//! `.state/save-fixtures` (`WUSEL_SAVE_FIXTURE=1`); `old_releases_load` in
//! `crates/wusel-engine/src/savegame.rs` loads them all.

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
            let dir = format!("{}/../../.state/save-fixtures", env!("CARGO_MANIFEST_DIR"));
            std::fs::create_dir_all(&dir).unwrap();
            let stem = std::path::Path::new(map).file_stem().unwrap().to_string_lossy();
            std::fs::write(format!("{dir}/{}-{stem}.bin", env!("CARGO_PKG_VERSION")), &body).unwrap();
        }
        let back = save_layout::convert(&body, &reg, &reg).unwrap();
        assert!(back == body, "{map}: re-encoded state differs");
    }
}
