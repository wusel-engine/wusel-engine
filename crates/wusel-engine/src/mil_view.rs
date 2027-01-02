//! Client side of the military: fog of war for the local player, cosmetic
//! missiles and angels from `Game::mil.events`, and the unit selection.

use wusel_game::entity::{Id, Kind};
use wusel_game::fog::Fog;
use wusel_game::game::{Fall, Game};
use wusel_game::grid::Pos;
use wusel_game::military::MilEvent;
use wusel_game::notices::Notice;
use wusel_game::vehicle::VehEvent;

/// A missile in flight (cosmetic).
pub struct Missile {
    pub from: Pos,
    pub to: Pos,
    pub start: u32,
    pub ticks: u32,
    pub kind: u8,
    /// Missile kind of the original (`wusel_game::military::missile`).
    pub missile: u8,
    /// Whose soldier shot it; 0: nobody knows.
    pub owner: u8,
    /// How far from the middle of its first cell it begins, in pixels: up on a tower.
    pub lift: (i32, i32),
}

impl Missile {
    /// Its path. `at`: where the middle of a cell is.
    pub fn flight(&self, look: &MissileLook, at: impl Fn(Pos) -> [f32; 2]) -> Flight {
        let from = at(self.from);
        Flight::new(look, [from[0] + self.lift.0 as f32, from[1] + self.lift.1 as f32], at(self.to))
    }
}

/// The dart of a fighter who looks like one with a net: his victim stands under it as long as he
/// cannot move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Net {
    pub over: Id,
    /// Who threw it.
    pub owner: u8,
    thrown: u32,
    /// When it fell over him; `None`: it has missed him so far.
    pub since: Option<u32>,
}

/// Somebody who fell, as he stood before. Only our own figures are seen falling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fallen {
    pub at: Pos,
    pub owner: u8,
    pub stype: u16,
    pub dir: u8,
    pub start: u32,
}

impl Fallen {
    /// How far he has fallen, and how much is still seen of him, both 0 to 1.
    pub fn look(&self, tick: f32) -> (f32, f32) {
        let age = (tick - self.start as f32).max(0.0);
        let left = FALLEN_TICKS as f32 - age;
        (age / FALL_TICKS, (left / FADE_TICKS).clamp(0.0, 1.0))
    }
}

/// So many ticks a fight is known, then it is news again.
const FIGHT: u32 = wusel_players::marks::ATTACK_LASTS as u32 * 14;

/// Ticks in which somebody falls, in which he is gone, and from the first to the last.
const FALL_TICKS: f32 = 13.0;
const FADE_TICKS: f32 = 12.0;
const FALLEN_TICKS: u32 = 40;

/// Ticks after a throw in which it shows whether the net holds somebody.
const NET_TICKS: u32 = 60;

/// Goes on with the nets by a tick. `held`: whether somebody cannot move.
fn nets_on_tick(nets: &mut Vec<Net>, t: u32, held: impl Fn(Id) -> bool) {
    nets.retain_mut(|n| {
        let is_held = held(n.over);
        if is_held && n.since.is_none() {
            n.since = Some(t);
        }
        is_held || n.since.is_none() && t < n.thrown + NET_TICKS
    });
}

/// Look of a missile kind: effect id (job of set 6, ids ≥ 100 → set
/// 37), Y offset, arc, time scale, size, 16-way direction, animated
/// (frame = t mod frames).
pub struct MissileLook {
    pub effect: u16,
    pub y_off: f32,
    pub arc: f32,
    pub time: f32,
    pub size: f32,
    pub dir16: bool,
    pub animated: bool,
}

pub fn missile_look(kind: u8) -> Option<MissileLook> {
    let l = |effect, y_off, arc, time, size, dir16, animated| {
        Some(MissileLook {
            effect,
            y_off,
            arc,
            time,
            size,
            dir16,
            animated,
        })
    };
    match kind {
        0 => l(1, -42.0, 0.10, 0.05, 50.0, true, false),
        1 => l(84, -32.0, 0.05, 0.05, 30.0, true, false),
        2 => l(9, -30.0, 0.15, 0.04, 90.0, false, true),
        3 => l(5, -20.0, 0.125, 0.04, 90.0, false, true),
        4 => l(10, -20.0, 0.125, 0.04, 90.0, false, true),
        5 => l(19, 0.0, 0.0, 0.05, 0.0, false, false),
        7 => l(65, -42.0, 0.10, 0.05, 50.0, false, false),
        8 => l(113, -42.0, 0.10, 0.05, 50.0, false, false),
        9 => l(112, -42.0, 0.10, 0.05, 50.0, false, false),
        10 => l(107, -42.0, 0.10, 0.05, 50.0, true, true),
        _ => None, // 6: Thor's hammer, an effect at the target
    }
}

