//! The folder of presets: thousands of them, broken ones, deleted ones, and what people did with them.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::time::{Duration, Instant, SystemTime};
use wusel_options::store::KEPT_DAYS;
use wusel_options::{Mark, OPTIONS, Preset, SHORT, Store, TOPICS, clean_group, find, former, text, working, working_id};

struct Folder(Store);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("wusel-folder-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Folder(Store { dir })
    }

    fn ids(&self) -> Vec<String> {
        self.0.own().presets.into_iter().map(|p| p.0.id).collect()
    }

    fn deleted(&self) -> Vec<String> {
        self.0.deleted().into_iter().map(|p| p.0.id).collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0.dir);
    }
}

/// Two thousand are read at once, and one that is broken, much too long or something else does not
/// hide the others.
#[test]
fn two_thousand() {
    let f = Folder::new("many");
    let begin = Instant::now();
    for n in 0..2000 {
        let mut p = Preset::own(&format!("Number {n}"), n % 3);
        for o in OPTIONS.iter().filter(|o| o.in_presets()) {
            p.set(o, if n % 11 == 0 { o.step(0, 1) } else { p.value(o) });
        }
        p.id = format!("many-{n}");
        f.0.save(&p).unwrap();
    }
    let written = begin.elapsed();
    let bad: [(&str, &[u8]); 6] =
        [("empty", b""), ("half", b"{\"name\": \"Ha"), ("other", b"{\"a\": 1}"), ("list", b"[1, 2]"), ("bytes", b"\xff\xfe\x00"), ("not_an_id", b"{\"name\": \"x\"}")];
    for (name, bytes) in bad {
        fs::write(f.0.dir.join(format!("{name}.json")), bytes).unwrap();
    }
    fs::File::create(f.0.dir.join("huge.json")).unwrap().set_len(3 << 30).unwrap();
    fs::create_dir(f.0.dir.join("folder.json")).unwrap();
    fs::write(f.0.dir.join("vanilla.json"), "{\"name\": \"Not the real one\"}").unwrap();
    let begin = Instant::now();
    let found = f.0.own();
    let read = begin.elapsed();
    println!("2000 presets: written in {written:?}, read in {read:?}");
    assert_eq!(found.presets.len(), 2000);
    assert_eq!(found.broken, ["bytes.json", "empty.json", "folder.json", "half.json", "huge.json", "list.json", "not_an_id.json", "other.json"]);
    assert!(found.presets.iter().all(|(p, when)| *when > 1_700_000_000 && p.custom));
    assert!(read < Duration::from_secs(5), "{read:?}");
    let all = f.0.list();
    assert_eq!((all.len(), all[0].id.as_str(), all[3].name.as_str()), (2003, "vanilla", "Number 0"));
}

#[test]
fn deleted_and_back() {
    let f = Folder::new("deleted");
    let p = f.0.copy(&Preset::own("Friday", 1), "Friday").unwrap();
    f.0.delete(&p.id).unwrap();
    assert!(f.ids().is_empty() && f.0.load(&p.id).is_none() && f.0.delete(&p.id).is_err());
    let (back, when) = f.0.deleted().remove(0);
    assert_eq!(back, p);
    assert!(SystemTime::UNIX_EPOCH.elapsed().unwrap().as_secs() - when < 100, "the time it was deleted");
    // its place is not taken by another of that name
    let q = f.0.add(Preset::own("Friday", 0)).unwrap();
    assert_ne!(p.id, q.id);
    f.0.restore_as(&p.id, &p.id).unwrap();
    assert_eq!((f.0.load(&p.id), f.deleted().len(), f.ids().len()), (Some(p.clone()), 0, 2));
    assert!(f.0.restore_as(&p.id, &p.id).is_err() && f.0.restore_as("../x", "x").is_err() && f.0.delete("vanilla").is_err());
    // nobody wants the old ones back
    f.0.delete(&p.id).unwrap();
    f.0.delete(&q.id).unwrap();
    let old = SystemTime::now() - Duration::from_secs((KEPT_DAYS + 1) * 24 * 3600);
    let file = f.0.dir.join(format!("deleted/{}.json", p.id));
    fs::File::options().append(true).open(&file).unwrap().set_modified(old).unwrap();
    assert_eq!(f.deleted(), [q.id]);
    assert!(!file.exists());
}

#[test]
fn one_working_copy_for_each() {
    let f = Folder::new("working");
    assert_eq!(["vanilla", "changed-vanilla-plus", "changed-x"].map(working), [None, Some(1), None]);
    let plus = Preset::builtin(1);
    for n in 1..4 {
        let mut p = f.0.working_copy(&plus, "Vanilla+, changed").unwrap();
        assert_eq!((p.id.as_str(), p.differences(&plus).len()), ("changed-vanilla-plus", 0));
        p.set(find("woodcutter_range").unwrap(), 9 + n);
        f.0.save(&p).unwrap();
        // what was there before can be brought back
        assert_eq!((f.ids().len(), f.deleted().len()), (1, n as usize - 1));
    }
    f.0.working_copy(&Preset::builtin(0), "Vanilla, changed").unwrap();
    assert_eq!(f.ids(), [working_id(1), working_id(0)].map(|id| id.to_string()).into_iter().rev().collect::<Vec<_>>());
    // with a name it is a preset like all others
    let p = f.0.rename(&working_id(1), "Wide woods").unwrap();
    assert_eq!((p.id.as_str(), p.value(find("woodcutter_range").unwrap())), ("my-wide-woods", 12));
    assert_eq!(f.ids(), ["changed-vanilla", "my-wide-woods"]);
    // whoever takes everything back has the built-in one again
    let mut p = f.0.load(&working_id(0)).unwrap();
    assert!(p.is_unchanged());
    let o = find("woodcutter_range").unwrap();
    p.set(o, 13);
    assert!(!p.is_unchanged());
    f.0.save(&p).unwrap();
    let before = f.deleted().len();
    f.0.delete(&p.id).unwrap();
    assert_eq!((f.ids().len(), f.deleted().len()), (1, before + 1));
    assert!(f.deleted().iter().all(|id| former(id).is_some() && working(id).is_none()), "{:?}", f.deleted());
    assert_eq!(["changed-vanilla-plus", "changed-vanilla-plus-2", "changed-vanilla-3", "my-2"].map(former), [None, Some(1), Some(0), None]);
    // and it is what it was when it comes back
    let id = f.deleted().into_iter().find(|id| former(id) == Some(0)).unwrap();
    f.0.restore_as(&id, &working_id(0)).unwrap();
    assert!(!f.0.load(&working_id(0)).unwrap().is_unchanged());
}

