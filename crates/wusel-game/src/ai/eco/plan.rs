//! The planner: turns "make more of that" and "build this near there" into places for buildings. Looking for one
//! is spread over many ticks.

use super::*;

const JOB_CHAIN: u8 = 0;
pub(super) const JOB_NEAR: u8 = 1;
const JOB_TOWER: u8 = 2;
/// The weakest link of a good: one step for every group of buildings that makes it, one site.
const JOB_WEAKEST: u8 = 3;

/// Percent of what a tower claims that have to be new land for it to be worth its material; as long as
/// the town is so small so many fields are enough where there is nothing better. Every which field is
/// counted.
const NEW_LAND: usize = 20;
const LITTLE_LAND: usize = 150;
const SMALL_TOWN: usize = 30;
const NEW_LAND_STEP: usize = 7;
/// Nearer to each other than this no two towers of a player stand, and none nearer to the land of an ally.
const APART: i32 = 20;
const OFF_ALLIES: usize = 12;

const SQUARES_PER_TICK: u32 = 4;
/// Squares around where it would like a mine in which a sturdy computer player looks for the best
/// place; further away than so many fields every one of them counts against it.
const MINE_REACH: i32 = 10;
const MINE_NEAR: i32 = 40;

fn bbox_of(g: &Game, tribe: u8, btype: u16) -> (i32, i32, i32, i32) {
    let Some(info) = crate::ai::info(g, tribe, btype) else {
        return (-3, -3, 3, 3);
    };
    let mut bb = (0, 0, 0, 0);
    for (dx, dy) in info.footprint.cells(info.hotspot) {
        bb.0 = bb.0.min(dx);
        bb.1 = bb.1.min(dy);
        bb.2 = bb.2.max(dx);
        bb.3 = bb.3.max(dy);
    }
    bb
}

fn boxes_overlap(a: Pos, ab: (i32, i32, i32, i32), c: Pos, cb: (i32, i32, i32, i32)) -> bool {
    a.x + ab.0 <= c.x + cb.2 + 1
        && c.x + cb.0 <= a.x + ab.2 + 1
        && a.y + ab.1 <= c.y + cb.3 + 1
        && c.y + cb.1 <= a.y + ab.3 + 1
}

/// Resource buildings value sites by resources.
fn is_resource_building(t: u16) -> bool {
    matches!(
        t,
        b::WOODCUTTER
            | b::STONECUTTER
            | b::FISHER
            | b::HUNTER
            | b::GRAINFARM
            | b::VINEYARD
            | b::AGAVEFARM
            | b::BEEKEEPER
            | b::SUNFLOWERFARM
            | b::RICEFARM
    ) || is_mine(t)
}

fn is_processing(t: u16) -> bool {
    matches!(
        t,
        b::FORESTER
            | b::SAWMILL
            | b::SLAUGHTER
            | b::MILL
            | b::BAKERY
            | b::RANCH
            | b::SMELTGOLD
            | b::SMELTIRON
            | b::TOOLSMITH
            | b::WEAPONSMITH
            | b::CHARCOAL
            | b::TEQUILA
            | b::MEAD
            | b::OILMAKER
            | b::BREWERY
            | b::DISTILLERY
            | b::SMALLTEMPLE
    )
}

/// Does the ground class of a cell allow normal buildings of the tribe
/// (/ check_build)?
fn tribe_ground(tribe: u8, class: u8) -> bool {
    crate::folk::builds_on(tribe, class)
}

impl EcoAi {
    /// What is to be looked for to answer a request; nothing if that is answered already.
    fn new_job(&mut self, g: &Game, player: u8, pa: &PlayerAi, req: PlanReq) -> Option<PlanJob> {
        let tribe = g.tribe_of(player);
        let job = |steps, kind, at| PlanJob {
            id: req.id,
            steps,
            step: 0,
            kind,
            target: None,
            chosen: Vec::new(),
            search: None,
            squares: Vec::new(),
            at,
            widened: false,
            everywhere: false,
        };
        let job = match req.goal {
            Goal::Chain { good, target } => {
                let steps: Vec<u16> = chain(good, tribe).into_iter().filter(|t| Self::is_of_use(g, pa, *t)).collect();
                PlanJob { target, ..job(steps, JOB_CHAIN, pa.base) }
            }
            Goal::Weakest { good } => {
                let links: Vec<(u16, Pos)> = self.groups(g, pa, tribe, good).iter().map(|x| x.weakest).filter(|x| Self::is_of_use(g, pa, x.0)).collect();
                let squares = links.iter().map(|x| (x.1.x, x.1.y)).collect();
                PlanJob { squares, ..job(links.iter().map(|x| x.0).collect(), JOB_WEAKEST, pa.base) }
            }
            Goal::Near { btype, at } => job(vec![btype], JOB_NEAR, at),
            Goal::Tower { target, squares, anywhere } => PlanJob { target: Some(target), squares, widened: anywhere, ..job(vec![b::SMALLTOWER], JOB_TOWER, target) },
        };
        // (there is nothing to do, or a script does not let him build it)
        let allowed = !job.steps.iter().any(|&t| g.is_forbidden_house(player, t));
        if job.steps.is_empty() || !allowed {
            self.results.push((job.id, allowed));
            return None;
        }
        Some(job)
    }

