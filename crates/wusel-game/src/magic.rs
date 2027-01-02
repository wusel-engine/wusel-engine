//! Magic: spell costs, priests casting, the military spells; mana
//! itself is collected by the economy (`PlayerState::mana`).

use crate::entity::{Id, Kind};
use crate::folk::{self, Effect};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::job::Walked;
use crate::military::{DARK_TRIBE, MilEvent, Mode, SpellJob, bt, fight_part, level, warrior_type, wt};
use crate::notices::Notice;
use crate::walk::wflag;
use serde::{Deserialize, Serialize};

/// Delayed effects (future events).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Future {
    pub at: u32,
    pub kind: FutureKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FutureKind {
    /// Damage an entity (Thor's hammer).
    Damage {
        id: Id,
        uid: u32,
        amount: i32,
        by: u8,
    },
}

/// Spell ids k.
pub mod spell {
    pub const GIFT: u8 = 0;
    pub const CONVERT_GOODS: u8 = 1;
    pub const FOOD: u8 = 2;
    pub const TERRAIN: u8 = 3;
    pub const DEFENCE: u8 = 4;
    pub const ATTACK: u8 = 5;
    pub const SOLDIERS: u8 = 6;
    pub const SPECIAL: u8 = 7;
}

/// What a spell does where it is cast, by the rules in force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    /// Fields around the target.
    pub radius: i32,
    /// So many it reaches there: chance decides between the two.
    pub least: i32,
    pub most: i32,
    /// How long it lasts, if it is one that does.
    pub seconds: i32,
}

impl Game {
    fn magic_array(&self, name: &str, tribe: u8, k: u8, default: i32) -> i32 {
        let t = crate::folk::magic_name(tribe);
        match self.rules().config.get("MAGIC", &format!("{name}{t}")) {
            Some(wusel_formats::cfg::Value::Array(v)) => v.get(k as usize).copied().unwrap_or(default),
            _ => default,
        }
    }

    fn base_cost(&self, tribe: u8, k: u8) -> i32 {
        self.magic_array("SpellCosts", tribe, k, 20).clamp(1, 1000)
    }

    pub fn init_spell_costs(&mut self, player: u8) {
        let tribe = self.tribe_of(player);
        let costs: Vec<i32> = (0..8).map(|k| self.base_cost(tribe, k)).collect();
        if let Some(p) = self.mil_player(player) {
            p.spell_cost = costs;
            p.spell_casts = vec![0; 8];
        }
    }

    /// Current cost of spell `k` for a player.
    pub fn spell_cost(&self, player: u8, k: u8) -> i32 {
        self.mil
            .players
            .get(player as usize - 1)
            .and_then(|p| p.spell_cost.get(k as usize).copied())
            .unwrap_or_else(|| self.base_cost(self.tribe_of(player), k))
    }

    /// What this spell of a tribe costs once it has been cast for `cost`.
    pub fn spell_cost_after(&self, tribe: u8, k: u8, cost: i32) -> i32 {
        let of = |own: &[[i32; 8]], key: &str, usual: i32| {
            let own = own.get(usize::from(tribe)).map_or(-1, |t| t[usize::from(k & 7)]);
            if own < 0 { self.rules().config.int("MAGIC", key, usual) } else { own }
        };
        let inc256 = of(&self.numbers().increase, "SpellCostIncrease", 25) * 256 / 100;
        let maxinc = of(&self.numbers().increase_max, "SpellCostMaxIncrease", 400);
        let cap = self.base_cost(tribe, k) * (maxinc + 100) / 100;
        (cost + ((cost * inc256) >> 8).max(1)).min(cap.max(cost))
    }

    /// How far around its target a spell works, and the most it does there.
    pub fn spell_size(&self, tribe: u8, k: u8) -> (i32, i32) {
        let radius = self.magic_array("SpellRadii", tribe, k, 8).clamp(0, 30);
        (radius, self.magic_array("SpellLimitsMax", tribe, k, 10).clamp(1, 5000))
    }

    /// All the numbers of a spell that are the same for every kind of it.
    pub fn spell_reach(&self, tribe: u8, k: u8) -> Reach {
        let (radius, most) = self.spell_size(tribe, k);
        let least = self.magic_array("SpellLimitsMin", tribe, k, 10).clamp(1, 5000);
        let seconds = self.magic_array("SpellDurations", tribe, k, 20).clamp(1, 600);
        Reach { radius, least, most: most.max(least), seconds }
    }

