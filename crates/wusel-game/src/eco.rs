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
/// In [`Building::accept`](crate::entity::Building::accept) of a finished house in which nobody works yet: its player has
/// stopped it and let it go on, and so it gets its goods already. (No good has this number.)
const STARTED: u64 = 1 << 63;
/// The most carriers a player can keep back in the original.
const MOST_KEPT: usize = 999;

/// Urgency score of a finished building's input pile, reproducing the
/// original's 32-bit wrap-around.
pub fn urgency(amount: u8, coming: u8, dist: i32) -> u32 {
    let u: i64 = 4000 * (16 - (coming as i64 + 2 * amount as i64));
    let num = (u.wrapping_mul(65536)) as i32;
    let d = dist.max(1);
    (num / d) as u32
}

/// The same of a trade building that comes before the workshops, after the sites.
pub(crate) const TRADE_SCORE: u32 = u32::MAX - 1;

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
        // the files know nothing of buildings that come from elsewhere: who is not among those that share a good never gets any
        for house in f.own_houses() {
            let Some(info) = rules.data.buildings[tribe as usize].get(&i32::from(house)) else { continue };
            for good in info.piles.iter().filter(|p| p.kind == 1).map(|p| p.good as u8) {
                if m.iter().any(|(k, w)| k.1 == good && *w > 0) {
                    m.entry((house, good)).or_insert(25);
                }
            }
        }
    }
    m
}