    /// One planner step: start the next request or continue the
    /// current site search.
    pub(super) fn plan_step(&mut self, g: &mut Desk, player: u8, pa: &mut PlayerAi) {
        if self.job.is_none() {
            let Some(req) = self.requests.pop_front() else {
                return;
            };
            self.job = self.new_job(g, player, pa, req);
            if self.job.is_none() {
                return;
            }
        }
        let mut job = self.job.take().unwrap();
        if job.search.is_none() {
            job.search = Some(self.start_search(g, player, pa, &job));
        }
        let mut search = job.search.take().unwrap();
        search.kept = (pa.skill_if_sturdy(g).fields > 0).then(|| self.kept_ground(g, player));
        search.keeps_a_wood = pa.sturdy(g) && pa.keeps_a_wood();
        search.short_ways = pa.sturdy(g) && pa.short_ways();
        search.off_rivers = pa.sturdy(g) && pa.skill().rivers > 0;
        let done = self.search_step(g, player, &mut search, &mut job);
        if !done || g.tick < search.ends {
            job.search = Some(search);
            self.job = Some(job);
            return;
        }
        // of the five best squares, by another measure; the last one of equal ones
        let kept = job.kept();
        let found: Vec<(u16, Pos)> = job.chosen.drain(kept..).collect();
        let worth = |c: &(u16, Pos)| self.last_value(g, player, &search, job.kind, c.1, (c.0 >> 8) as u8);
        let others = if job.kind == JOB_NEAR { found.clone() } else { Vec::new() };
        let mut best = found.into_iter().max_by_key(worth).or(search.best.map(|b| (search.btype, b.1)));
        if job.kind == JOB_WEAKEST {
            // the best one of all groups
            if let Some(&(t, pos)) = job.chosen.first() {
                let before = self.last_value(g, player, &Search { btype: t & 255, ..search.clone() }, job.kind, pos, (t >> 8) as u8);
                if best.as_ref().is_none_or(|b| worth(b) < before) {
                    best = Some((t, pos));
                }
            }
            job.step += 1;
            job.chosen.clear();
            job.chosen.extend(best);
            job.widened = best.is_some();
            if job.step < job.steps.len() {
                self.job = Some(job);
                return;
            }
        }
        let Some((t, pos)) = best else {
            // the only one of its kind may stand anywhere, and so may a house: without people
            // everything stops sooner or later
            // (nor does a town that has grown up to its middle's edge stop there)
            let grows = pa.together(g) > 1 && self.wanted.is_some_and(|w| w.1 == job.id);
            let only = pa.sturdy(g) && job.kind == JOB_NEAR && (grows || HOMES.contains(&search.btype) || self.count_all(pa, search.btype) == 0);
            if only && !self.no_place.iter().any(|x| x.0 == search.btype) {
                if !job.everywhere {
                    job.everywhere = true;
                    self.job = Some(job);
                    return;
                }
                self.no_place.push((search.btype, g.tick));
            }
            self.results.push((job.id, false));
            self.others_first = true;
            return;
        };
        if job.kind == JOB_WEAKEST {
            job.chosen = vec![(t & 255, pos)];
        } else {
            job.chosen.push((t & 255, pos));
            job.step += 1;
            job.widened = false;
            if job.step < job.steps.len() {
                self.job = Some(job);
                return;
            }
        }
        if !others.is_empty() {
            // (the places of the other squares it has just found)
            let more = self.more_like_it(g, player, pa, search.btype);
            let mut others: Vec<(i64, Pos)> = others.iter().map(|c| (worth(c), c.1)).collect();
            others.sort_by_key(|c| std::cmp::Reverse(c.0));
            for (_, at) in others {
                if job.chosen.len() <= more && job.chosen.iter().all(|c| c.1.dist(at) >= 5 && !boxes_overlap(at, search.bbox, c.1, search.bbox)) {
                    job.chosen.push((search.btype, at));
                }
            }
        }
        for &(btype, pos) in &job.chosen {
            let key = self.next_key;
            self.add(Entry::Site(SiteEv {
                btype,
                pos,
                state: 1,
                wait: 0,
                id: 0,
                uid: 0,
                key,
            }));
        }
        self.results.push((job.id, true));
        self.others_first = true;
    }

