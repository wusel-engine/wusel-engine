// SPDX-License-Identifier: GPL-3.0-or-later

//! How long scripts take at most: `script_speed [s3|s4] [size of the land]`.
//! Eight modes and the script of the map do nothing but one thing all the time, so every tick
//! uses all steps there are. Prints how long that takes here and on a weak phone.

#[path = "../tests/common/mod.rs"]
mod common;

use std::time::{Duration, Instant};
use wusel_match::ai::Crew;
use wusel_match::script::state::Kind;
use wusel_match::script::lines::STEPS;
use wusel_match::script::{MOST, Source, Start};
use wusel_match::{GameId, Match, load};

/// A core of a phone that just about runs matches, in per cent of the machine on which
/// [`load::speed`] is 100.
const WEAK_PHONE: f64 = 8.0;

/// What is done again and again, and what for.
const WORK: &[(&str, &str)] = &[
    ("numbers", "local x = 1  while true do x = (x * 7 + 3) % 1000003 end"),
    ("fractions", "local x = 1.5  while true do x = math.sin(x) ^ 2 + math.sqrt(x + 1) end"),
    ("calls", "local function f(a, b) return a + b end  local x = 0  while true do x = f(x, 1) end"),
    ("tables", "local t = {}  local n = 0  while true do n = n % 1000 + 1  t[n] = { n = n } end"),
    ("fields", "local t = { a = { b = { c = 0 } } }  while true do t.a.b.c = t.a.b.c + 1 end"),
    ("sorting", "while true do local t = {}  for n = 1, 200 do t[n] = (n * 7919) % 1009 end  table.sort(t) end"),
    ("texts", "local s = ''  while true do s = #s > 100 and '' or s .. 'x'  s = s:upper() end"),
    ("patterns", "local s = ('ab '):rep(200)  while true do local n = 0  for w in s:gmatch('%a+') do n = n + #w end end"),
    ("bad patterns", "local s = ('a'):rep(300)  while true do s:find('.-.-.-b') end"),
    ("concat", "local t = {}  for n = 1, 500 do t[n] = 'word' end  while true do local s = table.concat(t, ' ') end"),
    ("dice", "while true do local n = random(1, 6) end"),
    ("counting", "while true do for _, p in ipairs(players) do local n = p:count('soldiers') end end"),
    ("people", "while true do for _, p in ipairs(players) do local u = p:units() end end"),
    ("near", "local a = area(player(1).start, 20)  while true do for _, p in ipairs(players) do local u = p:units('soldiers', a) end end"),
    ("land", "local a = area(player(1).start, 60)  while true do local n = player(1):count('land', a) end"),
    ("buildings", "while true do for _, h in ipairs(player(1):buildings()) do local x = h.kind end end"),
    ("lines", "local function l() wait(0.1) end  while true do for n = 1, 50 do start(l) end  wait(0.1) end"),
    ("listeners", "for n = 1, 200 do every(1, function() local x = match.time end) end"),
    ("memory", "local t = {}  while true do t[#t + 1] = { #t }  if #t > 60000 then t = {} end end"),
];

fn worked() -> Duration {
    thread_local!(static BEGAN: Instant = Instant::now());
    let ns = std::fs::read_to_string("/proc/thread-self/schedstat").ok().and_then(|s| s.split_whitespace().next()?.parse().ok());
    ns.map_or_else(|| BEGAN.with(Instant::elapsed), Duration::from_nanos)
}

/// Middle and longest time of a tick in ms.
fn ticks(m: &mut Match, crew: &mut Crew, number: usize) -> (f64, f64) {
    let mut all: Vec<f64> = (0..number)
        .map(|_| {
            let orders = crew.think(m);
            let t = worked();
            m.step(&orders);
            (worked() - t).as_secs_f64() * 1000.0
        })
        .collect();
    all.sort_by(f64::total_cmp);
    (all[number / 2], all[number - 1])
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let game = if args.first().is_some_and(|a| a == "s4") { GameId::S4 } else { GameId::S3 };
    let size = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(512);
    let here = f64::from(load::speed());
    let phone = here / WEAK_PHONE;
    println!("this machine: {here} %, a weak phone: {WEAK_PHONE} %; {STEPS} steps in a tick, {MOST} scripts");
    let Some(crowd) = common::crowd(game, 4, size) else { return };
    // (a match in which something is there to count)
    let mut begun = crowd.begin(1);
    let mut crew = Crew::default();
    let (middle, longest) = ticks(&mut begun, &mut crew, 6000);
    let (later, _) = ticks(&mut begun, &mut crew, 400);
    println!("{} on {size} nodes, without scripts: {middle:.2} ms ({longest:.1} at most), at the end {later:.2} ms", game.title());
    let bytes = begun.to_bytes();
    for (name, text) in WORK {
        let mut m = Match::from_bytes(&bytes, &crowd.book).expect("loads");
        let scripts = (0..MOST).map(|n| Source {
            kind: if n == 0 { Kind::Map } else { Kind::Mode },
            name: format!("{name} {n}"),
            text: format!("wait(0.1)  {text}"),
            settings: Default::default(),
        });
        if let Err(e) = m.begin_scripts(Start { scripts: scripts.collect(), people: vec![1], ..Start::default() }) {
            println!("{name:>14}: {e}");
            continue;
        }
        let (middle, longest) = ticks(&mut m, &mut crew, 60);
        let errors = m.scripts().map_or(0, |s| s.all().flat_map(|s| &s.log).filter(|l| l.is_error).count());
        let t = worked();
        let size = m.to_bytes().len() - bytes.len();
        let saving = (worked() - t).as_secs_f64() * 1000.0;
        let t = worked();
        let _ = m.state_hash();
        let hash = (worked() - t).as_secs_f64() * 1000.0;
        let more = middle - later;
        println!(
            "{name:>14}: {more:>6.2} ms ({longest:>6.1} at most), on the phone {:>6.1} ms; saved {:>6} KB, {saving:>5.1} ms, sum {hash:>5.1} ms{}",
            more * phone,
            size / 1024,
            if errors > 0 { format!(", {errors} errors") } else { String::new() },
        );
    }
}