#[test]
fn what_people_did_with_them() {
    let f = Folder::new("marks");
    assert!(f.0.marks().is_empty());
    let mut a = Mark { star: true, used: 7, ..Mark::default() };
    a.join("  Friday \n evening ");
    a.join("Friday evening");
    a.join("");
    assert_eq!(a.groups, ["Friday evening"]);
    let b = Mark { received: true, added: 5, ..Mark::default() };
    let all = BTreeMap::from([("own-1".to_owned(), a), ("vanilla".to_owned(), b)]);
    let save = |all: &BTreeMap<String, Mark>| f.0.save_marks(all.iter().map(|(id, m)| (id.as_str(), m))).unwrap();
    save(&all);
    assert_eq!(f.0.marks(), all);
    assert!(f.ids().is_empty(), "no preset");
    // a later version knows more, and something has gone wrong
    let file = f.0.dir.join("marks.list");
    let mut data: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    data["own-1"]["colour"] = json!("red");
    data["own-1"]["used"] = json!("yesterday");
    data["own-2"] = json!(3);
    fs::write(&file, data.to_string()).unwrap();
    let mut read = f.0.marks();
    assert_eq!((read.len(), read["own-1"].used, read["own-1"].star), (2, 0, true));
    read.remove("vanilla");
    save(&read);
    let data: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(data, json!({ "own-1": { "star": true, "groups": ["Friday evening"], "colour": "red" } }));
    fs::write(&file, "{ \"own-1").unwrap();
    assert!(f.0.marks().is_empty());
    assert_eq!(clean_group(&"x".repeat(100)).len(), 32);
}

/// The menu reads codes with its own table: it gets the words of today.
#[test]
fn values_as_they_are_called_today() {
    let mut all: Map<String, Value> = Map::new();
    let given = json!({
        "ship_speed": 3, "replays": 1, "open_map": "original", "pace": "original", "fire_duration": "original", "woodcutter_range": 0,
        "sign_duration": 5000, "settler_limit": "octuple", "moon": 5, "language": 3, "coal_mines": "2x"
    });
    all.extend(given.as_object().unwrap().clone());
    text::renew(&mut all);
    let expected = json!({
        "ship_speed": "fast", "replays": true, "open_map": false, "pace": "original", "fire_duration": 100, "woodcutter_range": 6,
        "sign_duration": 5000, "settler_limit": "octuple", "moon": 5, "language": 3, "coal_mines": "2x"
    });
    assert_eq!(Value::Object(all), expected);
}

#[test]
fn what_is_not_known_goes_along() {
    let data = json!({ "name": "x", "colour": 1, "values": { "moon": 5, "replays": "sometimes" }, "numbers": { "s9": { "a.b": 1 }, "s4": { "a.b": "c" } } });
    let (p, _) = text::from_text(&wusel_share::encode(wusel_share::Kind::Preset, "9", &data)).unwrap();
    let unknown = p.unknown();
    let expected = json!({ "colour": 1, "values": { "moon": 5, "replays": "sometimes" }, "numbers": { "s4": { "a.b": "c" } } });
    assert_eq!(Value::Object(unknown.clone()), expected);
    let mut q = Preset::own("x", 2);
    q.set_all_numbers(p.all_numbers().clone());
    q.set_unknown(unknown);
    let data = wusel_share::find(&q.to_text("1")).unwrap().data;
    assert_eq!([&data["colour"], &data["values"]["moon"], &data["numbers"]["s9"]["a.b"]], [&json!(1), &json!(5), &json!(1)]);
    assert_eq!(data["values"]["replays"], "sometimes");
}

#[test]
fn the_first_page_is_short() {
    let all: Vec<&str> = SHORT.iter().flat_map(|part| part.1).copied().collect();
    assert!((5..10).contains(&all.len()), "{all:?}");
    let known = |key: &str| key.strip_prefix("topic:").map_or(find(key).is_some(), |t| TOPICS.iter().any(|x| x.0 == t));
    assert!(all.iter().all(|key| known(key)), "{all:?}");
    assert!(all.iter().enumerate().all(|(n, key)| !all[..n].contains(key)), "{all:?}");
    for (name, of) in TOPICS {
        assert!(of.iter().enumerate().all(|(n, key)| find(key).is_some() && !of[..n].contains(key)), "{name}: {of:?}");
    }
}
