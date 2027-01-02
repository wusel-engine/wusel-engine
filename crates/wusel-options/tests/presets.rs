//! Presets as files and as text: old ones, foreign ones, damaged ones.

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;
use wusel_options::text::{Error, from_text};
use wusel_options::{BESIDE, BUILTIN, Changes, Difference, EXPERIMENTAL, Game, Kind as Of, OPTIONS, Preset, RECOMMENDED, Scope, Stat, Store, Unit, find, most_like, of_game, settle, shared, value_in};
use wusel_share::{Kind, encode};

fn value(p: &Preset, key: &str) -> i32 {
    p.value(find(key).unwrap())
}

fn set(p: &mut Preset, key: &str, v: i32) {
    p.set(find(key).unwrap(), v);
}

/// A folder of its own for each test, empty.
struct Folder(Store);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("wusel-presets-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(Store { dir })
    }

    fn file(&self, id: &str) -> PathBuf {
        self.0.dir.join(format!("{id}.json"))
    }

    fn json(&self, id: &str) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.file(id)).unwrap()).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0.dir);
    }
}

#[test]
fn copy_rename_delete() {
    let f = Folder::new("store");
    let s = &f.0;
    // (three, and the newest of each kind of balance)
    assert_eq!(s.list().len(), 4);
    let mut p = s.copy(&Preset::builtin(1), "  My game\n").unwrap();
    assert_eq!((p.name.as_str(), p.id.as_str(), p.custom, p.base), ("My game", "my-my-game", true, 1));
    assert_eq!(value(&p, "replays"), 0);
    set(&mut p, "replays", 1);
    s.save(&p).unwrap();
    assert_eq!(s.load(&p.id).unwrap(), p);
    // a second copy of the same name gets its own file
    let q = s.copy(&p, "My game").unwrap();
    assert_ne!(q.id, p.id);
    assert_eq!((value(&q, "replays"), s.list().len()), (1, 6));
    let r = s.rename(&q.id, "Another").unwrap();
    assert_eq!((s.load(&q.id).unwrap().name.as_str(), &r.id), ("Another", &q.id));
    assert!(s.rename("vanilla", "x").is_err());
    assert!(s.delete("recommended").is_err());
    assert!(s.delete("../etc").is_err());
    assert!(s.load("../etc").is_none());
    s.delete(&q.id).unwrap();
    assert!(s.load(&q.id).is_none());
    assert_eq!(s.list().len(), 5);
}

/// A file of version 0.3, as it lies in many folders: numbers for choices, and
/// none of the options that came later.
#[test]
fn todays_files() {
    let f = Folder::new("today");
    let old = r#"{
  "base": "recommended",
  "name": "Abends",
  "values": {
    "big_selection": 1, "coop_campaign": 1, "debug_build_key": 0, "frame_log": 1, "fullscreen_key": 1, "game_speed": 1,
    "hd_graphics": 1, "hd_ground": 3, "hd_memory": 2, "map_search": 1, "repeat_build": 2, "replays": 0, "resizable_window": 1,
    "settler_limit": 2, "shared_tribes": 1, "split_screen": 0, "touch_buttons": 1, "transport_plus": 0
  }
}"#;
    std::fs::write(f.file("my-abends"), old).unwrap();
    let (p, report) = f.0.read("my-abends").unwrap();
    assert_eq!((p.name.as_str(), p.base, p.custom), ("Abends", 2, true));
    let all: Value = serde_json::from_str(old).unwrap();
    for (key, v) in all["values"].as_object().unwrap().iter().filter(|(k, _)| !["transport_plus", "hd_ground"].contains(&k.as_str())) {
        assert_eq!(value(&p, key), v.as_i64().unwrap() as i32, "{key}");
    }
    assert!(report.unknown.is_empty() && report.limited.is_empty());
    assert_eq!([value(&p, "hd_ground"), value(&p, "ground_set")], [1, 3], "snow in the New World");
    // (made from Wusel before there was an order of the transports)
    assert_eq!(value(&p, "transport_order"), 1);
    // what is new is as in the preset it was made from
    assert!(report.missing.contains(&"tool_ordering") && value(&p, "tool_ordering") == 1);
    f.0.save(&p).unwrap();
    assert_eq!(f.0.load("my-abends").unwrap(), p);
    assert_eq!(f.json("my-abends")["values"]["settler_limit"], "quadruple");
}

/// Whose pictures one sees was one choice for all games once. A file or code of then means the same for
/// each of them, until somebody chooses something else for one.
#[test]
fn pictures_of_each_game() {
    const GAMES: [Game; 4] = [Game::S1, Game::S2, Game::S3, Game::Widelands];
    let of = |p: &Preset, name| GAMES.map(|g| value(p, of_game(name, g)));
    let f = Folder::new("pictures");
    // (words, and the numbers of the first versions)
    let old = json!({ "name": "Old", "base": "recommended", "values": { "look_buildings": "s3", "look_goods": 1, "look_ground": "s5" } });
    std::fs::write(f.file("my-old"), old.to_string()).unwrap();
    let (mut p, report) = f.0.read("my-old").unwrap();
    assert_eq!([of(&p, "look_buildings"), of(&p, "look_goods"), of(&p, "look_nature")], [[2; 4], [1; 4], [0; 4]]);
    assert_eq!((report.unknown, report.limited.len()), (vec!["look_ground = s5".to_owned()], 0), "said once");
    assert!(report.missing.contains(&"look_nature") && report.missing.iter().all(|key| shared(key) == *key));
    // written as it was, for older versions as well
    f.0.save(&p).unwrap();
    let written = |f: &Folder, key: &str| f.json("my-old")["values"][key].clone();
    assert_eq!(["look_buildings", "look_goods", "look_nature", "look_ground"].map(|key| written(&f, key)), ["s3", "s4", "original", "s5"].map(Value::from));
    assert!(f.json("my-old")["values"].as_object().unwrap().keys().all(|key| shared(key) == key));
    assert_eq!(f.0.load("my-old").unwrap(), p);

    // II like IV: the others stay as they are
    set(&mut p, "look_buildings", 1);
    assert_eq!(of(&p, "look_buildings"), [2, 1, 2, 2]);
    // and I as it was once
    set(&mut p, "look_goods_s1", 0);
    assert_eq!(of(&p, "look_goods"), [0, 1, 1, 1]);
    f.0.save(&p).unwrap();
    assert_eq!(f.0.load("my-old").unwrap(), p);
    assert_eq!(["look_buildings", "look_buildings_s1", "look_goods_s1", "look_goods_s3"].map(|key| written(&f, key)), [json!("s4"), json!("s3"), json!("original"), json!(null)]);
    let (q, _) = from_text(&p.to_text("0.6.0")).unwrap();
    assert!(q.differences(&p).is_empty());
    // all alike again: one value again
    set(&mut p, "look_buildings", 2);
    f.0.save(&p).unwrap();
    assert_eq!([written(&f, "look_buildings"), written(&f, "look_buildings_s1")], [json!("s3"), json!(null)]);

    // the pages of the menu read it in the same way
    let mut values = old["values"].as_object().unwrap().clone();
    wusel_options::text::renew(&mut values, 2);
    assert!(GAMES.iter().all(|g| values[of_game("look_buildings", *g)] == "s3" && values[of_game("look_goods", *g)] == "s4"));
    wusel_options::text::fold(&mut values);
    assert_eq!(Value::Object(values), json!({ "look_buildings": "s3", "look_goods": "s4", "look_ground": "s5" }));
}