    /// The squares a computer player looks at for a building, and whether that is all its land:
    /// for the raw materials what lies around the richest squares of them, for a link that is
    /// missing or the first building of a chain with a target what lies around that.
    fn region(&self, own: &[(i32, i32)], btype: u16, at: Option<Pos>) -> (Vec<(i32, i32)>, bool) {
        const REACH: i32 = 6;
        const FAR: i32 = 80;
        let centers: Vec<(i32, i32)> = match btype {
            b::WOODCUTTER | b::STONECUTTER | b::FISHER | b::STONEMINE | b::GOLDMINE | b::COALMINE | b::SULFURMINE => {
                let list = prod(btype)
                    .and_then(|p| RES_CODES[..N_RES].iter().position(|&c| c == p.res))
                    .map(|i| self.lists[i].iter().map(|x| x.0));
                let near = |q: &(i32, i32)| at.is_none_or(|p| sq_center(q.0, q.1).dist(p) <= FAR);
                list.into_iter().flatten().filter(near).collect()
            }
            b::WATERWORKS | b::IRONMINE | b::SMALLTEMPLE | b::BIGTEMPLE => Vec::new(),
            _ => at.map(sq_of).into_iter().collect(),
        };
        if centers.is_empty() {
            return (own.to_vec(), true);
        }
        let around = |c: &(i32, i32), q: &(i32, i32)| {
            let (dx, dy) = (q.0 - c.0, q.1 - c.1);
            (-REACH - 1..=REACH).contains(&dx) && (-REACH - 1..=REACH).contains(&dy)
        };
        (own.iter().copied().filter(|q| centers.iter().any(|c| around(c, q))).collect(), false)
    }

    /// How long a computer player looks for a place for a building. It goes through all the
    /// squares, one piece of a square per tick (pieces as large as the building), and does nothing
    /// else meanwhile: that is what sets its pace.
    fn search_ticks(&self, g: &Game, tribe: u8, btype: u16, squares: &[(i32, i32)], whole: Option<usize>) -> u32 {
        // (without a place to look around at it first has to find its land)
        let finding = whole.map_or(1, |own| own as u32 / 2);
        let size = crate::ai::info(g, tribe, btype).map_or(1, |i| i.footprint.cells(i.hotspot).count()).max(1);
        let class = if is_mine(btype) { 2 } else { 1 };
        let looking: u32 = squares
            .iter()
            .filter(|q| self.suitable(g, tribe, btype, q.0, q.1))
            .filter_map(|q| g.ai.res.get(q.0, q.1))
            .map(|s| (u32::from(s.ground[class]) / size as u32).max(1) + 1)
            .sum();
        finding + looking
    }

    /// Squares to search for the current step of a plan.
    fn start_search(&self, g: &Game, player: u8, pa: &PlayerAi, job: &PlanJob) -> Search {
        let tribe = g.tribe_of(player);
        let btype = job.steps[job.step];
        let p = player as usize;
        let own = self.own_squares(g, player);
        let link = |i: usize| job.squares.get(i).map(|&(x, y)| Pos::new(x, y));
        let middle = |p: Pos| sq_center(sq_of(p).0, sq_of(p).1);
        let at = match job.kind {
            JOB_CHAIN if job.step == 0 => job.target,
            JOB_WEAKEST => link(job.step).map(middle),
            _ => None,
        };
        let (mut region, whole) = self.region(own, btype, at);
        region.retain(|q| self.suitable(g, tribe, btype, q.0, q.1));
        let squares: Vec<(i32, i32)>;
        let reference;
        match job.kind {
            JOB_TOWER => {
                let mut v = Vec::new();
                for &(sx, sy) in &job.squares {
                    for dx in -1..=1 {
                        for dy in -1..=1 {
                            let q = (sx + dx, sy + dy);
                            if g.ai.res.get(q.0, q.1).is_some_and(|s| s.owned_by(p) > 0) && !v.contains(&q) {
                                v.push(q);
                            }
                        }
                    }
                }
                squares = v;
                // the border square nearest to the target
                reference = job.squares.first().map_or(job.at, |q| sq_center(q.0, q.1));
            }
            JOB_CHAIN if job.step == 0 => {
                squares = region.clone();
                reference = Pos::new(0, 0);
            }
            _ => {
                reference = match job.kind {
                    JOB_CHAIN => job.chosen.last().map_or(job.at, |c| c.1),
                    JOB_WEAKEST => link(job.step).unwrap_or(job.at),
                    _ => job.at,
                };
                squares = match job.everywhere {
                    true => region.clone(),
                    // (a good mine may be further away)
                    false if is_mine(btype) && pa.sturdy(g) => near_squares(&region, reference, MINE_REACH),
                    false => near_squares(&region, reference, reach(job.kind, btype).0),
                };
            }
        }
        // (what an earlier group had it look at is known already)
        let mut fresh = region;
        for i in (0..job.step).filter(|&i| job.kind == JOB_WEAKEST && job.steps[i] == btype) {
            let (known, _) = self.region(own, btype, link(i).map(middle));
            fresh.retain(|q| !known.contains(q));
        }
        Search {
            btype,
            squares,
            sq_i: 0,
            cell_i: 0,
            best: None,
            reference,
            target: job.target,
            is_last: job.step + 1 == job.steps.len(),
            anywhere: job.kind == JOB_TOWER && job.widened,
            sturdy: pa.sturdy(g),
            bbox: bbox_of(g, tribe, btype),
            ends: match job.everywhere {
                true => g.tick,
                false => g.tick + self.search_ticks(g, tribe, btype, &fresh, whole.then_some(own.len())) * self.thinks(g, player, pa) / 100,
            },
            kept: None,
            keeps_a_wood: false,
            off_rivers: false,
            short_ways: false,
        }
    }