/// A missile's path in world pixels.
#[derive(Clone, Copy, Debug)]
pub struct Flight {
    pub start: [f32; 2],
    pub v: [f32; 2],
    pub k: f32,
    /// Travel ticks N (lands at t = N; drawn for t < N + 1).
    pub n: u32,
    /// 16-way sprite direction.
    pub dir: usize,
}

/// Which of a picture's 16 directions points along `d`, a way on the screen.
pub fn dir16(d: [f32; 2]) -> Option<usize> {
    let phi = d[1].atan2(d[0]).to_degrees();
    (d != [0.0; 2]).then(|| (((phi - 123.75).rem_euclid(360.0)) / 22.5) as usize % 16)
}

impl Flight {
    pub fn new(look: &MissileLook, a: [f32; 2], b: [f32; 2]) -> Flight {
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        let dir = dir16(d).filter(|_| look.dir16).unwrap_or(0);
        let flight = len - 2.0 * look.size;
        if len <= 0.0 || flight <= 0.0 {
            return Flight {
                start: [a[0], a[1] + look.y_off],
                v: [0.0; 2],
                k: 0.0,
                n: 0,
                dir,
            };
        }
        let u = [d[0] / len, d[1] / len];
        let n = ((look.time * flight) as u32).max(1);
        let h = look.arc * flight;
        let nf = n as f32;
        Flight {
            start: [a[0] + u[0] * look.size, a[1] + u[1] * look.size + look.y_off],
            v: [u[0] * flight / nf, u[1] * flight / nf - 4.0 * h / nf],
            k: 4.0 * h / (nf * nf),
            n,
            dir,
        }
    }

    /// Position at time `t` (ticks since the start, 0..=N).
    pub fn at(&self, t: f32) -> [f32; 2] {
        [
            self.start[0] + self.v[0] * t,
            self.start[1] + self.v[1] * t + self.k * t * t,
        ]
    }
}

/// An angel rising from a dead unit (cosmetic).
pub struct Angel {
    pub at: Pos,
    pub owner: u8,
    pub angel: u8,
    pub start: u32,
}

/// Ticks per frame of an angel's rise; it plays once and is gone after
/// its last frame (scene.rs).
pub const ANGEL_FRAME_TICKS: usize = 2;
/// Ticks an angel is kept at most (longer than any angel sequence).
pub const ANGEL_TICKS: u32 = 40;

/// A one-shot animation from the effect set (impact, destroyed vehicle).
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    pub at: Pos,
    /// `EFFECT_*` id (= job of the effect gfx set).
    pub effect: u16,
    pub start: u32,
}

/// Effect ids used by the client.
pub mod fx {
    pub const IMPACT_GROUND: u16 = 2;
    pub const IMPACT_WATER: u16 = 3;
    pub const IMPACT_HOUSE: u16 = 4;
    pub const DESTROYSMALL: u16 = 63;
    pub const IMPACT_SHIP: u16 = 85;
    /// The Viking war machine's shot (kind 6).
    pub const THORSHAMMER: u16 = 23;
    /// A mushroom dissolves; its spores in the air.
    pub const SPORES_GROW: usize = 20;
    pub const SPORES: usize = 21;
    pub const MAGIC_PILE: u16 = 51;
    pub const MAGIC_SETTLER: u16 = 55;
    /// A house falls: pulled down or destroyed, a big or a small one.
    pub const CRUSHBIG: u16 = 60;
    pub const DESTROYBIG: u16 = 61;
    pub const CRUSHSMALL: u16 = 62;
    /// Something small vanishes.
    pub const PUFF: u16 = 64;
    pub const DARKSMOKE: u16 = 67;
    pub const SLAVEFX: u16 = 76;
    pub const MUSHROOMFARM_CRASH: u16 = 77;
    pub const DARKFLAME: u16 = 78;
    /// Add-on effects (ids 100–115 = jobs 0–15 of set 36/37).
    pub const KOPTER_EXPLODE: u16 = 114;
}

