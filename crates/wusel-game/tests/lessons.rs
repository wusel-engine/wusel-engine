// SPDX-License-Identifier: GPL-3.0-or-later

//! The lessons of the original, played to their end by somebody who does what their texts ask
//! (`lessons.txt`: what to do in which step of a lesson's script). With the installed game only.
//! `WUSEL_LESSON=5` plays one of them and tells what happens, `WUSEL_LESSON_PLAN` names another plan,
//! `WUSEL_LESSON_SKIP=9-11` goes from one step to another.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Id, Kind};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::military::TowerOp;
use wusel_game::screen::{News, Question, page};
use wusel_game::vehicle::vt;

const ME: u8 = 1;
/// So often they look what is to be done.
const LOOKS: u32 = 7;
/// Nobody stays longer in one step.
const PATIENCE: u32 = 40_000;

fn rules() -> Arc<wusel_game::rules::Rules> {
    static R: OnceLock<Arc<wusel_game::rules::Rules>> = OnceLock::new();
    R.get_or_init(|| Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), false).unwrap())).clone()
}

fn game(map: &str) -> Option<Game> {
    let p = install::find()?.join(map);
    Some(Game::from_map_path(&MapFile::open(&p).ok()?, &p, rules()).unwrap())
}

/// One line of the plan.
struct Task {
    lesson: u32,
    step: i32,
    /// Again after so many ticks (0: once in this step).
    every: u32,
    what: String,
    rest: Vec<String>,
}

fn plan() -> Vec<Task> {
    let text = std::env::var("WUSEL_LESSON_PLAN").map_or_else(|_| include_str!("lessons.txt").to_owned(), |f| std::fs::read_to_string(f).unwrap());
    let mut lesson = 0;
    let mut tasks = Vec::new();
    for line in text.lines().map(|l| l.split('#').next().unwrap_or("").trim()).filter(|l| !l.is_empty()) {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words[0] == "lesson" {
            lesson = words[1].parse().unwrap();
            continue;
        }
        let (every, rest) = if words[1] == "every" { (words[2].parse().unwrap(), &words[3..]) } else { (0, &words[1..]) };
        let to_do = rest[1..].iter().map(|w| w.to_string()).collect();
        // (steps that ask for the same: 4,5,6)
        for step in words[0].split(',') {
            let (what, rest) = (rest[0].to_owned(), Vec::clone(&to_do));
            tasks.push(Task { lesson, step: step.parse().unwrap(), every, what, rest });
        }
    }
    tasks
}

struct Pupil {
    g: Game,
    orders: Vec<(u8, Command)>,
    /// Everything they have ordered, by tick.
    all: Vec<(u32, Vec<(u8, Command)>)>,
    /// Answers "yes" to whatever the script asks for, as far as it is there.
    looks: bool,
}

impl Pupil {
    fn new(g: Game) -> Pupil {
        Pupil { g, orders: Vec::new(), all: Vec::new(), looks: true }
    }

    fn number(&self, name: &str) -> i32 {
        self.g.script.lua.as_ref().and_then(|l| l.get_global(name).to_num()).map_or(-1, |n| n as i32)
    }

    /// Everything there is on their land, by the game's numbers, for each part of it.
    fn has(&self) -> String {
        let mut parts: std::collections::BTreeMap<u32, [std::collections::BTreeMap<i32, u32>; 5]> = Default::default();
        for e in self.g.entities.iter().filter(|e| e.alive && self.g.world.owner_at(e.pos) == ME) {
            let (list, what, n) = match &e.kind {
                Kind::Pile(p) if p.amount > 0 => (0, i32::from(p.good), u32::from(p.amount)),
                Kind::Building(b) => (if b.site.is_some() { 2 } else { 1 }, i32::from(b.btype), 1),
                Kind::Settler(s) if e.owner == ME => (3, i32::from(s.stype), 1),
                Kind::Vehicle(v) if e.owner == ME => (4, i32::from(v.vtype), 1),
                _ => continue,
            };
            *parts.entry(self.g.eco_of(e.pos)).or_default()[list].entry(what).or_default() += n;
        }
        let line = |(eco, lists): (&u32, &[std::collections::BTreeMap<i32, u32>; 5])| {
            let list = |l: &std::collections::BTreeMap<i32, u32>| l.iter().map(|(k, n)| format!("{k}:{n}")).collect::<Vec<_>>().join(" ");
            let all = ["goods", "houses", "sites", "people", "vehicles"].iter().zip(lists).map(|(name, l)| format!("{name} {}", list(l)));
            format!("part {eco}: {}", all.collect::<Vec<_>>().join("; "))
        };
        parts.iter().map(line).collect::<Vec<_>>().join("\n")
    }