    /// Whether a building of this type fits into a square.
    fn suitable(&self, g: &Game, tribe: u8, btype: u16, sx: i32, sy: i32) -> bool {
        let Some(s) = g.ai.res.get(sx, sy) else {
            return false;
        };
        let res = &g.ai.res;
        if is_mine(btype) {
            let k = match btype {
                b::STONEMINE => 5,
                b::IRONMINE => 2,
                b::GOLDMINE => 3,
                b::COALMINE => 1,
                _ => 4,
            };
            return s.res[k] > 0 && s.ground[2] > 0;
        }
        if !(0..16).any(|c| tribe_ground(tribe, c as u8) && s.ground[c] > 0) {
            return false;
        }
        match btype {
            b::WOODCUTTER | b::HUNTER => res.res_around(sx, sy, 7, 2) > 0,
            b::STONECUTTER => res.res_around(sx, sy, 6, 2) > 0,
            b::WATERWORKS => (-1..=1).any(|dy| {
                (-1..=1).any(|dx| res.get(sx + dx, sy + dy).is_some_and(|q| q.ground[6] > 0))
            }),
            b::FISHER => res.res_around(sx, sy, 0, 2) > 0,
            b::VINEYARD | b::SUNFLOWERFARM | b::GRAINFARM | b::BEEKEEPER | b::RICEFARM => s.ground[1] > 32,
            b::AGAVEFARM => res.get(sx, sy).is_some_and(|q| q.ground[4] > 16),
            _ => true,
        }
    }

    /// Continue a site search; returns true when finished. It takes a few whole squares a tick, so
    /// that it is through in half the time it has. Of every square the best place counts, and of
    /// all squares the five best are kept (of equal ones the earlier ones).
    fn search_step(&self, g: &Game, player: u8, s: &mut Search, job: &mut PlanJob) -> bool {
        let tribe = g.tribe_of(player);
        let kept = job.kept();
        // reserved sites: other planned events and this plan's choices
        let own = if job.kind == JOB_WEAKEST { 0 } else { kept };
        let mut reserved: Vec<(Pos, (i32, i32, i32, i32))> = job.chosen[..own]
            .iter()
            .map(|&(t, p)| (p, bbox_of(g, tribe, t)))
            .collect();
        for (_, e) in &self.entries {
            if let Entry::Site(x) = e {
                // (the last place for a tower is not kept for something that may never come)
                let gives_way = x.state == 1 && s.anywhere;
                if x.state <= 2 && !gives_way {
                    reserved.push((x.pos, bbox_of(g, tribe, x.btype)));
                }
            }
        }
        let (left, time) = (s.squares.len().saturating_sub(s.sq_i) as u32, s.ends.saturating_sub(g.tick));
        for _ in 0..(2 * left).div_ceil(time + 1).clamp(1, SQUARES_PER_TICK) {
            let Some(&q) = s.squares.get(s.sq_i) else {
                break;
            };
            s.sq_i += 1;
            let places = self.places(g, player, s, q);
            s.cell_i += u32::from(!places.is_empty());
            let mut best: Option<(i64, u8, Pos)> = None;
            for &(c, level) in places.iter().step_by(places.len() / 20 + 1) {
                if reserved.iter().any(|&(p, bb)| p.dist(c) < 5 || boxes_overlap(c, s.bbox, p, bb)) {
                    continue;
                }
                let v = self.value(g, player, s, c, level);
                if v > best.map_or(0, |b| b.0) {
                    best = Some((v, level, c));
                }
            }
            if let Some((v, level, c)) = best {
                let found = &job.chosen[kept..];
                let i = found.iter().take_while(|x| self.value(g, player, s, x.1, (x.0 >> 8) as u8) >= v).count();
                job.chosen.insert(kept + i, (s.btype + 256 * u16::from(level), c));
                job.chosen.truncate(kept + 5);
            }
        }
        if s.sq_i < s.squares.len() {
            return false;
        }
        // too few squares with a place around the reference: once more, further away
        let (_, wider, enough) = reach(job.kind, s.btype);
        if matches!(job.kind, JOB_NEAR | JOB_CHAIN) && !(job.kind == JOB_CHAIN && job.step == 0) && !job.widened && !job.everywhere && s.cell_i < enough {
            job.widened = true;
            let own: Vec<(i32, i32)> = self.own_squares(g, player).iter().copied().filter(|q| self.suitable(g, tribe, s.btype, q.0, q.1)).collect();
            s.squares = near_squares(&own, s.reference, wider);
            s.sq_i = 0;
            return s.squares.is_empty();
        }
        true
    }

