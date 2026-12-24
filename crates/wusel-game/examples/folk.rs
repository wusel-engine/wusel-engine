//! Tribes against each other: `folk <players' tribes, e.g. 5,2> [maps] [minutes] [level] [goods 1-3]`
//! lets computer players of these tribes (0 Romans, 1 Vikings, 2 Maya, 4 Trojans, 5 and up those of
//! `folk`) play each other on random maps, each map once more with changed sides, and counts who
//! wins. A match nobody has won when the time is up goes to whoever has more land and soldiers.
use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_game::randmap::{Params, map_for_path, name_of};
use wusel_game::script::{GameSetup, Slot};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let number = |i: usize, usual: u32| a.get(i).map_or(usual, |s| s.parse().expect("a number"));
    let tribes: Vec<u8> = a[1].split(',').map(|t| t.parse().expect("a tribe")).collect();
    let (maps, minutes, level, goods) = (number(2, 1), number(3, 90), number(4, 2) as u8, number(5, 2) as u8);
    let data = wusel_formats::install::find().expect("no files of Settlers IV");
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, false)?);
    let mut won = std::collections::BTreeMap::<u8, u32>::new();
    for seed in 0..maps {
        for turned in [false, true] {
            let mut order = tribes.clone();
            if turned {
                order.reverse();
            }
            let p = Params { seed: 100 + seed, size: 320, players: order.len() as u32, ..Params::default() };
            let map = map_for_path(std::path::Path::new(&name_of(&p))).expect("a random map");
            let mut setup = GameSetup::from_map(&map);
            setup.start_resources = goods;
            for (n, s) in setup.slots.iter_mut().enumerate() {
                *s = if n < order.len() { Slot { team: n as u8 + 1, kind: 3 } } else { Slot { team: 0, kind: 0 } };
            }
            setup.tribes = order.clone();
            setup.tribes.resize(setup.slots.len(), 0);
            let mut g = Game::from_map_with(&map, rules.clone(), setup)?;
            (g.tweaks.sturdy_computers, g.tweaks.make_way) = (true, true);
            let players = order.len() as u8;
            (1..=players).for_each(|p| g.set_ai(p, level));
            let mut end = None;
            for minute in 0..minutes {
                (0..60_000 / 71).for_each(|_| g.step(&[]));
                if (minute + 1) % 15 == 0 {
                    println!("  {:3} min", minute + 1);
                    (1..=players).for_each(|p| println!("{}", state(&g, p)));
                }
                let alive: Vec<u8> = (1..=players).filter(|&p| !g.loss_rule(p.into())).collect();
                if alive.len() < 2 {
                    end = alive.first().map(|&p| (p, minute + 1));
                    break;
                }
            }
            let (winner, how) = match end {
                Some((p, minute)) => (p, format!("after {minute} min")),
                None => ((1..=players).max_by_key(|&p| worth(&g, p)).unwrap_or(1), "by what it has".to_owned()),
            };
            let tribe = g.tribe_of(winner);
            *won.entry(tribe).or_default() += 1;
            println!("map {} {order:?}: tribe {tribe} {how}", p.key());
        }
    }
    println!("won: {won:?}");
    Ok(())
}

fn soldiers(g: &Game, p: u8) -> (u32, i32) {
    let mine = g.entities.iter().filter(|e| e.alive && e.owner == p);
    mine.fold((0, 0), |(n, w), e| match &e.kind {
        Kind::Settler(s) if (2..=5).contains(&wusel_game::military::warrior_type(s.stype)) => (n + 1, w + wusel_game::ai::mil::weight(s.stype)),
        _ => (n, w),
    })
}

fn land(g: &Game, p: u8) -> usize {
    g.world.owner.iter().filter(|&&o| o == p).count()
}

fn worth(g: &Game, p: u8) -> i64 {
    land(g, p) as i64 / 40 + i64::from(soldiers(g, p).1)
}

fn state(g: &Game, p: u8) -> String {
    let mut houses = std::collections::BTreeMap::<u16, u32>::new();
    for e in g.entities.iter().filter(|e| e.alive && e.owner == p) {
        if let Kind::Building(b) = &e.kind
            && b.site.is_none()
        {
            *houses.entry(b.btype).or_default() += 1;
        }
    }
    let ps = &g.players[usize::from(p) - 1];
    let drink = wusel_game::folk::get(g.tribe_of(p)).map_or(0, |f| ps.produced[f.drink as usize]);
    let (n, weight) = soldiers(g, p);
    format!(
        "    tribe {}: land {}, soldiers {n} worth {weight}, strength {}%, drink {drink}, mana {}, houses {houses:?}",
        g.tribe_of(p),
        land(g, p),
        g.offence(p) * 100 / 256,
        ps.mana_total
    )
}
