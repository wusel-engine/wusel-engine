//! What a computer player has and wants in the course of a match:
//! `aistate <map> [minutes] [every] [player] [level] [goods 1-3] [players] [tweaks]`; tweaks:
//! 1 people make way, 2 sturdy computer players, 4 steered without any wishes; everybody is a
//! computer player.
use std::collections::BTreeMap;
use wusel_game::ai::eco::Entry;
use wusel_game::script::{GameSetup, Slot};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let number = |i: usize, usual: u32| a.get(i).map_or(usual, |s| s.parse().expect("a number"));
    let (minutes, every, player, level) = (number(2, 30), number(3, 5), number(4, 1) as u8, number(5, 2) as u8);
    let map = wusel_game::randmap::open_map(std::path::Path::new(&a[1]))?;
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&wusel_formats::install::find().expect("no files of Settlers IV"), false)?);
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = number(6, 2) as u8;
    let players = number(7, 255) as usize;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < players { Slot { team: n as u8 + 1, kind: level + 1 } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = vec![0, 1, 2, 4].into_iter().cycle().take(setup.slots.len()).collect();
    let mut g = wusel_game::game::Game::from_map_with(&map, rules, setup)?;
    g.tweaks.make_way = number(8, 0) & 1 != 0;
    g.tweaks.sturdy_computers = number(8, 0) & 2 != 0;
    if number(8, 0) & 4 != 0 {
        for player in 1..=players.min(g.players.len()) as u8 {
            g.step(&[(0, wusel_game::game::Command::SteerAi { player, level, steer: Default::default() })]);
        }
    }
    for minute in 0..=minutes {
        if minute % every == 0 {
            if std::env::var_os("GROW").is_some() {
                let land = |p: u8| g.world.owner.iter().filter(|o| **o == p).count() / 9;
                let soldiers = |p: u8| g.mil.units.keys().filter(|id| g.entities.get(**id).is_some_and(|e| e.alive && e.owner == p)).count();
                let of = |p: u8| {
                    let ai = &g.ai.players[p as usize - 1];
                    let m = ai.mil.as_ref();
                    let built = ai.census.buildings.iter().filter(|b| b.built).count();
                    format!("{}/{built}/{}s/{}a", land(p), soldiers(p), m.map_or(0, |m| m.attacks))
                };
                for p in (1..=g.players.len().min(players) as u8).filter(|_| minute == minutes) {
                    let c = &g.ai.players[p as usize - 1].census;
                    let kinds = [("coal mine", 17), ("iron mine", 15), ("fisher", 11), ("bakery", 10), ("slaughter", 8), ("smelter", 20), ("toolsmith", 21), ("weaponsmith", 22), ("barracks", 24)];
                    let count = |t: u16| (c.built(t), c.count(t) - c.built(t), g.ai.players[p as usize - 1].eco.iter().flat_map(|e| &e.entries).filter(|(_, e)| matches!(e, Entry::Site(s) if s.state <= 2 && s.btype == t)).count());
                    let chain: Vec<String> = kinds.iter().map(|&(name, t)| (name, count(t))).map(|(name, (b, s, p))| format!("{name} {b}+{s}+{p}")).collect();
                    println!("chain {p}: {} | coal {} ore {} iron {} swords {} bows {} pickaxes {} hammers {}", chain.join(", "), c.stock(10), c.stock(21), c.stock(20), c.stock(34), c.stock(8), c.stock(25), c.stock(18));
                }
                println!("grow {minute}: {}", (1..=g.players.len().min(players) as u8).map(of).collect::<Vec<_>>().join(" "));
            } else {
                show(&g, player, minute);
            }
        }
        (0..if minute < minutes { 60_000 / 71 } else { 0 }).for_each(|_| g.step(&[]));
    }
    Ok(())
}

