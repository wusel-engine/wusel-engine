//! Script squads (`AI.NewSquad`): soldiers that scripts create are held as
//! "new units" of their player until `NewSquad` turns them into a squad
//! that walks home (7) or goes on a suicide mission (9); ships added "to
//! the AI" are moved to a spot (13) or moved there and vanish (8). Runs
//! for every player, with or without a computer player.

use serde::{Deserialize, Serialize};

use crate::entity::{Id, Kind};
use crate::game::{Command, Game};
use crate::grid::Pos;
use crate::military::bt;

pub const CMD_MOVE_HOME: i32 = 7;
pub const CMD_MOVE_AND_VANISH: i32 = 8;
pub const CMD_SUICIDE_MISSION: i32 = 9;
pub const CMD_MOVE_AND_STAY: i32 = 13;

/// A suicide squad: attacks the nearest enemy tower.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Suicide {
    pub player: u8,
    pub members: Vec<(Id, u32)>,
    pub target: Id,
    pub target_uid: u32,
    pub next: u32,
}

/// Script-ordered ships on their way (cmd 8: vanish at the spot).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShipOrder {
    pub ship: (Id, u32),
    pub to: Pos,
    pub vanish: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScriptSquads {
    /// Script-created warriors per player (index = player − 1) not yet
    /// given a `NewSquad` order; the AI leaves them alone.
    pub new_units: Vec<Vec<(Id, u32)>>,
    /// Ships added with `toAI = 1`, per player.
    pub new_ships: Vec<Vec<(Id, u32)>>,
    pub suicide: Vec<Suicide>,
    pub ships: Vec<ShipOrder>,
}

fn slot<T: Default>(v: &mut Vec<Vec<T>>, player: u8) -> &mut Vec<T> {
    let i = player as usize - 1;
    if v.len() <= i {
        v.resize_with(i + 1, Vec::new);
    }
    &mut v[i]
}

impl Game {
    fn alive_uid(&self, m: (Id, u32), player: u8) -> bool {
        self.entities
            .get(m.0)
            .is_some_and(|e| e.alive && e.uid == m.1 && e.owner == player)
    }

    /// A script created warrior `id` for `player` (event 20, flag 1).
    pub(crate) fn script_new_unit(&mut self, player: u8, id: Id) {
        if player == 0 {
            return;
        }
        let uid = self.entities.get(id).map_or(0, |e| e.uid);
        slot(&mut self.ai.script.new_units, player).push((id, uid));
    }

    /// A script added a ship for `player`'s AI (`AddVehicle(…, toAI = 1)`).
    pub(crate) fn script_new_ship(&mut self, player: u8, id: Id) {
        if player == 0 {
            return;
        }
        let uid = self.entities.get(id).map_or(0, |e| e.uid);
        slot(&mut self.ai.script.new_ships, player).push((id, uid));
    }

    /// Unit is held as a script "new unit" (not part of the AI's pools).
    pub(crate) fn is_script_new_unit(&self, player: u8, id: Id) -> bool {
        self.ai
            .script
            .new_units
            .get(player as usize - 1)
            .is_some_and(|v| v.iter().any(|m| m.0 == id))
    }

    pub(crate) fn has_script_units(&self, player: u8) -> bool {
        self.ai.script.new_units.get(usize::from(player) - 1).is_some_and(|v| !v.is_empty())
    }

    /// The map's script gives orders to such units.
    pub(crate) fn script_calls_units(&self) -> bool {
        self.script.setup.script.as_ref().is_some_and(|text| text.windows(8).any(|w| w == b"NewSquad"))
    }

    /// Script `AI.NewSquad(p, cmd [, x, y])`.
    pub fn ai_new_squad(&mut self, player: u8, cmd: i32, to: Option<Pos>) {
        if player == 0 || player as usize > self.players.len() {
            return;
        }
        match cmd {
            CMD_MOVE_HOME | CMD_SUICIDE_MISSION => {
                let units = std::mem::take(slot(&mut self.ai.script.new_units, player));
                let units: Vec<(Id, u32)> = units
                    .into_iter()
                    .filter(|&m| self.alive_uid(m, player))
                    .collect();
                if units.is_empty() {
                    return;
                }
                if cmd == CMD_SUICIDE_MISSION {
                    self.ai.script.suicide.push(Suicide {
                        player,
                        members: units,
                        target: 0,
                        target_uid: 0,
                        next: self.tick,
                    });
                } else if let Some(home) = self.ai_pick_base(player) {
                    // walk home; afterwards they are ordinary units
                    let ids = units.iter().map(|m| m.0).collect();
                    self.ai_cmd(
                        player,
                        Command::MoveUnits {
                            player,
                            ids,
                            to: home,
                            flags: 0,
                        },
                    );
                }
            }
            CMD_MOVE_AND_STAY | CMD_MOVE_AND_VANISH => {
                let Some(to) = to.filter(|&p| self.world.inside(p)) else {
                    return;
                };
                let ships = std::mem::take(slot(&mut self.ai.script.new_ships, player));
                let ships: Vec<(Id, u32)> = ships
                    .into_iter()
                    .filter(|&m| self.alive_uid(m, player))
                    .collect();
                if ships.is_empty() {
                    return;
                }
                let ids = ships.iter().map(|m| m.0).collect();
                self.ai_cmd(player, Command::MoveVehicles { player, ids, to });
                if cmd == CMD_MOVE_AND_VANISH {
                    for ship in ships {
                        self.ai.script.ships.push(ShipOrder {
                            ship,
                            to,
                            vanish: true,
                        });
                    }
                }
            }
            _ => {}
        }
    }