/// Sound ids.
pub mod snd {
    pub const IMPACT_TARGET: u16 = 85;
    pub const IMPACT_WATER: u16 = 86;
    /// The same for the ear.
    pub const CRUSH_BIG: u16 = 2;
    pub const CRUSH_SMALL: u16 = 3;
    pub const DESTROY_BIG: u16 = 90;
    pub const DESTROY_SMALL: u16 = 91;
    pub const WARMACHINE: u16 = 103;
    pub const THUNDER: u16 = 51;
    pub const TELEPORT: u16 = 63;
    pub const PUFF: u16 = 69;
    pub const SLAVE: u16 = 93;
    pub const DARKDRY: u16 = 97;
    pub const KOPTER_TURN: u16 = 99;
    pub const KOPTER_ROTOR: u16 = 100;
    pub const KOPTER_EXPLODE: u16 = 101;
}

/// Ticks between repeats of the manakopter's rotor sound (3.6 s).
const ROTOR_TICKS: u32 = 51;

pub struct MilView {
    pub fog: Option<Fog>,
    pub fog_on: bool,
    pub missiles: Vec<Missile>,
    pub nets: Vec<Net>,
    pub fallen: Vec<Fallen>,
    /// The soldiers as they stood a tick ago: where, whose, type and direction.
    stood: std::collections::BTreeMap<Id, (Pos, u8, u16, u8)>,
    pub angels: Vec<Angel>,
    /// Impact and destruction animations.
    pub effects: Vec<Effect>,
    /// Positional sounds raised by events (played by the scene).
    pub sounds: Vec<(u16, Pos)>,
    pub scripts: OfScripts,
    /// What the game tells this player, for the message window.
    pub notices: Vec<(Pos, Notice)>,
    /// Fights he heard of: where, and until when one near there is not worth another message.
    attacks: Vec<(Pos, u32)>,
    /// Manakopters in flight: id → tick of the last rotor sound.
    kopters: std::collections::BTreeMap<Id, u32>,
    /// Temple strikes in flight (cosmetic bolts): from, to, start.
    pub strikes: Vec<(Pos, Pos, u32)>,
    /// Spores on their way: from, to, start, ticks before they fly, arrival.
    pub spores: Vec<(Pos, Pos, u32, u32, u32)>,
    /// Butterflies, birds and the like.
    pub critters: crate::critters::Critters,
    /// Smoke over the houses, and what moves at them.
    pub moving: crate::moving::Moving,
    /// Selected own units, specialists or vehicles.
    pub selected: Vec<Id>,
    /// Selection rectangle being dragged (window pixels x0, y0, x1, y1).
    pub drag_box: Option<[f32; 4]>,
    last_tick: u32,
}

impl MilView {
    pub fn new(g: &Game, player: u8) -> Self {
        let fog_on = std::env::var_os("WUSEL_NO_FOG").is_none();
        MilView {
            fog: fog_on.then(|| Fog::new(g, player)),
            fog_on,
            missiles: Vec::new(),
            nets: Vec::new(),
            fallen: Vec::new(),
            stood: Default::default(),
            angels: Vec::new(),
            effects: Vec::new(),
            sounds: Vec::new(),
            scripts: OfScripts::default(),
            kopters: Default::default(),
            notices: Vec::new(),
            attacks: Vec::new(),
            strikes: Vec::new(),
            spores: Vec::new(),
            critters: Default::default(),
            moving: crate::moving::Moving::of(g),
            selected: Vec::new(),
            drag_box: None,
            last_tick: g.tick,
        }
    }