    /// All places in a square for the building looked for, with their levels.
    fn places(&self, g: &Game, player: u8, s: &Search, (sx, sy): (i32, i32)) -> Vec<(Pos, u8)> {
        let tribe = g.tribe_of(player);
        let mine = is_mine(s.btype);
        let w = &g.world;
        let mut places = Vec::new();
        for k in 0..256 {
            let c = Pos::new(sx * SQ + k % 16, sy * SQ + k / 16);
            if !w.inside(c) {
                continue;
            }
            let i = w.idx(c);
            if w.owner[i] != player || w.flags[i] & crate::world::flag::PLACEMENT != 0 {
                continue;
            }
            let r = g.stands_at(i);
            if (r >> 4 == 6 || r >> 4 == 7) && r & 15 > 0 {
                continue;
            }
            let class = w.ground[i] >> 4;
            if mine {
                if class != 2 && w.ground[i] != 0x11 {
                    continue;
                }
            } else if !tribe_ground(tribe, class) || g.eco_of(c) != self.eco {
                continue;
            }
            let Some(chk) = g.check_build(player, s.btype, c) else {
                continue;
            };
            // the flag cell must be in the eco-sector (reachable)
            if mine
                && let Some(info) = crate::ai::info(g, tribe, s.btype)
                && g.eco_of(c.offset(info.flag.0, info.flag.1)) != self.eco
            {
                continue;
            }
            places.push((c, chk.level));
        }
        places
    }

    /// What decides between the five best squares: near a position only the distance counts then
    /// (and nothing at all for houses and barracks), for the weakest link only the ground.
    fn last_value(&self, g: &Game, player: u8, s: &Search, kind: u8, pos: Pos, level: u8) -> i64 {
        match (kind, s.btype) {
            (JOB_NEAR, t) if is_processing(t) || t == b::BARRACKS && s.short_ways => 4000 - 220 * i64::from(pos.dist(s.reference)) - self.lacks_room(g, player, s, pos),
            (JOB_NEAR, b::BARRACKS | 40 | b::RES_MEDIUM | b::RES_BIG | b::BIGTEMPLE) => 1000 - s.kept.as_ref().map_or(0, |k| k.in_the_way(s.btype, pos)),
            (JOB_WEAKEST, t) if is_processing(t) => 3000 - 10 * i64::from(level),
            _ => self.value(g, player, s, pos, level),
        }
    }

    /// Its own towers whose land is still to come, and how far it goes: those that are planned, being
    /// built or empty.
    fn towers_to_come(&self, g: &Game, player: u8) -> Vec<(Pos, i32)> {
        let is_tower = |t: u16| matches!(t, b::SMALLTOWER | b::BIGTOWER);
        let planned = self.entries.iter().filter_map(|(_, e)| if let Entry::Site(s) = e { Some((s.pos, s.btype)) } else { None });
        let own = g.ai_towers(player);
        let empty = own.iter().filter(|id| g.mil.towers.get(*id).is_some_and(|t| !t.occupied)).filter_map(|&id| Some((g.entities.get(id)?.pos, g.entities.building(id)?.btype)));
        // (a claim is round, not six-sided: so far it goes in every direction)
        planned.chain(empty).filter(|x| is_tower(x.1)).map(|(at, t)| (at, g.numbers().territory_reach(t) * 9 / 10)).collect()
    }

    /// The fields a small tower here would bring: dry land that is nobody's, and that no other tower
    /// is going to bring.
    fn new_land(&self, g: &Game, player: u8, pos: Pos) -> usize {
        let to_come = self.towers_to_come(g, player);
        let part = Spiral::get().entries.iter().take(g.numbers().territory_entries(b::SMALLTOWER)).step_by(NEW_LAND_STEP);
        let new = part.map(|e| pos.offset(e.dx as i32, e.dy as i32)).filter(|&p| {
            g.world.inside(p) && {
                let i = g.world.idx(p);
                g.world.owner[i] == 0 && !crate::world::ground::is_water(g.world.ground[i])
            } && !to_come.iter().any(|(at, reach)| at.dist(p) <= *reach)
        });
        new.count() * NEW_LAND_STEP
    }

    /// A small tower here is worth its material: it brings enough new land, and none of its own
    /// stands or is going to stand beside it.
    fn wins_land(&self, g: &Game, player: u8, pos: Pos, anywhere: bool) -> bool {
        let all = g.numbers().territory_entries(b::SMALLTOWER);
        // (not the towers: those that hold nothing any more are torn down)
        let few = || g.entities.of(player).filter(|e| e.alive && matches!(e.kind, Kind::Building(_))).count() < SMALL_TOWN;
        let new = self.new_land(g, player, pos);
        (100 * new >= NEW_LAND * all || anywhere && new >= LITTLE_LAND && few()) && !self.has_tower_beside(g, player, pos)
    }