/// The transports were two options once, a switch and a choice: files, codes and lists of values with
/// both of them, or with one.
#[test]
fn transports_of_older_presets() {
    let f = Folder::new("transports");
    let cases = [
        (json!({ "transport_plus": false, "transport_order": "original" }), 0),
        (json!({ "transport_plus": true, "transport_order": "original" }), 2),
        (json!({ "transport_plus": false, "transport_order": "balanced" }), 1),
        (json!({ "transport_plus": true, "transport_order": "balanced" }), 1),
        // as numbers, as very old files have them
        (json!({ "transport_plus": 1, "transport_order": 0 }), 2),
        // and as they are written now
        (json!({ "transport_order": "plus" }), 2),
        (json!({ "transport_order": "original" }), 0),
    ];
    for (values, now) in cases {
        let name = ["original", "balanced", "plus"][now as usize];
        let word = json!({ "transport_order": name });
        for base in BUILTIN {
            let data = json!({ "name": "Old", "base": base, "values": values });
            std::fs::write(f.file("my-old"), data.to_string()).unwrap();
            let (file, a) = f.0.read("my-old").unwrap();
            let (code, b) = from_text(&encode(Kind::Preset, "0.5.0", &data)).unwrap();
            assert_eq!([value(&file, "transport_order"), value(&code, "transport_order")], [now; 2], "{data}");
            assert!(a.unknown.is_empty() && b.unknown.is_empty(), "{data}: {:?} {:?}", a.unknown, b.unknown);
            f.0.save(&file).unwrap();
            let written = &f.json("my-old")["values"];
            assert_eq!((&written["transport_order"], &written["transport_plus"]), (&word["transport_order"], &Value::Null));
        }
        let mut list = values.as_object().unwrap().clone();
        wusel_options::text::renew(&mut list, 0);
        assert_eq!(Value::from(list), word, "{values}");
    }
    // only the switch: the order is as in the preset it was made from (codes: as in the original)
    for (on, base, now) in [(true, 1, [2, 2]), (false, 1, [0, 0]), (true, 2, [1, 2]), (false, 2, [1, 0]), (true, 0, [2, 2])] {
        let data = json!({ "name": "Older", "base": BUILTIN[base], "values": { "transport_plus": on } });
        std::fs::write(f.file("my-older"), data.to_string()).unwrap();
        let code = from_text(&encode(Kind::Preset, "0.3.0", &data)).unwrap().0;
        assert_eq!([&f.0.load("my-older").unwrap(), &code].map(|p| value(p, "transport_order")), now, "{data}");
    }
    // a word of a later version stays in the file
    let later = json!({ "name": "Later", "base": "vanilla", "values": { "transport_plus": true, "transport_order": "by-weight" } });
    let (p, report) = from_text(&encode(Kind::Preset, "9.0.0", &later)).unwrap();
    assert_eq!(report.unknown, ["transport_order = by-weight"]);
    assert_eq!(f.json(&f.0.add(p).unwrap().id)["values"]["transport_order"], "by-weight");
}

/// The HD ground of Settlers IV had kinds of its own once, beside the option for the originals' ground.
/// Everybody sees what they saw, and whether the HD textures are used is a switch.
#[test]
fn grounds_of_older_presets() {
    let f = Folder::new("grounds");
    let words = ["map", "first", "new-world", "snow"];
    // (the HD ground, the ground)
    let cases = [
        (json!({ "hd_ground": "off" }), 0, 0),
        (json!({ "hd_ground": "map" }), 1, 0),
        (json!({ "hd_ground": "lava" }), 1, 2),
        (json!({ "hd_ground": "snow" }), 1, 3),
        // its own kinds were stronger than what was chosen for the originals
        (json!({ "hd_ground": "off", "ground_set": "first" }), 0, 1),
        (json!({ "hd_ground": "map", "ground_set": "new-world" }), 1, 2),
        (json!({ "hd_ground": "lava", "ground_set": "first" }), 1, 2),
        (json!({ "hd_ground": "snow", "ground_set": "map" }), 1, 3),
        // as numbers, as very old files have them
        (json!({ "hd_ground": 0 }), 0, 0),
        (json!({ "hd_ground": 1, "ground_set": 1 }), 1, 1),
        (json!({ "hd_ground": 2 }), 1, 2),
        (json!({ "hd_ground": 3 }), 1, 3),
        // and as they are written now
        (json!({ "hd_ground": true, "ground_set": "snow" }), 1, 3),
        (json!({ "hd_ground": false, "ground_set": "first" }), 0, 1),
    ];
    for (values, fine, now) in cases {
        for (n, base) in BUILTIN.into_iter().enumerate() {
            let mut list = values.as_object().unwrap().clone();
            wusel_options::text::renew(&mut list, n);
            assert_eq!(list["hd_ground"], json!(fine != 0), "{base}: {values}");
            assert_eq!(list.get("ground_set").map_or("map", |w| w.as_str().unwrap()), words[now as usize], "{base}: {values}");
            let data = json!({ "name": "Old", "base": base, "values": values });
            std::fs::write(f.file("my-old"), data.to_string()).unwrap();
            let (file, a) = f.0.read("my-old").unwrap();
            let (code, b) = from_text(&encode(Kind::Preset, "0.5.0", &data)).unwrap();
            for p in [&file, &code] {
                assert_eq!([value(p, "hd_ground"), value(p, "ground_set")], [fine, now], "{data}");
            }
            assert!(a.unknown.is_empty() && b.unknown.is_empty(), "{data}: {:?} {:?}", a.unknown, b.unknown);
            f.0.save(&file).unwrap();
            assert_eq!(f.0.load("my-old").unwrap(), file, "{data}");
        }
    }
}

