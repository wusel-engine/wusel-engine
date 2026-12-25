// SPDX-License-Identifier: GPL-3.0-or-later

//! Whom enemies see in a disguised saboteur or thief. Nobody of his own is ever deceived: he
//! himself, his allies and whoever watches the whole map see him as he is.
//!
//! For everybody else he belongs to where he stands. On somebody's land he is one of the owner's
//! carriers, with whatever he carries; on land that is nobody's he is a pioneer of the one who
//! looks. He is never drawn in his own clothes or his own colour, so that nothing on the screen
//! says more than the rules do. Geologists, pioneers and gardeners have no disguise.

use wusel_formats::defines;
use wusel_game::dark;
use wusel_game::entity::{Entity, Kind, Settler};
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::ids::settler::CARRIER;
use wusel_game::military::DARK_TRIBE;
use wusel_game::specialists::{PIONEER, SABOTEUR, THIEF};

/// Who somebody seems to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Role {
    /// Player from 1 on: whose colour he wears.
    pub owner: u8,
    pub tribe: u8,
    pub stype: u16,
    /// What he does: a job of the settlers' pictures; 0 = the usual one of his kind.
    pub anim: u16,
    pub carrying: u8,
    /// He takes or puts down something: another movement, that may have fewer pictures than his.
    pub busy: bool,
}

/// Who `viewer` sees in somebody; `None`: the one he is. Without a viewer the whole map is shown,
/// to somebody who plays no part in it.
pub fn role(g: &Game, e: &Entity, s: &Settler, viewer: Option<u8>) -> Option<Role> {
    let viewer = viewer?;
    if !matches!(s.stype, SABOTEUR | THIEF) || g.alliance(e.owner) == g.alliance(viewer) || !g.is_disguised(e.id) {
        return None;
    }
    let rules = g.rules();
    let names = rules.names();
    let named = |name: &str| u16::try_from(names.g(name)).unwrap_or(0);
    let busy = s.anim != 0 && ["TH_STEAL", "TH_DROP_GOOD"].iter().any(|n| named(n) == s.anim);
    // (during a step he counts as standing where it ends)
    let land = g.world.owner_at(e.pos);
    let (owner, carrying) = if land == 0 { (viewer, 0) } else { (land, s.carrying) };
    let tribe = g.tribe_of(owner);
    // the Dark Tribe has neither carriers nor pioneers
    let (stype, anim) = match (land != 0, tribe == DARK_TRIBE) {
        (true, true) => (dark::SLAVE, 0),
        (false, true) => (dark::DARK_GARDENER, 0),
        (true, false) if busy => (CARRIER, named("C_DOWN_NONE")),
        (true, false) => (CARRIER, walks_with(carrying).map_or(0, |n| named(&n))),
        (false, false) if busy => (PIONEER, named("P_WORK")),
        (false, false) => (PIONEER, 0),
    };
    Some(Role { owner, tribe, stype, anim, carrying, busy })
}

/// The name of a carrier's movement with this good.
fn walks_with(good: u8) -> Option<String> {
    let name = defines::name(defines::GOODS, i32::from(good)).filter(|_| good != 0)?;
    Some(format!("C_WALK_{}", name.trim_start_matches("GOOD_")))
}

/// The picture of another movement that goes with picture `frame` of `own` ones: the shorter one
/// is played in the middle of the longer.
pub fn in_the_middle(frame: usize, own: usize, shown: usize) -> usize {
    let late = (own as isize - shown as isize) / 2;
    (frame as isize - late).clamp(0, shown.max(1) as isize - 1) as usize
}

/// Whether the soldier's dot on the small map would give away who stands there: a player's map
/// has him among the civilians, whosever he is.
pub fn hides(g: &Game, e: &Entity, viewer: Option<u8>) -> bool {
    viewer.is_some() && matches!(e.kind, Kind::Settler(_)) && g.is_disguised(e.id)
}