    /// One of its towers stands beside this place, is being built there (also one nobody plans for any
    /// more) or is planned.
    pub(super) fn has_tower_beside(&self, g: &Game, player: u8, pos: Pos) -> bool {
        let is_tower = |e: &crate::entity::Entity| matches!(&e.kind, Kind::Building(x) if matches!(x.btype, b::SMALLTOWER | b::BIGTOWER));
        self.towers_to_come(g, player).iter().any(|(at, _)| at.dist(pos) < APART) || g.entities.of(player).any(|e| e.alive && is_tower(e) && e.pos.dist(pos) < APART)
    }

    /// Land of an ally begins right here.
    fn is_beside_an_ally(g: &Game, player: u8, pos: Pos) -> bool {
        let around = Spiral::get().up_to(OFF_ALLIES).iter().step_by(NEW_LAND_STEP).map(|e| pos.offset(e.dx.into(), e.dy.into()));
        around.filter(|p| g.world.inside(*p)).map(|p| g.world.owner_at(p)).any(|o| o != 0 && o != player && !g.enemies(player, o))
    }

    /// Site value.
    fn value(&self, g: &Game, player: u8, s: &Search, pos: Pos, level: u8) -> i64 {
        let t = s.btype;
        let level = level as i64;
        let (sx, sy) = sq_of(pos);
        let way = (s.sturdy && crate::ai::at_work::fetches(t)).then(|| self.first_way(g, player, s, pos));
        if way == Some(None) {
            return 0;
        }
        if is_resource_building(t) {
            let v = 10 * self.resource_amount(g, s, pos) - 10 * self.penalty(g, t, sx, sy);
            return match &s.kept {
                // (a bad place is better than none)
                Some(k) if v > 0 && k.in_the_way(t, pos) > 0 => (v / 4).max(1),
                _ => v,
            };
        }
        if is_processing(t) {
            let mut v = 2000 - 10 * level;
            let r = s.reference;
            v += 1000 - 10 * pos.dist(r) as i64;
            if let Some(tg) = s.target {
                if r.dist(tg) < pos.dist(tg) {
                    v -= 200 * (pos.dist(tg) - r.dist(tg)) as i64;
                }
                if s.is_last {
                    v += 1000 - 10 * pos.dist(tg) as i64;
                }
            }
            let lacks = self.lacks_room(g, player, s, pos);
            return if s.kept.is_some() && v > 0 { (v - lacks).max(1) } else { v - lacks };
        }
        match t {
            b::SMALLTOWER | b::BIGTOWER if s.sturdy && Self::is_beside_an_ally(g, player, pos) => 0,
            b::WATERWORKS if s.sturdy => (2000 - i64::from(pos.dist(s.reference)) - 25 * i64::from(way.flatten().unwrap_or(0))).max(1),
            b::WATERWORKS => {
                let river_cell = (0..256).find_map(|k| {
                    let c = Pos::new(sx * SQ + k % 16, sy * SQ + k / 16);
                    (g.world.inside(c) && g.world.ground[g.world.idx(c)] >> 4 == 6).then_some(c)
                });
                let d_river = river_cell.map_or(25, |c| c.dist(pos)) as i64;
                let base = if g.ai.res.get(sx, sy).is_some_and(|q| q.ground[6] > 0) {
                    2000
                } else {
                    1500
                };
                base - pos.dist(s.reference) as i64 - 25 * d_river
            }
            b::BARRACKS if s.short_ways => (3000 - 10 * level - 10 * i64::from(pos.dist(s.reference)) - self.lacks_room(g, player, s, pos)).max(1),
            b::BARRACKS | 40 | b::RES_MEDIUM | b::RES_BIG | b::BIGTEMPLE => (1000 - 80 * level - self.lacks_room(g, player, s, pos)).max(1),
            b::SMALLTOWER if s.sturdy && !self.wins_land(g, player, pos, s.anywhere) => 0,
            // whatever brings new land
            b::SMALLTOWER if s.anywhere => 10 * self.new_land(g, player, pos) as i64 - 3 * level,
            b::BIGTOWER if s.sturdy && s.target.is_none() => {
                if self.has_tower_beside(g, player, pos) { 0 } else { 10_000 - 3 * level - 20 * i64::from(pos.dist(s.reference)) }
            }
            b::SMALLTOWER | 47 => {
                let own = g.ai_towers(player);
                let mut near = own.iter().filter_map(|&id| g.entities.get(id)).filter(|e| e.pos.dist(pos) < APART);
                if near.any(|e| matches!(&e.kind, Kind::Building(x) if x.btype == t)) {
                    return 0;
                }
                if !s.sturdy {
                    return 1000 - 3 * level - 5 * i64::from(s.target.map_or(0, |to| pos.dist(to)));
                }
                // however far the target is: what counts is whether the place is nearer to it
                // than the border is
                let tg = s.target.unwrap_or(pos);
                100_000 - 3 * level - 5 * (pos.dist(tg) - s.reference.dist(tg)) as i64
            }
            t if crate::ai::steer::is_extra(t) || t == b::AMMOMAKER => match &s.kept {
                Some(k) => (3000 - 10 * level - 2 * pos.dist(s.reference) as i64 - k.in_the_way(t, pos)).max(1),
                None => 1000 - 10 * level - 2 * pos.dist(s.reference) as i64,
            },
            _ => 0,
        }
    }