    /// The match is at another time now: what happened just before is not to be seen there.
    pub fn jump(&mut self, g: &Game, player: u8) {
        match &mut self.fog {
            Some(fog) => fog.renew(g),
            None if self.fog_on => self.fog = Some(Fog::new(g, player)),
            None => {}
        }
        self.missiles.clear();
        self.nets.clear();
        self.fallen.clear();
        self.stood.clear();
        self.angels.clear();
        self.effects.clear();
        self.sounds.clear();
        self.scripts = OfScripts::default();
        self.kopters.clear();
        self.strikes.clear();
        self.spores.clear();
        self.critters.clear();
        self.attacks.clear();
        self.notices.clear();
        self.selected.retain(|&id| selectable(g, player, id));
        self.last_tick = g.tick;
    }

    /// After every simulated tick.
    pub fn on_tick(&mut self, g: &Game, player: u8) {
        if g.tick == self.last_tick {
            // (its ticks are longer than those of a match with another game)
            return;
        }
        if g.tick < self.last_tick
            || self
                .fog
                .as_ref()
                .is_some_and(|f| f.shown.len() != g.world.cells())
        {
            self.jump(g, player);
        }
        if g.tick == self.last_tick.wrapping_add(1) {
            self.moving.on_tick(g);
        } else {
            self.moving = crate::moving::Moving::of(g);
        }
        self.last_tick = g.tick;
        if let Some(f) = self.fog.as_mut() {
            f.update(g);
        }
        for &(_, at, what) in g.notices.iter().filter(|n| n.0 == player) {
            if self.notices.len() < 100 && (what != Notice::Attacked || self.new_attack(at, g.tick)) {
                self.notices.push((at, what));
            }
        }
        for ev in &g.mil.events {
            match *ev {
                MilEvent::Missile {
                    from,
                    to,
                    start,
                    kind,
                    missile,
                    lift,
                } => {
                    // war machines and warships shoot one tick later
                    let machine = matches!(kind, 8 | 10);
                    let start = start + machine as u32;
                    let ticks = if machine || g.world.inside(from) && g.world.inside(to) {
                        g.missile_ticks(missile, from, to)
                    } else {
                        1
                    };
                    let shooter = g.world.inside(from).then(|| g.world.map_obj[g.world.idx(from)]);
                    let shooter = shooter.and_then(|id| g.entities.get(id)).filter(|e| e.alive);
                    let target = shooter.and_then(|e| g.mil.units.get(&e.id)).map_or(0, |u| u.attack_target);
                    let owner = shooter.map_or(0, |e| e.owner);
                    let is_new = !self.nets.iter().any(|n| n.over == target);
                    if missile == wusel_game::military::missile::DART && target != 0 && is_new {
                        self.nets.push(Net { over: target, owner, thrown: g.tick, since: None });
                    }
                    let mut m = Missile { from, to, start, ticks, kind, missile, owner, lift };
                    // from a tower it is another way than over the ground
                    if let Some(look) = missile_look(missile).filter(|_| lift != (0, 0) && g.world.inside(from) && g.world.inside(to)) {
                        let at = |p: Pos| crate::landscape::point_pos(p.x as u32, p.y as u32, g.world.height[g.world.idx(p)]);
                        m.ticks = m.flight(&look, at).n + 1;
                    }
                    self.missiles.push(m);
                }
                MilEvent::Died { at, owner, angel } if angel > 0 => {
                    let gone = self.stood.iter().filter(|(id, s)| s.1 == owner && !g.mil.units.contains_key(id));
                    let who = gone.min_by_key(|(id, s)| ((s.0.x - at.x).abs() + (s.0.y - at.y).abs(), **id));
                    if let Some((&id, &(_, _, stype, dir))) = who.filter(|(_, s)| (s.0.x - at.x).abs().max((s.0.y - at.y).abs()) <= 1) {
                        self.stood.remove(&id);
                        self.fallen.push(Fallen { at, owner, stype, dir, start: g.tick });
                    }
                    self.angels.push(Angel {
                        at,
                        owner,
                        angel,
                        start: g.tick,
                    });
                }
                _ => {}
            }
        }
        let t = g.tick;
        // war-machine / warship missiles that land now: impact animation and sound
        for m in &self.missiles {
            // the lightning is seen from the start on, the others when they land
            let hammer = m.missile == wusel_game::military::missile::THORSHAMMER;
            let now = if hammer { m.start == t } else { m.start + m.ticks == t };
            if matches!(m.kind, 8 | 10) && now && g.world.inside(m.to) {
                let i = g.world.idx(m.to);
                let water = wusel_game::world::ground::is_water(g.world.ground[i]);
                let o = g.world.map_obj[i];
                let target = g.entities.get(o).filter(|e| e.alive && o >= 7);
                let (effect, sound) = match target.map(|e| &e.kind) {
                    Some(Kind::Vehicle(v)) if wusel_game::vehicle::is_ship(v.vtype) => {
                        (fx::IMPACT_SHIP, snd::IMPACT_WATER)
                    }
                    Some(Kind::Building(_)) => (fx::IMPACT_HOUSE, snd::IMPACT_TARGET),
                    _ if water => (fx::IMPACT_WATER, snd::IMPACT_WATER),
                    _ => (fx::IMPACT_GROUND, snd::IMPACT_TARGET),
                };
                let effect = if hammer { fx::THORSHAMMER } else { effect };
                let sound = if hammer { snd::THUNDER } else { sound };
                self.effects.push(Effect {
                    at: m.to,
                    effect,
                    start: t,
                });
                self.sounds.push((sound, m.to));
            }
        }
        for ev in &g.veh.events {
            match *ev {
                VehEvent::Fired { at, .. } => self.sounds.push((snd::WARMACHINE, at)),
                VehEvent::Destroyed { at, vtype, .. } => {
                    let ship = wusel_game::vehicle::is_ship(vtype);
                    self.effects.push(Effect {
                        at,
                        effect: if ship {
                            fx::IMPACT_WATER
                        } else {
                            fx::DESTROYSMALL
                        },
                        start: t,
                    });
                    self.sounds.push((
                        if ship {
                            snd::IMPACT_WATER
                        } else {
                            snd::DESTROY_SMALL
                        },
                        at,
                    ));
                }
                _ => {}
            }
        }
        for f in &g.falls {
            let (effect, sound) = fall_look(f);
            self.effects.push(Effect { at: f.at, effect, start: t });
            self.sounds.push((sound, f.at));
        }
        self.dark_events(g);
        self.critters.on_tick(g, &mut self.effects, &mut self.sounds);
        self.effects.retain(|e| t < e.start + EFFECT_TICKS);
        self.strikes.retain(|s| t < s.2 + STRIKE_TICKS);
        self.spores.retain(|s| t < s.4);
        self.sounds.truncate(32);
        self.missiles.retain(|m| t < m.start + m.ticks);
        self.fallen.retain(|f| t < f.start + FALLEN_TICKS);
        let soldiers = g.mil.units.keys().filter_map(|&id| Some((id, g.entities.get(id).filter(|e| e.alive)?)));
        self.stood = soldiers
            .filter_map(|(id, e)| match &e.kind {
                Kind::Settler(s) if s.visible => Some((id, (e.pos, e.owner, s.stype, s.dir))),
                _ => None,
            })
            .collect();
        nets_on_tick(&mut self.nets, t, |id| g.mil.units.get(&id).is_some_and(|u| u.frozen_until > t));
        self.angels.retain(|a| t < a.start + ANGEL_TICKS);
        // drop dead or no longer selectable units
        self.selected.retain(|&id| selectable(g, player, id));
    }

