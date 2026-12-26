// SPDX-License-Identifier: GPL-3.0-or-later

//! Scripts of maps and modes in real matches, with computer players: saved in the middle and on
//! two machines they go the same way. A game without files is skipped.

use crate::common;
use common::{Crowd, crowd};
use wusel_match::script::state::{Area, GoalState, Kind, Note, Setting};
use wusel_match::script::{Source, Start};
use wusel_match::setup::{Device, Problem, Tribe, Wish};
use wusel_match::{GameId, Match, Order, ai, files, modes};

/// Whose rules the two players play by.
const MATCHES: [(GameId, GameId); 6] = [
    (GameId::S4, GameId::S4),
    (GameId::S3, GameId::S3),
    (GameId::S4, GameId::S3),
    (GameId::S2, GameId::S2),
    (GameId::S1, GameId::S1),
    (GameId::Wl, GameId::Wl),
];

/// Those of them in which soldiers walk where one sends them.
const COMMANDED: usize = 3;

const EVERYTHING: &str = include_str!("scripts/everything.lua");
const ONLY_BOWS: &str = include_str!("scripts/only_bows.lua");
const KING: &str = include_str!("scripts/king_of_the_hill.lua");
const WAVES: &str = include_str!("scripts/waves.lua");
const BRIDGE: &str = include_str!("scripts/the_bridge.lua");
const CUP: &str = include_str!("scripts/cup.lua");
const PAYDAY: &str = include_str!("scripts/payday.lua");
const WINTER: &str = include_str!("scripts/winter.lua");

/// Two computer players on land that is large enough for both.
fn two((first, second): (GameId, GameId)) -> Option<Crowd> {
    if second != GameId::S1 && files::folder(second).is_none() {
        eprintln!("skipped: no {}", second.title());
        return None;
    }
    let mut c = crowd(first, 2, 256)?;
    // (Settlers IV ends a match in which nobody but computer players takes part)
    c.setup.places[0].computer = None;
    c.setup.apply(0, Wish::Join { local: 0, name: "Somebody".into(), device: Device::Mouse });
    assert_eq!(c.setup.players_of(0), [1]);
    if first != second {
        let p = &mut c.setup.places[1];
        p.tribe = Some(Tribe { game: second, number: 0 });
        p.computer = p.tribe.and_then(ai::stand_in);
    }
    if first == GameId::S1 {
        // (a person chooses the place of the castle when the match has begun)
        let m = c.begin(3);
        let g = m.s2().unwrap();
        let castles = [g.best_castle(), g.players[1].hq].map(|p| p.expect("room for a castle"));
        c.setup.starts.kind = wusel_match::starts::Kind::Free;
        for (place, castle) in c.setup.places.iter_mut().zip(castles) {
            place.at = Some((castle.x, castle.y));
        }
    }
    Some(c)
}

/// Does the same in every kind of match, and says at the end where it went wrong.
fn in_all(test: impl Fn((GameId, GameId), Crowd)) {
    in_each(&MATCHES, test);
}

fn in_each(matches: &[(GameId, GameId)], test: impl Fn((GameId, GameId), Crowd)) {
    let goes_wrong = |games: &(GameId, GameId)| {
        let done = two(*games).map(|c| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| test(*games, c))));
        done.is_some_and(|d| d.is_err())
    };
    let bad: Vec<_> = matches.iter().filter(|g| goes_wrong(g)).collect();
    assert!(bad.is_empty(), "{bad:?}");
}

fn mode(name: &str, text: &str) -> Source {
    Source { kind: Kind::Mode, name: name.into(), text: text.into(), settings: Default::default() }
}

/// With a minute of so many seconds, so nobody has to wait that long. (The lines stay the same.)
fn quick(text: &str, seconds: u32) -> String {
    text.replacen("-- SPDX-License-Identifier: GPL-3.0-or-later", &format!("local minute = {seconds}"), 1)
}

fn start(scripts: Vec<Source>) -> Start {
    Start { scripts, people: vec![1], seed: 5, ..Start::default() }
}