    /// What speaks against a place that costs trees: for a forester that there is little room to
    /// plant in, for anything else that it takes the room of a forester.
    fn lacks_room(&self, g: &Game, player: u8, s: &Search, pos: Pos) -> i64 {
        /// Enough places for trees around a forester, and what each one that is missing counts.
        const ROOM: i64 = 60;
        const EACH: i64 = 20;
        /// So near to a forester others only build when there is hardly any other place.
        const NEAR: usize = 9;
        const IN_THE_WAY: i64 = 350;
        if !s.sturdy {
            return 0;
        }
        if s.btype == b::FORESTER {
            let kept = s.kept.as_ref().map_or(0, |k| k.in_the_way(s.btype, pos) + crate::ai::ground::beside_mountains(g, pos));
            let wood = if s.keeps_a_wood { Self::wood_around(g, sq_of(pos)) } else { 0 };
            let river = if s.off_rivers { EACH * crate::ai::ground::river_around(g, pos) } else { 0 };
            return EACH * (ROOM - Self::room_for_trees(g, player, pos)).max(0) + kept + river - wood;
        }
        if let Some(k) = &s.kept {
            let river = if s.off_rivers { crate::ai::ground::at_a_river(g, pos) } else { 0 };
            return k.in_the_way(s.btype, pos) + river;
        }
        // (every other cell is enough to find a house)
        let cells = Spiral::get().up_to(NEAR).iter().step_by(2).map(|e| pos.offset(e.dx.into(), e.dy.into())).filter(|c| g.world.inside(*c));
        let mut things = cells.map(|c| g.world.map_obj[g.world.idx(c)]).filter(|id| *id != 0);
        let forester = |id: Id| g.entities.building(id).is_some_and(|x| x.btype == b::FORESTER);
        if things.any(forester) { IN_THE_WAY } else { 0 }
    }

    /// About how many places a forester finds for trees around a place.
    pub(super) fn room_for_trees(g: &Game, player: u8, at: Pos) -> i64 {
        /// (one cell of so many is looked at)
        const PART: usize = 5;
        let tribe = g.tribe_of(player);
        let seed = if matches!(tribe, 2 | 4) { crate::nature::Search::TreeSeedPosDesert } else { crate::nature::Search::TreeSeedPos };
        let radius = crate::ai::info(g, tribe, b::FORESTER).map_or(10, |i| i.working_area_radius.clamp(4, 30));
        let eco = g.eco_of(at);
        let cells = Spiral::get().up_to(radius as usize).iter().step_by(PART).map(|e| at.offset(e.dx.into(), e.dy.into()));
        (cells.filter(|c| g.world.inside(*c) && g.search_target_ok(seed, *c, eco)).count() * PART) as i64
    }

    /// ResourceAmount.
    fn resource_amount(&self, g: &Game, s: &Search, pos: Pos) -> i64 {
        let t = s.btype;
        let Some(pr) = prod(t) else { return 0 };
        let code = pr.res;
        let idx = RES_CODES[..N_RES].iter().position(|&c| c == code);
        match t {
            b::STONECUTTER if s.sturdy => {
                // stones the stonecutter can actually work
                let tribe = g.tribe_of(g.world.owner_at(pos));
                let Some(info) = crate::ai::info(g, tribe, t) else {
                    return 0;
                };
                let (x, y) = g.first_work_center(g.world.owner_at(pos), t).unwrap_or_default();
                let c = pos.offset(x, y);
                let r = info.working_area_radius.clamp(4, 30);
                let eco = self.eco;
                20 * count_cells(g, c, r, |g, i| {
                    let p = g.world.pos(i);
                    g.search_target_ok(crate::nature::Search::Stone, p, eco)
                }) as i64
            }
            b::WOODCUTTER | b::STONECUTTER | b::FISHER | b::HUNTER => {
                let mut s = 0i64;
                if let Some(i) = idx {
                    for &((sx, sy), a) in &self.lists[i] {
                        let d = sq_center(sx, sy).dist(pos) as i64;
                        if d < 20 {
                            s += (20 * a as i64 - d).max(0);
                        }
                    }
                }
                if s == 0 {
                    let (sx, sy) = sq_of(pos);
                    s = sq_amount(g, sx, sy, code) as i64;
                }
                s
            }
            t if is_mine(t) && s.sturdy => {
                // (the first of a chain has nothing it is to be near to)
                let far = if s.reference == Pos::new(0, 0) { 0 } else { i64::from(pos.dist(s.reference) - MINE_NEAR).max(0) };
                (self.digs_up(g, t, (code >> 4) as u8, pos) - far).max(0)
            }
            t if is_mine(t) => {
                let kind = (code >> 4) as u8;
                Spiral::get()
                    .up_to(3)
                    .iter()
                    .map(|e| pos.offset(e.dx as i32, e.dy as i32))
                    .filter(|p| g.world.inside(*p))
                    .map(|p| g.world.resource[g.world.idx(p)])
                    .filter(|r| r >> 4 == kind)
                    .map(|r| (r & 15) as i64)
                    .sum()
            }
            // the original's computer players find no place good enough for sunflowers, and so
            // never have oil or a temple's mana (seen in its own matches as well)
            b::SUNFLOWERFARM if !s.sturdy => 0,
            t if s.kept.is_some() && crate::ai::ground::field(t).is_some() => crate::ai::ground::worth_for_fields(g, g.world.owner_at(pos), t, pos, s.reference),
            _ => {
                // land types: best over the list
                let mut best = 0i64;
                if let Some(i) = idx {
                    for &((sx, sy), a) in &self.lists[i] {
                        let d = sq_center(sx, sy).dist(pos) as i64;
                        let v = 10 * a as i64 - if d > pr.max_dist as i64 { d } else { 0 };
                        // (the original means to take the best one, too, but takes the last)
                        best = if s.sturdy { best.max(v) } else { v };
                    }
                }
                if best == 0 {
                    let (sx, sy) = sq_of(pos);
                    best = sq_amount(g, sx, sy, code) as i64;
                }
                best
            }
        }
    }

