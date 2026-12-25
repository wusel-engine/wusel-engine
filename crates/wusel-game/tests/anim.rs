//! Animation invariants over whole computer-played games (ignored; the
//! renderer shows `Settler::anim`, so these are what the player sees):
//! - a settler taking a step walks with a walking animation (`*_WALK*`, or
//!   0 = his type's default walk), not with the last work/put-down one;
//! - an idle settler (not on strike) has no leftover job animation.
//! Violations are counted per (settler type, animation, activity) and the
//! test fails if any are found.
//! `cargo test --release -p wusel-game --test all anim:: -- --ignored --nocapture`
//! (WUSEL_ANIM_TICKS, default 9000 ≈ 10 game minutes; WUSEL_ANIM_MAPS: ';'-list).
use wusel_formats::defines::{self, SETTLER_JOB_PARTS_ANIMATIONS, SETTLER_TYPES};
use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Activity, Kind};
use std::collections::BTreeMap;
use std::sync::Arc;

fn activity(a: &Activity) -> &'static str {
    match a {
        Activity::Idle => "Idle",
        Activity::GoTo { .. } => "GoTo",
        Activity::Job(_) => "Job",
        Activity::Convert { .. } => "Convert",
        Activity::Dig { .. } => "Dig",
        Activity::Build { .. } => "Build",
        Activity::Military => "Military",
        Activity::Specialist => "Specialist",
        Activity::Courier => "Courier",
        Activity::Dark => "Dark",
    }
}

