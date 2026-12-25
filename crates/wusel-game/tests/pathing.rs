use wusel_formats::{install, map::MapFile};
use wusel_game::grid::Pos;
use wusel_game::path::{WalkerKind, coarse_path, fine_path};
use wusel_game::tiling::Tiling;
use wusel_game::world::World;

#[test]
fn paths_on_campaign_map() {
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
    let w = World::from_map(&map).unwrap();
    let t0 = std::time::Instant::now();
    let t = Tiling::new(&w);
    let alive = t.tiles.iter().filter(|x| x.alive).count();
    let sectors: std::collections::HashSet<u32> = t
        .tiles
        .iter()
        .filter(|x| x.alive)
        .map(|x| x.sector)
        .collect();
    eprintln!(
        "tiling {:?}: {alive} tiles, {} sectors",
        t0.elapsed(),
        sectors.len()
    );

    // two land cells near the Roman start
    let a = Pos::new(277, 128);
    let b = Pos::new(300, 150);
    assert!(!w.blocked(a) && !w.blocked(b));
    assert_eq!(t.sector(&w, a), t.sector(&w, b));
    let occ = |_p: Pos| -> Option<u8> { None };
    let steps = fine_path(&w, &t, WalkerKind::Normal, &occ, a, b).expect("fine path");
    assert_eq!(steps.len(), 16);
    // walk the first steps: never blocked
    let mut p = a;
    for d in &steps {
        p = p.step(*d);
        assert!(!w.blocked(p));
    }
    let coarse = coarse_path(&w, &t, WalkerKind::Normal, a, Pos::new(200, 300), true);
    eprintln!("coarse: {coarse:?}");
    assert!(coarse.is_some());
    let t1 = std::time::Instant::now();
    for _ in 0..100 {
        fine_path(&w, &t, WalkerKind::Normal, &occ, a, b).unwrap();
    }
    eprintln!("100 fine paths: {:?}", t1.elapsed());
}

/// What earlier searches of the same thread have left behind changes nothing.
#[test]
fn a_search_does_not_depend_on_earlier_ones() {
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
    let w = World::from_map(&map).unwrap();
    let t = Tiling::new(&w);
    let mut dice = 7u32;
    let mut roll = |n: i32| {
        dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (dice >> 8) as i32 % n
    };
    let occ = |p: Pos| -> Option<u8> { [None, None, Some(0), Some(5), Some(10)][((p.x * 7 + p.y * 13) % 5) as usize] };
    let search = |(a, near, far, worker): (Pos, Pos, Pos, bool)| {
        let kind = if worker { WalkerKind::Worker { owner: w.owner[w.idx(a)] } } else { WalkerKind::Normal };
        (fine_path(&w, &t, kind, &occ, a, near), coarse_path(&w, &t, kind, a, far, worker))
    };
    let mut found = (0, 0);
    for n in 0..300 {
        let a = Pos::new(roll(w.w), roll(w.h));
        let near = a.offset(roll(60) - 30, roll(60) - 30);
        let of = (a, near, Pos::new(roll(w.w), roll(w.h)), n % 2 == 0);
        if !w.inside(near) || w.blocked(a) {
            continue;
        }
        let here = search(of);
        // (a new thread has no earlier searches)
        assert_eq!(here, std::thread::scope(|s| s.spawn(|| search(of)).join().unwrap()), "{of:?}");
        found.0 += usize::from(here.0.is_some());
        found.1 += usize::from(here.1.is_some());
    }
    assert!(found.0 > 20 && found.1 > 20, "{found:?}");
}
