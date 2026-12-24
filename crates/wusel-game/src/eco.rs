//! Logistics and building roles (4).

use crate::entity::{Activity, Id, JobRun, Kind, PileRole, RoleState};
use crate::game::Game;
use crate::grid::Pos;
use crate::ids::{building, good, house, settler};
use crate::notices::Notice;
use crate::production::Next;
use crate::rules::Rules;
use std::collections::BTreeMap;

/// Pile/role update interval.
pub const PILE_TICKS: u32 = 31;
/// Settler limit per player.

/// Urgency score of a finished building's input pile, reproducing the
/// original's 32-bit wrap-around.
pub fn urgency(amount: u8, coming: u8, dist: i32) -> u32 {
    let u: i64 = 4000 * (16 - (coming as i64 + 2 * amount as i64));
    let num = (u.wrapping_mul(65536)) as i32;
    let d = dist.max(1);
    (num / d) as u32
}

/// Initial supply distribution weights of a tribe from `Transport.cfg`:
/// column tribe+1, except mine food, mill and vehicle hall which always
/// use column 0.
pub fn default_supply(rules: &Rules, tribe: u8) -> BTreeMap<(u16, u8), u8> {
    let mut m = BTreeMap::new();
    if tribe == 3 {
        return m; // the Dark Tribe has no table
    }
    let n = rules.names();
    let bt = |s: &str| n.g(&format!("BUILDING_{s}")).max(0) as u16;
    let consumers: [(&str, u16); 21] = [
        ("WEAPONSMITH", bt("WEAPONSMITH")),
        ("TOOLSMITH", bt("TOOLSMITH")),
        ("IRONMELT", bt("SMELTIRON")),
        ("GOLDMELT", bt("SMELTGOLD")),
        ("AMMOMAKERHUT", bt("AMMOMAKERHUT")),
        ("SHIPYARD", building::SHIPYARDA),
        ("VEHICLEHALL", bt("VEHICLEHALL")),
        ("ANIMALRANCH", bt("ANIMALRANCH")),
        ("ANIMALFARM", bt("ANIMALRANCH")),
        ("DONKEYFARM", bt("DONKEYRANCH")),
        ("MILL", bt("MILL")),
        ("BAKERY", bt("BAKERY")),
        ("MEADMAKERHUT", bt("MEADMAKERHUT")),
        ("TEQUILAMAKEHUT", bt("TEQUILAMAKERHUT")),
        ("COALMINE", bt("COALMINE")),
        ("GOLDMINE", bt("GOLDMINE")),
        ("IRONMINE", bt("IRONMINE")),
        ("SULFURMINE", bt("SULFURMINE")),
        ("STONEMINE", bt("STONEMINE")),
        ("CHARCOALMAKER", bt("CHARCOALMAKER")),
        ("SAWMILL", bt("SAWMILL")),
    ];
    let Some(sec) = rules.config.sections.get("BUILDINGSUPPLYPRIORITY") else {
        return m;
    };
    let mut keys: Vec<&String> = sec.keys().collect();
    keys.sort();
    for key in keys {
        let Some((gname, bname)) = key.split_once('_') else {
            continue;
        };
        let Some(&(_, btype)) = consumers.iter().find(|c| c.0 == bname) else {
            continue; // e.g. BREAD_COALMINE2 is never read
        };
        let g = n.g(&format!("GOOD_{gname}"));
        if g <= 0 || btype == 0 {
            continue;
        }
        let col = if matches!(gname, "BREAD" | "MEAT" | "FISH")
            || key == "GRAIN_MILL"
            || key == "IRONBAR_VEHICLEHALL"
        {
            0
        } else {
            crate::folk::kin(tribe) as usize + 1
        };
        if let Some(wusel_formats::cfg::Value::Array(v)) = sec.get(key) {
            let w = v.get(col).copied().unwrap_or(0).clamp(0, 100) as u8;
            m.insert((btype, g as u8), w);
        }
    }
    if let Some(f) = crate::folk::get(tribe) {
        // what makes the drink of an own tribe gets as much of each good as the kin's brewery of water
        let brewery = f.brewing[f.brewing.len() - 1];
        if let Some(info) = rules.data.buildings[tribe as usize].get(&(brewery as i32)) {
            for p in info.piles.iter().filter(|p| p.kind == 1) {
                m.entry((brewery, p.good as u8)).or_insert(25);
            }
        }
    }
    m
}