    /// A hit is news when nothing within 25 cells was hit in the last [`FIGHT`] ticks (up to 15
    /// places at a time).
    fn new_attack(&mut self, at: Pos, tick: u32) -> bool {
        self.attacks.retain(|a| tick <= a.1);
        let new = self.attacks.len() < 15 && self.attacks.iter().all(|a| a.0.dist(at) > 25);
        if new {
            self.attacks.push((at, tick + FIGHT));
        }
        new
    }

    /// Where he is attacked now, and for how many seconds.
    pub fn attacks(&self, tick: u32) -> impl Iterator<Item = (Pos, f32)> + '_ {
        self.attacks.iter().filter(move |a| tick <= a.1).map(move |a| (a.0, (tick + FIGHT).saturating_sub(a.1) as f32 / 14.0))
    }

    /// An effect that a script sets on the land, so many ticks from now, with its sound.
    pub fn show_effect(&mut self, now: u32, delay: i32, at: Pos, effect: u16, sound: Option<u16>) {
        self.scripts.want(&mut self.effects, now, delay, at, effect, sound);
    }

    /// Gives the scripts' new effects to everybody else who shares the window.
    pub fn share_effects(&mut self, others: &mut [(u8, &mut MilView)]) {
        let fresh = std::mem::take(&mut self.scripts.fresh);
        others.iter_mut().for_each(|(_, mil)| mil.effects.extend(fresh.iter().cloned()));
    }

    /// Dark Tribe events (dark/mod.rs `DarkEvent`) as effects and sounds;
    /// the manakopter's engine sounds.
    fn dark_events(&mut self, g: &Game) {
        use wusel_game::dark::DarkEvent;
        let t = g.tick;
        let fx = |at: Pos, effect: u16, sound: Option<u16>, me: &mut Self| {
            me.effects.push(Effect {
                at,
                effect,
                start: t,
            });
            if let Some(s) = sound {
                me.sounds.push((s, at));
            }
        };
        for ev in g.dark.events.clone() {
            match ev {
                DarkEvent::Enslaved { at, .. } => fx(at, fx::SLAVEFX, Some(snd::SLAVE), self),
                DarkEvent::Spell { spell: 2, at, .. } => {
                    fx(at, fx::DARKSMOKE, Some(snd::DARKDRY), self)
                }
                DarkEvent::Spell { spell: 7, at, .. } => {
                    fx(at, fx::MAGIC_PILE, Some(snd::TELEPORT), self)
                }
                DarkEvent::Strike { from, to } => {
                    self.strikes.push((from, to, t));
                    fx(to, fx::DARKFLAME, Some(snd::DARKDRY), self);
                }
                DarkEvent::Spores { from, to, grow, until } => self.spores.push((from, to, t, grow, until)),
                DarkEvent::Mana { at, .. } => fx(at, fx::MAGIC_PILE, None, self),
                DarkEvent::Produced { at, .. } => fx(at, fx::MAGIC_SETTLER, None, self),
                DarkEvent::KopterDestroyed { at } => {
                    fx(at, fx::KOPTER_EXPLODE, Some(snd::KOPTER_EXPLODE), self)
                }
                _ => {}
            }
        }
        // engine: turn sound when taking off, rotor while flying
        let mut flying = std::collections::BTreeMap::new();
        for (&id, k) in &g.dark.kopters {
            let Some(e) = g.entities.get(id).filter(|e| e.alive && e.uid == k.uid) else {
                continue;
            };
            if k.landed || k.dest.is_none() {
                continue;
            }
            let last = match self.kopters.get(&id) {
                None => {
                    self.sounds.push((snd::KOPTER_TURN, e.pos));
                    t
                }
                Some(&l) if t >= l + ROTOR_TICKS => {
                    self.sounds.push((snd::KOPTER_ROTOR, e.pos));
                    t
                }
                Some(&l) => l,
            };
            flying.insert(id, last);
        }
        self.kopters = flying;
    }

    /// Fog value 0..7 at a cell (0 everywhere without fog).
    pub fn fog_at(&self, p: Pos) -> u8 {
        self.fog.as_ref().map_or(0, |f| f.value(p))
    }
}

