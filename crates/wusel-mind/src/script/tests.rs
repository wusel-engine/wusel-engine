// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::words::{LANGUAGES, Why};
use wusel_match::GameId;

/// A match that is what a test says.
#[derive(Default)]
struct World {
    answers: BTreeMap<(&'static str, &'static str), i64>,
    rivals: Vec<Rival>,
    aims: Aims,
    /// Seconds, and what was done.
    done: Vec<(u32, Wish)>,
    fails: Option<Why>,
    said: Vec<Said>,
}

struct Look<'a>(&'a World);

impl Eyes for Look<'_> {
    fn answer(&mut self, ask: Ask, of: Option<&'static Thing>) -> Option<i64> {
        self.0.answers.get(&(ask.words().name, of.map_or("", |t| t.name))).copied()
    }
    fn rivals(&mut self) -> Vec<Rival> {
        self.0.rivals.clone()
    }
}

struct Do<'a>(&'a mut Aims, &'a mut Vec<(u32, Wish)>, u32, Option<Why>);

impl Hands for Do<'_> {
    fn aim(&mut self, aims: &Aims) {
        *self.0 = aims.clone();
    }
    fn act(&mut self, wish: &Wish) -> Result<(), Why> {
        self.1.push((self.2, *wish));
        self.3.map_or(Ok(()), Err)
    }
    fn has_no_place(&self, _: &'static Thing) -> bool {
        false
    }
}

impl World {
    fn set(&mut self, ask: &'static str, of: &'static str, v: i64) {
        self.answers.insert((ask, of), v);
    }

    /// Every second from `from` to before `to`.
    fn run(&mut self, mind: &mut Mind, from: u32, to: u32) {
        for t in from..to {
            let (mut aims, mut done) = (std::mem::take(&mut self.aims), Vec::new());
            mind.think(t, &mut Look(self), &mut Do(&mut aims, &mut done, t, self.fails));
            self.aims = aims;
            self.done.extend(done);
            self.said.extend(mind.take_said());
        }
    }

    fn said(&self) -> Vec<&str> {
        self.said.iter().map(|s| s.text.as_str()).collect()
    }

    fn errors(&self) -> Vec<&str> {
        self.said.iter().filter(|s| s.is_error).map(|s| s.text.as_str()).collect()
    }
}

/// It thinks every three seconds.
fn mind(script: &str) -> Mind {
    let recipe = Recipe { games: vec!["s4".into()], script: script.into(), ..Recipe::default() };
    Mind::new(&recipe, 3, 7, 0)
}

fn play(script: &str, seconds: u32) -> World {
    let (mut m, mut w) = (mind(script), World::default());
    w.run(&mut m, 0, seconds);
    w
}

#[test]
fn it_looks_and_acts() {
    let mut m = mind(
        r#"
        me:want("sawmill", 3)
        me:want("soldiers", 80)
        every(60, function()
          if me.soldiers > 40 and me:count("board") >= 5 then print(me:attack("weakest", 60)) end
        end)
        print(me.level, me.mana, match.time, me:count("sawmill"))
        "#,
    );
    let mut w = World::default();
    w.set("soldiers", "", 41);
    w.set("stock", "board", 5);
    w.run(&mut m, 0, 100);
    let attack = Wish { act: Act::Attack, of: About::Enemy(Whom::Weakest), n: 60, minutes: 0 };
    assert_eq!(w.done.iter().map(|d| d.1).collect::<Vec<_>>(), [attack], "{:?}", w.said);
    assert!((60..66).contains(&w.done[0].0));
    assert_eq!(w.aims.wants.iter().map(|x| (x.0.name, x.1)).collect::<Vec<_>>(), [("sawmill", 3)]);
    assert_eq!((w.aims.soldiers, w.aims.land), (Some(80), None));
    w.fails = Some(Why::NoSoldiers);
    w.run(&mut m, 100, 130);
    assert_eq!(w.said()[..2], ["3\tnil\t0\t0", "true"]);
    assert_eq!(w.said()[2], format!("false\t{}", Why::NoSoldiers.text("en")));
    w.set("soldiers", "", 40);
    w.run(&mut m, 130, 400);
    assert_eq!(w.done.len(), 2);
}