/// Who may receive a contested good in this pass.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Consumer {
    Anyone,
    Nobody,
    Type(u16),
}

impl Game {
    pub fn update_pile(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let Kind::Pile(p) = &e.kind else { return };
        let (role, bld, good, space, avail) =
            (p.role, p.building, p.good, p.has_space(self.numbers().pile as u8), p.available());
        if role == PileRole::Anywhere && p.amount == 0 && p.coming == 0 && p.leaving == 0 {
            self.remove_pile(id);
            return;
        }
        if role == PileRole::Deliver && space && good != 0 {
            let ok = self
                .entities
                .building(bld)
                .is_some_and(|b| b.working && b.worker_inside);
            if ok {
                self.requests[good as usize].push(bld);
            }
        }
        // hauling to storage
        let waits_too = self.tweaks.transport_order != 0 && wusel_haul::ideas::ideas().store;
        if waits_too {
            // (`haul.rs`)
        } else if (role == PileRole::Production && avail >= 2)
            || (role == PileRole::Anywhere && avail >= 1)
        {
            self.request_space(id);
        }
        if matches!(
            role,
            PileRole::Production | PileRole::Deliver | PileRole::Anywhere
        ) {
            self.sched.register(id, PILE_TICKS);
        }
    }

    /// Input pile of building `b` for `good` (deliver pile or site material pile).
    pub(crate) fn input_pile(&self, b: Id, good: u8) -> Option<Id> {
        let bld = self.entities.building(b)?;
        if let Some(site) = &bld.site {
            let k = [good::BOARD, good::STONE, good::GOLDBAR]
                .iter()
                .position(|&g| g == good)?;
            return (site.piles[k] != 0).then_some(site.piles[k]);
        }
        bld.piles
            .iter()
            .copied()
            .find(|&p| {
                self.entities
                    .pile(p)
                    .is_some_and(|pl| pl.role == PileRole::Deliver && pl.good == good)
            })
            .or_else(|| self.trade_input_slot(b, good)) // market/port export slots (trade.rs)
    }

    pub(crate) fn pile_offered(&self, id: Id) -> bool {
        let Some(p) = self.entities.pile(id) else {
            return false;
        };
        if p.available() == 0 || p.good == 0 {
            return false;
        }
        match p.role {
            PileRole::Production | PileRole::Storage | PileRole::Anywhere => true,
            // market places / ports offer only their import slots (trade.rs)
            PileRole::Trade => self.trade_slot_offered(id, p.building),
            PileRole::Deliver => self
                .entities
                .building(p.building)
                .is_some_and(|b| !b.working),
            PileRole::Site => false,
        }
    }