    /// The least and the most that a flash of lightning takes from whom it hits.
    pub fn lightning_damage(&self) -> (i32, i32) {
        let of = |key| self.rules().config.int("MAGIC", key, 100);
        let (least, most) = (of("LightningBoltDamageMin"), of("LightningBoltDamageMax"));
        (least, most.max(least))
    }

    /// Spell range: unlimited for the Maya defence and Trojan special spell.
    fn spell_range(&self, tribe: u8, k: u8) -> i32 {
        if matches!(folk::effect(tribe, k), Effect::Of(2, spell::DEFENCE) | Effect::Of(4, spell::SPECIAL) | Effect::CallHelp) {
            return i32::MAX;
        }
        self.rules()
            .config
            .int("MAGIC", "DefaultSpellRange", 15)
            .clamp(5, 50)
    }

    /// Whether a priest could cast this there now: there is mana for it, and nothing forbids it.
    pub fn can_cast(&self, priest: Id, k: u8, at: Pos) -> bool {
        let Some(e) = self.entities.get(priest).filter(|e| e.alive) else { return false };
        let free = k <= 7 && self.world.inside(at) && !(self.peace() && Game::spell_against(e.tribe, k) || self.spared(e.owner, at));
        let mana = self.players.get(usize::from(e.owner).wrapping_sub(1)).map_or(0, |p| p.mana as i32);
        free && self.unit(priest).is_none_or(|u| !u.inside) && mana >= self.spell_cost(e.owner, k)
    }

    /// A priest is ordered to cast a spell (message 5048).
    pub fn order_spell(&mut self, priest: Id, k: u8, at: Pos) {
        if k > 7 || !self.world.inside(at) {
            return;
        }
        // (the mana would be gone for nothing)
        let of = self.entities.get(priest).map_or((0, 0), |e| (e.owner, e.tribe));
        if self.peace() && Game::spell_against(of.1, k) || self.spared(of.0, at) {
            return;
        }
        if !self
            .entities
            .settler(priest)
            .is_some_and(|s| s.stype == crate::military::PRIEST)
        {
            return;
        }
        if self.unit(priest).is_none() {
            self.make_unit(priest);
        }
        let Some(u) = self.unit_mut(priest) else {
            return;
        };
        if u.inside {
            return;
        }
        u.spell = Some(SpellJob {
            spell: k,
            at,
            effect_at: 0,
        });
        u.dest = None;
        u.mode = Mode::Idle;
        self.sent_on(priest);
        self.heed(priest);
    }

    /// Priest: walk into range, cast, execute 12 ticks later.
    pub fn update_priest(&mut self, id: Id) {
        let tick = self.tick;
        let job = self.unit(id).unwrap().spell.clone().unwrap();
        let e = self.entities.get(id).unwrap();
        let (pos, owner, tribe) = (e.pos, e.owner, e.tribe);
        if job.effect_at != 0 {
            if tick < job.effect_at {
                self.sched.register(id, job.effect_at - tick);
                return;
            }
            self.unit_mut(id).unwrap().spell = None;
            if let Some(s) = self.entities.settler_mut(id) {
                s.anim = 0;
            }
            self.cast_effect(id, owner, tribe, job.spell, job.at);
            self.sched.register(id, 1);
            return;
        }
        let range = self.spell_range(tribe, job.spell);
        if pos.dist(job.at) > range {
            match self.unit_walk(id, job.at, wflag::CLOSE_ENOUGH | wflag::NEAREST, false) {
                Walked::Stepped(t) => self.sched.register(id, t),
                Walked::Waiting => self.sched.register(id, 1),
                Walked::Arrived | Walked::Failed => {
                    if let Some(s) = self.entities.settler_mut(id) {
                        s.walker.stop();
                    }
                    if self.entities.get(id).unwrap().pos.dist(job.at) > range {
                        self.unit_mut(id).unwrap().spell = None;
                    }
                    self.sched.register(id, 1);
                }
            }
            return;
        }
        // cast: check and pay mana, raise the cost
        let cost = self.spell_cost(owner, job.spell);
        let mana = self.player_mut(owner).map_or(0, |p| p.mana as i32);
        if mana < cost {
            self.unit_mut(id).unwrap().spell = None;
            self.sched.register(id, 1);
            return;
        }
        if let Some(p) = self.player_mut(owner) {
            p.mana -= cost as u32;
        }
        let dearer = self.spell_cost_after(tribe, job.spell, cost);
        if let Some(p) = self.mil_player(owner) {
            if let Some(c) = p.spell_cost.get_mut(job.spell as usize) {
                *c = dearer;
            }
            if let Some(n) = p.spell_casts.get_mut(job.spell as usize) {
                *n += 1;
            }
        }
        let dir = crate::grid::direction_of(job.at.x - pos.x, job.at.y - pos.y);
        let (part, _) = self.part_frames(tribe, fight_part(crate::military::PRIEST, false), dir);
        if let Some(s) = self.entities.settler_mut(id) {
            s.anim = part;
            s.anim_start = tick;
            s.dir = dir;
        }
        self.unit_mut(id).unwrap().spell.as_mut().unwrap().effect_at = tick + 12;
        self.happens(crate::happened::Happened::Spell { player: owner, spell: job.spell, at: job.at });
        self.mil.events.push(MilEvent::Spell {
            player: owner,
            spell: job.spell,
            at: job.at,
        });
        crate::script_api::spell_cast(self, owner, job.spell, job.at);
        self.sched.register(id, 12);
    }