/// Conditions and what follows are written as in maps.
#[test]
fn rules_are_those_of_maps() {
    let mut m = mind(
        r#"
        rule{ when = { { "soldiers", me, ">", 60 }, { "time", ">", 2 } }, does = { { "attack", me, "nearest", 80 }, { "mood", me, "attack", 30, 5 } }, pause = 5 }
        rule{ on = "attacked", does = { { "peace", me, 3 } }, times = 1 }
        "#,
    );
    let mut w = World::default();
    w.set("soldiers", "", 61);
    w.set("attackers", "", 0);
    w.run(&mut m, 0, 900);
    let when: Vec<u32> = w.done.iter().map(|d| d.0 / 60).collect();
    assert_eq!((when, w.said()), (vec![2, 7, 12], vec![]));
    assert_eq!((w.aims.of(Trait::Attack), w.aims.peace), (80, false));
    w.set("attackers", "", 9);
    w.run(&mut m, 900, 906);
    assert!(w.aims.peace);
}

#[test]
fn it_waits_and_goes_on() {
    let w = play(
        r#"
        local n = 0
        local h = every(10, function() n = n + 1 end)
        after(35, function() print("later", match.time) h:stop() end)
        start(function() wait(100) print("waited", match.time) end)
        print(wait_until(function() return n >= 2 end, 60), n)
        print(wait_until(function() return n > 100 end, 30), match.time)
        "#,
        200,
    );
    assert_eq!(w.said(), ["true\t2", "later\t36", "nil\t54", "waited\t102"]);
}

#[test]
fn it_hears_what_happens() {
    let mut m = mind(
        r#"
        for _, e in ipairs{ "attacked", "tower_lost", "tower_taken", "enemy_seen", "player_lost" } do
          on(e, function(what) print(what.event, what.player and what.player.number, what.player and what.player.soldiers) end)
        end
        once("enemy_seen", function() print("once") end)
        "#,
    );
    let mut w = World::default();
    let far = |player| Rival { player, ..Rival::default() };
    w.rivals = vec![far(2), far(5)];
    w.run(&mut m, 0, 30);
    assert_eq!(w.said(), [""; 0]);
    w.rivals = vec![far(2), Rival { player: 5, soldiers: Some(12), land: None }];
    w.set("attackers", "", 3);
    w.set("lost", "", 1);
    w.run(&mut m, 30, 60);
    assert_eq!(w.said(), ["attacked\tnil\tnil", "tower_lost\tnil\tnil", "enemy_seen\t5\t12", "once"]);
    w.said.clear();
    w.rivals = vec![Rival { land: Some(80), ..far(2) }];
    w.set("conquered", "", 1);
    w.run(&mut m, 60, 90);
    assert_eq!(w.said(), ["tower_taken\tnil\tnil", "enemy_seen\t2\tnil", "player_lost\t5\tnil"]);
}

#[test]
fn enemies_can_be_chosen() {
    let mut m = mind(
        "for _, e in ipairs(enemies) do if (e.land or 0) > 50 then me:attack(e) end end  print(#enemies, enemies[1].alive, tostring(enemies[2]))",
    );
    let mut w = World::default();
    w.rivals = vec![Rival { player: 2, ..Rival::default() }, Rival { player: 3, land: Some(51), soldiers: None }];
    w.run(&mut m, 0, 5);
    assert_eq!(w.done.iter().map(|d| (d.1.of, d.1.n)).collect::<Vec<_>>(), [(About::Enemy(Whom::Player(3)), 100)]);
    assert_eq!(w.said(), ["2\ttrue\tenemy 3"]);
}

