// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! Turns the things of a scene into sprites: what stands where, in which row,
//! how bright, and which parts belong to it (flags, smoke, soldiers, the load
//! of a ship).

use crate::{
    grid::{self, Heights, Visible},
    land::Tracker,
    look::*,
    scene::*,
    sprites::{Layer, Spot, Sprites},
};
use wusel_formats_s3::contents::{Action, Building, Direction, Good, Settler, ui};

/// What picking tells apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thing {
    Building(u32),
    Settler(u32),
    Ship(u32),
    /// A stack at a point.
    Stack(u16, u16),
}

/// A mark somebody else has found the place for: over the land in 3D.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pin {
    pub what: Pinned,
    /// Whose looks show it.
    pub player: Option<u8>,
    /// In pixels of the screen.
    pub at: [f32; 2],
    /// Of those, for one of the land.
    pub zoom: f32,
}

/// What a [`Pin`] shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pinned {
    Mark(MarkInfo),
    /// The picture of a building that does not fit at its place.
    Misfit(Placement),
}

/// The building under the pointer where it cannot stand.
const MISFIT: [u8; 3] = [255, 90, 90];
/// How dark houses on suggested places are.
const SUGGESTED: [u8; 3] = [120; 3];

/// One frame being put together.
pub struct Collector<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub looks: &'a Looks,
    pub scene: &'a SceneData,
    pub land: &'a Tracker,
    pub sprites: &'a mut Sprites<Thing>,
    /// On the land of another game, which has waves of its own.
    pub among: bool,
    /// Points whose things can reach into the picture.
    pub visible: Visible,
    pub parts: Parts,
    /// Of the players, instead of what the scene says.
    pub lent: Option<&'a [Lent]>,
}