    /// Settlers in spiral radius `r` around `at` (in spiral order).
    fn settlers_in(&self, at: Pos, r: i32) -> Vec<Id> {
        Spiral::get()
            .up_to(r.clamp(0, 30) as usize)
            .iter()
            .map(|s| at.offset(s.dx as i32, s.dy as i32))
            .filter(|c| self.world.inside(*c))
            .map(|c| self.world.map_obj[self.world.idx(c)])
            .filter(|&o| o >= 7 && self.entities.settler(o).is_some() && self.on_map(o))
            .collect()
    }

    fn unit_wt(&self, id: Id) -> u8 {
        if self.unit(id).is_some_and(|u| u.guard) {
            return wt::DOOR;
        }
        self.entities
            .settler(id)
            .map_or(0, |s| warrior_type(s.stype))
    }

    /// Execute spell `k` of `tribe` at `at` (military spells).
    pub(crate) fn cast_effect(&mut self, priest: Id, owner: u8, tribe: u8, k: u8, at: Pos) -> usize {
        let tick = self.tick;
        let Reach { radius, least, most, seconds } = self.spell_reach(tribe, k);
        let limit = if least >= most { least } else { least + self.rng.modulo((most - least + 1) as u32) as i32 } as usize;
        let dur = seconds as u32 * 14;
        let me = self.alliance(owner);
        let own = |g: &Game, id: Id| {
            g.entities
                .get(id)
                .is_some_and(|e| e.owner != 0 && g.alliance(e.owner) == me)
        };
        let enemy = |g: &Game, id: Id| {
            g.entities
                .get(id)
                .is_some_and(|e| g.at_war(owner, e.owner))
        };
        // soldiers, and priests if a number says so
        let priests = self.numbers().spells_priests != 0;
        let soldier = |g: &Game, id: Id| (2..=5).contains(&g.unit_wt(id)) || priests && g.unit_wt(id) == wt::PRIEST;
        let (like, what) = match folk::effect(tribe, k) {
            Effect::Of(like, what) => (like, what),
            Effect::Pioneers => return self.spell_pioneers(owner, at, radius, limit),
            Effect::BurnWood => return self.spell_burn_wood(owner, at, radius, limit),
            Effect::Forest => return self.spell_forest(owner, at, radius, limit),
            Effect::NoArrows => return self.spell_no_arrows(owner, at, radius, limit, dur),
            Effect::CallHelp => return self.spell_call_help(priest, owner, at, radius, limit),
        };
        match (like, what) {
            // Roman shield
            (0, spell::DEFENCE) => {
                let ids: Vec<Id> = self
                    .settlers_in(at, radius)
                    .into_iter()
                    .filter(|&i| own(self, i) && soldier(self, i))
                    .filter(|&i| self.unit(i).is_some_and(|u| u.shield_until <= tick))
                    .take(limit)
                    .collect();
                let done = ids.len();
                for i in ids {
                    self.unit_mut(i).unwrap().shield_until = tick + dur;
                }
                done
            }
            // Roman lightning
            (0, spell::ATTACK) => {
                let (dmin, dmax) = self.lightning_damage();
                let mut ids = self.settlers_in(at, radius);
                ids.retain(|&i| enemy(self, i) && (2..=7).contains(&self.unit_wt(i)));
                if self.numbers().lightning_soldiers != 0 {
                    ids.sort_by_key(|&i| self.unit_wt(i) == 7);
                }
                ids.truncate(limit);
                let done = ids.len();
                for i in ids {
                    let d = if dmax > dmin {
                        dmin + self.rng.modulo((dmax - dmin + 1) as u32) as i32
                    } else {
                        dmin
                    };
                    self.notice_for(i, Notice::Attacked);
                    self.decrease(i, d, owner);
                }
                done
            }
            // Roman convert soldiers
            (0, spell::SOLDIERS) => {
                let ids: Vec<Id> = self
                    .settlers_in(at, radius)
                    .into_iter()
                    .filter(|&i| enemy(self, i) && soldier(self, i))
                    .take(limit)
                    .collect();
                let done = ids.len();
                for i in ids {
                    let stype = self.entities.settler(i).unwrap().stype;
                    let normal = self.numbers().convert_normal != 0;
                    let new_type = match warrior_type(stype) {
                        // (medics stay what they are)
                        4 if normal && crate::military::class_of(stype) == Some(crate::military::Class::M) => stype,
                        4 if normal => {
                            // those of the axe get swords, all who shoot get bows
                            let class = if crate::military::class_of(stype) == Some(crate::military::Class::A) { 0 } else { 3 };
                            let slot = class + level(stype).clamp(1, 3) as usize - 1;
                            crate::barracks::recruit_need(tribe, slot).map_or(stype, |n| n.stype)
                        }
                        4 => {
                            let slot = 5 + level(stype).clamp(1, 3) as usize;
                            crate::barracks::recruit_need(tribe, slot).map_or(stype, |n| n.stype)
                        }
                        _ => stype,
                    };
                    self.convert_unit(i, owner, new_type);
                }
                done
            }
            // Viking freeze foes / fear / bloodlust
            (1, spell::DEFENCE) | (1, spell::SOLDIERS) => {
                let ids: Vec<Id> = self
                    .settlers_in(at, radius)
                    .into_iter()
                    .filter(|&i| enemy(self, i) && (2..=5).contains(&self.unit_wt(i)))
                    .filter(|&i| self.unit(i).is_some())
                    .take(limit)
                    .collect();
                let done = ids.len();
                for i in ids {
                    let u = self.unit_mut(i).unwrap();
                    if what == spell::DEFENCE {
                        u.frozen_until = tick + dur;
                    } else {
                        u.frightened_until = tick + dur;
                    }
                }
                done
            }
            (1, spell::ATTACK) => {
                let ids: Vec<Id> = self
                    .settlers_in(at, radius)
                    .into_iter()
                    .filter(|&i| own(self, i) && matches!(self.unit_wt(i), 2 | 4 | 5))
                    .filter(|&i| self.unit(i).is_some_and(|u| u.bloodlust_until <= tick))
                    .take(limit)
                    .collect();
                let done = ids.len();
                for i in ids {
                    self.unit_mut(i).unwrap().bloodlust_until = tick + dur;
                }
                done
            }
            // Thor's hammer: first enemy non-Dark building
            (1, spell::SPECIAL) => {
                let target = Spiral::get()
                    .up_to(radius as usize)
                    .iter()
                    .map(|s| at.offset(s.dx as i32, s.dy as i32))
                    .filter(|c| self.world.inside(*c))
                    .map(|c| self.world.map_obj[self.world.idx(c)])
                    .find(|&o| {
                        self.entities.get(o).is_some_and(|e| {
                            e.alive
                                && matches!(e.kind, Kind::Building(_))
                                && !self.dark_untouchable(e)
                                && self.at_war(owner, e.owner)
                        })
                    });
                if let Some(b) = target {
                    let uid = self.entities.get(b).unwrap().uid;
                    self.mil.future.push(Future {
                        at: tick + 25,
                        kind: FutureKind::Damage {
                            id: b,
                            uid,
                            amount: self.numbers().hammer_damage,
                            by: owner,
                        },
                    });
                }
                target.is_some() as usize
            }
            // Maya ban foes: enemies around the priest moved to the target
            (2, spell::DEFENCE) => {
                let ppos = self.entities.get(priest).map_or(at, |e| e.pos);
                let ids: Vec<Id> = self
                    .settlers_in(ppos, radius)
                    .into_iter()
                    .filter(|&i| enemy(self, i) && soldier(self, i))
                    .filter(|&i| self.unit(i).is_some())
                    .take(limit)
                    .collect();
                let done = ids.len();
                for i in ids {
                    let p = self.entities.get(i).unwrap().pos;
                    let aim = at.offset(p.x - ppos.x, p.y - ppos.y);
                    let Some(c) = Spiral::get()
                        .up_to(4)
                        .iter()
                        .map(|s| aim.offset(s.dx as i32, s.dy as i32))
                        .find(|&c| self.world.inside(c) && self.world.free(c))
                    else {
                        continue;
                    };
                    self.teleport(i, c);
                }
                done
            }
            // Maya punish bowmen
            (2, spell::ATTACK) => {
                // (those of the Mayas and Trojans shoot)
                let special = self.numbers().butterflies_special != 0;
                let shoots = |g: &Game, i: Id| special && g.unit_wt(i) == wt::SPECIAL && g.entities.get(i).is_some_and(|e| matches!(e.tribe, 2 | 4));
                let ids: Vec<Id> = self
                    .settlers_in(at, radius)
                    .into_iter()
                    .filter(|&i| enemy(self, i) && (self.unit_wt(i) == 3 || shoots(self, i)))
                    .take(limit)
                    .collect();
                let done = ids.len();
                for i in ids {
                    self.kill_entity(i, owner);
                }
                done
            }
            // Maya raise rank
            (2, spell::SOLDIERS) => {
                let mut n = 0;
                for i in self.settlers_in(at, radius) {
                    if n >= limit {
                        break;
                    }
                    if !own(self, i) || !(2..=4).contains(&self.unit_wt(i)) {
                        continue;
                    }
                    let stype = self.entities.settler(i).unwrap().stype;
                    let lvl = level(stype);
                    let new_type = if (61..=63).contains(&stype) {
                        stype
                    } else if lvl < 3 && stype != crate::military::SQUAD_LEADER {
                        stype + 1
                    } else {
                        continue;
                    };
                    let eo = self.entities.get(i).unwrap().owner;
                    self.convert_unit(i, eo, new_type);
                    n += 1;
                }
                n
            }
            // Trojan fortify doors
            (4, spell::DEFENCE) => {
                let towers: Vec<Id> = Spiral::get()
                    .up_to(radius as usize)
                    .iter()
                    .map(|s| at.offset(s.dx as i32, s.dy as i32))
                    .filter(|c| self.world.inside(*c))
                    .map(|c| self.world.map_obj[self.world.idx(c)])
                    .filter(|&o| {
                        self.entities.get(o).is_some_and(|e| self.helped_by(owner, e.owner))
                            && self
                                .entities
                                .building(o)
                                .is_some_and(|b| bt::is_tower(b.btype) && b.site.is_none())
                    })
                    .take(limit)
                    .collect();
                let done = towers.len();
                for t in towers {
                    if self.ensure_tower(t) {
                        self.mil.towers.get_mut(&t).unwrap().fortified_until = tick + dur;
                    }
                }
                done
            }
            // Trojan invisibility (own units only, unless a number says otherwise)
            (4, spell::ATTACK) => {
                let mut ids = self.settlers_in(at, radius);
                ids.retain(|&i| self.entities.get(i).is_some_and(|e| self.helped_by(owner, e.owner)) && (2..=5).contains(&self.unit_wt(i)));
                // (who is invisible already leaves room for another one)
                ids.retain(|&i| self.unit(i).is_some_and(|u| u.invisible_until <= tick));
                if self.numbers().invisible_first != 0 {
                    ids.sort_by_key(|&i| [wt::LEADER, wt::SWORD, wt::SPECIAL].iter().position(|w| *w == self.unit_wt(i)).unwrap_or(3));
                }
                ids.truncate(limit);
                let done = ids.len();
                for i in ids {
                    if let Some(u) = self.unit_mut(i) {
                        u.invisible_until = tick + dur;
                    }
                }
                done
            }
            // Trojan pacify
            (4, spell::SOLDIERS) => {
                let ids: Vec<Id> = self
                    .settlers_in(at, radius)
                    .into_iter()
                    .filter(|&i| enemy(self, i) && soldier(self, i))
                    .filter(|&i| self.unit(i).is_some())
                    .collect();
                let mut done = 0;
                for i in ids {
                    if done >= limit {
                        break;
                    }
                    let e = self.entities.get(i).unwrap();
                    let (pos, etribe) = (e.pos, e.tribe);
                    let kind = warrior_type(self.entities.settler(i).unwrap().stype);
                    if etribe == DARK_TRIBE {
                        // the Dark Tribe knows no peace: its swordsmen and
                        // bowmen die (beyond the limit), its others stay
                        if matches!(kind, wt::SWORD | wt::BOW) {
                            self.kill_entity(i, owner);
                        }
                        continue;
                    }
                    done += 1;
                    let fitting = self.numbers().peace_weapons != 0;
                    // (medics carry swords wherever they are)
                    let land = Some(self.world.owner_at(pos)).filter(|o| fitting && *o != 0 && etribe != 0);
                    let weapon = match kind {
                        wt::SWORD => crate::ids::good::SWORD,
                        wt::BOW => crate::ids::good::BOW,
                        wt::SPECIAL => crate::barracks::recruit_need(land.map_or(etribe, |o| self.tribe_of(o)), 6).map_or(0, |n| n.weapon),
                        wt::LEADER if fitting => crate::ids::good::SWORD,
                        // a squad leader leaves neither sword nor armour
                        _ => 0,
                    };
                    self.mil.units.remove(&i);
                    if let Some(s) = self.entities.settler_mut(i) {
                        s.stype = crate::ids::settler::CARRIER;
                    }
                    self.entities.get_mut(i).unwrap().health = 0;
                    self.release_settler(i);
                    if weapon != 0 {
                        self.drop_goods(pos, weapon, 1);
                    }
                    if kind == wt::LEADER && fitting {
                        self.drop_goods(pos, crate::ids::good::ARMOR, 1);
                    }
                }
                done
            }
            // Trojan oracle: lift the fog around the target
            (4, spell::SPECIAL) => {
                self.mil.fog_spots.retain(|s| s.2 > tick);
                self.mil.fog_spots.push((at, owner, tick + self.numbers().oracle_ticks as u32));
                1
            }
            // non-military spells (spells.rs)
            _ => self.cast_civil_spell(owner, tribe, (like, what), at, radius, limit),
        }
    }