/// What it keeps is saved, everything else begins again.
#[test]
fn memory() {
    const TEXT: &str = r#"
        memory.n = (memory.n or 0) + 1
        memory[3] = memory[3] or { "a", { x = 1.5, [true] = "käse" }, print }
        print(memory.n, memory[3][2].x, memory[3][2][true], memory[3][3])
        if memory.n == 1 then me:want("sawmill", 2) me:want("land", 150) end
    "#;
    let (mut m, mut w) = (mind(TEXT), World::default());
    w.run(&mut m, 0, 10);
    let saved = m.lasting().unwrap();
    let mut again = mind(TEXT);
    again.recall(&saved);
    w.run(&mut again, 0, 10);
    assert_eq!(w.said().len(), 2);
    assert!(w.said()[0].starts_with("1\t1.5\tkäse\tfunction") && w.said()[1] == "2\t1.5\tkäse\tnil", "{:?}", w.said());
    assert_eq!((w.aims.wants.len(), w.aims.land), (1, Some(150)));

    // nothing, or something else
    for bad in ["", "{\"memory\": 5, \"wants\": [[1, 2], [\"sawmill\", -4], 7]}", "\u{0}\u{0}"] {
        let mut m = mind(TEXT);
        m.recall(&Lasting { notes: bad.into(), ..saved });
        let mut w = World::default();
        w.run(&mut m, 0, 10);
        assert!(w.said()[0].starts_with("1\t") && w.errors().is_empty(), "{:?}", w.said());
    }
    // the script has been changed since, or there is none any more
    let (mut other, mut w) = (mind(&format!("{TEXT} ")), World::default());
    other.recall(&saved);
    w.run(&mut other, 0, 10);
    assert!(w.said().iter().any(|s| s.starts_with("1\t")), "{:?}", w.said());
    assert!(w.errors()[0].contains("not the script that was saved") && other.take_faults().len() == 1, "{:?}", w.errors());
    let mut without = mind("");
    without.recall(&saved);
    assert_eq!(without.lasting(), None);

    let w = play("for i = 1, 3000 do memory[i] = \"0123456789\" end", 100);
    assert!(w.errors().len() == 1 && w.errors()[0].contains("`memory` cannot be saved"), "{:?}", w.said());
}

#[test]
fn mistakes_while_it_runs() {
    let one = |text: &str| play(text, 400).errors().join(" | ");
    assert_eq!(one("print(me.soldier)"), "line 1: a computer player has no `soldier`. Did you mean \"soldiers\"?");
    assert!(one("me.soldiers = 5").contains("cannot be changed"));
    assert!(one("me:build('sawmil')").contains("Did you mean \"sawmill\"?"));
    assert!(one("me.attack()").contains("me:attack(whom?, percent?)"));
    assert!(one("me:give('board', 5)").contains("gives only orders that they could give"));
    assert!(one("on('sunrise', print)").contains("hears of no event"));
    assert!(one("me:attack('everybody')").contains("weakest"));
    assert!(one("x = ").contains("line 1"));
    // a line that never waits ends, the others go on
    let w = play("every(30, function() print('still here') end)  while true do end", 400);
    assert!(w.errors().len() == 1 && w.errors()[0].contains("without waiting"), "{:?}", w.said());
    assert!(w.said().iter().filter(|s| **s == "still here").count() >= 5);
    // too much memory
    assert!(!one("local t = {}  for i = 1, 1e7 do t[i] = { i } end").is_empty());
    // a handler that fails again and again is told once, and then switched off
    let w = play("every(10, function() error('no') end)", 400);
    assert_eq!(w.errors(), ["line 1: no", "line 1: no – it failed 10 times and is switched off"]);
    // as much as anybody may print
    let w = play("for i = 1, 5000 do print(i) end", 5);
    assert_eq!(w.said().len(), MOST_SAID);
}

#[test]
fn mistakes_before_a_match() {
    let one = |text: &str| mistakes(text).into_iter().map(|f| format!("{}: {}", f.line, f.text)).collect::<Vec<_>>();
    assert_eq!(one("\nme:build(\"sawmil\")"), ["2: there is no \"sawmil\". Did you mean \"sawmill\"?"]);
    assert_eq!(one("me:want('soldiers', 5) me:count 'board' me:left('stone')"), [""; 0]);
    assert_eq!(one("local me = 5  me.x = 7"), [""; 0]);
    assert!(one("if me.soldier then end")[0].contains("soldiers"));
    assert!(one("player(1):give('board', 5)")[0].contains("only maps and modes do"));
    assert!(one("os.time()")[0].contains("match.time"));
    assert!(one("once('atacked', print)")[0].contains("attacked"));
    assert!(one("evry(5, print)")[0].contains("every"));
    assert_eq!(one("x = = 5").len(), 1);
    // the recipe tells them too, and keeps the text
    let (r, problems) = Recipe::from_value(json!({ "script": "a = 1\r\n\tevry(5)\u{0}" })).unwrap();
    assert_eq!((r.script.as_str(), problems.len()), ("a = 1\n\tevry(5)", 1));
    assert!(LANGUAGES.iter().all(|l| problems[0].text(l).contains("2: there is no `evry`")), "{}", problems[0].text("de"));
    assert_eq!(Recipe::read(&r.to_text()).unwrap(), (r, problems));
}

