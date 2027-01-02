//! What it looks after: its building sites until they stand, and then every building at work.

use super::*;

/// For how many minutes a site that has been put down was not reached, as seen from turn to turn. `wait` keeps the minute in which that
/// began: turns are no measure of time, a large town has only a few of them in a minute. (Up to ten in `wait` are turns from before the site
/// was there; minutes are counted in rounds of four hours.)
fn minutes_alone(wait: &mut u8, tick: u32, reached: bool) -> i32 {
    const FIRST: u8 = 11;
    const ROUND: u32 = 240;
    let now = (tick / 840 % ROUND) as u8;
    if reached {
        *wait = 0;
        return 0;
    }
    if *wait < FIRST {
        *wait = FIRST + now;
    }
    (i32::from(now) - i32::from(*wait - FIRST)).rem_euclid(ROUND as i32)
}

impl EcoAi {
    /// Building event; returns (yielded, dead).
    pub(super) fn site_event(
        &mut self,
        g: &mut Desk,
        player: u8,
        pa: &mut PlayerAi,
        s: &mut SiteEv,
    ) -> (bool, bool) {
        let key = s.key;
        match s.state {
            1 => {
                if g.check_build(player, s.btype, s.pos).is_none() {
                    // (an old house may still be there: `homes.rs`)
                    s.wait = s.wait.saturating_sub(1);
                    return (s.wait > 0, s.wait == 0);
                }
                if !self.permission(g, player, pa, s, key) {
                    // (a plan goes on without what would wait for a tool nobody makes)
                    let in_vain = (pa.follows_a_plan() || self.is_poor(g, player, pa)) && self.lacks_a_tool(g, player, pa, s.btype);
                    return (!in_vain, in_vain);
                }
                // (another one may have come there since the place was chosen, also one it has conquered)
                if pa.sturdy(g) && matches!(s.btype, b::SMALLTOWER | b::BIGTOWER) && self.has_tower_beside(g, player, s.pos) {
                    return (false, true);
                }
                g.ai_cmd(
                    player,
                    Command::Build {
                        player,
                        btype: s.btype,
                        at: s.pos,
                    },
                );
                s.state = 2;
                s.wait = 0;
                (false, false)
            }
            2 => {
                let o = g.world.map_obj[g.world.idx(s.pos)];
                let ok = g
                    .entities
                    .get(o)
                    .is_some_and(|e| e.owner == player && e.pos == s.pos)
                    && g.entities.building(o).is_some_and(|x| x.btype == s.btype);
                if ok {
                    s.id = o;
                    s.uid = g.entities.get(o).unwrap().uid;
                    s.state = 4;
                    pa.census.dirty = true;
                    if prod(s.btype).is_some() {
                        self.add(Entry::Controller(Ctrl {
                            id: s.id,
                            uid: s.uid,
                            btype: s.btype,
                            pos: s.pos,
                            pending: None,
                            done: false,
                            paused: false,
                        }));
                    }
                    return (false, false);
                }
                s.wait += 1;
                (true, s.wait > 10)
            }
            _ => {
                let Some(e) = g.entities.get(s.id).filter(|e| e.alive && e.uid == s.uid) else {
                    return (false, true);
                };
                let _ = e;
                let Some(bld) = g.entities.building(s.id) else {
                    return (false, true);
                };
                if bld.site.is_none() {
                    return (false, true);
                }
                if pa.is_original() && pa.sturdy(g) && self.is_cut_off(g, s) {
                    g.ai_cmd(player, Command::Demolish { id: s.id });
                    return (false, true);
                }
                let allowed = self.permission(g, player, pa, s, key) || pa.sturdy(g) && Self::has_all(g, s.id);
                if !allowed && s.state == 4 {
                    g.ai_cmd(
                        player,
                        Command::SetWorking {
                            id: s.id,
                            on: false,
                        },
                    );
                    s.state = 5;
                } else if allowed && s.state == 5 {
                    g.ai_cmd(player, Command::SetWorking { id: s.id, on: true });
                    s.state = 4;
                }
                (false, false)
            }
        }
    }