/// The bar of Settlers IV and what stands in its panel were two options once. Nobody gets the stocks twice
/// out of that, and nobody loses them.
#[test]
fn stocks_of_older_presets() {
    let f = Folder::new("stocks");
    let words = ["panel", "corner", "both", "nothing", "numbers"];
    let cases = [
        (json!({ "counters": true, "side_block": "original" }), 1),
        (json!({ "counters": true, "side_block": "nothing" }), 1),
        (json!({ "counters": true, "side_block": "numbers" }), 4),
        (json!({ "counters": false, "side_block": "original" }), 0),
        (json!({ "counters": false, "side_block": "nothing" }), 3),
        (json!({ "counters": false, "side_block": "numbers" }), 4),
        // from before there was a block, and when it was a switch
        (json!({ "counters": true }), 1),
        (json!({ "counters": 1, "side_block": 0 }), 1),
        (json!({ "counters": 0, "side_block": 2 }), 3),
        (json!({ "counters": false, "side_block": true }), 4),
        (json!({ "counters": true, "side_block": false }), 1),
        // and as they are written now: the bar of Settlers III says nothing about Settlers IV
        (json!({ "counters": true, "stock_view": "panel" }), 0),
        (json!({ "counters": true, "stock_view": "both" }), 2),
        (json!({ "counters": true, "side_block": "original", "stock_view": "nothing" }), 3),
    ];
    for (values, said) in cases {
        for (n, base) in BUILTIN.into_iter().enumerate() {
            // (Wusel had nothing there: nobody chose that)
            let old = values.get("stock_view").is_none();
            let now = if old && said == 3 && n == RECOMMENDED { 0 } else { said };
            // the pages of the menu read presets with a table of their own
            let mut list = values.as_object().unwrap().clone();
            wusel_options::text::renew(&mut list, n);
            let word = if now == said { json!(words[now as usize]) } else { Value::Null };
            assert_eq!((list.get("stock_view").unwrap_or(&Value::Null), list.get("side_block")), (&word, None), "{base}: {values}");
            let data = json!({ "name": "Old", "base": base, "values": values });
            std::fs::write(f.file("my-old"), data.to_string()).unwrap();
            let (file, a) = f.0.read("my-old").unwrap();
            let (code, b) = from_text(&encode(Kind::Preset, "0.5.0", &data)).unwrap();
            assert_eq!([value(&file, "stock_view"), value(&code, "stock_view")], [now; 2], "{data}");
            assert!(a.unknown.is_empty() && b.unknown.is_empty(), "{data}: {:?} {:?}", a.unknown, b.unknown);
            let bar = i32::from(values["counters"] == json!(true) || values["counters"] == json!(1));
            assert_eq!(value(&file, "counters"), bar, "Settlers III keeps its own: {data}");
            // saved and read once more it is the same
            f.0.save(&file).unwrap();
            let written = &f.json("my-old")["values"];
            assert_eq!((&written["stock_view"], &written["side_block"]), (&json!(words[now as usize]), &Value::Null));
            assert_eq!(value(&f.0.load("my-old").unwrap(), "stock_view"), now);
        }
    }
    // a preset that says nothing of it is as the original
    for (base, now) in BUILTIN.into_iter().zip([0; 3]) {
        std::fs::write(f.file("my-other"), json!({ "name": "Other", "base": base, "values": { "clock": "time" } }).to_string()).unwrap();
        assert_eq!(value(&f.0.load("my-other").unwrap(), "stock_view"), now, "{base}");
    }
    // the second view of the map was off in Wusel as well; whoever switches it off now means it
    for (base, more, off) in [(RECOMMENDED, json!({}), 0), (0, json!({}), 1), (RECOMMENDED, json!({ "stock_view": "panel" }), 1)] {
        let mut values = json!({ "side_block": "nothing", "second_view": "off" });
        values.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        std::fs::write(f.file("my-view"), json!({ "name": "View", "base": BUILTIN[base], "values": values }).to_string()).unwrap();
        assert_eq!(value(&f.0.load("my-view").unwrap(), "second_view"), off, "{values}");
    }
}

/// The rules of a match without its preset, as savegames have them, are still called by its name.
#[test]
fn rules_are_like_a_preset() {
    for game in [Game::S1, Game::S2, Game::S3, Game::S4] {
        for base in 0..BUILTIN.len() {
            let mut rules = Preset::builtin(base).rules(&[game]);
            let (like, others) = most_like(&rules, game);
            // (two of them may have the same rules)
            let same = |a: usize| Preset::builtin(a).rules(&[game]).into_iter().filter(|r| !BESIDE.contains(&&*r.0)).collect::<Vec<_>>();
            assert_eq!((same(like), others), (same(base), 0), "{game:?} {base}");
            // what is chosen beside the rules says nothing about them
            rules.iter_mut().filter(|r| BESIDE.contains(&&*r.0)).for_each(|r| r.1 = 1);
            assert_eq!(most_like(&rules, game), (like, 0), "{game:?} {base}");
        }
        let mut rules = Preset::builtin(RECOMMENDED).rules(&[game]);
        let counts = |key: &str| find(key).is_some_and(|o| o.kind == Of::Switch && o.fits(&[game])) && !BESIDE.contains(&key) && !EXPERIMENTAL.contains(&key);
        let own = rules.iter_mut().find(|r| counts(&r.0)).unwrap();
        own.1 = 1 - own.1;
        assert_eq!(most_like(&rules, game), (RECOMMENDED, 1), "{game:?}");
    }
    assert!(BESIDE.iter().all(|key| find(key).is_some_and(|o| o.scope == Scope::Rule)));
}