#[test]
#[ignore]
fn settlers_walk_with_walk_animations() {
    let Some(d) = install::find() else { return };
    let rules = Arc::new(wusel_game::rules::Rules::load(&d, false).unwrap());
    let ticks: u32 = std::env::var("WUSEL_ANIM_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(9000);
    let maps = std::env::var("WUSEL_ANIM_MAPS").unwrap_or_else(|_| {
        "Map/Singleplayer/AllGreen.map;Map/Multiplayer/Rush Puppy.map;Map/Multiplayer/4 Isles.map;\
         Map/Multiplayer/Rivers.map;Map/Multiplayer/SixPack.map;Map/Multiplayer/Oasis.map"
            .into()
    });
    let bad: std::sync::Mutex<Bad> = Default::default();
    // WUSEL_ANIM_ONLY: run only matching maps (keeping their tribe rotation)
    let only = std::env::var("WUSEL_ANIM_ONLY").unwrap_or_default();
    let jobs: Vec<(usize, &str)> = maps
        .split(';')
        .map(str::trim)
        .enumerate()
        .filter(|(_, m)| m.contains(&only))
        .collect();
    std::thread::scope(|sc| {
        for &(mi, m) in &jobs {
            let (d, rules, bad) = (&d, rules.clone(), &bad);
            sc.spawn(move || {
                let path = d.join(m);
                let Ok(map) = MapFile::open(&path) else {
                    eprintln!("skip {m}");
                    return;
                };
                // every tribe somewhere: Romans, Vikings, Mayans, Trojans rotated per map
                let mut setup =
                    wusel_game::script::GameSetup::for_map_path(&map, &path, &rules.game_dir);
                setup.tribes = (0..8).map(|i| [0u8, 1, 2, 4][(i + mi) % 4]).collect();
                let mut g = wusel_game::game::Game::from_map_with(&map, rules, setup).unwrap();
                for p in 1..=g.players.len() as u8 {
                    g.set_ai(p, 2);
                }
                let mut mine = Bad::new();
                check(&mut g, m, ticks, &mut mine);
                let mut all = bad.lock().unwrap();
                for (k, v) in mine {
                    let e = all.entry(k).or_insert((0, v.1.clone()));
                    e.0 += v.0;
                }
            });
        }
    });
    let bad = bad.into_inner().unwrap();
    for ((st, anim, act, rule), (n, first)) in &bad {
        eprintln!("{st} {rule} {anim} ({act}): {n}× — first {first}");
    }
    assert!(bad.is_empty(), "{} kinds of wrong animations", bad.len());
}

type Bad = BTreeMap<(String, String, &'static str, &'static str), (u32, String)>;

fn check(g: &mut wusel_game::game::Game, m: &str, ticks: u32, out: &mut Bad) {
    let mut bad = Bad::new();
    let trace: Option<u32> = std::env::var("WUSEL_ANIM_TRACE").ok().and_then(|v| v.parse().ok());
    let mut last = String::new();
    // since when a settler stands on a blocked cell
    let mut on_blocked: std::collections::BTreeMap<u32, u32> = Default::default();
    {
        for _ in 0..ticks {
            g.step(&[]);
            let t = g.tick;
            if let Some(id) = trace
                && let Some(e) = g.entities.get(id)
                && let Kind::Settler(s) = &e.kind
            {
                let now = format!(
                    "{} {:?} vis {} home {} {:?} walker {:?}",
                    defines::name(SETTLER_TYPES, s.stype as i32).unwrap_or("?"),
                    e.pos, s.visible, s.home, s.activity, s.walker.state
                );
                if now != last {
                    eprintln!("trace {t}: {now}");
                    last = now;
                }
            }
            // where a visible settler stands still: a blocked cell (inside a
            // wall, a tree, a stone) or a cell another one stands on
            let mut seen: std::collections::BTreeMap<(i32, i32), u32> = Default::default();
            for e in g.entities.iter() {
                let Kind::Settler(s) = &e.kind else { continue };
                if !e.alive || !s.visible || s.vpos.is_some() {
                    continue;
                }
                if s.step_start + s.step_ticks as u32 > t {
                    continue;
                }
                let st = defines::name(SETTLER_TYPES, s.stype as i32).unwrap_or("?").to_string();
                let i = g.world.idx(e.pos);
                let blocked = g.world.flags[i] & wusel_game::world::flag::BLOCKED != 0;
                let since = if blocked {
                    *on_blocked.entry(e.id).or_insert(t)
                } else {
                    on_blocked.remove(&e.id);
                    t
                };
                let rule = if blocked && t > since + 60 {
                    Some("stands on a blocked cell")
                } else if let Some(o) = seen.insert((e.pos.x, e.pos.y), e.id) {
                    let _ = o;
                    Some("stands on another settler")
                } else {
                    None
                };
                if let Some(rule) = rule {
                    let k = (st, String::new(), activity(&s.activity), rule);
                    let v = bad.entry(k).or_insert((0, String::new()));
                    if v.0 == 0 {
                        let deco = defines::name(defines::MAP_OBJECT_TYPES, g.world.deco[i] as i32)
                            .unwrap_or("-");
                        let mo = g.world.map_obj[i];
                        let what = match g.entities.get(mo).map(|x| &x.kind) {
                            Some(Kind::Building(b)) => defines::name(defines::BUILDING_TYPES, b.btype as i32)
                                .unwrap_or("?")
                                .to_string(),
                            Some(Kind::Settler(_)) => format!("settler {mo}"),
                            Some(_) => "other".into(),
                            None => "-".into(),
                        };
                        v.1 = format!(
                            "{m} tick {t} id {} at {:?} flags {:#x} deco {deco} map_obj {what} home {} walker {:?}",
                            e.id, e.pos, g.world.flags[i], s.home, s.walker.state
                        );
                    }
                    v.0 += 1;
                }
            }
            for e in g.entities.iter() {
                let Kind::Settler(s) = &e.kind else { continue };
                if !e.alive || !s.visible || (s.anim == 0 && s.stype != 1) {
                    continue;
                }
                let name = match s.anim {
                    0 => "C_WALK".to_string(), // a carrier's default walk
                    a => defines::name(SETTLER_JOB_PARTS_ANIMATIONS, a as i32)
                        .unwrap_or("?")
                        .to_string(),
                };
                // a real step on the map that began this tick
                let stepping = s.step_start == t && s.step_ticks > 0 && s.vpos.is_none();
                let carrier_good = (s.stype == 1 && stepping).then(|| {
                    defines::name(defines::GOODS, s.carrying as i32)
                        .map(|g| g.trim_start_matches("GOOD_").to_string())
                });
                let rule = if stepping && !name.contains("WALK") {
                    "walks with"
                } else if let Some(good) = carrier_good
                    && match &good {
                        Some(g) if s.carrying != 0 => !name.ends_with(&format!("_{g}")),
                        _ => name != "C_WALK",
                    }
                {
                    "carries wrongly with"
                } else if !stepping
                    && matches!(s.activity, Activity::Idle)
                    && !s.strike
                    && !name.contains("IDLE")
                    && !name.contains("WALK")
                {
                    "idles with"
                } else {
                    continue;
                };
                let st = defines::name(SETTLER_TYPES, s.stype as i32).unwrap_or("?").to_string();
                let k = (st, name, activity(&s.activity), rule);
                let v = bad.entry(k).or_insert((0, String::new()));
                if v.0 == 0 {
                    v.1 = format!("{m} tick {t} id {} at {:?}", e.id, e.pos);
                }
                v.0 += 1;
            }
        }
    }
    for (k, v) in bad {
        let e = out.entry(k).or_insert((0, v.1.clone()));
        e.0 += v.0;
    }
}