fn run(m: &mut Match, seconds: u32) {
    for _ in 0..(seconds * 1000).div_ceil(m.tick_ms()) {
        m.step(&[]);
    }
}

fn log(m: &Match) -> Vec<String> {
    let all = m.scripts().unwrap().all().flat_map(|s| s.log.iter());
    all.map(|e| format!("{}{}: {}", if e.is_error { "ERROR " } else { "" }, e.second, e.text)).collect()
}

/// Runs until the script says how it ended, or for so many seconds.
fn until(m: &mut Match, seconds: u32, mut done: impl FnMut(&Match) -> bool) -> bool {
    for _ in 0..(seconds * 1000).div_ceil(m.tick_ms()) {
        m.step(&[]);
        if done(m) {
            return true;
        }
    }
    false
}

/// What every player has of something.
fn counts(m: &Match, what: &str) -> Vec<i64> {
    let mut copy = Match::clone(m);
    copy.begin_scripts(start(vec![mode("count", &format!("for _, p in ipairs(players) do print(p:count(\"{what}\")) end"))])).unwrap();
    log(&copy).iter().filter_map(|l| l.split_once(": ")?.1.parse().ok()).collect()
}

fn has_won(m: &Match, player: u8) -> bool {
    match m.s4() {
        Some(g) => g.winner().is_some_and(|w| w == g.alliance(player)),
        None => m.won(player),
    }
}

/// Lets a match run for so many seconds on two machines; on the second one it is saved and loaded
/// on the way.
fn twice(c: &Crowd, begin: impl Fn(&mut Match), seconds: u32) -> Match {
    let (mut a, mut b) = (c.begin(3), c.begin(3));
    begin(&mut a);
    begin(&mut b);
    assert_eq!(a.state_hash(), b.state_hash(), "at the beginning");
    for part in 0..6 {
        run(&mut a, seconds.div_ceil(6));
        run(&mut b, seconds.div_ceil(6));
        assert_eq!(a.quick_hash(), b.quick_hash(), "after part {part}: {:?}", log(&a));
        assert!(a.state_hash() == b.state_hash(), "after part {part}: {:?}\n{:?}", log(&a), log(&b));
        if part % 2 == 0 {
            b = Match::from_bytes(&b.to_bytes(), &c.book).unwrap();
            assert_eq!(a.state_hash(), b.state_hash(), "loaded after part {part}");
        }
    }
    a
}

#[test]
fn everything_works_in_every_game() {
    in_all(|games, c| {
        let mut m = c.begin(3);
        m.begin_scripts(start(vec![Source { kind: Kind::Map, ..mode("everything", EVERYTHING) }])).unwrap();
        let mut notes = Vec::new();
        until(&mut m, 240, |m| {
            notes.extend(m.script_news(m.tick() - 1).cloned());
            log(m).iter().any(|l| l.ends_with("done") || l.starts_with("ERROR") && !l.contains("several things"))
        });
        let log = log(&m);
        println!("{games:?}: {log:#?}");
        assert!(log.last().is_some_and(|l| l.ends_with("done")), "{games:?}: {log:#?}");
        // one mistake was made on purpose
        assert_eq!(log.iter().filter(|l| l.starts_with("ERROR")).count(), 1, "{games:?}: {log:#?}");
        assert!(!log.iter().any(|l| l.contains("WRONG")), "{games:?}: {log:#?}");
        let said: Vec<String> = notes.iter().filter_map(|n| if let Note::Say { player: 1, text, .. } = n { Some(text.read("de", &|p| format!("P{p}"))) } else { None }).collect();
        assert_eq!(said, ["P1 hat 5 Bretter", "Hello!"], "{games:?}");
        assert!(notes.iter().any(|n| matches!(n, Note::Look { player: 1, .. })) && notes.iter().any(|n| matches!(n, Note::Error { .. })));
        assert!(notes.iter().any(|n| matches!(n, Note::Point { player: 1, .. })));
        assert!(has_won(&m, 1) && m.defeated(2) && !m.defeated(1));
    });
}