    /// No way leads from the town to this site for long: nobody will ever bring anything there, and as long as it lies there an easy or a
    /// normal one waits for it, with towers most of all. (The border or a new house may close a way for a while.)
    fn is_cut_off(&self, g: &Game, s: &mut SiteEv) -> bool {
        const LONG: i32 = 10;
        let reached = g.entity_eco(s.id) == self.eco;
        minutes_alone(&mut s.wait, g.tick, reached) >= LONG
    }

    // ------------------------------------------------------------- controllers

    /// A building that runs low gets a larger share of what it uses; a mine
    /// short of the food it looks for takes a share of every food there is.
    fn supplies(g: &mut Desk, player: u8, pa: &PlayerAi, c: &Ctrl) {
        const SHARED: [u8; 8] = [good::BOARD, good::BREAD, good::COAL, good::FISH, good::GRAIN, good::IRONBAR, good::MEAT, good::WATER];
        const FEW: u32 = 3;
        let holds = |good: u8| -> u32 {
            let piles = g.entities.building(c.id).map(|b| &b.piles[..]).unwrap_or_default();
            piles.iter().filter_map(|p| g.entities.pile(*p)).filter(|p| p.good == good).map(|p| u32::from(p.amount)).sum()
        };
        if is_mine(c.btype) && pa.sturdy(g) {
            return; // (`feed_mines`)
        }
        let mut raise: Vec<u8> = Vec::new();
        let inputs = prod(c.btype).map_or([0; 2], |p| p.inputs);
        if let Some(&good) = inputs.iter().find(|i| SHARED.contains(i) && holds(**i) < FEW) {
            raise.push(good);
        } else if let Some(food) = looked_for(c.btype)
            && holds(food) < FEW
        {
            raise.extend([good::FISH, good::MEAT, good::BREAD].into_iter().filter(|f| pa.census.stock(*f) > 0));
        }
        for good in raise {
            let share = g.players.get(usize::from(player) - 1).and_then(|p| p.supply.get(&(c.btype, good))).copied().unwrap_or(0);
            if share < 100 {
                g.ai_cmd(player, Command::SetSupplyWeight { player, btype: c.btype, good, weight: share + 5 });
            }
        }
    }

    /// What square (sx, sy) holds for a building of `btype`: trees and stones only where one can
    /// stand on the land `eco` to fell or break them.
    pub(in crate::ai) fn content(g: &Game, btype: u16, sx: i32, sy: i32, eco: u32) -> u32 {
        let (kind, beside) = match btype {
            b::STONECUTTER => (6, 2),
            b::FISHER => return g.ai.res.get(sx, sy).map_or(0, |s| s.res[0].into()),
            _ => (7, 1),
        };
        let cells = (0..SQ * SQ).map(|k| Pos::new(sx * SQ + k % SQ, sy * SQ + k / SQ)).filter(|&p| g.world.inside(p));
        cells
            .map(|p| (p, g.stands_at(g.world.idx(p))))
            .filter(|&(p, r)| r >> 4 == kind && r & 15 > 0 && g.eco_of(p.offset(beside, beside)) == eco)
            .map(|(_, r)| u32::from(r & 15))
            .sum()
    }