/// In Settlers IV "Original" and "Wusel" are the same but for the transport and what goes with it. Who plays exactly as the
/// original has nothing of it, and no other game changes.
#[test]
fn the_same_rules_in_settlers_iv() {
    let of = |base: usize, game: Game| Preset::builtin(base).rules(&[game]);
    let (original, wusel) = (of(1, Game::S4), of(RECOMMENDED, Game::S4));
    // (whom people play is chosen beside the rules)
    let differ = original.iter().zip(&wusel).filter(|(a, b)| a.1 != b.1 && !BESIDE.contains(&&*a.0)).map(|(a, _)| &*a.0);
    assert_eq!(differ.collect::<BTreeSet<&str>>(), BTreeSet::from(["trade_first", "transport_limit_grows", "transport_order"]));
    assert_eq!([&original, &wusel].map(|r| ["transport_order", "transport_limit_grows", "trade_first"].map(|key| value_in(r, key))), [[0, 1, 0], [1, 0, 1]]);
    for rules in [&original, &wusel] {
        let all = ["make_way", "coop_campaign", "shared_tribes", "host_speed", "tribes", "settler_limit", "paths_planted", "same_tribes", "start_choose", "handicap", "goods_early"];
        assert_eq!(all.map(|key| value_in(rules, key)), [1, 1, 1, 1, 0, 3, 0, 0, 0, 0, 0]);
    }
    for (key, v) in of(0, Game::S4) {
        let o = find(&key).unwrap();
        assert_eq!(v, o.in_games(o.presets[0], &[Game::S4]), "{key}");
    }
    for base in 0..BUILTIN.len() {
        assert!(of(base, Game::S3).iter().all(|(key, v)| find(key).is_some_and(|o| *v == o.in_games(o.presets[base], &[Game::S3]))), "{base}");
    }
}

/// An own preset of an older release says something else about what is decided: it is kept in its file and its code, and a new
/// match has it as everybody.
#[test]
fn what_an_own_preset_says_about_it() {
    let mut p = Preset::own("Mine", RECOMMENDED);
    for (key, v) in [("make_way", 0), ("paths_planted", 2), ("same_tribes", 4), ("transport_order", 0)] {
        set(&mut p, key, v);
    }
    let (same, _) = from_text(&p.to_text("1")).unwrap();
    assert_eq!(["make_way", "paths_planted", "same_tribes"].map(|key| value(&same, key)), [0, 2, 4]);
    let rules = p.rules(&[Game::S4]);
    assert_eq!(["make_way", "paths_planted", "same_tribes", "transport_order", "trade_first"].map(|key| value_in(&rules, key)), [1, 0, 0, 0, 0]);
    // (it still has other rules than Wusel, by the transport)
    assert!(!p.has_rules_of(&Preset::builtin(RECOMMENDED), &[Game::S4]));
    set(&mut p, "transport_order", 1);
    assert!(p.has_rules_of(&Preset::builtin(RECOMMENDED), &[Game::S4]));
    // while a match is arranged, the transport may change, and what goes with it follows when it begins
    let mut rules = p.rules(&[Game::S4]);
    rules.iter_mut().filter(|r| r.0 == "transport_order").for_each(|r| r.1 = 2);
    settle(&mut rules, Game::S4);
    assert_eq!(value_in(&rules, "trade_first"), 0);
    let mut other = vec![("transport_order".to_string(), 1)];
    settle(&mut other, Game::S3);
    assert_eq!(other.len(), 1);
    settle(&mut other, Game::S4);
    assert_eq!(value_in(&other, "trade_first"), 1);
}

/// Whatever a preset says, a new match has the tribes of Settlers IV only: its host allows others.
#[test]
fn the_tribes_are_chosen_anew() {
    use wusel_options::tribes::{ALL, OWN, allowed};
    let mut p = Preset::own("Mine", RECOMMENDED);
    set(&mut p, "tribes", ALL);
    let (same, _) = from_text(&p.to_text("1")).unwrap();
    assert_eq!((value(&same, "tribes"), allowed(&same.rules(&[Game::S4]))), (ALL, OWN));
    for base in 0..BUILTIN.len() {
        let rules = Preset::builtin(base).rules(&[Game::S4]);
        assert_eq!((value_in(&rules, "tribes"), allowed(&rules)), (0, OWN));
        assert!(!rules.iter().any(|r| r.0 == "more_tribes"), "that is for Settlers III");
    }
    // and the match with others has the rules of its preset
    let mut rules = Preset::builtin(RECOMMENDED).rules(&[Game::S4]);
    rules.iter_mut().filter(|r| r.0 == "tribes").for_each(|r| r.1 = ALL);
    assert_eq!(most_like(&rules, Game::S4), (RECOMMENDED, 0));
    // a preset of an older release had a switch for the Dark Tribe: it is read, and nobody is told
    let old = json!({ "name": "Old", "base": BUILTIN[RECOMMENDED], "values": { "dark_tribe": true } });
    let f = Folder::new("dark");
    std::fs::write(f.file("my-dark"), old.to_string()).unwrap();
    let (old, now) = (f.0.load("my-dark").unwrap(), Preset::builtin(RECOMMENDED));
    assert!(old.unknown().is_empty() && old.rules(&[Game::S4]) == now.rules(&[Game::S4]));
}