#[test]
fn everything_goes_the_same_way_after_loading() {
    in_all(|games, c| {
        let m = twice(&c, |m| m.begin_scripts(start(vec![mode("everything", EVERYTHING)])).unwrap(), 90);
        assert!(log(&m).last().is_some_and(|l| l.ends_with("done")), "{games:?}: {:#?}", log(&m));
    });
}

#[test]
fn only_bows() {
    in_each(&MATCHES[..COMMANDED], |_, c| {
        let m = twice(&c, |m| m.begin_scripts(start(vec![mode("only bows", ONLY_BOWS)])).unwrap(), 120);
        assert!(log(&m).iter().all(|l| !l.starts_with("ERROR")), "{:?}", log(&m));
        let script = m.scripts().unwrap().all().next().unwrap();
        assert_eq!(script.settings["guards"], Setting::Switch(true));
    });
}

/// "When … then …" as data: what is looked at, how often it happens, and what is said when it is
/// written wrong.
#[test]
fn rules_say_when_and_then() {
    const TEXT: &str = r#"
local a, b, giv, gulden = player(1), player(2), "giv", "gulden"
local gold = a:count("gold")
rule{ name = "gold", when = { { "gold", a, "<", gold + 5 } }, does = { { "give", a, "gold", 3 } }, pause = 0.1 }
rule{ does = function() print("twice") end, pause = 0, times = 2 }
rule{ when = { { "time", ">", 0.05 }, { "any", { "time", ">", 900 }, { "alive", b } }, { "not", { "number", a, ">", 1 } }, { "chance", 100 } }, does = { function() print("three") end }, times = 1 }
rule{ when = { "chance", 0 }, does = function() print("never") end, pause = 0 }
rule{ when = { { "count", a, "gold", ">=", function() return gold + 6 end }, { "all" } }, does = { function() print("rich") end, { "wait", 2 }, function() print("still") end }, times = 1 }
rule{ on = "clock_over", does = { function(e) print(e.event) end }, times = 1 }
clock{ text = "Peace", seconds = 12 }
clock{ text = "Peace", seconds = 12 }
rule{ on = { "player_lost", player = b }, when = { { "number", "player", "==", 2 } }, does = { { "win", a }, function() print("won") end } }
rule{ name = "wrong", does = { { giv, a, "gold" } }, times = 1 }
rule{ when = { gulden, a }, does = { "win", a }, times = 1 }:stop()
for _, wrong in ipairs{ { whne = 1, does = print }, { when = { "gold", a } }, { does = { "give" } }, { does = { "win", "player" } }, { does = print, pause = "x" }, { on = "clock_ovre", does = print } } do
  local fine, why = pcall(rule, wrong)
  print(fine, why)
end
wait(18)
b:lose()
"#;
    in_all(|games, c| {
        let m = twice(&c, |m| m.begin_scripts(start(vec![mode("rules", TEXT)])).unwrap(), 24);
        let all = log(&m);
        let at = |second: u32, text: &str| all.iter().filter(|l| **l == format!("{second}: {text}")).count();
        let made: Vec<&str> = all.iter().filter_map(|l| l.strip_prefix("0: false\t")).collect();
        let wanted = ["`whne`", "`does`", "\"give\" needs", "no `on`", "`pause`", "clock_over"];
        assert!(made.len() == wanted.len() && made.iter().zip(wanted).all(|(m, w)| m.contains(w)), "{games:?}: {made:#?}");
        assert_eq!([at(1, "twice"), at(2, "twice"), at(3, "twice")], [1, 1, 0], "{games:?}: {all:#?}");
        assert_eq!([at(4, "three"), at(7, "rich"), at(9, "still"), at(12, "clock_over")], [1, 1, 1, 1], "{games:?}: {all:#?}");
        let wrong: Vec<&String> = all.iter().filter(|l| l.starts_with("ERROR")).collect();
        assert!(wrong.len() == 1 && wrong[0].contains("rule \"wrong\"") && wrong[0].contains("`giv`"), "{games:?}: {wrong:?}");
        assert!(!all.iter().any(|l| l.ends_with("never")) && has_won(&m, 1), "{games:?}: {all:#?}");
    });
}