    /// Bowmen of the enemy put their bows away and become pioneers.
    fn spell_pioneers(&mut self, owner: u8, at: Pos, radius: i32, limit: usize) -> usize {
        let bow = wt::BOW;
        let ids: Vec<Id> = self
            .settlers_in(at, radius)
            .into_iter()
            .filter(|&i| self.entities.get(i).is_some_and(|e| self.at_war(owner, e.owner) && e.tribe != DARK_TRIBE))
            .filter(|&i| self.unit_wt(i) == bow && self.unit(i).is_some_and(|u| !u.inside))
            .take(limit)
            .collect();
        for &i in &ids {
            self.leave_groups(i);
            self.mil.units.remove(&i);
            if let Some(s) = self.entities.settler_mut(i) {
                s.stype = crate::specialists::PIONEER;
                s.walker.stop();
            }
            self.entities.get_mut(i).unwrap().health = 0;
            self.release_settler(i);
        }
        ids.len()
    }

    /// Trees burn down, from the target outwards.
    fn spell_burn_wood(&mut self, owner: u8, at: Pos, radius: i32, limit: usize) -> usize {
        let near = Spiral::get().up_to(radius as usize).iter().map(|s| at.offset(s.dx as i32, s.dy as i32));
        let trees: Vec<Pos> = near
            .filter(|&c| self.world.inside(c) && crate::nature::is_tree(self.world.deco[self.world.idx(c)]))
            .filter(|&c| !self.spared(owner, c))
            .collect();
        // (one that is cut down already or too small stays)
        trees.into_iter().filter(|&c| self.gather_from(c)).take(limit).count()
    }