    /// Nearest offered pile of `good` in `eco`, on the land of `owner` (production piles at half
    /// distance).
    pub fn nearest_offered_pile(&self, owner: u8, eco: u32, good: u8, to: Pos, exclude: Id) -> Option<Id> {
        let mut best: Option<(i32, Id)> = None;
        // (an eco-sector lies on the land of one player, and a pile is his whose land it lies on)
        for e in self.entities.of(owner) {
            let Kind::Pile(p) = &e.kind else { continue };
            if p.good != good
                || e.id == exclude
                || !e.alive
                || !self.pile_offered(e.id)
                || self.eco_of(e.pos) != eco
            {
                continue;
            }
            let mut d = e.pos.dist(to);
            if p.role == PileRole::Production {
                d /= 2;
            }
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, e.id));
            }
        }
        best.map(|b| b.1)
    }

    /// Free settler of `stype` nearest to `to` (most recently freed first on
    /// ties); carriers on strike are skipped.
    pub fn nearest_free(&self, owner: u8, eco: u32, stype: u16, to: Pos) -> Option<Id> {
        let mut best: Option<(i32, std::cmp::Reverse<(u32, u32)>, Id)> = None;
        for e in self.entities.of(owner) {
            let Kind::Settler(s) = &e.kind else { continue };
            if e.owner != owner
                || s.stype != stype
                || !s.is_idle()
                || s.home != 0
                || s.carrying != 0
                || s.strike
                || !e.alive
                || self.eco_of(e.pos) != eco
            {
                continue;
            }
            let key = (e.pos.dist(to), std::cmp::Reverse(offer_rank(e, s)));
            if best.is_none_or(|b| key < (b.0, b.1)) {
                best = Some((key.0, key.1, e.id));
            }
        }
        best.map(|b| b.2)
    }

    /// Idle, free carriers of a player: (offer rank, id, position).
    pub(crate) fn free_carriers(&self, player: u8) -> Vec<((u32, u32), Id, Pos)> {
        self.entities
            .of(player)
            .filter_map(|e| match &e.kind {
                Kind::Settler(s)
                    if e.owner == player
                        && e.alive
                        && s.stype == settler::CARRIER
                        && s.is_idle()
                        && s.home == 0
                        && s.carrying == 0
                        && !s.strike =>
                {
                    Some((offer_rank(e, s), e.id, e.pos))
                }
                _ => None,
            })
            .collect()
    }

    /// Carrier `c` carries one unit of `good` from pile `src` to pile `dest`.
    pub fn start_transport(&mut self, c: Id, src: Id, dest: Id, good: u8) {
        if let Some(p) = self.entities.pile_mut(src) {
            p.leaving += 1;
        }
        if let Some(p) = self.entities.pile_mut(dest) {
            p.coming += 1;
        }
        self.trade_unit_sent(dest); // trade.rs
        let list = self.rules().names().g("JOB_CARRIER_TRANSPORT_GOOD");
        let cpos = self.entities.get(c).unwrap().pos;
        let mut run = JobRun::new(list, 0, cpos);
        run.source = src;
        run.dest = dest;
        run.good = good;
        run.return_to = Some(cpos);
        self.start_activity(c, Activity::Job(run));
    }

    /// Every 16 ticks: transports and recruitment for every eco-sector.
    pub fn economy_pass(&mut self) {
        if self.tweaks.transport_order != 0 {
            self.balanced_pass();
            return self.recruit_specialists();
        }
        // eco-sectors that have requests, with their owner
        let mut ecos: Vec<(u32, u8)> = Vec::new();
        for g in 0..good::COUNT {
            for &b in &self.requests[g] {
                if let Some(e) = self.entities.get(b) {
                    let eco = self.entity_eco(b);
                    if eco != 0 && !ecos.contains(&(eco, e.owner)) {
                        ecos.push((eco, e.owner));
                    }
                }
            }
        }
        ecos.sort();
        for (eco, owner) in ecos {
            let order = self
                .players
                .get(owner.saturating_sub(1) as usize)
                .map(|p| p.transport.clone())
                .unwrap_or_default();
            for g in order {
                if self.tweaks.transport_plus {
                    self.transport_all(eco, owner, g);
                    continue;
                }
                let passes = if g == good::COAL { 2 } else { 1 };
                for pass in 0..passes {
                    self.transport_good(
                        eco,
                        owner,
                        g,
                        pass == 0 && passes == 2,
                        pass == passes - 1,
                    );
                }
            }
        }
        // drop requests nobody could serve (they are re-entered within 31 ticks)
        for r in &mut self.requests {
            r.clear();
        }
        self.recruit_specialists();
    }

    fn btype_of(&self, b: Id) -> u16 {
        self.entities
            .building(b)
            .map_or(0, |x| building::canonical(x.btype))
    }

    fn is_working(&self, b: Id) -> bool {
        self.entities.building(b).is_some_and(|x| x.working)
    }

    /// The consumer a good goes to.
    fn choose_consumer(&self, owner: u8, g: u8, reqs: &[Id]) -> Consumer {
        let Some(p) = self.players.get(owner.saturating_sub(1) as usize) else {
            return Consumer::Anyone;
        };
        let weighted: Vec<(u16, u8)> = p
            .supply
            .iter()
            .filter(|(k, w)| k.1 == g && **w > 0)
            .map(|(k, w)| (k.0, *w))
            .collect();
        if weighted.is_empty() {
            return Consumer::Anyone;
        }
        let mut best = Consumer::Nobody;
        let mut best_score = u32::MAX;
        for (t, w) in weighted {
            if !reqs
                .iter()
                .any(|&b| self.btype_of(b) == t && self.is_working(b))
            {
                continue;
            }
            let d = p.delivered.get(t as usize).copied().unwrap_or(0) as u32;
            let score = (d * 256 + 128) / w as u32;
            if score < best_score {
                best_score = score;
                best = Consumer::Type(t);
            }
        }
        best
    }

    /// A delivery counts for the share of the kind of building the sliders chose, not for goods
    /// that go to whoever asks (ore, stone, boards): those would use up a smelter's coal.
    fn count_delivery(&mut self, owner: u8, chosen: Consumer) {
        if let Consumer::Type(t) = chosen
            && t <= 41
            && let Some(d) = self.player_mut(owner).and_then(|p| p.delivered.get_mut(usize::from(t)))
        {
            *d = d.wrapping_add(1);
        }
    }

    /// The same for kinds that are known to wait (`haul.rs`).
    pub(crate) fn share_of(&self, owner: u8, g: u8, kinds: &[u16]) -> wusel_haul::Share {
        use wusel_haul::Share;
        let Some(p) = self.players.get(owner.saturating_sub(1) as usize) else { return Share::Anyone };
        let (mut any, mut best) = (true, None);
        for (&(t, _), &w) in p.supply.iter().filter(|(k, w)| k.1 == g && **w > 0) {
            any = false;
            if kinds.contains(&t) {
                let d = p.delivered.get(usize::from(t)).copied().unwrap_or(0) as u32;
                let score = (d * 256 + 128) / u32::from(w);
                if best.is_none_or(|b: (u32, u16)| score < b.0) {
                    best = Some((score, t));
                }
            }
        }
        match best {
            _ if any => Share::Anyone,
            Some((_, t)) => Share::Kind(t),
            None => Share::Nobody,
        }
    }

    pub(crate) fn count_share(&mut self, owner: u8, kind: u16, g: u8) {
        let shared = self.players.get(usize::from(owner) - 1).is_some_and(|p| p.supply.iter().any(|(k, w)| k.1 == g && *w > 0));
        if shared && kind != wusel_haul::NO_KIND {
            self.count_delivery(owner, Consumer::Type(kind));
        }
    }

    fn transport_good(&mut self, eco: u32, owner: u8, g: u8, first_of_two: bool, last_pass: bool) {
        let gi = g as usize;
        let reqs: Vec<Id> = self.requests[gi]
            .iter()
            .copied()
            .filter(|&b| {
                self.entities.get(b).is_some_and(|e| e.owner == owner) && self.entity_eco(b) == eco
            })
            .collect();
        if reqs.is_empty() {
            return;
        }
        let allowed = self.choose_consumer(owner, g, &reqs);
        let cands: Vec<Id> = reqs
            .iter()
            .copied()
            .filter(|&b| {
                let t = self.btype_of(b);
                let trade = t == building::MARKETPLACE || t == building::PORTA;
                (trade && self.is_working(b))
                    || allowed == Consumer::Anyone
                    || (allowed == Consumer::Type(self.btype_of(b)) && self.is_working(b))
            })
            .take(100)
            .collect();
        if last_pass {
            let set: std::collections::BTreeSet<Id> = reqs.iter().copied().collect();
            self.requests[gi].retain(|b| !set.contains(b));
        }
        // score candidates
        let mut best: Option<(u32, Id, Id, Id)> = None; // (score, building, input pile, source)
        for b in cands {
            let Some(bp) = self.entities.get(b).map(|e| e.pos) else {
                continue;
            };
            let Some(pin) = self.input_pile(b, g) else {
                continue;
            };
            let Some(src) = self.nearest_offered_pile(owner, eco, g, bp, pin) else {
                continue;
            };
            let Some(pp) = self.entities.pile(pin) else {
                continue;
            };
            if !pp.has_space(self.numbers().pile as u8) {
                continue;
            }
            let d = bp.dist(self.entities.get(src).unwrap().pos);
            let site = self.entities.building(b).is_some_and(|x| x.site.is_some());
            let score = if site {
                65536
            } else {
                urgency(pp.amount, pp.coming, d)
            };
            if score > 0 && best.is_none_or(|x| score > x.0) {
                best = Some((score, b, pin, src));
            }
        }
        let Some((_, b, pin, src)) = best else { return };
        let src_pos = self.entities.get(src).unwrap().pos;
        let Some(c) = self.nearest_free(owner, eco, settler::CARRIER, src_pos) else {
            return;
        };
        if first_of_two {
            if let Some(i) = self.requests[gi].iter().position(|&x| x == b) {
                self.requests[gi].remove(i);
            }
        }
        self.count_delivery(owner, allowed);
        self.start_transport(c, src, pin, g);
    }

    /// Transport+ (`Tweaks::transport_plus`): like `transport_good`, but
    /// every request that has a source and a free carrier gets its
    /// transport in this pass, best score first. The supply distribution
    /// is chosen again before each one, so the shares stay as set.
    fn transport_all(&mut self, eco: u32, owner: u8, g: u8) {
        let gi = g as usize;
        let reqs: Vec<Id> = self.requests[gi]
            .iter()
            .copied()
            .filter(|&b| {
                self.entities.get(b).is_some_and(|e| e.owner == owner) && self.entity_eco(b) == eco
            })
            .collect();
        if reqs.is_empty() {
            return;
        }
        let set: std::collections::BTreeSet<Id> = reqs.iter().copied().collect();
        self.requests[gi].retain(|b| !set.contains(b));
        // (score, list position, building, input pile), best first
        let mut open: Vec<(u32, usize, Id, Id)> = Vec::new();
        for (i, &b) in reqs.iter().take(100).enumerate() {
            let Some(bp) = self.entities.get(b).map(|e| e.pos) else {
                continue;
            };
            let Some(pin) = self.input_pile(b, g) else {
                continue;
            };
            let Some(src) = self.nearest_offered_pile(owner, eco, g, bp, pin) else {
                continue;
            };
            let Some(pp) = self.entities.pile(pin) else {
                continue;
            };
            if !pp.has_space(self.numbers().pile as u8) {
                continue;
            }
            let d = bp.dist(self.entities.get(src).unwrap().pos);
            let site = self.entities.building(b).is_some_and(|x| x.site.is_some());
            let score = if site { 65536 } else { urgency(pp.amount, pp.coming, d) };
            if score > 0 {
                open.push((score, i, b, pin));
            }
        }
        open.sort_by_key(|&(score, i, _, _)| (std::cmp::Reverse(score), i));
        while !open.is_empty() {
            open.retain(|&(_, _, _, pin)| self.entities.pile(pin).is_some_and(|p| p.has_space(self.numbers().pile as u8)));
            let left: Vec<Id> = open.iter().map(|x| x.2).collect();
            let allowed = self.choose_consumer(owner, g, &left);
            let pick = open.iter().position(|&(_, _, b, _)| {
                let t = self.btype_of(b);
                let trade = t == building::MARKETPLACE || t == building::PORTA;
                (trade && self.is_working(b))
                    || allowed == Consumer::Anyone
                    || (allowed == Consumer::Type(t) && self.is_working(b))
            });
            let Some(k) = pick else { break };
            let (_, _, b, pin) = open.remove(k);
            let Some(bp) = self.entities.get(b).map(|e| e.pos) else {
                continue;
            };
            let Some(src) = self.nearest_offered_pile(owner, eco, g, bp, pin) else {
                continue;
            };
            // no carrier left: nothing more this pass
            let src_pos = self.entities.get(src).unwrap().pos;
            let Some(c) = self.nearest_free(owner, eco, settler::CARRIER, src_pos) else {
                break;
            };
            self.count_delivery(owner, allowed);
            self.start_transport(c, src, pin, g);
        }
    }

    /// Tool needed to become `stype` (SettlerValues `tool`), 0 = none.
    pub fn tool_of(&self, tribe: u8, stype: u16) -> u8 {
        self.rules()
            .data
            .settlers
            .get(tribe as usize)
            .and_then(|m| m.get(&(stype as i32)))
            .map_or(0, |s| s.tool.max(0) as u8)
    }

    /// Digger/builder/specialist conversions from the wanted deltas.
    fn recruit_specialists(&mut self) {
        for pi in 0..self.players.len() {
            let player = pi as u8 + 1;
            let tribe = self.players[pi].tribe;
            for stype in [settler::DIGGER, settler::BUILDER, 46, 47, 48, 49, 50] {
                let want = self.want_mut(player, stype).map_or(0, |w| *w);
                if want > 0 {
                    // the head of the carrier offer list: the most
                    // recently freed carrier (at game start the last one
                    // the map placed)
                    let carriers = self.free_carriers(player);
                    if carriers.len() <= self.players[pi].min_carriers as usize {
                        continue;
                    }
                    let Some(&(_, c, cpos)) = carriers.iter().max_by_key(|x| x.0)
                    else {
                        continue;
                    };
                    let tool = self.tool_of(tribe, stype);
                    if tool == 0 {
                        if let Some(s) = self.entities.settler_mut(c) {
                            s.stype = stype;
                        }
                        crate::script_api::settler_changed_type(self, stype);
                        *self.want_mut(player, stype).unwrap() -= 1;
                        continue;
                    }
                    let eco = self.eco_of(cpos);
                    let Some(pile) = self.nearest_offered_pile(self.world.owner_at(cpos), eco, tool, cpos, 0) else {
                        continue;
                    };
                    if let Some(p) = self.entities.pile_mut(pile) {
                        p.leaving += 1;
                    }
                    *self.want_mut(player, stype).unwrap() -= 1;
                    self.start_activity(
                        c,
                        Activity::Convert {
                            profession: stype,
                            tool_pile: pile,
                            then: 0,
                        },
                    );
                } else if want < 0 {
                    // the most recently freed idle one becomes a carrier again
                    let Some((_, s, pos)) = self
                        .entities
                        .of(player)
                        .filter_map(|e| match &e.kind {
                            Kind::Settler(st)
                                if e.owner == player
                                    && e.alive
                                    && st.stype == stype
                                    && st.is_idle()
                                    && st.home == 0 =>
                            {
                                Some((offer_rank(e, st), e.id, e.pos))
                            }
                            _ => None,
                        })
                        .max_by_key(|x| x.0)
                    else {
                        continue;
                    };
                    self.to_carrier(s, pos);
                    *self.want_mut(player, stype).unwrap() += 1;
                }
            }
        }
    }

    /// A settler becomes a carrier again and drops his tool.
    pub fn to_carrier(&mut self, s: Id, pos: Pos) {
        let (tribe, stype) = match self.entities.get(s) {
            Some(e) => match &e.kind {
                Kind::Settler(st) => (e.tribe, st.stype),
                _ => return,
            },
            None => return,
        };
        let tool = self.tool_of(tribe, stype);
        if let Some(st) = self.entities.settler_mut(s) {
            st.stype = settler::CARRIER;
            st.idle_since = self.tick;
        }
        if tool != 0 {
            self.drop_goods(pos, tool, 1);
        }
    }

    /// Beds and strikes, every 32 ticks: as many idle carriers as lack a bed lay down their work,
    /// one after the other from every part of the land; when there are beds again, those who
    /// struck last go back first.
    pub fn update_strikes(&mut self) {
        for pi in 0..self.players.len() {
            let player = pi as u8 + 1;
            let mut carriers = 0i64;
            let mut strikers: Vec<(u32, Id)> = Vec::new();
            // the idle ones by eco-sector, who came last first
            let mut idle: std::collections::BTreeMap<u32, Vec<(u32, Id)>> = Default::default();
            for e in self.entities.of(player) {
                let Kind::Settler(s) = &e.kind else { continue };
                if e.owner != player || !e.alive || s.stype != settler::CARRIER {
                    continue;
                }
                carriers += 1;
                if s.strike {
                    strikers.push((s.idle_since, e.id));
                } else if s.is_idle() && s.home == 0 && s.carrying == 0 {
                    idle.entry(self.eco_of(e.pos)).or_default().push((s.idle_since, e.id));
                }
            }
            let tick = self.tick;
            let excess = carriers - self.players[pi].beds as i64 - strikers.len() as i64;
            if excess > 0 {
                let part = self.rules().names().g("C_STRIKE1").max(0) as u16;
                idle.values_mut().for_each(|v| v.sort_unstable());
                let mut left = excess;
                while left > 0 && idle.values().any(|v| !v.is_empty()) {
                    for v in idle.values_mut() {
                        let Some((_, c)) = (if left > 0 { v.pop() } else { None }) else { continue };
                        left -= 1;
                        if let Some(s) = self.entities.settler_mut(c) {
                            s.strike = true;
                            s.idle_since = tick;
                            s.anim = part;
                            s.anim_start = tick;
                        }
                    }
                }
            } else if excess < 0 {
                strikers.sort_unstable();
                for &(_, c) in strikers.iter().rev().take(-excess as usize) {
                    if let Some(s) = self.entities.settler_mut(c) {
                        s.strike = false;
                        s.anim = 0;
                        s.idle_since = tick;
                    }
                }
            }
        }
    }

    /// Who has raised his sign for the strike goes on waving it.
    pub(crate) fn strike_pose(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else { return };
        let Kind::Settler(s) = &e.kind else { return };
        let (raise, frames) = self.part_frames(e.tribe, "C_STRIKE1", s.dir);
        if s.strike && s.anim == raise && self.tick >= s.anim_start + frames {
            let wave = self.rules().names().g("C_STRIKE2").max(0) as u16;
            let tick = self.tick;
            let s = self.entities.settler_mut(id).unwrap();
            s.anim = wave;
            s.anim_start = tick;
        }
    }

    /// Settlers a player owns (all types, soldiers included).
    pub(crate) fn settler_total(&self, player: u8) -> usize {
        self.entities
            .of(player)
            .filter(|e| e.owner == player && e.alive && matches!(e.kind, Kind::Settler(_)))
            .count()
    }

    /// Settlers a player can have.
    pub(crate) fn settler_limit(&self) -> usize {
        // For more than four players the sum of four; for more than the eight of the original
        // everybody has as many as with eight.
        let limit = self.numbers().settler_limit as usize * 4 / self.players.len().clamp(4, 8);
        match self.tweaks.settler_limit {
            more @ 0..=2 => limit << more,
            _ => usize::MAX,
        }
    }

    /// Building roles of finished buildings.
    pub fn update_role(&mut self, id: Id) {
        let (owner, at) = self.entities.get(id).map(|e| (e.owner, e.pos)).unwrap();
        let b = self.entities.building(id).unwrap().clone();
        let Some(info) = self.building_info(self.tribe_of(owner), b.btype) else {
            return;
        };
        if info.house_kind == house::RESIDENCE {
            if b.to_release > 0 {
                // (`counter`: the rest of a wait that is longer than one step of the schedule)
                let mut wait = b.counter;
                if wait == 0 {
                    wait = self.numbers().residence_ticks as u32;
                    if self.settler_total(owner) < self.settler_limit() {
                        let door = at.offset(info.door.0, info.door.1);
                        if let Some(p) = self.free_cell_near(door) {
                            let who = if self.dark_playable(owner) { crate::dark::SLAVE } else { settler::CARRIER };
                            if self.spawn_settler(owner, who, p).is_some() {
                                self.entities.building_mut(id).unwrap().to_release -= 1;
                                self.tally_settler(owner, who);
                            }
                        }
                    }
                }
                let step = wait.min(31);
                self.entities.building_mut(id).unwrap().counter = wait - step;
                self.sched.register(id, step.into());
            }
            return;
        }
        if info.house_kind == house::BIGTEMPLE {
            self.update_big_temple(id, &b, &info);
            return;
        }
        // a port has a worker too, but no work for him to do: he only has to be there (trade.rs)
        let port = info.house_kind == house::TRADE && matches!(b.role, RoleState::NeedWorker);
        if info.inhabitant <= 0 || !(port || crate::production::has_worker_role(info.house_kind)) {
            return;
        }
        match b.role {
            RoleState::NeedWorker => {
                if self.order_worker(id, owner, at, &info) {
                    self.entities.building_mut(id).unwrap().role = RoleState::WorkerComing;
                } else {
                    self.sched.register(id, PILE_TICKS);
                }
            }
            RoleState::WorkerComing | RoleState::Working => {}
            RoleState::WorkCheck => {
                if !b.working || !b.worker_inside {
                    self.sched.register(id, PILE_TICKS);
                    return;
                }
                self.work_offset = (0, 0);
                let (list, target) = match self.choose_job(id, &b, &info) {
                    Next::Job(l, t) => (l, t),
                    Next::Wait(n) => {
                        self.sched.register(id, n);
                        return;
                    }
                    Next::Rest => {
                        self.entities.building_mut(id).unwrap().role =
                            RoleState::Rest { counter: 0 };
                        self.sched.register(id, 14);
                        return;
                    }
                };
                self.entities.building_mut(id).unwrap().role = RoleState::Working;
                let worker = b.worker;
                let mut run = JobRun::new(list, id, at);
                run.target = target;
                let (ox, oy) = self.work_offset;
                run.work = target.map(|t| t.offset(ox, oy));
                if let Some(t) = target {
                    let i = self.world.idx(t);
                    self.world.flags[i] |= crate::world::flag::WORK;
                    run.reserved = true;
                }
                if let Some(s) = self.entities.settler_mut(worker) {
                    s.vpos = Some(at.offset(info.door.0, info.door.1));
                }
                // the worker steps out of the door
                if let Some(e) = self.entities.get(worker) {
                    let wp = e.pos;
                    let i = self.world.idx(wp);
                    if self.world.map_obj[i] == 0 {
                        self.world.map_obj[i] = worker;
                    }
                }
                self.start_activity(worker, Activity::Job(run));
            }
            RoleState::Rest { counter } => {
                let pd = if info.house_kind == house::MINE {
                    info.production_delay.max(4)
                } else {
                    info.production_delay
                } as u16;
                let b = self.entities.building_mut(id).unwrap();
                if counter > pd {
                    b.role = RoleState::WorkCheck;
                    self.sched.register(id, 1);
                } else {
                    b.role = RoleState::Rest {
                        counter: counter + 1,
                    };
                    self.sched.register(id, 14);
                }
            }
        }
    }

    /// Find or make a worker for building `id`.
    fn order_worker(
        &mut self,
        id: Id,
        owner: u8,
        at: Pos,
        info: &wusel_formats::gamedata::BuildingInfo,
    ) -> bool {
        let prof = info.inhabitant as u16;
        let eco = self.entity_eco(id);
        let door = at.offset(info.door.0, info.door.1);
        if let Some(s) = self.nearest_free(owner, eco, prof, at) {
            self.assign_worker(id, s, door);
            return true;
        }
        let carriers = self.free_carriers(owner).len();
        let min = self
            .players
            .get(owner as usize - 1)
            .map_or(5, |p| p.min_carriers as usize);
        if carriers <= min {
            self.notice(owner, at, Notice::NoSettler);
            return false;
        }
        let tool = self.tool_of(self.tribe_of(owner), prof);
        if tool > 0 {
            let Some(pile) = self.nearest_offered_pile(owner, eco, tool, at, 0) else {
                self.notice_tool(id, tool);
                return false;
            };
            let ppos = self.entities.get(pile).unwrap().pos;
            let Some(c) = self.nearest_free(owner, eco, settler::CARRIER, ppos) else {
                return false;
            };
            if let Some(p) = self.entities.pile_mut(pile) {
                p.leaving += 1;
            }
            self.entities.building_mut(id).unwrap().worker = c;
            self.start_activity(
                c,
                Activity::Convert {
                    profession: prof,
                    tool_pile: pile,
                    then: id,
                },
            );
            true
        } else {
            let Some(c) = self.nearest_free(owner, eco, settler::CARRIER, at) else {
                self.notice(owner, at, Notice::NoSettler);
                return false;
            };
            if let Some(s) = self.entities.settler_mut(c) {
                s.stype = prof;
            }
            crate::script_api::settler_changed_type(self, prof);
            self.assign_worker(id, c, door);
            true
        }
    }

    pub fn assign_worker(&mut self, building: Id, s: Id, door: Pos) {
        self.entities.building_mut(building).unwrap().worker = s;
        if let Some(st) = self.entities.settler_mut(s) {
            st.home = building;
        }
        self.start_activity(
            s,
            Activity::GoTo {
                to: door,
                enter: true,
            },
        );
    }

    /// The worker reached the door / finished a job list (CHECKIN).
    pub fn check_in(&mut self, building: Id, s: Id) {
        if let Some(st) = self.entities.settler_mut(s) {
            st.visible = false;
            st.vpos = None;
            st.activity = Activity::Idle;
            st.home = building;
        }
        // the worker stands inside: free his cell
        if let Some(e) = self.entities.get(s) {
            let i = self.world.idx(e.pos);
            if self.world.map_obj[i] == s {
                self.world.map_obj[i] = 0;
            }
        }
        let Some(b) = self.entities.building_mut(building) else {
            return;
        };
        let first = matches!(b.role, RoleState::WorkerComing);
        let piles = if first { b.piles.clone() } else { Vec::new() };
        b.worker = s;
        b.worker_inside = true;
        b.role = RoleState::Rest { counter: 0 };
        self.sched.register(building, 14);
        // from now on it asks for what it needs
        for p in piles {
            if self.entities.pile(p).is_some_and(|p| p.role == PileRole::Deliver) {
                self.sched.register(p, PILE_TICKS);
            }
        }
    }
}

/// Position of an idle settler on his eco-sector's offer list: higher =
/// nearer the head. The list takes new entries at its head, so the most
/// recently freed settler comes first; settlers freed in the same tick, and
/// those the map placed at game start (offered in map order as they are
/// created), by creation order, the last one first.
pub(crate) fn offer_rank(e: &crate::entity::Entity, s: &crate::entity::Settler) -> (u32, u32) {
    (s.idle_since, e.uid)
}