/// The cloud over a house that falls, and its noise.
fn fall_look(f: &Fall) -> (u16, u16) {
    match (f.destroyed, f.big) {
        (true, _) if f.btype == wusel_game::dark::bt::MUSHROOM_FARM => (fx::MUSHROOMFARM_CRASH, snd::DESTROY_BIG),
        (true, true) => (fx::DESTROYBIG, snd::DESTROY_BIG),
        (true, false) => (fx::DESTROYSMALL, snd::DESTROY_SMALL),
        (false, true) => (fx::CRUSHBIG, snd::CRUSH_BIG),
        (false, false) => (fx::CRUSHSMALL, snd::CRUSH_SMALL),
    }
}

/// What scripts want to be seen and heard on the land.
#[derive(Default)]
pub struct OfScripts {
    /// Heard also from under the fog: tick, sound, place.
    later: Vec<(u32, u16, Pos)>,
    /// What others who share the window have not seen yet.
    fresh: Vec<Effect>,
}

impl OfScripts {
    fn want(&mut self, effects: &mut Vec<Effect>, now: u32, delay: i32, at: Pos, effect: u16, sound: Option<u16>) {
        // (a script may set some in every tick, for much later)
        const MOST: usize = 2000;
        let start = now + delay.clamp(0, 14 * 60 * 60) as u32;
        let shown = Effect { at, effect, start };
        if effect != 0 && effects.len() < MOST {
            effects.push(shown.clone());
            if self.fresh.len() < MOST {
                self.fresh.push(shown);
            }
        }
        if let Some(sound) = sound.filter(|_| self.later.len() < MOST) {
            self.later.push((start, sound, at));
        }
    }