/// Somebody is asked, answers, and the script goes on with it; nobody can answer for others.
#[test]
fn people_are_asked() {
    const TEXT: &str = r#"
local a, b = player(1), player(2)
print("computer", b:ask{ text = "?", answers = { yes = "Yes", no = "No" }, otherwise = "no" })
start(function()
  print("late", a:ask{ text = "Quick!", answers = { yes = "Yes" }, seconds = 5, otherwise = "yes" })
end)
print("said", a:ask{ who = "The elder", text = text{ en = "Help!", de = "Hilfe!" }, answers = { yes = "Of course.", no = "Never!" } })
print("read", a:ask{ text = "Well then." })
"#;
    let open = |m: &Match| -> Vec<(u32, String)> {
        let all = m.scripts().unwrap().all().flat_map(|s| s.questions());
        all.map(|(n, q)| (n, q.text.read("de", &|_| String::new()))).collect()
    };
    let named = |m: &Match, text: &str| open(m).iter().find(|q| q.1 == text).map(|q| q.0).unwrap();
    in_all(|games, c| {
        let mut m = c.begin(3);
        m.begin_scripts(start(vec![mode("questions", TEXT)])).unwrap();
        run(&mut m, 1);
        assert_eq!(open(&m).len(), 2, "{games:?}: {:?}", log(&m));
        let help = named(&m, "Hilfe!");
        let mut m = Match::from_bytes(&m.to_bytes(), &c.book).unwrap();
        for (player, choice) in [(2, 1), (1, 2), (0, 1)] {
            m.step(&[(player, Order::Answer { script: 0, question: help, choice })]);
            assert_eq!(open(&m).len(), 2, "{games:?}: player {player} chose {choice}");
        }
        m.step(&[(1, Order::Answer { script: 0, question: help, choice: 1 })]);
        let read = named(&m, "Well then.");
        // (the first one has been answered, and there is one script only)
        m.step(&[(1, Order::Answer { script: 0, question: help, choice: 0 }), (1, Order::Answer { script: 1, question: read, choice: 0 })]);
        assert_eq!(open(&m).len(), 2, "{games:?}: {:?}", log(&m));
        run(&mut m, 6);
        m.step(&[(1, Order::Answer { script: 0, question: read, choice: 0 })]);
        let said: Vec<String> = log(&m).iter().filter_map(|l| Some(l.split_once(": ")?.1.to_owned())).collect();
        assert_eq!(said, ["computer\tno", "said\tno", "late\tyes", "read\tok"], "{games:?}");
    });
}