    /// The work area goes to the square around the building with the most in it, if that is more
    /// than in the present one. True if it was moved.
    fn best_work_area(&self, g: &mut Desk, player: u8, c: &Ctrl, now: Pos) -> bool {
        let eco = g.entity_eco(c.id);
        let (x, y) = sq_of(now);
        let mut most = Self::content(g, c.btype, x, y, eco);
        let mut best = None;
        let (x, y) = sq_of(c.pos);
        for (sx, sy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy))) {
            // fish only at the border and in rivers
            let shore = || self.border.contains(&(sx, sy)) || g.ai.res.get(sx, sy).is_some_and(|s| s.ground[6] > 0);
            if c.btype == b::FISHER && !shore() {
                continue;
            }
            let there = Self::content(g, c.btype, sx, sy, eco);
            if there > most {
                (most, best) = (there, Some(sq_center(sx, sy)));
            }
        }
        if let Some(at) = best {
            g.ai_cmd(player, Command::SetWorkArea { id: c.id, at });
        }
        best.is_some()
    }

    /// A forester without room for new trees plants in the square nearby with the most of it.
    fn wood_elsewhere(&self, g: &mut Desk, player: u8, c: &Ctrl, now: Pos, off_rivers: bool) {
        const LITTLE: i64 = 10;
        if Self::room_for_trees(g, player, now) >= LITTLE {
            return;
        }
        let (x, y) = sq_of(c.pos);
        let around = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| sq_center(x + dx, y + dy)));
        let rooms = around.filter(|at| g.world.inside(*at)).map(|at| (Self::room_for_trees(g, player, at), at)).filter(|b| b.0 >= 3 * LITTLE);
        let worth = |(room, at): (i64, Pos)| if off_rivers { room - crate::ai::ground::river_around(g, at) } else { room };
        if let Some((_, y, x)) = rooms.map(|b| (worth(b), b.1.y, b.1.x)).max() {
            g.ai_cmd(player, Command::SetWorkArea { id: c.id, at: Pos::new(x, y) });
        }
    }

    /// Productivity controller; returns "dead".
    pub(super) fn controller(&mut self, g: &mut Desk, player: u8, pa: &mut PlayerAi, c: &mut Ctrl) -> bool {
        let Some(e) = g
            .entities
            .get(c.id)
            .filter(|e| e.alive && e.uid == c.uid && e.owner == player)
        else {
            return true;
        };
        let tribe = e.tribe;
        let Some(bld) = g.entities.building(c.id) else {
            return true;
        };
        if let Some(id) = c.pending {
            let Some(found) = self.take_result(id) else { return false };
            c.pending = None;
            // (no room for the first barracks: without it there are no soldiers for towers, and without those no land.
            // The next tower goes where it would stand)
            if !found && c.btype == b::WEAPONSMITH && pa.is_original() && pa.sturdy(g) {
                self.no_place.retain(|x| x.0 != b::BARRACKS);
                self.no_place.push((b::BARRACKS, g.tick));
                self.look_for_land(pa, b::BARRACKS);
            }
        }
        let built = bld.site.is_none();
        if built {
            Self::supplies(g, player, pa, c);
        }
        let Some(bld) = g.entities.building(c.id) else {
            return true;
        };
        let work_center = c.pos.offset(bld.work_center.0, bld.work_center.1);
        let radius =
            crate::ai::info(g, tribe, c.btype).map_or(10, |i| i.working_area_radius.clamp(4, 30));
        if built && c.btype == b::FORESTER {
            self.open_wood(g, player, pa, c, work_center, radius);
        }
        match c.btype {
            // (areas are chosen and foresters asked for as soon as the site is there)
            b::WOODCUTTER => return self.woodcutter(g, player, pa, c, built, work_center),
            b::FORESTER if built => self.forester(g, player, pa, c, work_center, radius),
            // (before there are smiths a plan has better use for the coal: tools)
            b::SMELTIRON if built && (c.paused || pa.follows_a_plan()) => {
                let bars = pa.census.stock(good::IRONBAR);
                let early = pa.follows_a_plan() && pa.census.built(b::WEAPONSMITH) == 0;
                if c.paused != (early && bars >= if c.paused { BARS_FOR_TOOLS / 2 } else { BARS_FOR_TOOLS }) {
                    c.paused = !c.paused;
                    g.ai_cmd(player, Command::SetWorking { id: c.id, on: !c.paused });
                }
            }
            t if crate::ai::at_work::fetches(t) && pa.sturdy(g) => {
                let richer = matches!(t, b::STONECUTTER | b::FISHER) && self.best_work_area(g, player, c, work_center);
                if !richer && self.has_nothing_to_do(g, player, c, work_center) {
                    return true;
                }
            }
            b::HUNTER => {
                self.best_work_area(g, player, c, work_center);
            }
            b::STONECUTTER | b::FISHER => {
                if !self.best_work_area(g, player, c, work_center) && built {
                    let (sx, sy) = sq_of(work_center);
                    if Self::content(g, c.btype, sx, sy, g.entity_eco(c.id)) == 0 {
                        g.ai_cmd(player, Command::Demolish { id: c.id });
                        return true;
                    }
                }
            }
            b::BAKERY | b::RANCH => {
                let ww = self.count_all(pa, b::WATERWORKS);
                let near = pa
                    .census
                    .buildings
                    .iter()
                    .any(|x| x.btype == b::WATERWORKS && x.pos.dist(c.pos) <= 150)
                    || self.planned(b::WATERWORKS) > 0;
                let near = if pa.sturdy(g) { self.enough_water(pa) } else { near };
                if ww < Self::cap(pa, tribe, g.ai.eco_flags, b::WATERWORKS) && !near {
                    self.wants_beside(pa, c, b::WATERWORKS);
                }
            }
            t if is_mine(t) && built => {
                if let Some((kind, _)) = crate::production::mine_kind(t) {
                    let around = Spiral::get().up_to(4).iter().map(|s| c.pos.offset(s.dx as i32, s.dy as i32));
                    let lies = around.filter(|p| g.world.inside(*p)).map(|p| g.world.resource[g.world.idx(p)]);
                    let sum: u32 = lies.filter(|r| r >> 4 == kind).map(|r| u32::from(r & 15)).sum();
                    // (gold as long as there is a single piece)
                    let least = if t == b::GOLDMINE && pa.sturdy(g) { 1 } else { 3 };
                    if sum < least || pa.sturdy(g) && Self::gives_up(g, pa, t, c.id) {
                        g.ai_cmd(player, Command::Demolish { id: c.id });
                        return true;
                    }
                }
            }
            b::WEAPONSMITH => {
                if self.count_all(pa, b::BARRACKS) == 0 {
                    self.wants_beside(pa, c, b::BARRACKS);
                }
            }
            b::BARRACKS if built && !c.done => {
                c.done = true;
                // (each of the three levels orders its own soldiers: `MilAi::levels`)
                if !pa.has_ways_of_its_own(g) {
                    g.ai_cmd(player, Command::RecruitOrder { id: c.id, slot: 0, delta: 2 });
                }
            }
            b::VINEYARD | b::TEQUILA | b::MEAD | b::BREWERY | b::DISTILLERY => {
                if self.count_all(pa, b::SMALLTEMPLE) == 0 {
                    self.wants_beside(pa, c, b::SMALLTEMPLE);
                }
            }
            b::SMALLTEMPLE => {
                let drink_b = drink(tribe).1;
                if Self::working(pa, drink_b) > 0 && self.count_all(pa, b::BIGTEMPLE) == 0 {
                    self.wants_beside(pa, c, b::BIGTEMPLE);
                }
            }
            _ => {}
        }
        false
    }

    /// The next link of a chain, or what this house needs, near it. (A plan knows by itself what comes next.)
    fn wants_beside(&mut self, pa: &PlayerAi, c: &mut Ctrl, btype: u16) {
        if !pa.follows_a_plan() {
            c.pending = Some(self.request(Goal::Near { btype, at: c.pos }));
        }
    }

    /// He gets the best wood around him and a forester beside him, and goes when it is felled; true: he is gone.
    fn woodcutter(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi, c: &mut Ctrl, built: bool, work_center: Pos) -> bool {
        let moved = match pa.skill_if_sturdy(g).close_wood {
            0 => self.best_work_area(g, player, c, work_center),
            enough => self.closest_wood(g, player, c, work_center, enough as u32),
        };
        if Self::only_clears(g, pa, (c.pos, c.id)) {
            let (sx, sy) = sq_of(work_center);
            if built && !moved && Self::content(g, c.btype, sx, sy, g.entity_eco(c.id)) == 0 {
                g.ai_cmd(player, Command::Demolish { id: c.id });
                return true;
            }
            return false;
        }
        let (sx, sy) = sq_of(c.pos);
        let trees = Self::content(g, c.btype, sx, sy, g.entity_eco(c.id));
        let near = |t: u16| pa.census.buildings.iter().filter(|x| x.btype == t && x.pos.dist(c.pos) < 50).count();
        if built && !moved && pa.sturdy(g) && near(b::FORESTER) + self.planned(b::FORESTER) == 0 && Self::felled_all(g, pa, c) {
            g.ai_cmd(player, Command::Demolish { id: c.id });
            return true;
        }
        // (those from state 4 on are among the buildings)
        let planned = |until: u8| {
            let is = |e: &Entry| matches!(e, Entry::Site(s) if s.state <= until && s.btype == b::FORESTER && s.pos.dist(c.pos) < 50);
            self.entries.iter().filter(|(_, e)| is(e)).count()
        };
        let enough = if pa.sturdy(g) {
            // one forester does not keep more than one woodcutter going
            near(b::FORESTER) + planned(2) >= (near(b::WOODCUTTER) * pa.skill().foresters as usize).div_ceil(100) || self.count_all(pa, b::FORESTER) > pa.census.count(b::WOODCUTTER)
        } else {
            near(b::FORESTER) + planned(u8::MAX) > 0
        };
        let heaps = pa.together(g) > 1 && pa.census.stock(good::LOG) >= MUCH_WOOD;
        if !enough && !heaps && !self.looked_for(b::FORESTER) && trees as i32 <= prod(b::WOODCUTTER).unwrap().min_wl {
            self.wants_beside(pa, c, b::FORESTER);
        }
        false
    }

    /// He plants until there are enough trees around him.
    fn forester(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi, c: &mut Ctrl, work_center: Pos, radius: i32) {
        let trees = count_cells(g, work_center, radius, |g, i| crate::nature::is_tree(g.world.deco[i]) && g.world.deco_stage[i] <= 3);
        // (several plant in the same wood: each of them may have as many)
        let several = pa.census.buildings.iter().filter(|x| x.btype == b::FORESTER && x.built && x.pos.dist(c.pos) <= radius).count().clamp(1, 5);
        let sturdy = pa.sturdy(g);
        let most = if sturdy { 10 * several } else { 10 };
        let wood = pa.census.stock(good::LOG);
        // (whoever never stops grows no wood where nobody needs it)
        if sturdy && !c.paused && (pa.skill().plants == 0 || wood < MUCH_WOOD / 3) {
            self.wood_elsewhere(g, player, c, work_center, pa.skill().rivers > 0);
        }
        // (a sturdy one lets them plant as long as it could do with more wood, and does not
        // stop them for a few trees more or less)
        let (stop, on) = match sturdy {
            true if pa.skill().plants > 0 => (false, true),
            true => (trees > 3 * most || trees > most && wood >= MUCH_WOOD, trees < most / 2 || trees < 2 * most && wood < MUCH_WOOD / 3),
            false => (trees > most, trees < most / 2),
        };
        if stop && !c.paused {
            c.paused = true;
            g.ai_cmd(player, Command::SetWorking { id: c.id, on: false });
        } else if on && c.paused {
            c.paused = false;
            g.ai_cmd(player, Command::SetWorking { id: c.id, on: true });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::minutes_alone;

    #[test]
    fn minutes_without_a_way() {
        const MINUTE: u32 = 840;
        // (what is left of the turns it waited until the site was there does not count)
        let mut wait = 7;
        assert_eq!(minutes_alone(&mut wait, 5 * MINUTE, false), 0);
        assert_eq!(minutes_alone(&mut wait, 5 * MINUTE + 100, false), 0);
        // however many turns there are in between
        assert_eq!(minutes_alone(&mut wait, 14 * MINUTE, false), 9);
        assert_eq!(minutes_alone(&mut wait, 15 * MINUTE, false), 10);
        // with a way it begins anew
        assert_eq!(minutes_alone(&mut wait, 16 * MINUTE, true), 0);
        assert_eq!(minutes_alone(&mut wait, 238 * MINUTE, false), 0);
        // over the end of a round
        assert_eq!(minutes_alone(&mut wait, 243 * MINUTE, false), 5);
        // whatever a damaged savegame says
        for mut wait in 0..=u8::MAX {
            assert!((0..240).contains(&minutes_alone(&mut wait, 0, false)));
        }
    }
}