    /// The sounds whose time has come. (Nobody wants to hear a whole minute at once.)
    pub fn due(&mut self, now: u32) -> Vec<(u16, Pos)> {
        let due = self.later.extract_if(.., |s| s.0 <= now);
        due.filter(|s| s.0 + 14 > now).map(|(_, sound, at)| (sound, at)).collect()
    }
}

/// Longest effect animation kept (ticks).
pub const EFFECT_TICKS: u32 = 64;
/// Flight time of a temple strike bolt (the damage lands 6..21 ticks later).
pub const STRIKE_TICKS: u32 = 6;

/// What a selection consists of (one kind at a time).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum SelKind {
    Units,
    Specialists,
    Vehicles,
    /// The Dark Tribe's manakopter.
    Kopter,
    /// Nobody orders a donkey about; a click shows what it carries.
    Donkey,
}

/// An own soldier/priest that can be selected and ordered.
pub fn selectable_unit(g: &Game, player: u8, id: Id) -> bool {
    g.entities
        .get(id)
        .is_some_and(|e| e.alive && e.owner == player && matches!(e.kind, Kind::Settler(_)))
        && g.unit(id)
            .is_some_and(|u| !u.inside && !u.guard && u.recruit.is_none())
}

/// An own specialist (geologist, pioneer, thief, saboteur, gardener)
/// standing on the map.
pub fn selectable_specialist(g: &Game, player: u8, id: Id) -> bool {
    g.entities.get(id).is_some_and(|e| {
        e.alive
            && e.owner == player
            && matches!(&e.kind, Kind::Settler(s)
                if s.visible && (wusel_game::specialists::is_specialist(s.stype)
                    || s.stype == wusel_game::dark::DARK_GARDENER))
    }) && g.on_map(id)
}

/// An own finished vehicle on the map (not aboard a ferry).
pub fn selectable_vehicle(g: &Game, player: u8, id: Id) -> bool {
    g.entities.get(id).is_some_and(|e| {
        e.alive
            && e.owner == player
            && matches!(&e.kind, Kind::Vehicle(v) if v.ready() && v.aboard == 0)
    })
}

/// An own manakopter (Dark Tribe).
pub fn selectable_kopter(g: &Game, player: u8, id: Id) -> bool {
    g.entities.get(id).is_some_and(|e| {
        e.alive && e.owner == player && g.dark.kopters.get(&id).is_some_and(|k| k.uid == e.uid)
    })
}

/// An own donkey one can look at, as in the original.
pub fn donkey_to_see(g: &Game, player: u8, id: Id) -> bool {
    let own = |e: &wusel_game::entity::Entity| {
        e.alive && e.owner == player && matches!(&e.kind, Kind::Settler(s) if s.stype == wusel_game::ids::settler::DONKEY && s.visible)
    };
    g.entities.get(id).is_some_and(own) && g.on_map(id)
}

/// Whether the player can send a selected one somewhere. Donkeys and trading ships go only where a
/// market place or a port sends them, as in the original.
pub fn steered(g: &Game, id: Id) -> bool {
    use wusel_game::{ids::settler, vehicle::vt};
    g.entities.get(id).is_some_and(|e| match &e.kind {
        Kind::Settler(s) => s.stype != settler::DONKEY,
        Kind::Vehicle(v) => v.vtype != vt::TRANSPORT,
        _ => false,
    })
}