fn show(g: &wusel_game::game::Game, player: u8, minute: u32) {
    let Some(ai) = g.ai.players.get(player as usize - 1) else { return };
    let c = &ai.census;
    println!("\n== {minute} min, tribe {}, land {}", g.players[player as usize - 1].tribe, g.world.owner.iter().filter(|o| **o == player).count() / 9);
    let mut built: BTreeMap<u16, u32> = BTreeMap::new();
    c.buildings.iter().filter(|b| b.built).for_each(|b| *built.entry(b.btype).or_default() += 1);
    println!("built {built:?}");
    let sites: Vec<_> = c.buildings.iter().filter(|b| !b.built).map(|b| (b.btype, b.pos.x, b.pos.y, b.progress)).collect();
    println!("sites (type, x, y, progress) {sites:?}");
    for b in c.buildings.iter().filter(|b| !b.built) {
        if let Some(x) = g.entities.building(b.id) {
            let s = x.site.as_ref();
            println!("  site {} working {} {:?}", b.btype, x.working, s.map(|s| (s.stage, s.level_left, s.level_total, s.diggers.len(), s.builders.len(), s.consumed, s.cost, s.piles, s.digger_came)));
            for id in s.iter().flat_map(|s| s.piles).filter(|id| *id != 0) {
                println!("    pile {id}: {:?}", g.entities.get(id).map(|e| (e.pos, &e.kind)));
            }
            for (p, to) in s.iter().flat_map(|s| &s.dig) {
                let i = g.world.idx(*p);
                if g.world.height[i] != *to {
                    println!("    to level {p:?} {} -> {to}, flags {:x}, object {}", g.world.height[i], g.world.flags[i], g.world.map_obj[i]);
                }
            }
            for d in s.iter().flat_map(|s| &s.diggers) {
                let at = g.entities.get(*d).map_or(wusel_game::grid::Pos::new(0, 0), |e| e.pos);
                for dy in -4..=4 {
                    let row: Vec<String> = (-6..=4).map(|dx| at.offset(dx, dy)).filter(|p| g.world.inside(*p)).map(|p| {
                        let i = g.world.idx(p);
                        let o = g.world.map_obj[i];
                        let what = g.entities.get(o).map_or(String::new(), |e| match &e.kind {
                            wusel_game::entity::Kind::Settler(s) => format!("s{}", s.stype),
                            wusel_game::entity::Kind::Building(b) => format!("b{}", b.btype),
                            _ => "x".into(),
                        });
                        format!("{o:5}{what:<4}{:02x}", g.world.flags[i])
                    }).collect();
                    println!("      {}", row.join(" "));
                }
                for dx in [-1, -2] {
                    let o = g.world.map_obj[g.world.idx(at.offset(dx, 0))];
                    println!("      at {dx}: {:?}", g.entities.settler(o));
                }
                println!("    digger {d} {:?}", g.entities.get(*d).map(|e| (e.pos, g.entities.settler(*d).map(|s| (&s.activity, &s.walker)))));
            }
        }
    }
    for b in c.buildings.iter().filter(|b| b.built && b.btype == 24) {
        let x = g.entities.building(b.id);
        println!("  barracks {:?} {:?}", x.map(|x| (x.working, x.worker, x.worker_inside, &x.role)), x.map(|x| x.piles.iter().filter_map(|p| g.entities.pile(*p)).map(|p| (p.good, p.amount, p.coming)).collect::<Vec<_>>()));
        println!("  recruits {:?}", g.players[player as usize - 1].min_carriers);
    }
    let stock: Vec<_> = c.stock.iter().enumerate().filter(|(_, n)| **n > 0).collect();
    println!("stock {stock:?}");
    for e in g.entities.iter().filter(|e| e.alive && e.owner == player) {
        if let wusel_game::entity::Kind::Pile(p) = &e.kind && (p.good == 7 || p.good == 32) {
            println!("  heap {} at {:?}: {p:?}", e.id, e.pos);
        }
    }
    let towers: Vec<_> = c.buildings.iter().filter(|b| b.btype == 46).map(|b| b.pos).collect();
    let mut squares: BTreeMap<(i32, i32), [u32; 2]> = BTreeMap::new();
    for i in (0..g.world.owner.len()).filter(|i| g.world.owner[*i] == player) {
        let p = g.world.pos(i);
        if p.x % 2 == 0 && p.y % 2 == 0 && g.check_build(player, 46, p).is_some() {
            let at = squares.entry((p.x / 16, p.y / 16)).or_default();
            at[usize::from(towers.iter().any(|t| t.dist(p) <= 20))] += 1;
        }
    }
    println!("towers {towers:?}; places for one by square (far from others, near) {squares:?}");
    println!("border {:?}", ai.eco.as_ref().map(|e| &e.border));
    let people: Vec<_> = c.settlers.iter().enumerate().filter(|(_, n)| **n > 0).collect();
    println!("people {people:?}");
    let Some(e) = &ai.eco else { return };
    println!("alert {} site {} since {} blocked {:?}; job {:?}", e.alert, e.alert_site, e.alert_since, e.alert_blocked, e.job.as_ref().map(|j| (&j.steps, j.step, j.kind)));
    println!("requests {:?}", e.requests);
    for (key, entry) in &e.entries {
        match entry {
            Entry::Controller(c) if !c.paused && c.pending.is_none() => {}
            Entry::Expand(x) => println!("  {key} expand code {} radius {} conc {} pending {:?} for {}", x.code, x.radius, x.conc.len(), x.pending, x.requester),
            other => println!("  {key} {other:?}"),
        }
    }
}
