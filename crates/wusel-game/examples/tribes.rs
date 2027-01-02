//! How tribes fare against each other: `tribes <map|RD_key> <tribes, e.g. 3,0> [minutes] [level]
//! [goods 1-3] [every] [0: the Dark Tribe with towers]` lets computer players of these tribes (0
//! Romans, 1 Vikings, 2 Maya, 3 Dark Tribe, 4 Trojans) play each other and prints what they have
//! every few minutes, and who has won.
use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_game::script::{GameSetup, Slot};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let number = |i: usize, usual: u32| a.get(i).map_or(usual, |s| s.parse().expect("a number"));
    let tribes: Vec<u8> = a[2].split(',').map(|t| t.parse().expect("a tribe")).collect();
    let (minutes, level, every) = (number(3, 60), number(4, 2) as u8, number(6, 5));
    let map = wusel_game::randmap::open_map(std::path::Path::new(&a[1]))?;
    let data = wusel_formats::install::find().expect("no files of Settlers IV");
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, false)?);
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = number(5, 2) as u8;
    setup.dark_full = number(7, 1) != 0;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        let kind = level.min(2) + 1;
        *s = if n < tribes.len() { Slot { team: n as u8 + 1, kind } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = tribes.clone();
    setup.tribes.resize(setup.slots.len(), 0);
    let mut g = Game::from_map_with(&map, rules, setup)?;
    g.tweaks.sturdy_computers = true;
    g.tweaks.make_way = true;
    let players = tribes.len() as u8;
    // (the third level is none a map's setup knows)
    (1..=players).for_each(|p| g.set_ai(p, level));
    for minute in 0..=minutes {
        let alive: Vec<u8> = (1..=players).filter(|&p| !g.loss_rule(p.into())).collect();
        if minute % every == 0 || alive.len() < 2 {
            println!("{minute:3} min");
            (1..=players).for_each(|p| show(&g, p));
        }
        if alive.len() < 2 {
            println!("won by {:?} after {minute} min", alive.first().map(|&p| g.tribe_of(p)));
            return Ok(());
        }
        (0..if minute < minutes { 840 } else { 0 }).for_each(|_| g.step(&[]));
    }
    let land = |p: u8| g.world.owner.iter().filter(|&&o| o == p).count();
    let best = (1..=players).max_by_key(|&p| land(p)).unwrap_or(1);
    println!("undecided, most land: {}", g.tribe_of(best));
    Ok(())
}

fn show(g: &Game, p: u8) {
    let cells = g.world.owner.iter().filter(|&&o| o == p).count();
    let mut b = std::collections::BTreeMap::<u16, (u32, u32)>::new();
    let mut s = std::collections::BTreeMap::<u16, u32>::new();
    for e in g.entities.iter().filter(|e| e.alive && e.owner == p) {
        match &e.kind {
            Kind::Building(x) if x.site.is_none() => b.entry(x.btype).or_default().0 += 1,
            Kind::Building(x) => b.entry(x.btype).or_default().1 += 1,
            Kind::Settler(x) if x.stype != wusel_game::military::DOOR_TYPE => *s.entry(x.stype).or_default() += 1,
            _ => {}
        }
    }
    // (warrior types: sword, bow, special, leader)
    let fights = |t: u16| (2..=5).contains(&wusel_game::military::warrior_type(t));
    let soldiers: u32 = s.iter().filter(|(t, _)| fights(**t)).map(|(_, n)| n).sum();
    let weight: i32 = s.iter().map(|(&t, &n)| wusel_game::ai::mil::weight(t) * n as i32).sum();
    let towers: u32 = b.iter().filter(|(t, _)| (46..=48).contains(*t)).map(|(_, n)| n.0).sum();
    let ps = &g.players[usize::from(p) - 1];
    let m = &g.mil.players[usize::from(p) - 1];
    print!(
        "  {} tribe {}: land {cells} towers {towers} buildings {} soldiers {soldiers} worth {weight} (made {}, kills {}) strength {}%",
        p,
        g.tribe_of(p),
        b.values().map(|n| n.0).sum::<u32>(),
        m.soldiers_produced,
        m.kills,
        g.offence(p) * 100 / 256
    );
    if g.dark_playable(p) {
        let d = g.dark_player_ref(p).unwrap();
        let n = |t: u16| b.get(&t).copied().unwrap_or_default();
        print!(
            " | mana {} of {}, dark {}, farms {:?} camps {:?} forts {:?} slaves {} gardeners {} shamans {} spheres {}",
            ps.mana, ps.mana_total, d.land, n(49), n(41), n(if g.dark_full(p) { 51 } else { 47 }),
            s.get(&55).unwrap_or(&0), s.get(&52).unwrap_or(&0), s.get(&54).unwrap_or(&0), d.mana_spheres
        );
    }
    println!();
}