    /// Saplings come up around the target, wherever a forester could plant.
    fn spell_forest(&mut self, owner: u8, at: Pos, radius: i32, limit: usize) -> usize {
        use crate::world::flag;
        let mut n = 0;
        for s in Spiral::get().up_to(radius as usize) {
            let c = at.offset(s.dx as i32, s.dy as i32);
            if n >= limit {
                break;
            }
            // (not side by side, or nobody comes through)
            if (c.x + 2 * c.y).rem_euclid(5) != 0 || !self.world.inside(c) || self.spared(owner, c) {
                continue;
            }
            let w = &self.world;
            let i = w.idx(c);
            let empty = w.map_obj[i] == 0 && w.deco[i] == 0 && w.pile[i] == 0 && w.flags[i] & 0x7F & !flag::DARK == 0;
            if empty && w.ground[i] >> 4 == 1 && w.ground[i] != crate::world::ground::PAVED_PATH {
                self.plant_tree(c);
                n += 1;
            }
        }
        n
    }

    /// Bowmen of the enemy have no arrows for a while.
    fn spell_no_arrows(&mut self, owner: u8, at: Pos, radius: i32, limit: usize, ticks: u32) -> usize {
        let until = self.tick + ticks;
        let bow = wt::BOW;
        let foes = self.settlers_in(at, radius).into_iter().filter(|&i| {
            self.unit_wt(i) == bow && self.unit(i).is_some() && self.entities.get(i).is_some_and(|e| self.at_war(owner, e.owner))
        });
        let ids: Vec<Id> = foes.take(limit).collect();
        for &i in &ids {
            if let Some(u) = self.unit_mut(i) {
                u.no_arrows_until = until;
                // (what he has shot already flies)
                (u.target, u.chasing) = (0, false);
            }
        }
        ids.len()
    }