    fn tick(&mut self) {
        let orders = std::mem::take(&mut self.orders);
        self.g.step(&orders);
        if !orders.is_empty() {
            self.all.push((self.g.tick, orders));
        }
        self.g.script.outbox.clear();
    }

    fn order(&mut self, c: Command) {
        self.orders.push((ME, c));
    }

    fn tell(&mut self, news: News) {
        self.order(Command::Screen { player: ME, news });
    }

    /// What the screen would show: they look where they are told to, and choose what they have.
    fn answer(&mut self) {
        let own: Vec<Id> = self.g.entities.iter().filter(|e| e.alive && e.owner == ME).map(|e| e.id).collect();
        let asked = self.g.script.asked.clone();
        for a in asked {
            let yes = self.looks && if let Question::Seen(_) = a.what { true } else { self.g.is_chosen(a.what, &own) };
            if yes != a.yes.contains(&ME) {
                self.tell(News::Answer { to: a.what, yes });
            }
        }
    }

    fn building(&self, name: &str) -> u16 {
        rules().names().g(&format!("BUILDING_{name}")) as u16
    }

    fn houses(&self, name: &str) -> Vec<Id> {
        let wanted = self.building(name);
        let of = |k: &Kind| matches!(k, Kind::Building(b) if wusel_game::ids::building::plain(b.btype) == wanted);
        let mut all: Vec<_> = self.g.entities.iter().filter(|e| e.alive && e.owner == ME && of(&e.kind)).collect();
        // (the oldest first: a new one may have the number of one that is gone)
        all.sort_by_key(|e| e.uid);
        all.into_iter().map(|e| e.id).collect()
    }

    fn people(&self, stype: u16) -> Vec<Id> {
        let of = |k: &Kind| matches!(k, Kind::Settler(s) if s.stype == stype);
        self.g.entities.iter().filter(|e| e.alive && e.owner == ME && of(&e.kind)).map(|e| e.id).collect()
    }

    fn vehicles(&self, vtype: u8) -> Vec<Id> {
        let of = |k: &Kind| matches!(k, Kind::Vehicle(v) if v.vtype == vtype);
        self.g.entities.iter().filter(|e| e.alive && e.owner == ME && of(&e.kind)).map(|e| e.id).collect()
    }

    fn build(&mut self, name: &str, at: Pos, far: usize) {
        let btype = self.building(name);
        self.tell(News::Picked(btype));
        let near = Spiral::get().up_to(far).iter().map(|e| at.offset(e.dx as i32, e.dy as i32));
        let found = near.into_iter().find(|p| self.g.check_build(ME, btype, *p).is_some());
        match found {
            Some(at) => self.order(Command::Build { player: ME, btype, at }),
            None => println!("no room for {name} at {},{}", at.x, at.y),
        }
    }