/// Whether deliveries to this kind of building count for its share: the kinds the original counts, and the engine's own.
fn counts(kind: u16) -> bool {
    kind <= 41 || (building::BREWERY..=building::LABORATORY).contains(&kind)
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
        if role == PileRole::Deliver && space && good != 0 && self.takes_goods(bld) {
            self.requests[good as usize].push(bld);
        }
        let cleared = self.is_cleared(id);
        // hauling to storage (in the balanced order it waits with all others, `haul.rs`)
        if !self.tweaks.balanced() && ((role == PileRole::Production && avail >= 2) || ((role == PileRole::Anywhere || cleared) && avail >= 1)) {
            self.request_space(id);
        }
        if cleared || matches!(
            role,
            PileRole::Production | PileRole::Deliver | PileRole::Anywhere
        ) {
            self.sched.register(id, PILE_TICKS);
        }
    }

    /// Whether house `b` asks for what it works with.
    pub(crate) fn takes_goods(&self, b: Id) -> bool {
        let early = self.tweaks.agreed.goods_early();
        self.entities.building(b).is_some_and(|b| b.working && (b.worker_inside || early || b.accept & STARTED != 0))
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

    /// A player (no computer) stops house `id` or lets it go on: if nobody works there yet it asks for its goods from then on.
    pub(crate) fn started_by_hand(&mut self, id: Id, on: bool) {
        let computer = self.entities.get(id).is_none_or(|e| self.ai_level(e.owner) > 0);
        if let Some(b) = self.entities.building_mut(id).filter(|b| on && !computer && !b.working && !b.worker_inside && b.site.is_none()) {
            b.accept |= STARTED;
        }
    }

    /// What was brought to a house or a building site that stands still now is carried away, to whoever needs it or else
    /// to a storage (`Tweaks::small_repairs`). Computer players stop theirs for a moment again and again, and keep it.
    pub(crate) fn is_cleared(&self, id: Id) -> bool {
        let Some(p) = self.entities.pile(id).filter(|p| self.tweaks.small_repairs && matches!(p.role, PileRole::Deliver | PileRole::Site)) else {
            return false;
        };
        self.entities.building(p.building).is_some_and(|b| !b.working) && self.entities.get(p.building).is_some_and(|e| self.ai_level(e.owner) == 0)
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
            PileRole::Site => self.is_cleared(id),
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

    /// Carriers of a player who are not about to learn a trade, those at work included: as many
    /// as this more than the least number may be taken for something else.
    pub(crate) fn carriers_left(&self, player: u8, eco: Option<u32>) -> usize {
        let stays = |e: &crate::entity::Entity| match &e.kind {
            Kind::Settler(s) => s.stype == settler::CARRIER && !matches!(s.activity, Activity::Convert { .. } | Activity::Military),
            _ => false,
        };
        let there = |e: &crate::entity::Entity| eco.is_none_or(|eco| self.eco_of(e.pos) == eco);
        self.entities.iter().filter(|e| e.alive && e.owner == player && stays(e) && there(e)).count()
    }

    /// Whether carriers of a player may be taken for something else.
    pub(crate) fn may_take_carriers(&self, player: u8, eco: Option<u32>) -> bool {
        let least = self.players.get(usize::from(player).wrapping_sub(1)).map_or(5, |p| usize::from(p.min_carriers));
        self.carriers_left(player, eco) > least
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
        self.rest_beaten();
        if self.tweaks.balanced() || self.tweaks.transport_plus {
            self.full_pass(self.tweaks.balanced());
            return self.recruit_specialists();
        }
        if self.tweaks.limit_grows() {
            self.pass_of_jams();
        }
        // eco-sectors that have requests, with their owner
        let mut ecos: Vec<(u32, u8)> = Vec::new();
        for g in 0..good::COUNT {
            for &b in &self.requests[g] {
                if let Some(e) = self.entities.get(b) {
                    let eco = self.entity_eco(b);
                    if eco != 0 && !ecos.contains(&(eco, e.owner)) && !self.town_rests(e.owner) {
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

    /// A match from a version that forgot a building among those that share a good: it gets its share from now on, and
    /// nothing for the time before. (Matches of this version have them all: loading one changes nothing.)
    pub(crate) fn complete_shares(&mut self) {
        let rules = self.rules();
        for p in self.players.iter_mut().filter(|p| crate::folk::get(p.tribe).is_some()) {
            for ((kind, good), w) in default_supply(&rules, p.tribe) {
                if w == 0 || p.supply.contains_key(&(kind, good)) {
                    continue;
                }
                let others = p.supply.iter().filter(|(k, w)| k.1 == good && **w > 0);
                let least = others.filter_map(|(k, _)| p.delivered.get(usize::from(k.0)).copied()).filter(|d| *d > 0).min().unwrap_or(0);
                if let Some(d) = p.delivered.get_mut(usize::from(kind)) {
                    *d = (*d).max(least);
                }
                p.supply.insert((kind, good), w);
            }
        }
    }

    /// A delivery counts for the share of the kind of building the sliders chose, not for goods
    /// that go to whoever asks (ore, stone, boards): those would use up a smelter's coal.
    fn count_delivery(&mut self, owner: u8, chosen: Consumer) {
        if let Consumer::Type(t) = chosen
            && counts(t)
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

    /// Whether houses of this kind get any of a good, by what its player has set.
    pub(crate) fn has_share(&self, owner: u8, g: u8, kind: u16) -> bool {
        let Some(p) = self.players.get(usize::from(owner).wrapping_sub(1)) else { return true };
        p.supply.get(&(kind, g)).is_some_and(|w| *w > 0) || !p.supply.iter().any(|(k, w)| k.1 == g && *w > 0)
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
            // (the original has room for 100)
            .take(self.widened(100))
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
                self.site_score()
            } else if self.trade_before(b, g) {
                TRADE_SCORE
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

    /// How urgent the wish of a building site is, beside the [`urgency`] of the others.
    pub(crate) fn site_score(&self) -> u32 {
        if self.tweaks.sites_first { u32::MAX } else { 65536 }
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

    /// `delta` more (or less) people of this trade in the part of the land around `at`.
    pub(crate) fn want_here(&mut self, player: u8, stype: u16, delta: i16, at: Pos) {
        // (over somebody else's land, or none: anywhere)
        let eco = if self.world.owner_at(at) == player { self.eco_of(at) } else { 0 };
        let Some(all) = self.want_mut(player, stype) else { return };
        if eco == 0 {
            *all = all.saturating_add(delta);
            return;
        }
        // (first what is wanted anywhere, if this is the opposite)
        // (the numbers come from other machines and may be any: the least one has no opposite)
        let same = if all.signum() == -delta.signum() { delta.signum() * delta.saturating_abs().min(all.saturating_abs()) } else { 0 };
        *all += same;
        let left = delta - same;
        let Some(pi) = usize::from(player).checked_sub(1) else { return };
        let old = self.players[pi].wanted.iter().position(|w| w.stype == stype && self.eco_of(w.at) == eco);
        let wanted = &mut self.players[pi].wanted;
        match old {
            Some(k) => wanted[k].n = wanted[k].n.saturating_add(left),
            None => wanted.push(crate::game::Wanted { at, stype, n: left }),
        }
        wanted.retain(|w| w.n != 0);
    }

    /// What is wanted of a trade in one part of the land, and in all of it.
    pub fn wanted(&self, player: u8, stype: u16, eco: u32) -> i16 {
        let Some(p) = self.players.get(usize::from(player).wrapping_sub(1)) else { return 0 };
        let all = match stype {
            settler::DIGGER => p.want_diggers,
            settler::BUILDER => p.want_builders,
            _ => usize::from(stype).checked_sub(46).and_then(|k| p.want_special.get(k)).copied().unwrap_or(0),
        };
        let here = p.wanted.iter().filter(|w| w.stype == stype && eco != 0 && self.eco_of(w.at) == eco).map(|w| w.n);
        here.fold(all, i16::saturating_add)
    }

    /// Digger/builder/specialist conversions from the wanted deltas.
    fn recruit_specialists(&mut self) {
        for pi in 0..self.players.len() {
            let player = pi as u8 + 1;
            if self.town_rests(player) {
                continue;
            }
            // as in the original: all the specialists that are wanted at once, diggers and
            // builders one after the other
            for stype in [46, 47, 48, 49, 50, settler::DIGGER, settler::BUILDER] {
                let want = self.want_mut(player, stype).map_or(0, |w| *w);
                let done = self.recruit_specialists_of(player, stype, want, None);
                if done != 0 {
                    *self.want_mut(player, stype).unwrap() -= done;
                }
            }
            for w in std::mem::take(&mut self.players[pi].wanted) {
                let eco = self.eco_of(w.at);
                // (land that is lost wants nobody any more)
                if eco == 0 || self.world.owner_at(w.at) != player {
                    continue;
                }
                let n = w.n - self.recruit_specialists_of(player, w.stype, w.n, Some(eco));
                if n != 0 {
                    self.players[pi].wanted.push(crate::game::Wanted { n, ..w });
                }
            }
        }
    }

    /// What of the wish for a trade is done in one pass: one digger or builder (people may agree
    /// on all of them), or as many specialists as there are people and tools for.
    fn recruit_specialists_of(&mut self, player: u8, stype: u16, want: i16, part: Option<u32>) -> i16 {
        let all = self.tweaks.agreed.trades_at_once() && self.ai_level(player) == 0;
        let one = matches!(stype, settler::DIGGER | settler::BUILDER) && !all;
        let mut done = 0;
        while done != want {
            let step = self.recruit_specialist(player, stype, want - done, part);
            done += step;
            if step == 0 || one {
                break;
            }
        }
        done
    }

    /// One more of a trade that is wanted, or one less: what of it was done.
    fn recruit_specialist(&mut self, player: u8, stype: u16, want: i16, part: Option<u32>) -> i16 {
        let here = |g: &Game, p: Pos| part.is_none_or(|eco| g.eco_of(p) == eco);
        if want > 0 && !self.is_forbidden_unit(player, stype) {
            // the head of the carrier offer list: the most recently freed carrier (at game start
            // the last one the map placed)
            if !self.may_take_carriers(player, part) {
                return 0;
            }
            let free = self.free_carriers(player).into_iter().filter(|x| here(self, x.2)).max_by_key(|x| x.0);
            let Some((_, c, cpos)) = free else { return 0 };
            let tool = self.tool_of(self.players[usize::from(player) - 1].tribe, stype);
            if tool == 0 {
                if let Some(s) = self.entities.settler_mut(c) {
                    s.stype = stype;
                }
                crate::script_api::settler_changed_type(self, stype);
                self.unit_made(c);
                return 1;
            }
            let eco = self.eco_of(cpos);
            let Some(pile) = self.nearest_offered_pile(self.world.owner_at(cpos), eco, tool, cpos, 0) else {
                return 0;
            };
            if let Some(p) = self.entities.pile_mut(pile) {
                p.leaving += 1;
            }
            self.start_activity(c, Activity::Convert { profession: stype, tool_pile: pile, then: 0 });
            return 1;
        }
        if want < 0 {
            // the most recently freed idle one becomes a carrier again
            let last = self
                .entities
                .of(player)
                .filter_map(|e| match &e.kind {
                    Kind::Settler(st) if e.owner == player && e.alive && st.stype == stype && st.is_idle() && st.home == 0 => Some((offer_rank(e, st), e.id, e.pos)),
                    _ => None,
                })
                .filter(|x| here(self, x.2))
                .max_by_key(|x| x.0);
            let Some((_, s, pos)) = last else { return 0 };
            self.to_carrier(s, pos);
            return -1;
        }
        0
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
        self.widened(self.numbers().settler_limit as usize * 4 / self.players.len().clamp(4, 8))
    }

    /// An amount that was a limit of the original's memory, with what the players agreed on: they
    /// are all lifted together.
    pub(crate) fn widened(&self, amount: usize) -> usize {
        match self.tweaks.settler_limit {
            more @ 0..=2 => amount << more,
            _ => usize::MAX,
        }
    }

    /// The most carriers that can be kept back from other work.
    pub fn most_kept_carriers(&self) -> u16 {
        self.widened(MOST_KEPT).min(u16::MAX.into()) as u16
    }

    /// Building roles of finished buildings.
    pub fn update_role(&mut self, id: Id) {
        let (owner, at) = self.entities.get(id).map(|e| (e.owner, e.pos)).unwrap();
        if self.town_rests(owner) {
            // (nobody comes, nobody goes to work, nobody moves out, unless the house gets another owner)
            self.sched.register(id, 31);
            return;
        }
        let b = self.entities.building(id).unwrap().clone();
        let Some(info) = self.building_info(self.tribe_of(owner), b.btype) else {
            return;
        };
        if info.house_kind == house::RESIDENCE {
            if b.to_release > 0 {
                // (`counter`: the rest of a wait that is longer than one step of the schedule)
                let mut wait = b.counter;
                if wait == 0 {
                    // (in the game's files all of them have a pause of 2)
                    wait = (self.numbers().residence_ticks + 14 * (info.production_delay - 2)).max(2) as u32;
                    if self.settler_total(owner) < self.settler_limit() {
                        let door = at.offset(info.door.0, info.door.1);
                        if let Some(p) = self.free_cell_near(door) {
                            let who = if self.dark_playable(owner) { crate::dark::SLAVE } else { settler::CARRIER };
                            if let Some(new) = self.spawn_settler(owner, who, p) {
                                self.entities.building_mut(id).unwrap().to_release -= 1;
                                self.tally_settler(owner, who);
                                self.unit_made(new);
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
        // ports and lookout towers have a worker too, but no work for him to do: he only has to be
        // there (trade.rs, tower.rs)
        let stays = matches!(info.house_kind, house::TRADE | house::LOOKOUTTOWER) && matches!(b.role, RoleState::NeedWorker);
        if info.inhabitant <= 0 || !(stays || crate::production::has_worker_role(info.house_kind)) {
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
                // (the hunter comes near what he is after, which walks about)
                let hunts = self.entities.settler(worker).is_some_and(|s| s.stype == crate::animals::HUNTER);
                run.work = target.filter(|_| !hunts).map(|t| t.offset(ox, oy));
                if let Some(t) = target {
                    let i = self.world.idx(t);
                    self.world.flags[i] |= crate::world::flag::WORK;
                    run.reserved = true;
                }
                // his way begins at the door; the Romans' miners take none: their carts are painted
                // where they roll out of the house
                let carts = info.house_kind == house::MINE && crate::folk::kin(self.tribe_of(owner)) == 0;
                let begin = if carts { at } else { at.offset(info.door.0, info.door.1) };
                if let Some(s) = self.entities.settler_mut(worker) {
                    s.vpos = Some(begin);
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
                let pd = crate::production::rest_rounds(&info);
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
        if !self.may_take_carriers(owner, None) {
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
            self.unit_made(c);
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
        b.accept &= !STARTED;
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