    /// Own soldiers around the target stand beside the priest.
    fn spell_call_help(&mut self, priest: Id, owner: u8, at: Pos, radius: i32, limit: usize) -> usize {
        let Some(home) = self.entities.get(priest).map(|e| e.pos) else { return 0 };
        let own = self.settlers_in(at, radius).into_iter().filter(|&i| {
            (2..=5).contains(&self.unit_wt(i))
                && self.unit(i).is_some_and(|u| !u.inside && u.recruit.is_none())
                && self.entities.get(i).is_some_and(|e| e.owner == owner)
        });
        let ids: Vec<Id> = own.take(limit).collect();
        let mut n = 0;
        for i in ids {
            let near = Spiral::get().up_to(6).iter().map(|s| home.offset(s.dx as i32, s.dy as i32));
            let Some(c) = near.into_iter().find(|&c| self.world.inside(c) && self.world.free(c)) else { break };
            self.leave_groups(i);
            self.teleport(i, c);
            n += 1;
        }
        n
    }

    /// A unit changes owner/type and is re-created at full health.
    fn convert_unit(&mut self, id: Id, owner: u8, stype: u16) {
        let tribe = self.tribe_of(owner);
        self.entities.set_owner(id, owner);
        if let Some(e) = self.entities.get_mut(id) {
            e.tribe = tribe;
        }
        if let Some(s) = self.entities.settler_mut(id) {
            s.stype = stype;
            s.walker.stop();
        }
        self.leave_groups(id);
        self.mil.units.remove(&id);
        self.entities.get_mut(id).unwrap().health = 0;
        self.make_unit(id);
        self.sched.register(id, 1);
    }