    fn act(&mut self, t: &Task) {
        let word = |n: usize| t.rest.get(n).map_or("", String::as_str);
        let num = |n: usize| word(n).parse::<i32>().unwrap_or_else(|_| panic!("{} {}: {} {:?}", t.lesson, t.step, t.what, t.rest));
        let settler = |n: usize| word(n).parse::<u16>().unwrap_or_else(|_| rules().names().g(&format!("SETTLER_{}", word(n))) as u16);
        let good = |n: usize| rules().names().g(&format!("GOOD_{}", word(n))) as u8;
        let vehicle = |n: usize| match word(n) {
            "CART" => vt::CART,
            "WARMACHINE" => vt::WARMACHINE,
            "WARSHIP" => vt::WARSHIP,
            v => panic!("{v}?"),
        };
        match t.what.as_str() {
            "space" => self.tell(News::Space),
            "page" => self.tell(News::Page(page(num(0) as usize).expect("a page of the scripts"))),
            "button" => self.tell(News::Button(num(0) as u16)),
            "build" => self.build(word(0), Pos::new(num(1), num(2)), if word(3).is_empty() { 4 } else { num(3) as usize }),
            // (somewhere at that place, not where it is asked for: the script takes it away again)
            "want" => {
                let (player, stype, delta) = (ME, settler(0), num(1) as i16);
                // (in the part of the land that is looked at)
                self.order(if word(2).is_empty() { Command::WantSpecialists { player, stype, delta } } else { Command::WantHere { player, stype, delta, at: Pos::new(num(2), num(3)) } });
            }
            "tool" => self.order(Command::SetToolOrder { player: ME, good: good(0), count: num(1) as u8 }),
            "weapon" => self.order(Command::SetWeaponOrder { player: ME, good: good(0), count: num(1) as u8 }),
            "send" => {
                let mut ids = self.people(settler(0));
                ids.truncate(if word(3).is_empty() { 40 } else { num(3) as usize });
                let (player, to) = (ME, Pos::new(num(1), num(2)));
                let c = if wusel_game::specialists::is_specialist(settler(0)) { Command::MoveSpecialists { player, ids, to } } else { Command::MoveUnits { player, ids, to, flags: 0 } };
                self.order(c);
            }
            // (only those who stand so near a place: elsewhere they would go another way home)
            "dismiss" => {
                let near = |id: &Id| self.g.entities.get(*id).is_some_and(|e| word(1).is_empty() || e.pos.dist(Pos::new(num(1), num(2))) <= num(3));
                let ids = self.people(settler(0)).into_iter().filter(near).collect();
                self.order(Command::DismissSpecialists { player: ME, ids });
            }
            "demolish" => {
                for id in self.houses(word(0)) {
                    self.order(Command::Demolish { id });
                }
            }
            "accept" => {
                for id in self.houses(word(0)) {
                    self.order(Command::SetStorageAccept { id, good: good(1), on: true });
                }
            }
            "area" => {
                for id in self.houses(word(0)) {
                    self.order(Command::SetWorkArea { id, at: Pos::new(num(1), num(2)) });
                }
            }
            "man" => {
                for id in self.houses(word(0)) {
                    self.order(Command::TowerCommand { id, op: TowerOp::More { kind: num(1) as u8 } });
                }
            }
            "recruit" => {
                for id in self.houses("BARRACKS") {
                    self.order(Command::RecruitOrder { id, slot: num(0) as u8, delta: num(1) as i16 });
                }
            }
            "order" => {
                let of = if vehicle(1) == vt::WARSHIP { "SHIPYARD" } else { "VEHICLEHALL" };
                assert_eq!(of, word(0));
                for id in self.houses(of) {
                    self.order(Command::WorkshopOrder { id, vtype: vehicle(1), delta: num(2) as i16 });
                }
            }
            "drive" => {
                let ids = self.vehicles(vehicle(0));
                self.order(Command::MoveVehicles { player: ME, ids, to: Pos::new(num(1), num(2)) });
            }
            "shoot" => {
                let ids = self.vehicles(vehicle(0));
                self.order(Command::VehicleAttack { player: ME, ids, at: Pos::new(num(1), num(2)) });
            }
            // (the nearest building of that kind that is not theirs)
            "attack" | "siege" => {
                let of = self.building(word(1));
                let siege = t.what == "siege";
                let mut ids = if siege { self.vehicles(vehicle(0)) } else { self.people(settler(0)) };
                let Some(from) = ids.first().and_then(|id| self.g.entities.get(*id)).map(|e| e.pos) else { return };
                let theirs = self.g.entities.iter().filter(|e| e.alive && e.owner == 2 && matches!(&e.kind, Kind::Building(b) if b.btype == of));
                let Some(at) = theirs.map(|e| e.pos).min_by_key(|p| p.dist(from)) else { return };
                ids.truncate(40);
                let (player, to) = (ME, at);
                self.order(match (siege, self.g.free_cell_near(at)) {
                    (true, _) => Command::VehicleAttack { player, ids, at },
                    (false, near) => Command::MoveUnits { player, ids, to: near.unwrap_or(to), flags: 0 },
                });
            }
            // (where the others have most of it)
            "steal" => {
                let ids = self.people(settler(0));
                let Some(from) = ids.first().and_then(|id| self.g.entities.get(*id)).map(|e| e.pos) else { return };
                let wanted = good(1);
                let piles = self.g.entities.iter().filter(|e| e.alive && matches!(&e.kind, Kind::Pile(p) if p.good == wanted && p.amount > 0));
                let theirs = piles.map(|e| e.pos).filter(|p| self.g.world.owner[self.g.world.idx(*p)] == 2);
                let Some(to) = theirs.min_by_key(|p| p.dist(from)) else { return };
                self.order(Command::MoveSpecialists { player: ME, ids, to });
            }
            "ammo" => {
                for id in self.vehicles(vehicle(0)) {
                    self.order(Command::RequestAmmo { id });
                }
            }
            "morph" => {
                for id in self.vehicles(vt::CART) {
                    self.order(Command::MorphFoundationCart { id });
                }
            }
            "found" => {
                for id in self.vehicles(vt::CART) {
                    self.order(Command::FoundSettlement { id });
                }
            }
            "target" => {
                let m = self.houses("MARKETPLACE");
                self.order(Command::SetTradeTarget { id: m[0], target: m[1] });
            }
            "trade" => {
                let m = self.houses("MARKETPLACE");
                self.order(Command::SetTradeOrder { id: m[0], good: good(0), count: num(1) as u8 });
            }
            "cast" => {
                if let Some(&priest) = self.people(45).first() {
                    self.order(Command::CastSpell { priest, spell: num(0) as u8, at: Pos::new(num(1), num(2)) });
                }
            }
            // (only who has made the match may do that)
            "computer" => self.orders.push((0, Command::SetAi { player: ME, level: num(0) as u8 })),
            other => panic!("{other}?"),
        }
    }
}