/// What is forbidden can neither be ordered nor comes by itself; the rest does as always.
#[test]
fn only_what_is_allowed_is_built_and_trained() {
    use wusel_game::game::Command;
    use wusel_game::military::bt;
    use wusel_s3::geo::Pos as Pos3;
    use wusel_s3::kinds::BuildingKind;
    const TEXT: &str = r#"
players:forbid({ "castle", "soldiers" })
players:allow("bowman")
local a = player(1)
local bows, swords = a:count("bowman"), a:count("swordsman")
local hall = a:build("barracks", a.start)
a:give("sword", 4, hall.place)
a:give("bow", 4, hall.place)
a:create("carrier", 20, hall.place)
wait_until(function() return a:count("bowman") >= bows + 4 end, 400)
wait(20)
print("trained", a:count("bowman") - bows, a:count("swordsman") - swords)
players:allow({ "castle", "soldiers" })
print("allowed", a:allowed("castle"))
wait_until(function() return a:count("swordsman") >= swords + 4 end, 400)
print("trained", a:count("bowman") - bows, a:count("swordsman") - swords)
"#;
    // where the first player could put a castle now
    let castles = |m: &Match| {
        let (x, y) = common::first_house(m, 1).unwrap();
        let around = (0..91 * 91).map(|n| (n % 91 - 45, n / 91 - 45));
        match (m.s4(), m.s3().and_then(|s| s.read())) {
            (Some(g), _) => around.filter(|d| g.check_build(1, bt::CASTLE, wusel_game::grid::Pos::new(i32::from(x) + d.0, i32::from(y) + d.1)).is_some()).count(),
            (_, Some(r)) => around.filter(|d| r.can_build(0, BuildingKind::Castle, Pos3::new(i32::from(x) + d.0, i32::from(y) + d.1))).count(),
            _ => 0,
        }
    };
    in_each(&MATCHES[..COMMANDED], |games, c| {
        let mut m = c.begin(3);
        assert!(castles(&m) > 0, "{games:?}");
        m.begin_scripts(start(vec![mode("forbidden", TEXT)])).unwrap();
        assert_eq!(castles(&m), 0, "{games:?}");
        for _ in 0..900 {
            // (in Settlers IV somebody has to order them, swordsmen and bowmen of all levels, again and again)
            let halls = m.s4().into_iter().flat_map(|g| g.entities.of(1).map(|e| e.id).filter(|&id| g.entities.building(id).is_some_and(|b| b.btype == bt::BARRACKS)));
            let orders: Vec<(u8, Order)> = halls.flat_map(|id| (0..6).map(move |slot| (1, Command::RecruitOrder { id, slot, delta: 1 }.into()))).collect();
            m.step(&orders);
            run(&mut m, 1);
            if log(&m).len() == 3 {
                break;
            }
        }
        let log = log(&m);
        assert_eq!(log.len(), 3, "{games:?}: {log:?}");
        assert!(log[0].ends_with("trained\t4\t0") && log[1].ends_with("allowed\ttrue") && log[2].ends_with("trained\t4\t4"), "{games:?}: {log:?}");
        assert!(castles(&m) > 0, "{games:?}: castles are allowed again");
    });
}

#[test]
fn king_of_the_hill() {
    in_all(|games, c| {
        let begin = |m: &mut Match| {
            // (the hill is where the second player lives)
            let at = common::first_house(m, 2).unwrap();
            let areas = [("hill".to_owned(), Area { at: at.into(), radius: 4 })].into();
            let text = quick(KING, 6);
            let settings = [("minutes".to_owned(), Setting::Number(10))].into();
            m.begin_scripts(Start { areas, ..start(vec![Source { settings, ..mode("king of the hill", &text) }]) }).unwrap();
        };
        let mut m = twice(&c, begin, 54);
        let clocks: Vec<u64> = m.scripts().unwrap().all().flat_map(|s| s.clocks()).map(|(_, c)| c.left_at(m.script_time())).collect();
        assert!(clocks.len() == 2 && clocks[0] == 60_000 && clocks[1] < 10_000, "{games:?}: {clocks:?} {:?}", log(&m));
        run(&mut m, 12);
        assert!(has_won(&m, 2) && !has_won(&m, 1), "{games:?}: {:?}", log(&m));
    });
}

#[test]
fn waves() {
    in_each(&MATCHES[..COMMANDED], |games, c| {
        let begin = |m: &mut Match| {
            let settings = [("waves".to_owned(), Setting::Number(3))].into();
            let seats = [("raiders".to_owned(), 2)].into();
            m.begin_scripts(Start { seats, ..start(vec![Source { settings, ..mode("waves", &quick(WAVES, 6)) }]) }).unwrap();
        };
        let mut m = twice(&c, begin, 240);
        assert!(log(&m).iter().all(|l| !l.starts_with("ERROR")), "{games:?}: {:?}", log(&m));
        assert!(until(&mut m, 2400, |m| has_won(m, 1) || has_won(m, 2)), "{games:?}: nobody won: {:?}, bowmen {:?}", counts(&m, "soldiers"), counts(&m, "bowman"));
        println!("{games:?}: after {} s, defenders {}", m.seconds(), has_won(&m, 1));
    });
}