    /// Occupied enemy military building nearest to `c` (optionally within
    /// `max`, optionally only of player `only`).
    fn nearest_enemy_tower(&self, player: u8, c: Pos, max: i32, only: u8) -> Option<(i32, Id, u32)> {
        self.mil
            .towers
            .iter()
            .filter_map(|(&id, t)| {
                let e = self.entities.get(id)?;
                let ok = e.alive
                    && e.uid == t.uid
                    && t.occupied
                    && self.enemies(player, e.owner)
                    && (only == 0 || e.owner == only);
                let d = e.pos.dist(c);
                (ok && (max == 0 || d <= max)).then_some((d, id, e.uid))
            })
            .min()
    }

    /// Suicide squads (every 100 ticks) and vanishing ships.
    pub(crate) fn script_squads_tick(&mut self) {
        let now = self.tick;
        if !self.ai.script.ships.is_empty() && now % 16 == 0 {
            let orders = std::mem::take(&mut self.ai.script.ships);
            let mut keep = Vec::new();
            for o in orders {
                let Some(e) = self.entities.get(o.ship.0).filter(|e| e.alive && e.uid == o.ship.1)
                else {
                    continue;
                };
                let (pos, owner) = (e.pos, e.owner);
                let idle = matches!(&e.kind, Kind::Vehicle(v) if v.path.is_empty());
                if pos.dist(o.to) <= 3 || (idle && pos.dist(o.to) <= 8) {
                    if o.vanish {
                        self.destroy_vehicle(o.ship.0, 0);
                    }
                } else if idle {
                    self.ai_cmd(
                        owner,
                        Command::MoveVehicles {
                            player: owner,
                            ids: vec![o.ship.0],
                            to: o.to,
                        },
                    );
                    keep.push(o);
                } else {
                    keep.push(o);
                }
            }
            self.ai.script.ships = keep;
        }
        if self.ai.script.suicide.is_empty() {
            return;
        }
        let mut squads = std::mem::take(&mut self.ai.script.suicide);
        for s in &mut squads {
            if s.next > now {
                continue;
            }
            s.next = now + 100;
            let player = s.player;
            s.members.retain(|&m| {
                self.alive_uid(m, player) && self.unit(m.0).is_some_and(|u| u.free()) && self.on_map(m.0)
            });
            let ps: Vec<Pos> = s
                .members
                .iter()
                .filter_map(|m| self.entities.get(m.0).map(|e| e.pos))
                .collect();
            if ps.is_empty() {
                continue;
            }
            let n = ps.len() as i32;
            let c = Pos::new(
                ps.iter().map(|p| p.x).sum::<i32>() / n,
                ps.iter().map(|p| p.y).sum::<i32>() / n,
            );
            let cur = self
                .entities
                .get(s.target)
                .filter(|e| e.alive && e.uid == s.target_uid && self.enemies(player, e.owner))
                .map(|e| (e.pos.dist(c), s.target, s.target_uid));
            let near = self.nearest_enemy_tower(player, c, 32, 0);
            let pick = match (cur, near) {
                (Some(a), Some(b)) if b.0 + 10 < a.0 => Some(b),
                (Some(a), _) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => {
                    // strongest offence goal of the player's AI, else the
                    // nearest tower of player 1 (campaign design)
                    let goal = self
                        .ai
                        .players
                        .get(player as usize - 1)
                        .and_then(|pa| pa.mil.as_ref())
                        .and_then(|m| {
                            m.off
                                .iter()
                                .filter(|(id, o)| {
                                    self.entities
                                        .get(**id)
                                        .is_some_and(|e| e.alive && e.uid == o.uid)
                                })
                                .max_by(|a, b| a.1.influence.cmp(&b.1.influence).then(b.0.cmp(a.0)))
                                .map(|(&id, o)| (0, id, o.uid))
                        });
                    goal.or_else(|| {
                        let v = self.nearest_enemy_tower(player, c, 0, 1)?;
                        let t = self.entities.get(v.1)?;
                        let sector = |p: Pos| self.tiling().sector(&self.world, p);
                        let small_big_castle = matches!(&t.kind, Kind::Building(b)
                            if matches!(b.btype, bt::SMALL_TOWER | bt::BIG_TOWER | bt::CASTLE));
                        let door = crate::ai::building_offset(self, v.1, true).unwrap_or(t.pos);
                        (small_big_castle && sector(door) == sector(c)).then_some(v)
                    })
                }
            };
            let Some((_, id, uid)) = pick else {
                continue; // hold position
            };
            let changed = id != s.target;
            s.target = id;
            s.target_uid = uid;
            let walking = s
                .members
                .iter()
                .any(|m| self.unit(m.0).is_some_and(|u| u.dest.is_some()));
            if changed || !walking {
                if let Some(door) = crate::ai::building_offset(self, id, true) {
                    let ids = s.members.iter().map(|m| m.0).collect();
                    self.ai_cmd(
                        player,
                        Command::MoveUnits {
                            player,
                            ids,
                            to: door,
                            flags: 0,
                        },
                    );
                }
            }
        }
        squads.retain(|s| !s.members.is_empty());
        self.ai.script.suicide.append(&mut squads);
    }
}