/// How a lesson went: the step it ended in and its orders, or where it stands still.
fn play(lesson: u32, plan: &[Task]) -> Option<Result<Pupil, String>> {
    let mut p = Pupil::new(game(&format!("Map/Tutorial/Tutorial{lesson:02}.map"))?);
    let tell = std::env::var_os("WUSEL_LESSON").is_some();
    // `WUSEL_LESSON_SKIP=9-11,20-21`: on from a step where it stands still, to see what comes after it
    let skips = std::env::var("WUSEL_LESSON_SKIP").unwrap_or_default();
    let skips: Vec<(i32, i32)> = skips.split(',').filter_map(|s| s.split_once('-')).map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).collect();
    // (when each task was done, in the step it is now)
    let mut done: HashMap<usize, u32> = HashMap::new();
    let (mut step, mut since) = (i32::MIN, 0);
    while !p.g.script.exit_requested {
        p.tick();
        if let Some(e) = p.g.script.errors.first() {
            return Some(Err(format!("lesson {lesson}, step {step}: {e}")));
        }
        if p.g.tick % LOOKS != 0 {
            continue;
        }
        let now = p.number("gTutorialStep");
        if now != step {
            if tell {
                println!("lesson {lesson}: step {step} -> {now} at {} (after {})", p.g.tick, p.g.tick - since);
            }
            (step, since) = (now, p.g.tick);
            done.clear();
        }
        if let Some((_, to)) = skips.iter().find(|(from, _)| *from == now && p.g.tick - since > 200) {
            let l = p.g.script.lua.as_mut().unwrap();
            l.set_global("gTutorialStep", wusel_script::Value::Num(f64::from(*to)));
            continue;
        }
        if p.g.tick - since > PATIENCE {
            return Some(Err(format!("lesson {lesson} stands still in step {step}: {:?}\n{}", p.g.script.asked, p.has())));
        }
        p.answer();
        let mut nothing = true;
        for (n, t) in plan.iter().enumerate().filter(|(_, t)| t.lesson == lesson && t.step == step) {
            nothing = false;
            if done.get(&n).is_none_or(|at| t.every > 0 && p.g.tick - at >= t.every) {
                done.insert(n, p.g.tick);
                p.act(t);
            }
        }
        // (where there is nothing to be done, the text ends with "go on")
        if nothing && p.number("gSpaceOk") == 1 && p.g.tick - since >= 2 * LOOKS {
            p.tell(News::Space);
        }
    }
    if tell {
        println!("lesson {lesson} ends in step {step} at {}", p.g.tick);
    }
    let won = p.g.winner() == Some(p.g.alliance(ME));
    Some(if won { Ok(p) } else { Err(format!("lesson {lesson} ends in step {step}, but it is not won")) })
}

