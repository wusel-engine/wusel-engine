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