impl Collector<'_> {
    pub fn collect(&mut self) {
        self.on_the_ground();
        // things in the same row are drawn in this order
        let scene = self.scene;
        for thing in &scene.nature {
            self.nature(thing);
        }
        for building in &scene.buildings {
            self.building(building);
        }
        for site in &scene.ship_sites {
            self.ship_site(site);
        }
        for stack in &scene.stacks {
            if let Some(spot) = self.spot(stack.x, stack.y) {
                let spot = self.of_the_land(spot, stack.x, stack.y);
                let hit = Some(Thing::Stack(stack.x, stack.y));
                self.add(Group::Goods, &spot, hit, |l, o| l.stack(stack.good, stack.count, o));
            }
        }
        for ship in &scene.ships {
            self.ship(ship);
        }
        for settler in &scene.settlers {
            self.settler(settler);
        }
        for shot in &scene.shots {
            self.shot(shot);
        }
        for effect in &scene.effects {
            if let Some(spot) = self.spot(effect.x, effect.y) {
                let spot = self.owned(spot, effect.player);
                self.add(Group::Settlers, &spot, None, |l, o| {
                    l.effect(effect.what, effect.progress, o)
                });
            }
        }
        self.marks();
    }

    fn heights(&self) -> Heights<'_> {
        self.scene.land.heights()
    }

    fn moment(&self, x: u16, y: u16) -> Moment {
        Moment { time: self.scene.time, x, y }
    }

    fn color(&self, player: u8) -> [u8; 3] {
        let known = self.scene.players.get(player as usize);
        known.map_or_else(|| ui::player_color(player), |p| p.color)
    }

    /// Where a thing at a point stands; `None` if it cannot be seen.
    fn spot(&self, x: u16, y: u16) -> Option<Spot> {
        let (column, row) = (x as i32, y as i32);
        if !self.visible.contains(column, row) {
            return None;
        }
        let fog = self.scene.land.fog(column, row);
        (fog > UNEXPLORED).then(|| Spot {
            at: self.heights().place(column, row),
            row: row as f32,
            layer: Layer::Standing,
            player: [255; 3],
            looks: Lent::default(),
            light: self.scene.land.light(column, row) as f32 / VISIBLE as f32,
        })
    }

    fn lent(&self, player: u8) -> Lent {
        let player = player as usize;
        let own = self.lent.map_or_else(|| self.scene.players.get(player).map(|p| p.looks), |all| all.get(player).copied());
        own.unwrap_or_default()
    }

    /// The spot of a player's thing.
    fn owned(&self, spot: Spot, player: u8) -> Spot {
        Spot { player: self.color(player), looks: self.lent(player), ..spot }
    }

    /// The same for things of whom only the place is known: whose land it is.
    fn of_the_land(&self, spot: Spot, x: u16, y: u16) -> Spot {
        self.owned(spot, self.scene.land.owner(x as i32, y as i32))
    }

    /// Asks the looks and adds what the first one answers. Returns its number.
    fn add(
        &mut self,
        group: Group,
        spot: &Spot,
        hit: Option<Thing>,
        question: impl Fn(&dyn Look, &mut Parts) -> bool,
    ) -> Option<usize> {
        let first = spot.looks[group as usize];
        let look = self.looks.ask_first(first, group, &mut self.parts, question)?;
        self.sprites.add(self.device, self.queue, self.looks, look, &self.parts, spot, hit);
        Some(look)
    }

    /// Waves, border posts and docks lie below everything.
    fn on_the_ground(&mut self) {
        let land = self.land;
        for y in self.visible.rows() {
            let columns = self.visible.columns(y);
            let shown = |row: &[u16]| {
                let from = row.partition_point(|&x| (x as i32) < *columns.start());
                let to = row.partition_point(|&x| x as i32 <= *columns.end());
                from..to
            };
            let waves = if self.among { &[] } else { land.waves(y) };
            for &x in &waves[shown(waves)] {
                if let Some(spot) = self.spot(x, y as u16) {
                    let spot = Spot { layer: Layer::Flat, ..spot };
                    let at = self.moment(x, y as u16);
                    self.add(Group::Nature, &spot, None, |l, o| {
                        l.nature(&NatureInfo::Waves, at, o)
                    });
                }
            }
            let borders = land.borders(y);
            for &x in &borders[shown(borders)] {
                let Some(spot) = self.spot(x, y as u16) else { continue };
                // posts are where one sees now, a foreign border may have moved
                if self.scene.land.fog(x as i32, y) <= EXPLORED {
                    continue;
                }
                let owner = self.scene.land.owner(x as i32, y);
                let player = self.scene.players.get(owner as usize).copied();
                if player.is_some_and(|p| !p.posts) {
                    continue;
                }
                let player = player.unwrap_or_else(|| {
                    PlayerView::new(owner, wusel_formats_s3::contents::People::Roman)
                });
                let (layer, looks) = (Layer::Flat, self.lent(owner));
                let spot = Spot { layer, player: player.color, looks, ..spot };
                self.add(Group::Buildings, &spot, None, |l, o| l.border_post(player.people, o));
            }
        }
        for dock in &self.scene.docks {
            if let Some(spot) = self.spot(dock.x, dock.y) {
                let spot = Spot { layer: Layer::Flat, ..self.owned(spot, dock.player) };
                self.add(Group::Buildings, &spot, None, |l, o| l.dock(o));
            }
        }
    }

    fn nature(&mut self, thing: &NatureView) {
        if let Some(mut spot) = self.spot(thing.x, thing.y) {
            let at = self.moment(thing.x, thing.y);
            // what somebody has planted or breeds
            if matches!(
                thing.what,
                NatureInfo::Crop { .. } | NatureInfo::Hive { .. } | NatureInfo::Pig | NatureInfo::Donkey
            ) {
                spot = self.of_the_land(spot, thing.x, thing.y);
            }
            self.add(Group::Nature, &spot, None, |l, o| l.nature(&thing.what, at, o));
        }
    }

    fn building(&mut self, b: &BuildingView) {
        let Some(spot) = self.spot(b.x, b.y) else { return };
        let spot = self.owned(spot, b.player);
        let hit = Some(Thing::Building(b.id));
        let at = self.moment(b.x, b.y);
        if let Some(stage) = Stage::from_progress(b.progress) {
            let what = BuildingInfo {
                kind: b.kind,
                own: b.own,
                people: b.people,
                stage,
                working: b.working,
                metal: b.metal,
            };
            let look = self.add(Group::Buildings, &spot, hit, |l, o| l.building(&what, at, o));
            if stage == Stage::Finished
                && let Some(look) = look
            {
                self.at_building(b, &what, look, &spot, at);
            }
        }
        let above = Spot { layer: Layer::Top, light: 1.0, ..spot };
        if b.selected {
            self.add(Group::Marks, &above, None, |l, o| l.mark(MarkInfo::SelectedBuilding, o));
        }
        if b.soundness < 1.0 {
            self.add(Group::Marks, &above, None, |l, o| l.mark(MarkInfo::Health(b.soundness), o));
        }
    }

    /// Flag, smoke, bowl and soldiers of a finished building; their places
    /// belong to the look that drew it.
    fn at_building(
        &mut self,
        b: &BuildingView,
        what: &BuildingInfo,
        look: usize,
        spot: &Spot,
        at: Moment,
    ) {
        let hit = Some(Thing::Building(b.id));
        if let Some(fill) = b.bowl {
            self.add(Group::Buildings, spot, None, |l, o| l.bowl(b.people, fill, o));
        }
        let looks = self.looks;
        let Some(places) = looks.get(look).places_of(what) else { return };
        let beside = |place: &Place| Spot {
            at: [spot.at[0] + place.at[0], spot.at[1] + place.at[1]],
            row: spot.row + place.row,
            ..*spot
        };
        if let Some((kind, place)) = places.flag.as_ref().filter(|_| b.flag) {
            self.add(Group::Buildings, &beside(place), hit, |l, o| l.flag(*kind, b.people, at, o));
        }
        if let (Some(progress), Some((fire, place))) = (b.smoke, &places.smoke) {
            let what = EffectInfo::Smoke { fire: *fire };
            self.add(Group::Buildings, &beside(place), None, |l, o| l.effect(what, progress, o));
        }
        if spot.light * VISIBLE as f32 <= EXPLORED as f32 {
            return; // who is inside is not known
        }
        for guard in &b.guards {
            let Some(place) = places.soldiers.get(guard.place as usize) else { continue };
            let there = beside(&Place { at: place.at, row: 0.0 });
            if place.roof {
                let what = SettlerInfo {
                    kind: guard.kind,
                    people: b.people,
                    action: guard.action,
                    direction: guard.direction,
                    good: Good::NoMaterial,
                    progress: guard.progress,
                };
                self.add(Group::Settlers, &there, hit, |l, o| l.settler(&what, o));
            } else {
                self.add(Group::Settlers, &there, hit, |l, o| {
                    l.guard(guard.kind, b.people, place.right, o)
                });
            }
        }
    }

    /// Moves a spot to where something is on its way from the point behind.
    fn walking(&self, spot: &mut Spot, x: u16, y: u16, direction: Direction, progress: f32) {
        let (dx, dy) = grid::step(direction);
        let (x, y) = (x as i32, y as i32);
        let progress = progress.clamp(0.0, 1.0);
        spot.at = self.heights().between((x - dx, y - dy), (x, y), progress);
        spot.row = y as f32 - dy as f32 * (1.0 - progress);
    }

    fn settler(&mut self, s: &SettlerView) {
        let Some(mut spot) = self.spot(s.x, s.y) else { return };
        if spot.light * VISIBLE as f32 <= EXPLORED as f32 {
            return;
        }
        spot = self.owned(spot, s.player);
        let mut progress = s.progress;
        if s.action == Action::Walking {
            self.walking(&mut spot, s.x, s.y, s.direction, s.progress);
            progress = wusel_formats_s3::contents::settlers::walk_progress(progress, s.right_step);
        }
        let what = SettlerInfo {
            kind: s.kind,
            people: s.people,
            action: s.action,
            direction: s.direction,
            good: s.good,
            progress,
        };
        let hit = Some(Thing::Settler(s.id));
        self.add(Group::Settlers, &spot, hit, |l, o| l.settler(&what, o));
        self.settler_marks(&spot, s.selected, s.health, &s.spells);
    }

    fn settler_marks(&mut self, spot: &Spot, selected: bool, health: f32, spells: &[Spell]) {
        let spot = Spot { layer: Layer::Top, light: 1.0, ..*spot };
        if selected {
            self.add(Group::Marks, &spot, None, |l, o| l.mark(MarkInfo::SelectedSettler, o));
            self.add(Group::Marks, &spot, None, |l, o| l.mark(MarkInfo::Health(health), o));
        }
        for (number, &spell) in spells.iter().enumerate() {
            let what = MarkInfo::Spell { spell, number: number as u8 };
            self.add(Group::Marks, &spot, None, |l, o| l.mark(what, o));
        }
    }

    /// Only marks, the later ones above the others.
    pub fn pins(&mut self, pins: impl IntoIterator<Item = Pin>) {
        for pin in pins {
            let looks = pin.player.map_or_else(Lent::default, |player| self.lent(player));
            let spot = Spot { at: pin.at, row: 0.0, layer: Layer::Top, player: [255; 3], looks, light: 1.0 };
            let look = match pin.what {
                Pinned::Mark(what) => {
                    let question = |l: &dyn Look, o: &mut Parts| l.mark(what, o);
                    self.looks.ask_first(looks[Group::Marks as usize], Group::Marks, &mut self.parts, question)
                }
                Pinned::Misfit(p) => {
                    let (what, at) = (BuildingInfo::new(p.kind, p.people), self.moment(p.x, p.y));
                    let question = |l: &dyn Look, o: &mut Parts| l.building(&what, at, o);
                    self.looks.ask_first(looks[Group::Buildings as usize], Group::Buildings, &mut self.parts, question)
                }
            };
            let Some(look) = look else { continue };
            if matches!(pin.what, Pinned::Misfit(_)) {
                self.parts.list.retain(|part| !part.shadow);
                for part in &mut self.parts.list {
                    (part.flat, part.row, part.tint) = (false, 0.0, MISFIT);
                }
            }
            for part in &mut self.parts.list {
                part.at = part.at.map(|v| v * pin.zoom);
                part.scale *= pin.zoom;
            }
            self.sprites.add(self.device, self.queue, self.looks, look, &self.parts, &spot, None);
        }
    }

    fn ship_site(&mut self, site: &ShipSiteView) {
        let Some(spot) = self.spot(site.x, site.y) else { return };
        let spot = self.owned(spot, site.player);
        let what = ShipInfo {
            kind: site.kind,
            people: site.people,
            direction: site.direction,
            sailing: false,
        };
        self.add(Group::Settlers, &spot, None, |l, o| l.ship_site(&what, site.progress, o));
    }

    /// Hull, load behind the sail, sail, load before it, front.
    fn ship(&mut self, ship: &ShipView) {
        let Some(mut spot) = self.spot(ship.x, ship.y) else { return };
        spot = self.owned(spot, ship.player);
        if let Some(progress) = ship.sailing {
            self.walking(&mut spot, ship.x, ship.y, ship.direction, progress);
        }
        let what = ShipInfo {
            kind: ship.kind,
            people: ship.people,
            direction: ship.direction,
            sailing: ship.sailing.is_some(),
        };
        let hit = Some(Thing::Ship(ship.id));
        let look = self.add(Group::Settlers, &spot, hit, |l, o| l.ship(&what, ShipLayer::Hull, o));
        let deck = look.map_or(Deck::of_three(ship.kind), |l| self.looks.get(l).deck(ship.kind));
        let mut load = self.load(ship, &spot, &deck);
        load.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (behind, before): (Vec<_>, Vec<_>) = load.into_iter().partition(|l| l.0 <= 0.0);
        self.add_load(behind);
        self.add(Group::Settlers, &spot, hit, |l, o| l.ship(&what, ShipLayer::Sail, o));
        self.add_load(before);
        self.add(Group::Settlers, &spot, hit, |l, o| l.ship(&what, ShipLayer::Front, o));
        self.settler_marks(&spot, ship.selected, ship.health, &[]);
    }

    /// The load with its places: how far before the middle of the ship, spot, what.
    fn load(&self, ship: &ShipView, spot: &Spot, deck: &Deck) -> Vec<(f32, Spot, Load)> {
        let step = |d: Direction| {
            let (dx, dy) = grid::step(d);
            self.scene.land.rows.to_land(dx as f32, dy as f32, 0.0)
        };
        let ahead = step(ship.direction);
        let [a, b] = [1, 2].map(|turns| step(grid::turn(ship.direction, turns)));
        let right = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let place = |(front, side): (f32, f32)| {
            let x = front * ahead[0] + side * right[0];
            let y = front * ahead[1] + side * right[1];
            (y, Spot { at: [spot.at[0] + x, spot.at[1] + y - deck.height], ..*spot })
        };
        if ship.kind == Settler::Ferry {
            let people = ship.passengers.iter().zip(deck.seats).enumerate();
            people
                .map(|(i, (&(kind, people), seat))| {
                    let (y, spot) = place(seat);
                    // they look around
                    let turn = |v: u16| (v as u64 + i as u64 + self.scene.time / 3200) as i32;
                    let turns = (turn(ship.x) / 8 + turn(ship.y) / 11 + i as i32) % 3 - 1;
                    let what = SettlerInfo {
                        kind,
                        people,
                        action: Action::NoAction,
                        direction: grid::turn(ship.direction, turns),
                        good: Good::NoMaterial,
                        progress: 0.0,
                    };
                    (y, spot, Load::Passenger(what))
                })
                .collect()
        } else {
            let stacks = ship.cargo.iter().zip(deck.seats).filter(|((_, count), _)| *count > 0);
            stacks
                .map(|(&(good, count), seat)| {
                    let (y, spot) = place(seat);
                    (y, spot, Load::Stack(good, count))
                })
                .collect()
        }
    }

    fn add_load(&mut self, load: Vec<(f32, Spot, Load)>) {
        for (_, spot, what) in load {
            match what {
                Load::Passenger(p) => {
                    self.add(Group::Settlers, &spot, None, |l, o| l.settler(&p, o));
                }
                Load::Stack(good, count) => {
                    self.add(Group::Goods, &spot, None, |l, o| l.stack(good, count, o));
                }
            }
        }
    }

    fn shot(&mut self, shot: &ShotView) {
        let progress = shot.progress.clamp(0.0, 1.0);
        let on_way = |a: u16, b: u16| a as f32 + (b as f32 - a as f32) * progress;
        let (x, y) = (on_way(shot.from.0, shot.to.0), on_way(shot.from.1, shot.to.1));
        let Some(spot) = self.spot(x as u16, y as u16) else { return };
        let mut spot = self.of_the_land(spot, shot.from.0, shot.from.1);
        let point = |p: (u16, u16)| (p.0 as i32, p.1 as i32);
        spot.at = self.heights().between(point(shot.from), point(shot.to), progress);
        spot.row = y;
        self.add(Group::Settlers, &spot, None, |l, o| {
            l.shot(shot.kind, shot.direction, progress, o)
        });
    }

    fn marks(&mut self) {
        let scene = self.scene;
        let marks = &scene.marks;
        let mut mark = |x: i32, y: i32, layer, what| {
            let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else { return };
            if let Some(spot) = self.spot(x, y) {
                let spot = Spot { layer, light: 1.0, ..spot };
                self.add(Group::Marks, &spot, None, |l, o| l.mark(what, o));
            }
        };
        for &(x, y) in &marks.site_posts {
            mark(x as i32, y as i32, Layer::Standing, MarkInfo::SitePost);
        }
        for &(x, y) in &marks.site_signs {
            mark(x as i32, y as i32, Layer::Standing, MarkInfo::SiteSign);
        }
        if let Some((x, y, radius)) = marks.work_area {
            let owner = scene.land.owner(x as i32, y as i32);
            for circle in 0..4 {
                let what = MarkInfo::WorkArea(circle as f32 / 3.0);
                for (x, y) in grid::ring(x as i32, y as i32, radius * (circle + 1) as f32 / 4.0) {
                    // posts stand only on the own land
                    if scene.land.owner(x, y) == owner {
                        mark(x, y, Layer::Standing, what);
                    }
                }
            }
        }
        for &(x, y, radius) in &marks.work_areas {
            let owner = scene.land.owner(x as i32, y as i32);
            for (x, y) in grid::ring(x as i32, y as i32, radius) {
                if scene.land.owner(x, y) == owner {
                    mark(x, y, Layer::Standing, MarkInfo::WorkArea(1.0));
                }
            }
        }
        for &(x, y, digging) in &marks.construction {
            mark(x as i32, y as i32, Layer::Top, MarkInfo::Construction(digging));
        }
        for &(x, y, age) in &marks.move_targets {
            mark(x as i32, y as i32, Layer::Standing, MarkInfo::MoveTarget(age));
        }
        if let Some((x, y, age)) = marks.go_to {
            mark(x as i32, y as i32, Layer::Top, MarkInfo::Goto { small: age >= 0.5 });
        }
        for p in &marks.suggested {
            if self.visible.contains(p.x as i32, p.y as i32) {
                self.placement(p, SUGGESTED);
            }
        }
        if let Some(p) = marks.placement {
            self.placement(&p, if p.fits { [255; 3] } else { MISFIT });
        }
    }

    /// The finished building without shadow, above everything.
    fn placement(&mut self, p: &Placement, tint: [u8; 3]) {
        let Some(spot) = self.spot(p.x, p.y) else { return };
        let what = BuildingInfo::new(p.kind, p.people);
        let at = self.moment(p.x, p.y);
        let question = |l: &dyn Look, o: &mut Parts| l.building(&what, at, o);
        let first = self.owned(spot, p.player).looks[Group::Buildings as usize];
        let look = self.looks.ask_first(first, Group::Buildings, &mut self.parts, question);
        let Some(look) = look else { return };
        self.parts.list.retain(|part| !part.shadow);
        for part in &mut self.parts.list {
            part.flat = false;
            part.row = 0.0;
            part.tint = tint;
        }
        // the one under the pointer covers the others, points lie on all of them
        let row = if tint == SUGGESTED { spot.row - 1000.0 } else { 2000.0 };
        let spot = Spot { layer: Layer::Top, light: 1.0, row, ..spot };
        self.sprites.add(self.device, self.queue, self.looks, look, &self.parts, &spot, None);
    }
}

enum Load {
    Passenger(SettlerInfo),
    Stack(Good, u8),
}

/// Whether the building has a flag on its roof, only while somebody works in
/// it; other buildings show theirs as long as they are lived in.
pub fn needs_worker(kind: Building) -> bool {
    use Building::*;
    !matches!(
        kind,
        SmallLivinghouse
            | MediumLivinghouse
            | BigLivinghouse
            | LookoutTower
            | Tower
            | BigTower
            | Castle
            | Barrack
            | Harbor
            | Stock
            | Temple
            | BigTemple
            | MarketPlace
    )
}