fn to_the_end(lesson: u32) {
    if std::env::var("WUSEL_LESSON").is_ok_and(|l| l != lesson.to_string()) {
        return;
    }
    let Some(end) = play(lesson, &plan()) else { return };
    let end = end.unwrap_or_else(|e| panic!("{e}"));
    // the orders alone make the same of it: a replay, or another machine
    let mut again = game(&format!("Map/Tutorial/Tutorial{lesson:02}.map")).unwrap();
    // (with a savegame in the middle)
    let middle = end.g.tick / 2;
    let mut orders = end.all.iter().peekable();
    while again.tick < end.g.tick {
        let now = orders.next_if(|(t, _)| *t == again.tick + 1).map_or(&[][..], |(_, o)| o);
        again.step(now);
        again.script.outbox.clear();
        if again.tick == middle {
            again = bincode::deserialize(&bincode::serialize(&again).unwrap()).unwrap();
            again.rebuild_derived(rules());
        }
    }
    assert_eq!(again.state_hash(), end.g.state_hash(), "lesson {lesson} is another one the second time");
}

macro_rules! lessons {
    ($($name:ident $n:literal)*) => { $(#[test] fn $name() { to_the_end($n); })* };
}
lessons! {
    lesson_1 1 lesson_2 2 lesson_3 3 lesson_4 4 lesson_5 5 lesson_6 6
    lesson_7 7 lesson_8 8 lesson_9 9 lesson_10 10 lesson_11 11 lesson_12 12
}

/// Somebody who never looks at the snowman does not come any further: it is not enough to wait.
#[test]
fn a_lesson_waits() {
    let Some(mut p) = game("Map/Tutorial/Tutorial01.map").map(Pupil::new) else { return };
    p.looks = false;
    for _ in 0..600 {
        p.tick();
        if p.g.tick % 20 == 0 {
            p.answer();
            p.tell(News::Space);
        }
    }
    assert_eq!(p.number("gTutorialStep"), 6);
    p.looks = true;
    p.answer();
    p.tick();
    for _ in 0..3 {
        p.tick();
    }
    assert_eq!(p.number("gTutorialStep"), 7);
}

/// A mission of the first add-on: a priest of the neighbours greens the land as soon as somebody
/// comes to see them.
#[test]
fn a_mission_waits_for_a_look() {
    let Some(mut p) = game("Map/Campaign/AO_settle3.map").map(Pupil::new) else { return };
    p.looks = false;
    let vars = |p: &Pupil| {
        let l = p.g.script.lua.as_ref().unwrap();
        l.table(&l.get_global("Vars")).unwrap().get_str("Save1").to_num().unwrap() as i32
    };
    for _ in 0..30 {
        p.tick();
    }
    let l = p.g.script.lua.as_mut().unwrap();
    let t = l.get_global("Vars");
    l.set_field(&t, "Save1", wusel_script::Value::Num(2.0));
    for _ in 0..50 {
        p.tick();
        p.answer();
    }
    assert_eq!(vars(&p), 2);
    p.looks = true;
    p.answer();
    for _ in 0..12 {
        p.tick();
    }
    assert_eq!(vars(&p), 3);
}