/// Kind of a selectable entity.
pub fn sel_kind(g: &Game, player: u8, id: Id) -> Option<SelKind> {
    if selectable_unit(g, player, id) {
        Some(SelKind::Units)
    } else if selectable_vehicle(g, player, id) {
        Some(SelKind::Vehicles)
    } else if selectable_specialist(g, player, id) {
        Some(SelKind::Specialists)
    } else if selectable_kopter(g, player, id) {
        Some(SelKind::Kopter)
    } else if donkey_to_see(g, player, id) {
        Some(SelKind::Donkey)
    } else {
        None
    }
}

/// What is selected together, as in the original.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Sort {
    /// Specialists, soldiers with their priests, vehicles, ships: of what there is in a
    /// box, it takes the last of these.
    pub class: u8,
    /// Specialists: the trade; a box takes one of them only.
    pub trade: u16,
    /// Soldiers: swords, bows and so on. A box takes them all, a click with a key held
    /// down only those of the same arm.
    pub arm: u8,
}

/// [`Sort::class`] of donkeys: no box takes them.
pub const DONKEYS: u8 = 0;

/// [`Sort::class`] of soldiers.
pub const SOLDIERS: u8 = 3;

impl Sort {
    /// Whether a box that takes `self` takes `other` too.
    pub fn in_box_with(self, other: Self) -> bool {
        (self.class, self.trade) == (other.class, other.trade)
    }

    /// A priest: he goes with soldiers, but does not fight.
    pub fn is_priest(self) -> bool {
        self.class == SOLDIERS && self.arm == 0
    }
}

pub fn sort_of(g: &Game, player: u8, id: Id) -> Option<Sort> {
    use wusel_game::military::{warrior_type, wt};
    let sort = |class, trade, arm| Some(Sort { class, trade, arm });
    let kind = sel_kind(g, player, id)?;
    match (&g.entities.get(id)?.kind, kind) {
        (Kind::Vehicle(v), _) => sort(if wusel_game::vehicle::is_ship(v.vtype) { 5 } else { 4 }, 0, 0),
        (_, SelKind::Kopter) => sort(4, 1, 0),
        (_, SelKind::Donkey) => sort(DONKEYS, 0, 0),
        (Kind::Settler(s), SelKind::Units) => match warrior_type(s.stype) {
            // (no soldier has 0, see `Sort::is_priest`)
            wt::PRIEST => sort(SOLDIERS, 0, 0),
            arm => sort(SOLDIERS, 0, arm),
        },
        (Kind::Settler(s), _) => sort(2, s.stype, 0),
        _ => None,
    }
}

/// An own unit, specialist or vehicle that can be selected and ordered.
pub fn selectable(g: &Game, player: u8, id: Id) -> bool {
    sel_kind(g, player, id).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_net_stays_as_long_as_it_holds() {
        let thrown = |over| Net { over, owner: 1, thrown: 100, since: None };
        let mut nets = vec![thrown(7), thrown(8)];
        for t in 100..300 {
            nets_on_tick(&mut nets, t, |id| id == 7 && (110..200).contains(&t));
            let over = |id| nets.iter().find(|n| n.over == id);
            assert_eq!(over(7).is_some(), t < 200, "{t}");
            assert_eq!(over(7).and_then(|n| n.since), (110..200).contains(&t).then_some(110), "{t}");
            // The other one was missed.
            assert_eq!(over(8).is_some(), t < 100 + NET_TICKS, "{t}");
        }
    }

    #[test]
    fn a_scripts_effects_come_when_they_should() {
        let at = Pos::new(5, 5);
        let (mut mine, mut effects) = (OfScripts::default(), Vec::new());
        mine.want(&mut effects, 100, 30, at, 4, Some(7));
        mine.want(&mut effects, 100, -5, at, 0, Some(8));
        assert_eq!(effects, [Effect { at, effect: 4, start: 130 }]);
        assert_eq!(effects, mine.fresh);
        assert_eq!(mine.due(100), [(8, at)]);
        assert_eq!(mine.due(129), []);
        assert_eq!(mine.due(130), [(7, at)]);
        // whoever goes ahead does not hear what was in between
        mine.want(&mut effects, 200, 10, at, 0, Some(9));
        assert_eq!((mine.due(400), mine.due(401)), (vec![], vec![]));
    }
}
