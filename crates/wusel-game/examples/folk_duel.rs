//! How strong is a tribe's special soldier? `folk_duel [a side] [rounds]`: for each tribe and level
//! half a side of its special soldiers with as many swordsmen meets a whole side of swordsmen, and
//! the same with bowmen on the other side. Prints what is left of each side's health in percent
//! (mean of the rounds, each on two sides), so that the tribes of `folk` can be compared with those
//! of the game.
use std::sync::Arc;
use wusel_game::entity::{Id, Kind};
use wusel_game::game::Game;
use wusel_game::grid::{Pos, Spiral};
use wusel_game::randmap::{Params, map_for_path, name_of};
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};

const SWORD: u16 = 29;
const BOW: u16 = 32;

fn match_of(rules: &Arc<Rules>, seed: u32, tribes: [u8; 2]) -> Game {
    let p = Params { seed, size: 256, players: 2, ..Params::default() };
    let map = map_for_path(std::path::Path::new(&name_of(&p))).expect("a random map");
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = 1;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < 2 { Slot { team: n as u8 + 1, kind: 1 } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = tribes.to_vec();
    setup.tribes.resize(setup.slots.len(), 0);
    Game::from_map_with(&map, rules.clone(), setup).expect("a match")
}

/// An open field, far from both.
fn field(g: &Game) -> Pos {
    let open = |p: Pos| {
        let cells = Spiral::get().up_to(14);
        let free = cells.iter().filter(|s| {
            let c = p.offset(s.dx as i32, s.dy as i32);
            g.world.inside(c) && g.world.free(c) && g.world.owner[g.world.idx(c)] == 0
        });
        free.count() * 100 / cells.len()
    };
    let (w, h) = (g.world.w as i32, g.world.h as i32);
    let all = (24..h - 24).step_by(8).flat_map(|y| (24..w - 24).step_by(8).map(move |x| Pos::new(x, y)));
    all.max_by_key(|&p| (open(p), p.x, p.y)).expect("a map with room")
}

fn line_up(g: &mut Game, player: u8, at: Pos, who: &[u16]) -> Vec<Id> {
    who.iter()
        .filter_map(|&stype| {
            let c = g.free_cell_near(at)?;
            let id = g.spawn_settler(player, stype, c)?;
            g.make_unit(id);
            Some(id)
        })
        .collect()
}

/// What is left of the health of both sides in percent.
fn fight(rules: &Arc<Rules>, seed: u32, tribe: u8, special: u16, foe: u16, side: usize, turned: bool) -> [i64; 2] {
    let me = if turned { 2 } else { 1 };
    let mut g = match_of(rules, seed, if turned { [0, tribe] } else { [tribe, 0] });
    let middle = field(&g);
    let (a, b) = (middle.offset(-6, 0), middle.offset(6, 0));
    let level = wusel_game::military::level(special) as u16 - 1;
    let mut own = vec![SWORD + level; side / 2];
    own.resize(side, special);
    let others = vec![foe + level; side];
    let mine = line_up(&mut g, me, if turned { b } else { a }, &own);
    let theirs = line_up(&mut g, 3 - me, if turned { a } else { b }, &others);
    let health = |g: &Game, ids: &[Id], stypes: &[u16], tribe: u8| {
        let most: i64 = stypes.iter().map(|&s| i64::from(g.max_hp(tribe, s))).sum();
        let left = ids.iter().filter_map(|&i| g.entities.get(i)).filter(|e| e.alive && matches!(e.kind, Kind::Settler(_)));
        left.map(|e| i64::from(e.health.max(0))).sum::<i64>() * 100 / most.max(1)
    };
    for _ in 0..3000 {
        g.step(&[]);
        if health(&g, &mine, &own, tribe) == 0 || health(&g, &theirs, &others, 0) == 0 {
            break;
        }
    }
    [health(&g, &mine, &own, tribe), health(&g, &theirs, &others, 0)]
}

fn main() -> anyhow::Result<()> {
    let number = |i: usize, usual: u32| std::env::args().nth(i).map_or(usual, |s| s.parse().expect("a number"));
    let (side, rounds) = (number(1, 20) as usize, number(2, 4));
    let data = wusel_formats::install::find().expect("no files of Settlers IV");
    let rules = Arc::new(Rules::load(&data, false)?);
    // the swordsmen themselves say how even it is
    let game = [(0, SWORD, "sword"), (0, 35, "medic"), (1, 38, "axe"), (2, 41, "blowgun"), (4, 61, "backpack")];
    let own = wusel_game::folk::all().iter().map(|f| (f.tribe, f.fighter, f.name));
    let who: Vec<_> = game.into_iter().chain(own).collect();
    println!("{side} a side, half of them special, {rounds} rounds on both sides: health left, own : foe");
    println!("{:10} {:>5} {:>11} {:>11}", "", "level", "swordsmen", "bowmen");
    let jobs: Vec<_> = who.iter().flat_map(|&(tribe, first, name)| (0..3u16).map(move |l| (tribe, first + l, name, l + 1))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(&(tribe, special, name, level)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let [a, b] = [SWORD, BOW].map(|foe| {
                        let mut sum = [0; 2];
                        for (seed, turned) in (0..rounds).flat_map(|n| [(n, false), (n, true)]) {
                            let r = fight(&rules, seed + 1, tribe, special, foe, side, turned);
                            (sum[0], sum[1]) = (sum[0] + r[0], sum[1] + r[1]);
                        }
                        sum.map(|s| s / i64::from(rounds * 2))
                    });
                    done.lock().expect("nobody fails").push((tribe, name, level, a, b));
                }
            });
        }
    });
    let mut all = done.into_inner()?;
    all.sort_unstable_by_key(|r| (r.0, r.1 != "sword", r.2));
    for (_, name, level, a, b) in all {
        println!("{name:10} {level:>5} {:>5} :{:>4} {:>5} :{:>4}", a[0], a[1], b[0], b[1]);
    }
    Ok(())
}