/// The same for whoever stands at a place.
pub fn hides_at(g: &Game, at: Pos, viewer: Option<u8>) -> bool {
    let id = if g.world.inside(at) { g.world.map_obj[g.world.idx(at)] } else { 0 };
    id != 0 && g.entities.get(id).is_some_and(|e| e.alive && hides(g, e, viewer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use wusel_formats::{install, map::MapFile};
    use wusel_game::entity::Id;
    use wusel_game::ids::good;
    use wusel_game::rules::Rules;
    use wusel_game::specialists::{GARDENER, GEOLOGIST};

    const SWORDSMAN: u16 = 29;

    /// A map for several players, the first two of them allies.
    fn game() -> Option<Game> {
        let folder = install::find()?;
        let map = MapFile::open(&folder.join("Map/Multiplayer/Issos Brawl.map")).ok()?;
        let mut g = Game::from_map(&map, Arc::new(Rules::load(&folder, false).unwrap())).unwrap();
        for (i, player) in g.mil.players.iter_mut().enumerate() {
            player.alliance = i.max(1) as u8;
        }
        Some(g)
    }

    fn put(g: &mut Game, player: u8, stype: u16, near: Pos) -> Id {
        let at = g.free_cell_near(near).unwrap();
        g.spawn_settler(player, stype, at).unwrap()
    }

    /// Whose land he stands on (0: nobody's).
    fn stands_on(g: &mut Game, id: Id, owner: u8) {
        let at = g.world.idx(g.entities.get(id).unwrap().pos);
        g.world.owner[at] = owner;
    }

    fn disguised(g: &mut Game, id: Id) {
        let uid = g.entities.get(id).unwrap().uid;
        g.specialists.disguised.insert(id, uid);
        assert!(g.is_disguised(id));
    }

    fn seen(g: &Game, id: Id, viewer: Option<u8>) -> Option<Role> {
        let e = g.entities.get(id).unwrap();
        role(g, e, g.entities.settler(id).unwrap(), viewer)
    }

    #[test]
    fn enemies_take_him_for_somebody_harmless() {
        let Some(mut g) = game() else { return };
        let (own, ally, enemy, third) = (1, 2, 3, 4);
        assert!(g.enemies(own, enemy) && g.enemies(enemy, third) && !g.enemies(own, ally));
        let start = g.players[0].start;
        for stype in [SABOTEUR, THIEF] {
            let id = put(&mut g, own, stype, start);
            // not disguised: as he is, for everybody
            for viewer in [Some(own), Some(ally), Some(enemy), Some(third), None] {
                assert_eq!(seen(&g, id, viewer), None);
            }
            disguised(&mut g, id);
            for land in 0..=4 {
                stands_on(&mut g, id, land);
                for viewer in [Some(own), Some(ally), None] {
                    assert_eq!(seen(&g, id, viewer), None, "{stype} on the land of {land} for {viewer:?}");
                }
                for viewer in [enemy, third] {
                    // the land's carrier, or the viewer's pioneer
                    let (owner, stype) = if land == 0 { (viewer, PIONEER) } else { (land, CARRIER) };
                    let expected = Role { owner, tribe: g.tribe_of(owner), stype, anim: 0, carrying: 0, busy: false };
                    assert_eq!(seen(&g, id, Some(viewer)), Some(expected), "on the land of {land} for {viewer}");
                }
            }
        }
    }

    #[test]
    fn what_a_thief_carries_is_a_carriers() {
        let Some(mut g) = game() else { return };
        let rules = g.rules();
        let named = |n: &str| rules.names().g(n) as u16;
        let start = g.players[0].start;
        let id = put(&mut g, 1, THIEF, start);
        disguised(&mut g, id);
        g.entities.settler_mut(id).unwrap().carrying = good::AXE;
        stands_on(&mut g, id, 3);
        let role = seen(&g, id, Some(3)).unwrap();
        assert_eq!((role.stype, role.carrying, role.anim), (CARRIER, good::AXE, named("C_WALK_AXE")));
        assert_ne!(role.anim, 0);
        // a pioneer carries nothing
        stands_on(&mut g, id, 0);
        let role = seen(&g, id, Some(3)).unwrap();
        assert_eq!((role.stype, role.carrying, role.anim), (PIONEER, 0, 0));
        // he takes something: they bend down
        for (own, land, shown) in [("TH_STEAL", 3, "C_DOWN_NONE"), ("TH_DROP_GOOD", 3, "C_DOWN_NONE"), ("TH_STEAL", 0, "P_WORK")] {
            g.entities.settler_mut(id).unwrap().anim = named(own);
            stands_on(&mut g, id, land);
            let role = seen(&g, id, Some(3)).unwrap();
            assert_eq!((role.anim, role.busy), (named(shown), true), "{own}");
            assert_ne!(role.anim, 0, "{shown}");
        }
    }

    #[test]
    fn the_others_have_no_disguise() {
        let Some(mut g) = game() else { return };
        let start = g.players[0].start;
        let ids = [GEOLOGIST, PIONEER, GARDENER, CARRIER].map(|t| put(&mut g, 1, t, start));
        for _ in 0..100 {
            g.step(&[]);
        }
        for id in ids {
            assert!(!g.is_disguised(id));
            assert_eq!(seen(&g, id, Some(3)), None);
        }
    }

    #[test]
    fn a_soldier_near_by_ends_it() {
        let Some(mut g) = game() else { return };
        let start = g.players[0].start;
        let id = put(&mut g, 1, SABOTEUR, start);
        for _ in 0..46 {
            g.step(&[]);
        }
        let sees = |g: &Game| [Some(1), Some(2), Some(3)].map(|v| seen(g, id, v).is_some());
        assert_eq!(sees(&g), [false, false, true]);
        let at = g.entities.get(id).unwrap().pos;
        assert!(hides_at(&g, at, Some(3)) && hides_at(&g, at, Some(1)) && !hides_at(&g, at, None));
        let soldier = put(&mut g, 3, SWORDSMAN, at.offset(2, 0));
        g.make_unit(soldier);
        for _ in 0..16 {
            g.step(&[]);
        }
        assert_eq!(sees(&g), [false; 3]);
        let at = g.entities.get(id).unwrap().pos;
        assert!(!hides_at(&g, at, Some(3)));
    }

    /// The colour of whoever stands at a place on the small map.
    #[test]
    fn the_small_map_does_not_tell() {
        use crate::minimap::{SMALL, Shown, people};
        let Some(mut g) = game() else { return };
        let start = g.players[0].start;
        let id = put(&mut g, 1, SABOTEUR, start);
        let carrier = put(&mut g, 1, CARRIER, start);
        let worn = crate::worn::Worn::default();
        let look = |g: &Game, id: Id, viewer: Option<u8>| {
            let at = g.entities.get(id).unwrap().pos;
            let shown = Shown { game: g, me: viewer.unwrap_or(1), viewer, fog: None, mask: 2 | 4, live: false, numbered: false, worn: &worn };
            shown.on(at).unwrap().0
        };
        // the same with everybody in every picture: how many of a colour there are for the enemy
        let live = |g: &Game, color: [u8; 3]| {
            let shown = Shown { game: g, me: 3, viewer: Some(3), fog: None, mask: 2 | 4, live: true, numbered: false, worn: &worn };
            assert!(shown.on(g.entities.get(id).unwrap().pos).is_none_or(|on| !on.1));
            people(SMALL, &shown, &[]).iter().filter(|p| p.1 == color).count()
        };
        let harmless = look(&g, carrier, Some(3));
        let all = [Some(1), Some(2), Some(3), None];
        assert!(all.iter().all(|v| look(&g, carrier, *v) == harmless));
        // he can be seen: own, ally, enemy
        let [own, ally, enemy, _] = all.map(|v| look(&g, id, v));
        assert!(own != ally && ally != enemy && own != enemy && ![own, ally, enemy].contains(&harmless));
        let before = [enemy, harmless].map(|c| live(&g, c));
        disguised(&mut g, id);
        assert_eq!(all.map(|v| look(&g, id, v)), [harmless, harmless, harmless, own]);
        assert_eq!([enemy, harmless].map(|c| live(&g, c)), [before[0] - 1, before[1] + 1]);
    }

    #[test]
    fn a_shorter_movement_is_played_in_the_middle() {
        // 20 pictures of his, 10 to show
        let shown = [0, 5, 9, 14, 15, 19].map(|f| in_the_middle(f, 20, 10));
        assert_eq!(shown, [0, 0, 4, 9, 9, 9]);
        // the other way round it begins later
        assert_eq!([0, 9].map(|f| in_the_middle(f, 10, 20)), [5, 14]);
        assert_eq!(in_the_middle(3, 5, 0), 0);
    }
}