/// Matches, savegames and recordings of older releases have two switches instead of the choice.
#[test]
fn the_switches_of_before_are_tribes() {
    use wusel_options::{renew_rules, tribes::{ALL, DARK, OF_THREE, OWN, allowed}};
    let of = |all: &[(&str, i32)]| all.iter().map(|(k, v)| (k.to_string(), *v)).collect::<Vec<_>>();
    for (rules, want) in [
        (of(&[]), OWN),
        (of(&[("dark_tribe", 0), ("more_tribes", 0)]), OWN),
        (of(&[("dark_tribe", 1)]), OWN | DARK),
        (of(&[("more_tribes", 1)]), OWN | OF_THREE),
        (of(&[("dark_tribe", 1), ("more_tribes", 1)]), ALL),
        // (what is said today counts)
        (of(&[("dark_tribe", 1), ("more_tribes", 1), ("tribes", 0)]), OWN),
        (of(&[("more_tribes", 1), ("tribes", 1)]), 1),
        // (somebody has to be there to play, and the Dark Tribe alone is not enough)
        (of(&[("tribes", DARK)]), OWN | DARK),
        (of(&[("tribes", OF_THREE)]), OF_THREE),
        (of(&[("tribes", 5000)]), ALL),
    ] {
        assert_eq!(allowed(&rules), want, "{rules:?}");
        let mut new = rules.clone();
        renew_rules(&mut new);
        assert_eq!(allowed(&new), want, "{new:?}");
        assert!(!new.iter().any(|r| r.0 == "dark_tribe"));
        assert_eq!(value_in(&new, "more_tribes"), value_in(&rules, "more_tribes"), "a match of Settlers III has it still");
    }
}

/// A match of an older release, as its savegame has it, is still called by the preset it began with.
#[test]
fn older_matches_are_like_their_preset() {
    // (what no release had yet, and what only Wusel had)
    let new = ["archers_alike", "quarter_strength", "converted_beside", "lasting_ground", "level_first", "seats_count", "unload_there", "dark_full", "transport_limit_grows"];
    let other = ["stone_mine"];
    for base in [0, 1, RECOMMENDED] {
        let then = |key: &str, v: i32| match key {
            _ if new.contains(&key) => 0,
            _ if other.contains(&key) => (base == RECOMMENDED).into(),
            "transport_order" => [0, 2, 1][base],
            _ => v,
        };
        let all = OPTIONS.iter().filter(|o| o.in_presets() && o.scope == Scope::Rule && o.fits(&[Game::S4]));
        let rules: Vec<(String, i32)> = all.map(|o| (o.key.to_string(), then(o.key, o.in_games(o.presets[base], &[Game::S4])))).collect();
        assert_eq!(most_like(&rules, Game::S4), (base, 0));
    }
}

/// In a mission nobody has agreed on anything, and its computer players are those of the original. It is still called by its
/// preset: the table of its soldiers depends on it, also after a savegame.
#[test]
fn missions_are_like_their_preset() {
    let not_there = [
        "sturdy_computers", "computer_towers", "computer_provoked", "quarter_strength", "peaceful", "peace_time", "peace_wall", "peace_machines", "peace_axis", "all_mines", "endless_fish", "ground_stays",
        "allied_ferries", "leader_for_all", "paths_planted", "statistics_of_others", "giving_up", "beaten_rest", "trades_at_once", "goods_early",
    ];
    for base in 0..BUILTIN.len() {
        let mut rules = Preset::builtin(base).rules(&[Game::S4]);
        rules.iter_mut().filter(|r| not_there.contains(&&*r.0)).for_each(|r| r.1 = 0);
        assert_eq!(most_like(&rules, Game::S4).0, base);
    }
}

/// The box of explanations of 0.5.5294 and before could have a frame or a line of its own. It is one box now, and nothing
/// else in such a file is lost.
#[test]
fn explanations_of_older_presets() {
    let f = Folder::new("explanations");
    for (n, (was, now)) in [("original", 0), ("frame", 1), ("line", 1), ("pointer", 1)].into_iter().enumerate() {
        let old = json!({ "base": "recommended", "name": "Abends", "values": { "explain_beside": was, "replays": false, "settler_limit": "quadruple", "to_the_edges": false } });
        let id = format!("my-{n}");
        std::fs::write(f.file(&id), old.to_string()).unwrap();
        let (p, report) = f.0.read(&id).unwrap();
        assert_eq!(value(&p, "explain_beside"), now, "{was}");
        assert_eq!((p.name.as_str(), p.base), ("Abends", 2));
        assert_eq!(["replays", "settler_limit", "to_the_edges"].map(|k| value(&p, k)), [0, 2, 0], "{was}");
        assert!(report.unknown.is_empty(), "{was}: {:?}", report.unknown);
        f.0.save(&p).unwrap();
        assert_eq!(f.0.load(&id).unwrap(), p);
        assert_eq!(f.json(&id)["values"]["settler_limit"], "quadruple");
    }
}