#[test]
fn cup() {
    in_all(|games, c| {
        // (where nobody does anything it is a tie until somebody gets a point)
        let help = mode("help", "wait(110)\nplayer(1):give(\"gold\", 3)");
        let begin = |m: &mut Match| m.begin_scripts(start(vec![Source { kind: Kind::Map, ..mode("cup", &quick(CUP, 1)) }, help.clone()])).unwrap();
        let mut m = twice(&c, begin, 90);
        assert!(!has_won(&m, 1) && !has_won(&m, 2), "{games:?}: {:?}", log(&m));
        assert!(until(&mut m, 300, |m| has_won(m, 1) || has_won(m, 2)), "{games:?}: {:?}", log(&m));
        assert!(log(&m).iter().all(|l| !l.starts_with("ERROR")), "{games:?}: {:?}", log(&m));
    });
}

/// A mission with a dialogue and goals one after the other. A second script does what the player
/// would have to do.
#[test]
fn the_bridge() {
    const HELP: &str = r#"
local me, robbers = player(1), player(2)
wait(8)
me:give("board", 30)
me:build("woodcutter", me.start)
wait(10)
robbers:buildings():remove()
"#;
    in_each(&MATCHES[..COMMANDED], |games, c| {
        let mut m = c.begin(3);
        let [(x, y), (cx, cy)] = [1, 2].map(|p| common::first_house(&m, p).unwrap());
        let head = format!("map{{ areas = {{ village = {{ {x}, {y}, 8 }}, bridge = {{ {x}, {y}, 5 }} }}, names = {{ [\"robbers' castle\"] = {{ {cx}, {cy} }} }} }}");
        // (no iron on this land)
        let text = quick(BRIDGE, 1).replacen('\n', &format!(" {head}\n"), 1).replace("iron_mine", "woodcutter");
        m.begin_scripts(start(vec![Source { kind: Kind::Map, ..mode("the bridge", &text) }, mode("help", HELP)])).unwrap();
        let mut notes = Vec::new();
        let mut step = |m: &mut Match, orders: &[(u8, Order)]| {
            m.step(orders);
            notes.extend(m.script_news(m.tick() - 1).cloned());
        };
        while m.script_time() < 4000 {
            step(&mut m, &[]);
        }
        let (question, asked) = m.scripts().unwrap().all().flat_map(|s| s.questions()).next().map(|(n, q)| (n, q.clone())).expect("the elder asks");
        assert_eq!((asked.player, asked.answers.iter().map(|a| a.0.as_str()).collect::<Vec<_>>()), (1, vec!["help", "gold"]), "{games:?}");
        let gold = counts(&m, "gold")[0];
        step(&mut m, &[(1, Order::Answer { script: 0, question, choice: 1 })]);
        assert_eq!(counts(&m, "gold")[0], gold + 4, "{games:?}: {:?}", log(&m));
        while !has_won(&m, 1) && m.script_time() < 60_000 {
            step(&mut m, &[]);
        }
        assert!(has_won(&m, 1), "{games:?}: {:?}", log(&m));
        assert!(m.scripts().unwrap().all().flat_map(|s| s.goals()).filter(|(_, g)| g.state == GoalState::Done).count() == 3, "{games:?}");
        let said: Vec<String> = notes.iter().filter_map(|n| if let Note::Say { player: 1, text, .. } = n { Some(text.read("de", &|_| String::new())) } else { None }).collect();
        assert_eq!(said, ["Dann nimm unser letztes Gold, aber beeil dich.", "Wir wissen jetzt, wo ihre Burg steht!"], "{games:?}");
        assert!(log(&m).iter().all(|l| !l.starts_with("ERROR")), "{games:?}: {:?}", log(&m));
    });
}