    /// Move a unit to a free cell at once.
    pub(crate) fn teleport(&mut self, id: Id, to: Pos) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let from = e.pos;
        let fi = self.world.idx(from);
        if self.world.map_obj[fi] == id {
            self.world.map_obj[fi] = 0;
        }
        let ti = self.world.idx(to);
        self.world.map_obj[ti] = id;
        self.entities.get_mut(id).unwrap().pos = to;
        if let Some(s) = self.entities.settler_mut(id) {
            s.from = to;
            s.walker.stop();
        }
        if let Some(u) = self.unit_mut(id) {
            u.dest = None;
            u.target = 0;
            u.chasing = false;
            u.attack_until = 0;
        }
        self.sched.register(id, 1);
    }

    /// Due future effects.
    pub fn run_future(&mut self) {
        if self.mil.future.is_empty() {
            return;
        }
        let tick = self.tick;
        let (due, keep): (Vec<Future>, Vec<Future>) = std::mem::take(&mut self.mil.future)
            .into_iter()
            .partition(|f| f.at <= tick);
        self.mil.future = keep;
        for f in due {
            match f.kind {
                FutureKind::Damage {
                    id,
                    uid,
                    amount,
                    by,
                } => {
                    if self
                        .entities
                        .get(id)
                        .is_some_and(|e| e.alive && e.uid == uid)
                    {
                        self.decrease(id, amount, by);
                    }
                }
            }
        }
    }
}