#[test]
fn files_are_forgiven() {
    let f = Folder::new("odd");
    let odd = r#"{"name":"Odd","base":"vanilla","values":{"replays":7,"frame_log":-3,"nonsense":1,"language":5,"split_screen":true}}"#;
    std::fs::write(f.file("odd"), odd).unwrap();
    std::fs::write(f.file("broken"), "{").unwrap();
    std::fs::write(f.file("something-else"), r#"{"a":1}"#).unwrap();
    std::fs::write(f.file("not_an_id"), odd).unwrap();
    let (p, report) = f.0.read("odd").unwrap();
    assert_eq!(p.base, 0);
    assert_eq!(["replays", "frame_log", "split_screen", "fullscreen_key"].map(|k| value(&p, k)), [1, 0, 1, 1]);
    assert!(!p.values.contains_key("nonsense") && !p.values.contains_key("language"));
    assert_eq!(report.unknown, ["language", "nonsense"]);
    assert_eq!(report.limited, [("frame_log".to_owned(), 0), ("replays".to_owned(), 1)]);
    assert!(f.0.load("broken").is_none());
    assert_eq!(f.0.list().len(), 5);
}

/// From a later version: other options, words, games and things around them.
fn future() -> Value {
    json!({
        "name": "Übermorgen", "base": "hardcore", "description": "Zwei\nZeilen", "author": "Somebody", "colour": [1, 2],
        "values": {
            "replays": "network-only", "settler_limit": "octuple", "fire_duration": 1000, "endless_fish": true,
            "moon_phase": "full", "ship_speed": "fast"
        },
        "numbers": {
            "s5": { "castle.cost.stone": 3 },
            "s4": { "2/woodcutter.cost.boards": 3, "tower.shape": "round", "tower.height": 9_999_999_999u64 },
            "s2": "all"
        }
    })
}

#[test]
fn nothing_is_lost() {
    let text = encode(Kind::Preset, "7.0.1", &future());
    let (p, report) = from_text(&text).unwrap();
    assert_eq!(report.engine, "7.0.1");
    assert_eq!((p.name.as_str(), p.author.as_str(), p.description.as_str()), ("Übermorgen", "Somebody", "Zwei\nZeilen"));
    let unknown = ["base = hardcore", "moon_phase", "s5", "replays = network-only", "settler_limit = octuple", "s2 = all", "s4: tower.shape = round"];
    for u in unknown {
        assert!(report.unknown.iter().any(|x| x == u), "{u}: {:?}", report.unknown);
    }
    assert_eq!(report.unknown.len(), unknown.len() + 2, "{:?}", report.unknown); // and the colour, the height
    assert_eq!(report.limited, [("fire_duration".to_owned(), 400)]);
    // rules it cannot read are the original's, its own things as in the preset it was made from
    assert_eq!(["settler_limit", "replays", "fire_duration", "ship_speed", "endless_fish"].map(|k| value(&p, k)), [0, 1, 400, 3, 1]);
    assert_eq!(p.numbers(Game::S4).0.get("2/woodcutter.cost.boards"), Some(&3));

    // through a file and back into a text: all of it is still there
    let f = Folder::new("future");
    let mut p = f.0.add(p).unwrap();
    assert_eq!(p.id, "my-bermorgen");
    let holds = |data: &Value| {
        for (key, v) in future().as_object().unwrap() {
            match v.as_object() {
                Some(inner) => inner.iter().for_each(|(k, v)| assert_eq!(&data[key][k], v, "{key}: {k}")),
                None => assert_eq!(&data[key], v, "{key}"),
            }
        }
    };
    holds(&f.json(&p.id));
    let again = f.0.load(&p.id).unwrap();
    assert_eq!(again, p);
    holds(&wusel_share::find(&again.to_text("0.3.0")).unwrap().data);
    let mut copy = f.0.copy(&again, "Copy").unwrap();
    copy.name = p.name.clone();
    holds(&wusel_share::find(&copy.to_text("")).unwrap().data);

    // until somebody changes it
    set(&mut p, "settler_limit", 1);
    p.set_numbers(Game::S2, Changes([("a.b".to_owned(), 1)].into()));
    f.0.save(&p).unwrap();
    let data = f.json(&p.id);
    assert_eq!((&data["values"]["settler_limit"], &data["values"]["replays"]), (&json!("double"), &json!("network-only")));
    assert_eq!(data["numbers"]["s2"], json!({ "a.b": 1 }));
}

/// Every value of every option by its name, there and back.
#[test]
fn text_and_back() {
    for o in OPTIONS.iter().filter(|o| o.in_presets()) {
        let mut v = o.step(0, 1);
        loop {
            let mut p = Preset::own("Ä – 尺寸", 1);
            p.set(o, v);
            let (q, report) = from_text(&p.to_text("0.3.0")).unwrap();
            assert!(report.unknown.is_empty() && report.limited.is_empty() && report.missing.is_empty(), "{}: {report:?}", o.key);
            assert_eq!((q.value(o), q.name.as_str(), q.base), (v, "Ä – 尺寸", 1), "{}", o.key);
            assert!(p.differences(&q).is_empty());
            if v == 0 {
                break;
            }
            v = o.step(v, 1);
        }
    }
}

/// Players read Original and Wusel. Files, codes and savegames keep the names they always had, and what
/// somebody writes by hand may have either, also the names that the two had before.
#[test]
fn both_names_of_a_preset() {
    assert_eq!(BUILTIN, ["vanilla", "vanilla-plus", "recommended"], "these are in files: they stay");
    let f = Folder::new("names");
    for (n, shown) in ["Strict-Vanilla", "Original", "Wusel"].into_iter().enumerate() {
        let before = [shown, "Classic", "Modern"][n];
        for name in [BUILTIN[n], shown, &shown.to_lowercase(), before, &before.to_lowercase()] {
            assert_eq!(f.0.load(name).map(|p| p.id), Some(BUILTIN[n].to_string()), "{name}");
            let code = encode(Kind::Preset, "0.6.0", &json!({ "name": "By hand", "base": name, "values": {} }));
            assert_eq!(from_text(&code).unwrap().0.base, n, "{name}");
        }
        // what others get can be read by every release
        let code = Preset::own("For a friend", n).to_text("0.6.0");
        assert_eq!(wusel_share::find(&code).unwrap().data["base"], BUILTIN[n]);
    }
    assert!(f.0.load("nothing").is_none());
    // somebody's own may be called like that
    let own = f.0.add(Preset::own("Original", RECOMMENDED)).unwrap();
    assert_eq!((f.0.load(&own.id).unwrap().custom, f.0.load("original").unwrap().custom), (true, false));
}

/// A code has a personal option only if it differs from the preset it was made from. Any release reads
/// the same out of it, and a file has them all (what is the same for several games once).
#[test]
fn personal_options_in_a_code() {
    for base in 0..3 {
        for o in OPTIONS.iter().filter(|o| o.in_presets() && o.personal) {
            let mut p = Preset::own("Mine", base);
            let mentioned = |p: &Preset| {
                let data = wusel_share::find(&p.to_text("0.6.0")).unwrap().data;
                OPTIONS.iter().filter(|o| o.personal && !data["values"][o.key].is_null()).map(|o| o.key).collect::<Vec<_>>()
            };
            assert!(mentioned(&p).is_empty(), "{}", o.key);
            let other = o.step(p.value(o), 1);
            p.set(o, other);
            assert_eq!(mentioned(&p), [o.key]);
            let (q, report) = from_text(&p.to_text("0.6.0")).unwrap();
            assert_eq!((q.value(o), report.missing.len()), (other, 0), "{}", o.key);
            assert!(OPTIONS.iter().filter(|o| o.in_presets()).all(|o| q.value(o) == p.value(o)), "{}", o.key);
        }
    }
    let f = Folder::new("personal");
    let id = f.0.add(Preset::own("Mine", 2)).unwrap().id;
    let file = f.json(&id);
    assert!(OPTIONS.iter().filter(|o| o.in_presets()).all(|o| file["values"][o.key].is_null() == (shared(o.key) != o.key)));
}

/// What a code does not mention came later.
#[test]
fn missing_entries() {
    let code = encode(Kind::Preset, "0.1.0", &json!({ "name": "Old", "base": "recommended", "values": { "endless_fish": true } }));
    let (p, report) = from_text(&code).unwrap();
    for o in OPTIONS.iter().filter(|o| o.in_presets()) {
        let expected = match o.scope {
            _ if o.key == "endless_fish" => 1,
            Scope::Rule => 0,
            _ => o.presets[2],
        };
        assert_eq!(p.value(o), expected, "{}", o.key);
    }
    assert_eq!(report.missing.len(), OPTIONS.iter().filter(|o| o.in_presets() && !o.personal && shared(o.key) == o.key).count() - 1);
    // and stays so when it is passed on
    let (again, report) = from_text(&p.to_text("0.3.0")).unwrap();
    assert!(again.differences(&p).is_empty() && report.missing.is_empty());
}

#[test]
fn in_a_chat_and_cut() {
    let mut p = Preset::own("Friday", 1);
    set(&mut p, "sea_attacks", 2);
    let text = p.to_text("0.3.0");
    let lines: Vec<String> = text.as_bytes().chunks(70).map(|l| format!("> {}\r\n", String::from_utf8_lossy(l))).collect();
    let (q, _) = from_text(&format!("Hi all, Wusel Engine tonight? ```\n{}``` see you", lines.concat())).unwrap();
    assert_eq!(value(&q, "sea_attacks"), 2);
    // from the end of the prefix on
    let head = text.find('-').unwrap() + 1;
    for part in 0..10 {
        let cut = &text[..head + (text.len() - head) * part / 10];
        assert!(matches!(from_text(cut), Err(Error::Code(wusel_share::Error::Cut))), "{cut}");
    }
    assert_eq!(from_text("hello"), Err(Error::Code(wusel_share::Error::None)));
    assert_eq!(from_text(&encode(Kind::Map, "1", &json!({ "seed": 1 }))), Err(Error::NoPreset));
    for no_preset in [json!(null), json!([1, 2]), json!("text")] {
        assert_eq!(from_text(&encode(Kind::Preset, "1", &no_preset)), Err(Error::NoPreset));
    }
}

#[test]
fn compare() {
    let plus = Preset::builtin(1);
    let mut p = Preset::own("Mine", 1);
    assert!(p.differences(&plus).is_empty());
    let has_rules = |p: &Preset| [Game::S2, Game::S3, Game::S4].map(|g| p.has_rules_of(&plus, &[g]));
    set(&mut p, "replays", 1);
    assert_eq!(has_rules(&p), [true; 3], "his own business");
    set(&mut p, "open_map", 1);
    assert_eq!(has_rules(&p), [false, false, true]);
    set(&mut p, "open_map", 0);
    p.set_numbers(Game::S4, Changes([("tower.health".to_owned(), 7)].into()));
    assert_eq!(has_rules(&p), [true, true, false]);
    let found: Vec<String> = p
        .differences(&plus)
        .iter()
        .map(|d| match *d {
            Difference::Option { option, here, there } => format!("{} {here} {there}", option.key),
            Difference::Number { game, name, here, there } => format!("{game} {name} {here:?} {there:?}"),
        })
        .collect();
    assert_eq!(found, ["replays 1 0", "s4 tower.health Some(7) None"]);
    p.set_numbers(Game::S4, Changes::default());
    assert_eq!(p.numbers(Game::S4), &Changes::default());
    assert_eq!(p.differences(&plus).len(), 1);
}

#[test]
fn numbers_are_checked_by_their_game() {
    let changes = Changes([("tower.health".to_owned(), 7000), ("ladder.length".to_owned(), 2)].into());
    let mut p = Preset::own("Mine", 0);
    p.set_numbers(Game::S4, changes.clone());
    let (q, mut report) = from_text(&p.to_text("1")).unwrap();
    assert_eq!(q.numbers(Game::S4), &changes);
    let tower = Stat {
        name: "tower.health".into(),
        old: &[],
        subject: wusel_stats::Subject::Building,
        of: "TOWER".into(),
        field: "health".into(),
        tribe: None,
        unit: Unit::Points,
        original: 100,
        min: 1,
        max: 1000,
    };
    report.check_numbers(&q, Game::S4, &[tower]);
    assert_eq!(report.unknown, ["s4: ladder.length"]);
    assert_eq!(report.limited, [("s4: tower.health".to_owned(), 1000)]);
}

/// A preset with a description, thirty changed options and fifty changed
/// numbers still fits into one message of Discord.
#[test]
fn fits_into_a_message() {
    let mut p = Preset::own("Friday evening rules", 2);
    p.description = "Our rules for four players on Friday: long games, no sea attacks, expensive towers.".into();
    p.author = "Somebody".into();
    let sizes = |p: &Preset| p.to_text("0.3.700").len();
    let plain = sizes(&p);
    for (i, o) in OPTIONS.iter().filter(|o| o.in_presets()).enumerate().filter(|(i, _)| i % 2 == 0).take(30) {
        let v = (0..=i % 3).fold(p.value(o), |v, _| o.step(v, 1));
        p.set(o, v);
    }
    let options = sizes(&p);
    let buildings = ["woodcutter", "sawmill", "stonecutter", "forester", "farm", "mill", "bakery", "waterworks", "tower.small", "tower.large"];
    let fields = ["cost.boards", "cost.stone", "work.time", "health", "radius"];
    let names = buildings.iter().enumerate().flat_map(|(b, name)| {
        fields.iter().enumerate().map(move |(f, field)| (format!("{}/{name}.{field}", b % 3), (b * 37 + f * 101) as i32 % 250))
    });
    p.set_numbers(Game::S4, Changes(names.collect()));
    let numbers = sizes(&p);
    println!("characters: {plain} as Modern, {options} with 30 options changed, {numbers} with 60 numbers too");
    // the message's limit is 2000 characters; every option takes about 20 of them
    assert!(plain < 1500 && options < 1600 && numbers < 2000, "{plain} {options} {numbers}");
    let (q, report) = from_text(&p.to_text("0.3.700")).unwrap();
    assert!(q.differences(&p).is_empty() && report.unknown.is_empty());
}

/// Codes of all versions, in `codes.txt`, and what they must give for ever.
#[test]
fn old_codes() {
    let mut codes = 0;
    for part in include_str!("codes.txt").split("\n\n").filter(|p| !p.trim_start().starts_with('#')) {
        let mut lines = part.lines().filter(|l| !l.trim().is_empty());
        let Some(code) = lines.next() else { continue };
        let (p, report) = from_text(code).unwrap_or_else(|e| panic!("{code}: {e}"));
        assert!(report.missing.iter().all(|k| find(k).is_some()));
        for line in lines {
            let (key, expected) = line.split_once(" = ").unwrap_or_else(|| panic!("{line}"));
            let found = match key.split_once(' ') {
                None if key == "name" => p.name.clone(),
                None if key == "base" => wusel_options::BUILTIN[p.base].into(),
                None if key == "unknown" && report.unknown.is_empty() => "nothing".into(),
                None if key == "unknown" => report.unknown.join(", "),
                Some(("numbers", rest)) => {
                    let (game, name) = rest.split_once(' ').unwrap();
                    p.numbers(Game::from_name(game).unwrap()).0[name].to_string()
                }
                _ => value(&p, key).to_string(),
            };
            assert_eq!(found, expected, "{line}\n{code}");
        }
        codes += 1;
    }
    assert!(codes >= 3, "{codes}");
}

/// Prints new lines for `codes.txt`:
/// `cargo test -p wusel-options --test all presets:: -- --ignored --nocapture new_codes`
#[test]
#[ignore = "prints codes for codes.txt"]
fn new_codes() {
    let engine = env!("CARGO_PKG_VERSION");
    println!("{}\n", Preset::own("All as recommended", 2).to_text(engine));
    let mut p = Preset::own("Every kind", 1);
    for (key, v) in [("endless_fish", 1), ("ship_speed", 3), ("fire_duration", 50), ("woodcutter_range", 9), ("catapult_limit", 3), ("replays", 1)] {
        set(&mut p, key, v);
    }
    p.set_numbers(Game::S4, Changes([("2/woodcutter.cost.boards".to_owned(), 3)].into()));
    println!("{}\n", p.to_text(engine));
    println!("{}\n", encode(Kind::Preset, "7.0.1", &future()));
}

/// There is one main menu now, and some options chose what everybody has now. What somebody has said about the former ones, in a file, a code or what the pages of the menu
/// read, says nothing any more: nobody is told of it, and all else in there counts.
#[test]
fn former_menus_are_forgotten() {
    let f = Folder::new("menus");
    let switches = || vec![json!(true), json!(false), json!(0), json!(1)];
    let words = |of: &[&str]| of.iter().map(|w| json!(w)).chain((0..of.len()).map(|n| json!(n))).collect::<Vec<_>>();
    let former = [
        ("menu", words(&["original", "living", "storybook", "toybox", "village", "oak", "stone"])),
        ("front_page", words(&["plain", "village"])),
        ("menus_tidy", switches()),
        ("menus_drawn", switches()),
        ("menu_hour", words(&["day", "clock", "evening"])),
        // (the mills turn evenly for everybody)
        ("even_sails", switches()),
    ];
    for (key, all) in former {
        assert!(find(key).is_none(), "{key}");
        for was in all {
            let base = json!({ "name": "Old", "base": "vanilla-plus", "values": { "menu_match": "moving", "settler_limit": "quadruple", key: was } });
            std::fs::write(f.file("my-old"), base.to_string()).unwrap();
            let (file, a) = f.0.read("my-old").unwrap();
            let (code, b) = from_text(&encode(Kind::Preset, "0.5.0", &base)).unwrap();
            for (p, said) in [(&file, a), (&code, b)] {
                assert!(said.unknown.is_empty() && said.limited.is_empty(), "{key} = {was}: {:?} {:?}", said.unknown, said.limited);
                assert_eq!([value(p, "menu_match"), value(p, "settler_limit")], [2, 2], "{key} = {was}");
            }
            // it is not written again, and the file reads the same
            f.0.save(&file).unwrap();
            assert_eq!((&f.json("my-old")["values"][key], f.0.load("my-old").unwrap()), (&Value::Null, file), "{key} = {was}");
            let mut list = base["values"].as_object().unwrap().clone();
            wusel_options::text::renew(&mut list, 1);
            assert!(!list.contains_key(key) && list.contains_key("menu_match"), "{key} = {was}");
        }
    }
}

/// Whoever goes from Vanilla to another preset gets all of it.
#[test]
fn a_preset_is_as_the_table_says() {
    let modern = Preset::builtin(RECOMMENDED);
    for o in OPTIONS.iter().filter(|o| o.in_presets()) {
        assert_eq!(modern.value(o), o.presets[RECOMMENDED], "{}", o.key);
    }
}