    /// What speaks against a square: other things are found there or further on (to the lower
    /// right, as far as the original's test goes).
    fn penalty(&self, g: &Game, t: u16, sx: i32, sy: i32) -> i64 {
        let mut p = 0i64;
        let res = &g.ai.res;
        if !matches!(t, b::WATERWORKS | b::FISHER | b::SMALLTOWER) {
            let water = (-1..=1).any(|dy| {
                (-1..=1).any(|dx| {
                    res.get(sx + dx, sy + dy)
                        .is_some_and(|q| q.ground[0] > 0 || q.ground[6] > 0)
                })
            });
            if water {
                p += 2;
            }
            if self.border.contains(&(sx, sy)) {
                p += 10;
            }
        }
        // desert
        if res.get(sx, sy).is_some_and(|q| q.ground[4] > 0) {
            p += 30;
        }
        for (i, list) in self.lists.iter().enumerate() {
            if !list.iter().any(|x| sx <= x.0.0 && sy <= x.0.1) {
                continue;
            }
            p += 1;
            p += match RES_CODES[i] {
                0 if !matches!(t, b::WATERWORKS | b::FISHER) => 1,
                16 | 32
                    if !matches!(
                        t,
                        b::IRONMINE | b::COALMINE | b::SMELTIRON | b::TOOLSMITH | b::WEAPONSMITH
                    ) =>
                {
                    2
                }
                48 | 64 if matches!(t, b::IRONMINE | b::COALMINE) => 1,
                96 if t != b::STONECUTTER => 1,
                112 if matches!(t, b::FORESTER | b::SAWMILL | b::STONECUTTER | b::FISHER) => 1,
                _ => 0,
            };
        }
        p
    }
}

impl PlanJob {
    /// How many of `chosen` are not places of the search that goes on.
    fn kept(&self) -> usize {
        let n = if self.kind == JOB_WEAKEST { usize::from(self.widened) } else { self.step };
        n.min(self.chosen.len())
    }
}

/// How many squares around its reference a building is looked for, how many if there are too few
/// squares with a place, and how many would be enough.
fn reach(kind: u8, btype: u16) -> (i32, i32, u32) {
    let related = prod(btype).map_or(1, |p| p.max_dist / 16 + 1);
    match kind {
        JOB_CHAIN => (related, 3, 2),
        JOB_WEAKEST => (related, 2, 1),
        _ => (4, 8, 5),
    }
}

/// Those of the squares that are at most `r` away from that of `at`, column by column.
fn near_squares(squares: &[(i32, i32)], at: Pos, r: i32) -> Vec<(i32, i32)> {
    let (cx, cy) = sq_of(at);
    let mut v: Vec<(i32, i32)> = squares.iter().copied().filter(|&(sx, sy)| (sx - cx).abs() <= r && (sy - cy).abs() <= r).collect();
    v.sort_unstable();
    v
}

/// Number of cells within `r` of `p` satisfying `f`.
pub(super) fn count_cells(g: &Game, p: Pos, r: i32, f: impl Fn(&Game, usize) -> bool) -> usize {
    Spiral::get()
        .up_to(r as usize)
        .iter()
        .map(|e| p.offset(e.dx as i32, e.dy as i32))
        .filter(|&c| g.world.inside(c) && f(g, g.world.idx(c)))
        .count()
}