/// The first ones that somebody who begins with it reads.
#[test]
fn examples() {
    in_all(|games, c| {
        let mut m = c.begin(3);
        let gold = counts(&m, "gold");
        m.begin_scripts(start(vec![mode("payday", &quick(PAYDAY, 1))])).unwrap();
        run(&mut m, 25);
        let now = counts(&m, "gold");
        assert_eq!([now[0] - gold[0], now[1] - gold[1]], [10, 10], "{games:?}: {:?}", log(&m));

        let mut m = c.begin(3);
        m.begin_scripts(start(vec![Source { kind: Kind::Map, ..mode("winter", &quick(WINTER, 1)) }, mode("help", "wait(20)\nplayer(1):give(\"board\", 30)")])).unwrap();
        run(&mut m, 23);
        let (question, _) = m.scripts().unwrap().all().flat_map(|s| s.questions()).next().map(|(n, q)| (n, q.clone())).expect("the neighbours ask");
        let (boards, soldiers) = (counts(&m, "board")[0], counts(&m, "swordsman")[0]);
        m.step(&[(1, Order::Answer { script: 0, question, choice: 0 })]);
        assert_eq!((counts(&m, "board")[0], counts(&m, "swordsman")[0]), (boards - 10, soldiers + 5), "{games:?}: {:?}", log(&m));
        assert!(until(&mut m, 5, |m| has_won(m, 1)), "{games:?}: {:?}", log(&m));
        assert!(log(&m).iter().all(|l| !l.starts_with("ERROR")), "{games:?}: {:?}", log(&m));
    });
}

/// The modes that come along, chosen as in a lobby, with the least of everything.
#[test]
fn our_own_modes_can_be_played() {
    in_all(|games, mut c| {
        let before = c.setup.clone();
        for found in modes::all(None) {
            let (id, mode) = (found.id, found.mode.unwrap());
            if !mode.plays(games.0) {
                continue;
            }
            c.setup = before.clone();
            let numbers: Vec<(String, i64)> = mode.head.settings.iter().filter(|s| matches!(s.usual, Setting::Number(_))).map(|s| (s.key.clone(), s.from)).collect();
            let has_seat = !mode.head.seat.is_empty();
            assert!(c.setup.add_mode(mode));
            for (key, least) in numbers {
                assert!(c.setup.choose(Some(&id), &key, Setting::Number(least)), "{id}: {key}");
            }
            // (the first game can be played without its files here)
            let mut wrong = c.setup.problems();
            wrong.retain(|p| !matches!(p, Problem::Files { game, .. } if files::folder(*game).is_none()));
            assert_eq!(wrong, [], "{games:?}, {id}");
            // (its player sits where a computer player was)
            assert_eq!(c.setup.places[1].computer.as_ref().is_some_and(|c| c.ai == ai::SCRIPT), has_seat, "{games:?}, {id}");
            let mut m = c.begin(3);
            let mut said = Vec::new();
            until(&mut m, 150, |m| {
                said.extend(m.script_news(m.tick() - 1).filter_map(|n| if let Note::Say { player: 1, text, .. } = n { Some(text.read("de", &|p| format!("P{p}"))) } else { None }));
                false
            });
            println!("{games:?}, {id}: {said:?} {:?}", log(&m));
            assert!(log(&m).iter().all(|l| !l.starts_with("ERROR")), "{games:?}, {id}: {:?}", log(&m));
            assert_eq!(said.is_empty(), id == "only-bows", "{games:?}, {id}");
            assert!(Match::from_bytes(&m.to_bytes(), &c.book).unwrap().state_hash() == m.state_hash());
        }
    });
}