#[test]
fn a_file_with_a_head() {
    let base = Recipe { id: "mind-otter".into(), ..Recipe::default() };
    let text = "computer{ name = \"Otter\", about = \"swims\", games = { \"s4\" }, character = { attack = 80 }, cheats = { \"sight\" } }\nme:expand(1)";
    let r = read(text, &base).unwrap();
    assert_eq!((r.id.as_str(), r.name.as_str(), r.about.as_str(), r.game_ids()), ("mind-otter", "Otter", "swims", vec![GameId::S4]));
    assert_eq!((r.character(Trait::Attack), r.cheats().len(), r.script.as_str()), (80, 1, text));
    assert_eq!(read("computer{ name = \"A\" }", &r).unwrap().games, r.games, "what it does not say stays");
    assert_eq!(play(text, 5).done.len(), 1, "it runs with its head");
    for (bad, why) in [
        ("me:expand(1)", "has to stand before"),
        ("local x = 5", "begins with computer{"),
        ("computer{}", "needs a `name`"),
        ("computer{ nam = \"A\" }", "name"),
        ("computer{ name = \"A\", character = { atack = 5 } }", "attack"),
        ("computer{ name = \"A\", cheats = { \"everything\" } }", "no cheat"),
        ("computer{ name = ", "1"),
        ("while true do end", "does not come to an end"),
    ] {
        let said = read(bad, &base).unwrap_err();
        assert!(said.contains(why), "{bad}: {said}");
    }
}

/// Every row has its texts, and an example that runs; every question and action is there.
#[test]
fn rows() {
    let mut w = World::default();
    for a in &words::ASKS {
        w.set(a.name, "", 5);
    }
    w.set("stock", "board", 5);
    w.rivals = vec![Rival { player: 2, soldiers: Some(5), land: Some(100) }];
    for r in ROWS {
        assert_eq!(mistakes(r.example), [], "{}", r.example);
        let mut m = mind(r.example);
        w.said.clear();
        w.run(&mut m, 0, 700);
        assert_eq!(w.errors(), [""; 0], "{}", r.example);
        assert!(LANGUAGES.iter().all(|l| !r.says(l).is_empty()));
        assert!(r.example.contains(r.name) || r.of == Of::Job, "{}", r.example);
        assert_eq!(ROWS.iter().filter(|x| (x.of, x.name) == (r.of, r.name)).count(), 1, "{}", r.name);
    }
    let asked = |a: Ask| ROWS.iter().any(|r| matches!(&r.says, Says::Ask(x) if *x == a));
    // (`match.time`, `random`, `me.stage`, `me:count` and `#enemies`)
    let others = [Ask::Time, Ask::StageTime, Ask::Stage, Ask::Chance, Ask::Buildings, Ask::Stock, Ask::Enemies];
    let missing: Vec<&str> = words::ASKS.iter().filter(|a| !asked(a.it) && !others.contains(&a.it)).map(|a| a.name).collect();
    assert_eq!(missing, [""; 0]);
    let acts = |a: Act| ROWS.iter().any(|r| matches!(&r.says, Says::Act(x) if *x == a)) || [Act::Attack, Act::Mood].contains(&a);
    assert!(words::ACTS.iter().all(|a| acts(a.it)));
    for l in LANGUAGES {
        assert_eq!(reference(l).lines().filter(|l| l.starts_with("| `")).count(), ROWS.len());
    }
}