/// Whoever arranges a match has to look for the script beside its map; the match alone reads no file.
#[test]
fn the_script_beside_a_map() {
    let Some(mut c) = two((GameId::S3, GameId::S3)) else { return };
    let folder = std::env::temp_dir().join(format!("wusel-beside-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let map = folder.join("island.map");
    c.setup.look_beside(GameId::S3, &map).unwrap();
    assert!(!c.setup.scripted(), "there is none");
    std::fs::write(folder.join("island.lua"), "print(\"here\")").unwrap();
    let plain = c.setup.begin(&c.map, Some(&map), &c.book, 3).unwrap();
    assert!(plain.scripts().is_none());
    c.setup.look_beside(GameId::S3, &map).unwrap();
    assert_eq!(log(&c.begin(3)), ["0: here"]);
    // (beside maps of other games lie scripts of other programs)
    c.setup.look_beside(GameId::S2, &map).unwrap();
    assert!(!c.setup.scripted());
    // a map of the editor has its script and the areas for it inside, whatever lies beside it
    let mut e = wusel_map::edit::Editor::new(wusel_map::doc::Document::new(wusel_map::doc::Game::S3, 0, 64, 64).unwrap());
    let own = |language: &str| wusel_map::doc::Script {
        game: wusel_map::doc::Game::S3,
        language: language.into(),
        source: "local h = area(\"hill\")  print(h.center.x .. \" \" .. h.center.y .. \" \" .. h.radius)".into(),
    };
    let map = folder.join("island.wuselmap");
    std::fs::remove_file(folder.join("island.lua")).unwrap();
    for (language, is_ours) in [("lua3.2", false), (wusel_map::doc::Script::OWN, true)] {
        e.edit_info("test", |i| {
            i.places = vec![wusel_map::doc::Place { name: "hill".into(), x: 30, y: 20, radius: 6 }];
            i.script = Some(own(language));
        });
        wusel_map::file::save(e.doc(), &map).unwrap();
        c.setup.look_beside(GameId::S3, &map).unwrap();
        assert_eq!(c.setup.scripted(), is_ours, "{language}");
    }
    std::fs::write(folder.join("island.lua"), "print(\"here\")").unwrap();
    c.setup.look_beside(GameId::S3, &map).unwrap();
    let said = log(&c.begin(3));
    assert_eq!(said, ["0: 30 20 6"]);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn several_scripts_do_not_disturb_each_other() {
    let Some(c) = two(MATCHES[0]).or_else(|| two(MATCHES[1])) else { return };
    let mut m = c.begin(3);
    let greedy = "x = 0\nwhile true do x = x + 1 end";
    let shy = "x = 5\nevery(1, function() x = x + 1 end)\nwait(10)\nprint(\"x\", x)";
    let stubborn = "wait(1)\ntable.sort({ 3, 2, 1 }, function() while true do end end)";
    m.begin_scripts(start(vec![mode("greedy", greedy), mode("stubborn", stubborn), mode("shy", shy)])).unwrap();
    run(&mut m, 12);
    let log = log(&m);
    assert!(log.iter().any(|l| l.contains("line 2: this runs for too long")), "{log:?}");
    assert!(log.iter().any(|l| l.contains("line 2: this script does not come to an end")), "{log:?}");
    assert!(log.iter().any(|l| l.starts_with("10: x") && (l.ends_with("14") || l.ends_with("15"))), "{log:?}");
}

#[test]
fn what_cannot_run_is_refused() {
    let Some(c) = two(MATCHES[0]).or_else(|| two(MATCHES[1])) else { return };
    let refused = |text: &str| c.begin(3).begin_scripts(start(vec![mode("test", text)])).unwrap_err();
    assert!(refused("local x = ").starts_with("test, line 1: "));
    assert!(refused("wait(1)\nplayer(1):give(\"borad\", 3)").contains("line 2: there is no \"borad\". Did you mean \"board\"?"));
    assert!(refused("mode{ name = \"x\", games = { \"wl\" } }").contains("not made for"));
    assert!(refused("mode{ name = \"x\", areas = { \"hill\" } }").contains("\"hill\""));
    // a mistake that shows only when it runs does not
    let mut m = c.begin(3);
    m.begin_scripts(start(vec![mode("test", "local t = {}\nprint(t.x.y)")])).unwrap();
    assert!(log(&m)[0].starts_with("ERROR 0: line 2: "), "{:?}", log(&m));
}
