// SPDX-License-Identifier: GPL-3.0-or-later

//! From the state to a scene: what one player, or somebody who watches, can
//! see.
//!
//! The land comes from [`crate::terrain`], what moves is looked up near the view
//! only. Behind the fog the land and the buildings of others stay as they were
//! when somebody last looked.

use crate::light::Light;
use crate::names;
use crate::selection::Selection;
use crate::terrain::{self, PAUSE, Terrain};
use std::collections::BTreeMap;
use wusel_formats_s3::contents as shown;
use wusel_s3::state::State;
use wusel_s3::building::{Building, Part, Phase, tower};
use wusel_s3::fog::View as Fog;
use wusel_s3::geo::{Dir, Pos};
use wusel_s3::ground::Ground;
use wusel_s3::kinds::{Action, BuildingKind, Good, HEALTH_UNIT, MAX_RESOURCE, MovableKind, Resource};
use wusel_s3::land::{Nature, NatureKind, S3Ground, Stage};
use wusel_s3::magic::Influence;
use wusel_s3::movable::Movable;
use wusel_s3::objects::{Effect, Object};
use wusel_s3::read::Reader;
use wusel_s3::siege::Shot;
use wusel_view_s3::grid::{Rows, Visible};
use wusel_view_s3::look::{BLOW_LANDS, Crop, CropPhase, EffectInfo, NatureInfo, ShotKind, Spell, TREE_KINDS, TreePhase};
use wusel_view_s3::View;
use wusel_view_s3::scene::*;

/// Milliseconds of a game frame of the match: two steps of the rules.
pub const TICK: u32 = 50;
/// Game frames until the fog of the whole land was compared.
const FRAMES: usize = 40;
/// Milliseconds of a match in which everything is looked at each time.
const BEGINNING: u32 = 1500;

/// The moment that is drawn, in milliseconds of the game: a little after the
/// state's own time while the next game frame is on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Now(pub f64);

impl Now {
    /// `part`: how much of the running game frame is over, 0 to 1.
    pub fn new(state: &State, part: f32) -> Self {
        Now(state.now as f64 + (part.clamp(0.0, 1.0) * TICK as f32) as f64)
    }

    /// How far something is that began at `since` and takes `time`.
    fn share(self, since: u32, time: u32) -> f32 {
        if time == 0 {
            return 1.0;
        }
        ((self.0 - since as f64) / time as f64).clamp(0.0, 1.0) as f32
    }
}

/// The points that matter for a view. Large pictures reach into it from farther
/// away than small ones, and most things are small.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// For buildings and ships.
    pub far: Visible,
    /// For trees and whatever else stands or lies on the land.
    pub near: Visible,
    /// A little more, so that not each step of the view needs a new list.
    around: Visible,
    /// For settlers.
    pub close: Visible,
}

/// Land pixels to the left and right, above and below the view, in which things
/// are looked for that may reach into it: they stand below its lower edge, and
/// their shadows fall to the right.
const NEAR: [f32; 3] = [110.0, 50.0, 160.0];
const CLOSE: [f32; 3] = [50.0, 30.0, 64.0];
const AROUND: [f32; 3] = [170.0, 90.0, 200.0];

impl Frame {
    /// `highest`: see [`Eyes::highest`].
    pub fn new(camera: &wusel_gpu::Camera, size: (u32, u32), highest: f32, rows: Rows) -> Self {
        let half = [size.0, size.1].map(|s| s as f32 / 2.0 / camera.zoom);
        let [x, y] = camera.center;
        let with = |[side, above, below]: [f32; 3]| {
            let area = [x - half[0] - side, y - half[1] - above, x + half[0] + side, y + half[1] + below];
            Visible::with_rows(area, highest, rows)
        };
        let far = View::visible(camera, size, highest, rows);
        Self { far, near: with(NEAR), around: with(AROUND), close: with(CLOSE) }
    }

    /// For a picture that is not seen from straight above: everything near in `of`, a list for `around`, and the
    /// buildings and ships of `whole`.
    pub fn about(of: Visible, around: Visible, whole: Visible) -> Self {
        Self { far: whole, near: of, around, close: of }
    }

    /// Everything in some part of the land.
    pub fn all(of: Visible) -> Self {
        Self { far: of, near: of, around: of, close: of }
    }
}

/// Somebody or a building of another game in the match, for the small map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stranger {
    pub x: u16,
    pub y: u16,
    pub player: u8,
    pub building: bool,
    pub soldier: bool,
}

/// Where everybody is, for all views together: most are in none of them.
#[derive(Default)]
pub struct Crowd {
    pub strangers: Vec<Stranger>,
    /// Sorted by rows.
    all: Vec<(Pos, u32)>,
    /// Where each row begins in the list, and its end.
    rows: Vec<usize>,
}

impl Crowd {
    pub fn gather(&mut self, state: &State) {
        let height = state.size().1.max(0) as usize;
        let seen = || state.movables.iter().filter(|m| m.visible && m.aboard.is_none() && (0..height as i32).contains(&m.pos.xy().1));
        self.rows.clear();
        self.rows.resize(height + 1, 0);
        for m in seen() {
            self.rows[m.pos.xy().1 as usize + 1] += 1;
        }
        for y in 0..height {
            self.rows[y + 1] += self.rows[y];
        }
        let count = self.rows[height];
        self.all.clear();
        self.all.resize(count, (Pos::new(0, 0), 0));
        let mut next = self.rows.clone();
        for m in seen() {
            let place = &mut next[m.pos.xy().1 as usize];
            self.all[*place] = (m.pos, m.id.0);
            *place += 1;
        }
    }

    /// Those in some rows.
    fn rows(&self, rows: std::ops::RangeInclusive<i32>) -> &[(Pos, u32)] {
        let Some(height) = self.rows.len().checked_sub(1) else { return &[] };
        let from = (*rows.start()).clamp(0, height as i32) as usize;
        let to = (*rows.end()).saturating_add(1).clamp(0, height as i32) as usize;
        &self.all[self.rows[from]..self.rows[to.max(from)]]
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
}

/// Something that ends by itself.
#[derive(Clone, Copy)]
struct Passing {
    at: Pos,
    what: Effect,
    player: u8,
    since: u32,
    until: u32,
}

/// Somebody who died, for as long as his soul rises.
#[derive(Clone, Copy)]
struct Fallen {
    at: Pos,
    since: u32,
    until: u32,
    what: EffectInfo,
}

/// The blow of a machine that lives on mana: nothing flies, it is seen where it lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Blow {
    at: Pos,
    player: u8,
    lands: u32,
}

/// How long a blow is seen (100 milliseconds for each of its eight pictures), and how much of that
/// before it hits.
const BLOW: u32 = 800;
const COMES: u32 = BLOW * BLOW_LANDS as u32 / 8;

impl Blow {
    /// Takes in what is on its way now, and leaves out what is over (or was in a game before this one).
    fn look<'a>(blows: &mut Vec<Self>, shots: impl Iterator<Item = &'a Shot>, now: u32) {
        blows.retain(|b| now < b.lands + BLOW - COMES && b.lands < now + 60_000);
        for s in shots.filter(|s| s.machine.takes_mana()) {
            let blow = Blow { at: s.to, player: s.player, lands: s.lands };
            if !blows.contains(&blow) {
                blows.push(blow);
            }
        }
    }

    /// `None`: it is still to come.
    fn progress(&self, now: Now) -> Option<f32> {
        let since = self.lands.saturating_sub(COMES);
        (now.0 >= since as f64).then(|| now.share(since, BLOW)).filter(|&p| p < 1.0)
    }
}

pub struct Eyes {
    /// Nothing: sees everything.
    pub player: Option<u8>,
    pub scene: SceneData,
    /// Counts the changes of the land and its owners.
    pub changes: u32,
    /// The highest point, in the rules' steps.
    highest: u8,
    light: Light,
    /// The row that is compared next.
    next: usize,
    /// For each row, up to which look the land was taken over from the terrain.
    taken: Vec<u32>,
    /// Something in the views has changed, and the picture does not know yet.
    changed: bool,
    /// Something elsewhere: the picture is told now and then, since looking for
    /// changes costs it time.
    untold: bool,
    due: bool,
    /// What was in view at the last look.
    views: Vec<Visible>,
    /// Buildings as they were when they were last seen.
    known: BTreeMap<u32, BuildingView>,
    passing: Vec<Passing>,
    /// Those whose souls rise now, as they were last seen.
    fallen: Vec<Fallen>,
    blows: Vec<Blow>,
    /// Time and place of what is in the lists that change only with the state.
    listed: Option<(u32, Visible)>,
    /// On the land of another game. Then trees, stones and what belongs to its
    /// players are left out: that game draws them.
    among: bool,
    /// What can be seen, if it is the other game's fog that counts.
    seen: Option<Vec<u8>>,
}

/// The state's own land. Without one there is nothing to see.
fn land_of(state: &State) -> Option<(Reader<'_>, &S3Ground)> {
    Some((state.read()?, state.land()?))
}

fn fog_value(view: Fog) -> u8 {
    match view {
        Fog::Unknown => UNEXPLORED,
        Fog::Explored => EXPLORED,
        Fog::Visible => VISIBLE,
    }
}

impl Eyes {
    pub fn new(state: &State, terrain: &Terrain, players: Vec<PlayerView>, player: Option<u8>) -> Self {
        let (width, height) = state.size();
        let mut land = Land::new(width.max(0) as u32, height.max(0) as u32);
        let count = land.heights.len();
        land.owner = vec![NOBODY; count];
        if player.is_some() {
            land.fog = vec![UNEXPLORED; count];
        }
        land.version = 1;
        let mut eyes = Self {
            player,
            scene: SceneData { land, players, ..SceneData::default() },
            changes: 1,
            highest: 0,
            light: Light::default(),
            next: 0,
            taken: vec![0; height.max(0) as usize],
            changed: false,
            untold: false,
            due: false,
            views: Vec::new(),
            known: BTreeMap::new(),
            passing: Vec::new(),
            fallen: Vec::new(),
            blows: Vec::new(),
            listed: None,
            among: false,
            seen: None,
        };
        (eyes.scene.land.height_step, eyes.scene.land.rows) = (terrain.step, terrain.rows);
        eyes.look_everywhere(state, terrain);
        eyes
    }

    /// The match is one with another game, and what its fog leaves to be seen
    /// is this.
    pub fn set_among(&mut self, state: &State, terrain: &Terrain, seen: Option<Vec<u8>>) {
        let first = !std::mem::replace(&mut self.among, true);
        let had_sight = self.seen.is_some();
        self.seen = seen.filter(|s| s.len() == self.scene.land.heights.len());
        // (another fog altogether, not only another tick of it)
        let turned = had_sight != self.seen.is_some();
        // (whose picture it is may be known only later)
        let fog = if self.has_fog() { self.scene.land.heights.len() } else { 0 };
        let differs = self.scene.land.fog.len() != fog;
        if differs {
            self.scene.land.fog = vec![UNEXPLORED; fog];
        }
        if first || differs {
            for (i, player) in self.scene.players.iter_mut().enumerate() {
                player.posts = !state.is_guest(i as u8);
            }
        }
        if first || differs || turned {
            self.look_everywhere(state, terrain);
        }
    }

    /// What these eyes see by the other game's fog.
    pub(crate) fn sight(&self) -> Option<Vec<u8>> {
        self.seen.clone()
    }

    /// Not everything can be seen.
    fn has_fog(&self) -> bool {
        self.player.is_some() || self.seen.is_some()
    }

    /// Land pixels by which the highest point is lifted.
    pub fn highest(&self) -> f32 {
        self.highest as f32 * self.scene.land.height_step
    }

    /// Whether the player sees a place right now.
    pub fn sees(&self, p: Pos) -> bool {
        self.scene.land.fog(p.x as i32, p.y as i32) >= VISIBLE
    }

    /// The point under a place of the land, given in land pixels.
    ///
    /// [`wusel_view_s3::grid::Heights::pick`] looks for the highest point of the
    /// whole map each time; here it is known.
    pub fn pick(&self, at: [f32; 2]) -> Option<(u16, u16)> {
        let land = &self.scene.land;
        let first = land.rows.to_point(at, 0.0)[1].floor() as i32 - 2;
        let last = land.rows.to_point(at, self.highest())[1].ceil() as i32 + 2;
        let from = first.clamp(0, land.height as i32);
        let to = (last + 1).clamp(from, land.height as i32);
        if to - from < 2 {
            return None;
        }
        // Only the rows that can be there, so that nobody looks at the rest.
        let width = land.width as usize;
        let rows = wusel_view_s3::grid::Heights {
            width: land.width,
            height: (to - from) as u32,
            heights: &land.heights[from as usize * width..to as usize * width],
            step: land.height_step,
            rows: land.rows,
        };
        let above = land.rows.to_land(0.0, from as f32, 0.0);
        let (x, y) = rows.pick([at[0] - above[0], at[1] - above[1]])?;
        Some((x, y + from as u16))
    }

    /// The state is another one: everything may be different.
    pub fn look_everywhere(&mut self, state: &State, terrain: &Terrain) {
        let Some((reader, _)) = land_of(state).filter(|_| self.fits(terrain)) else { return };
        self.known.clear();
        self.listed = None;
        self.highest = terrain.highest();
        for y in 0..terrain.height {
            // What lies behind the fog of a savegame is not known better.
            self.take(reader, terrain, y, 0..terrain.width, true);
        }
        if self.player.is_some() {
            self.light.everywhere(&mut self.scene.land);
        }
        self.remember_buildings(state, true);
        self.tell();
    }

    fn fits(&self, terrain: &Terrain) -> bool {
        (self.scene.land.width as usize, self.scene.land.height as usize) == (terrain.width, terrain.height)
    }

    /// The land has changed, as far as pictures are concerned.
    fn tell(&mut self) {
        (self.changed, self.untold, self.due) = (false, false, false);
        self.scene.land.version += 1;
        self.changes += 1;
    }

    /// Takes in what has changed on the land. `views`: what is on the screen.
    /// `turn`: the number of this one among all eyes, and how many there are:
    /// not all look at once, and many of them less often.
    pub fn look(&mut self, state: &State, terrain: &Terrain, views: &[Visible], turn: (u32, u32)) {
        let Some((reader, _)) = land_of(state).filter(|_| self.fits(terrain)) else { return };
        self.highest = terrain.highest();
        // The rules uncover the land for one player after the other when a match
        // begins; nobody looks at a black screen longer than that.
        let begins = state.now < BEGINNING;
        let part = if begins { terrain.height } else { terrain.height.div_ceil(FRAMES) };
        for y in self.next..(self.next + part).min(terrain.height) {
            self.untold |= self.take(reader, terrain, y, 0..terrain.width, false);
        }
        let rows = self.next..(self.next + part).min(terrain.height);
        self.untold |= self.light.elsewhere(&mut self.scene.land, rows, if begins { &[] } else { views });
        self.next += part;
        if self.next >= terrain.height {
            (self.next, self.due) = (0, true);
        }
        for view in views {
            for y in terrain::rows_now(view, terrain.height, terrain.looks()) {
                self.changed |= self.take(reader, terrain, y, terrain::columns(view, y, terrain.width), false);
            }
        }
        let pause = if turn.1 > 2 { 2 * PAUSE } else { PAUSE };
        if !begins && !(terrain.looks() + turn.0).is_multiple_of(pause) {
            return;
        }
        for view in views {
            self.changed |= self.light.view(&mut self.scene.land, view);
        }
        self.remember_buildings(state, false);
        let moved = views != self.views;
        if moved {
            self.views = views.to_vec();
        }
        if self.changed || self.untold && (self.due || moved) {
            self.tell();
        }
    }

    /// Brings a part of a row up to date. `true`: something was different.
    fn take(&mut self, reader: Reader, terrain: &Terrain, y: usize, columns: std::ops::Range<usize>, all: bool) -> bool {
        let has_fog = self.has_fog();
        let own = &mut self.scene.land;
        let first = y * terrain.width;
        let mut changed = false;
        if let Some(seen) = &self.seen {
            let row = first + columns.start..first + columns.end;
            if own.fog[row.clone()] != seen[row.clone()] {
                own.fog[row.clone()].copy_from_slice(&seen[row]);
                changed = true;
            }
        } else if let Some(player) = self.player {
            for x in columns.clone() {
                let fog = fog_value(reader.view(player, Pos::new(x as i32, y as i32)));
                if own.fog[first + x] != fog {
                    own.fog[first + x] = fog;
                    changed = true;
                }
            }
        }
        if !changed && !all && !terrain.is_newer(y, self.taken[y]) {
            return false;
        }
        let whole = columns.len() == terrain.width;
        for i in first + columns.start..first + columns.end {
            // Behind the fog it stays as it was.
            if !all && has_fog && own.fog[i] == EXPLORED {
                continue;
            }
            let new = (terrain.heights[i], terrain.landscape[i], terrain.owner[i]);
            if (own.heights[i], own.landscape[i], own.owner[i]) != new {
                (own.heights[i], own.landscape[i], own.owner[i]) = new;
                changed = true;
            }
        }
        if whole {
            self.taken[y] = terrain.looks();
        }
        changed
    }

    fn remember_buildings(&mut self, state: &State, all: bool) {
        if !self.has_fog() {
            return;
        }
        let land = &self.scene.land;
        let sees = |x: u16, y: u16| land.fog(x as i32, y as i32) >= VISIBLE;
        self.known.retain(|_, b| !sees(b.x, b.y));
        for b in state.buildings.iter().filter(|b| !(self.among && state.is_guest(b.player))) {
            let at = names::point(b.pos);
            let known = land.fog(at.x as i32, at.y as i32) > UNEXPLORED;
            if sees(at.x, at.y) || all && known {
                self.known.insert(b.id.0, still(state, b));
            }
        }
    }

    /// Everybody in the view and everything that lies there. `crowd`: of the
    /// same state.
    pub fn show(&mut self, state: &State, crowd: &Crowd, now: Now, frame: &Frame, selection: &Selection) {
        self.scene.time = now.0.max(0.0) as u64;
        let Some((reader, land)) = land_of(state) else { return };
        if !self.listed.is_some_and(|(at, listed)| at == state.now && covers(&listed, &frame.near)) {
            self.listed = Some((state.now, frame.around));
            self.list(state, reader, land, &frame.around);
        }
        self.buildings(state, reader, now, &frame.far, selection);
        self.movables(state, crowd, now, frame, selection);
        let scene = &mut self.scene;
        scene.shots.clear();
        scene.effects.clear();
        let arrows = state.war.arrows.iter().map(|(_, a)| (ShotKind::Arrow, a.from, a.to, a.since, a.lands));
        let shots = state.war.shots.iter();
        // Nothing is seen of the sound of a gong.
        let shots = shots.filter(|(_, s)| s.good().is_some());
        let shots = shots.map(|(_, s)| (ShotKind::Of(names::settler(s.machine)), s.from, s.to, s.since, s.lands));
        for (kind, start, goal, since, lands) in arrows.chain(shots) {
            let (from, to) = (names::point(start), names::point(goal));
            let near = |x: u16, y: u16| frame.far.contains(x as i32, y as i32);
            if near(from.x, from.y) || near(to.x, to.y) {
                scene.shots.push(ShotView {
                    from: (from.x, from.y),
                    to: (to.x, to.y),
                    kind,
                    direction: names::direction(Dir::towards(start, goal)),
                    progress: now.share(since, lands.saturating_sub(since)),
                });
            }
        }
        Blow::look(&mut self.blows, state.war.shots.iter().map(|(_, s)| s), state.now);
        for b in &self.blows {
            let at = names::point(b.at);
            let (x, y) = (at.x as i32, at.y as i32);
            if let Some(progress) = b.progress(now).filter(|_| frame.far.contains(x, y) && scene.land.fog(x, y) >= VISIBLE) {
                scene.effects.push(EffectView { x: at.x, y: at.y, what: EffectInfo::Blow, progress, player: b.player });
            }
        }
        for e in &self.passing {
            let at = names::point(e.at);
            if let Effect::Arrow(dir) = e.what {
                scene.shots.push(ShotView {
                    from: (at.x, at.y),
                    to: (at.x, at.y),
                    kind: ShotKind::Arrow,
                    direction: names::direction(dir),
                    progress: 1.0,
                });
            }
            if let Some(what) = fallen(&self.fallen, e) {
                let progress = now.share(e.since, e.until.saturating_sub(e.since));
                scene.effects.push(EffectView { x: at.x, y: at.y, what, progress, player: e.player });
            }
            let Some(what) = effect(e.what) else { continue };
            let progress = now.share(e.since, e.until.saturating_sub(e.since));
            scene.effects.push(EffectView { x: at.x, y: at.y, what, progress, player: e.player });
        }
    }

    /// What ends by itself near the last picture, and since when it is there; those who died fall where their souls rise.
    pub(crate) fn passing(&self) -> impl Iterator<Item = (Pos, EffectInfo, u8, u32)> {
        self.passing.iter().flat_map(move |e| {
            let both = [fallen(&self.fallen, e), effect(e.what)];
            both.into_iter().flatten().map(move |what| (e.at, what, e.player, e.since))
        })
    }

    /// The blows of machines that live on mana, and how many milliseconds ago each could be seen first.
    pub(crate) fn blows(&self, now: Now) -> impl Iterator<Item = (Pos, f32)> {
        self.blows.iter().filter_map(move |b| Some((b.at, b.progress(now)? * BLOW as f32)))
    }

    /// What stands and lies on the land: it changes with the state only.
    fn list(&mut self, state: &State, reader: Reader, land: &S3Ground, visible: &Visible) {
        let among = self.among;
        let scene = &mut self.scene;
        scene.nature.clear();
        scene.stacks.clear();
        self.passing.clear();
        self.fallen.retain(|f| state.now < f.until);
        let (width, height) = state.size();
        for y in (*visible.rows().start()).max(0)..=(*visible.rows().end()).min(height - 1) {
            let columns = visible.columns(y);
            for x in (*columns.start()).max(0)..=(*columns.end()).min(width - 1) {
                let fog = scene.land.fog(x, y);
                if fog == UNEXPLORED {
                    continue;
                }
                let p = Pos::new(x, y);
                let at = names::point(p);
                // (a tree that was felled lies there, which only the own game knows)
                let others = |n: &Nature| match n.kind {
                    NatureKind::Tree => n.stage != Stage::Dead,
                    NatureKind::Stone => true,
                    _ => false,
                };
                for n in land.nature(p).filter(|n| !(among && others(n))) {
                    if let Some(what) = nature(p, n, state.now) {
                        scene.nature.push(NatureView { x: at.x, y: at.y, what });
                    }
                }
                if fog < VISIBLE {
                    continue;
                }
                // Few of them, so that the sea does not boil.
                if !among && x % 7 == 3 && y % 5 == 2 && land.landscape(p).is_water() && land.resource(p).0 == Resource::Fish {
                    scene.nature.push(NatureView { x: at.x, y: at.y, what: NatureInfo::Fish });
                }
                for object in reader.objects_at(p) {
                    match *object {
                        Object::Stack { good, amount } => {
                            let count = amount.min(8);
                            scene.stacks.push(StackView { x: at.x, y: at.y, good: names::good(good), count });
                        }
                        Object::Sign { resource, amount } => {
                            let amount = amount as f32 / MAX_RESOURCE as f32;
                            let what = NatureInfo::Sign { found: names::resource(resource), amount };
                            scene.nature.push(NatureView { x: at.x, y: at.y, what });
                        }
                        Object::Effect { effect, player, since, until } => {
                            let is_new = effect == Effect::Ghost && !self.fallen.iter().any(|f| (f.at, f.since) == (p, since));
                            // (these are the settlers of the last picture)
                            let mut there = scene.settlers.iter().filter(|s| (s.x, s.y, s.player) == (at.x, at.y, player));
                            if let Some(s) = there.next().filter(|_| is_new) {
                                let what = EffectInfo::Dying { kind: s.kind, people: s.people, direction: s.direction };
                                self.fallen.push(Fallen { at: p, since, until, what });
                            }
                            self.passing.push(Passing { at: p, what: effect, player, since, until });
                        }
                    }
                }
            }
        }
        scene.docks.clear();
        scene.ship_sites.clear();
        for b in state.buildings.iter() {
            let at = names::point(b.pos);
            // A dock may be far from its building.
            if let Some(dock) = b.dock().filter(|d| visible.contains(d.at.x as i32, d.at.y as i32)) {
                for p in std::iter::once(dock.at).chain(dock.pier()) {
                    let p = names::point(p);
                    scene.docks.push(DockView { x: p.x, y: p.y, player: b.player });
                }
            }
            if let Some(site) = b.ship_site(state.numbers()) {
                let p = names::point(site.at);
                scene.ship_sites.push(ShipSiteView {
                    x: p.x,
                    y: p.y,
                    kind: names::settler(site.kind),
                    people: names::whose_settler(site.kind, b.people),
                    player: b.player,
                    direction: names::direction(site.dir),
                    progress: site.progress as f32 / 1000.0,
                });
            }
            if !visible.contains(at.x as i32, at.y as i32) || scene.land.fog(at.x as i32, at.y as i32) < VISIBLE {
                continue;
            }
            for (kind, p, _) in b.animals() {
                let what = if kind == MovableKind::Donkey { NatureInfo::Donkey } else { NatureInfo::Pig };
                let p = names::point(p);
                scene.nature.push(NatureView { x: p.x, y: p.y, what });
            }
        }
    }

    fn buildings(&mut self, state: &State, reader: Reader, now: Now, visible: &Visible, selection: &Selection) {
        let scene = &mut self.scene;
        scene.buildings.clear();
        scene.marks.site_posts.clear();
        scene.marks.site_signs.clear();
        for b in state.buildings.iter().filter(|b| !(self.among && state.is_guest(b.player))) {
            let at = names::point(b.pos);
            if !visible.contains(at.x as i32, at.y as i32) || scene.land.fog(at.x as i32, at.y as i32) < VISIBLE {
                continue;
            }
            let mut view = still(state, b);
            view.selected = selection.has_building(b.id);
            let data = b.data();
            if matches!(b.phase, Phase::Placed | Phase::Levelling) {
                scene.marks.site_signs.push((at.x, at.y));
                let posts = data.build_marks.iter().map(|&o| names::point(b.pos.plus(o)));
                scene.marks.site_posts.extend(posts.map(|p| (p.x, p.y)));
            }
            let smoke = reader.objects_at(b.pos.plus(data.smoke)).find_map(|o| match *o {
                Object::Effect { effect: Effect::Smoke | Effect::SmokeWithFire, since, until, .. } => {
                    Some(now.share(since, until.saturating_sub(since)))
                }
                _ => None,
            });
            view.smoke = smoke;
            if matches!(b.kind, BuildingKind::GoldMelt | BuildingKind::IronMelt) {
                let worker = b.worker.and_then(|id| state.movables.get(id));
                let pours = worker.filter(|m| m.action == Action::Action1 && m.pos.distance(b.pos) < 12);
                view.metal = pours.map(|m| now.share(m.action_since, m.action_time));
            }
            if b.kind == BuildingKind::Temple && b.is_finished() {
                let stack = data.wants.first().map(|s| s.at);
                let count: u8 = stack.map_or(0, |o| reader.stacks_at(b.pos.plus(o)).map(|s| s.1).sum());
                view.bowl = Some(count.min(8) as f32 / 8.0);
            }
            if let Part::Tower(t) = &b.part {
                for (place, taken) in t.places.iter().enumerate() {
                    let tower::Place::Inside(id) = taken else { continue };
                    let Some(m) = state.movables.get(*id) else { continue };
                    view.guards.push(GuardView {
                        kind: names::settler(m.kind),
                        place: place as u8,
                        action: names::action(m.action),
                        direction: names::direction(m.dir),
                        progress: progress(m, now),
                    });
                }
            }
            scene.buildings.push(view);
        }
        // Those behind the fog, as they were.
        for b in self.known.values() {
            let (x, y) = (b.x as i32, b.y as i32);
            if visible.contains(x, y) && scene.land.fog(x, y) == EXPLORED {
                scene.buildings.push(b.clone());
            }
        }
    }

    fn movables(&mut self, state: &State, crowd: &Crowd, now: Now, frame: &Frame, selection: &Selection) {
        let scene = &mut self.scene;
        scene.settlers.clear();
        scene.ships.clear();
        // Ships are large and few.
        for &(pos, id) in crowd.rows(frame.far.rows()) {
            let (x, y) = pos.xy();
            if !frame.far.contains(x, y) || scene.land.fog(x, y) < VISIBLE {
                continue;
            }
            let Some(m) = state.movables.get(wusel_s3::arena::MovableId(id)) else { continue };
            if self.among && state.is_guest(m.player) {
                continue;
            }
            let people = state.players.get(m.player as usize);
            let people = people.map_or(shown::People::Roman, |p| names::whose_settler(m.kind, p.people));
            let selected = selection.has_movable(m.id);
            if m.kind.is_ship() {
                scene.ships.push(ship(state, m, people, selected, now));
                continue;
            }
            if !frame.close.contains(x, y) {
                continue;
            }
            let at = names::point(m.pos);
            let load = m.transport().and_then(|t| t.cargo.first()).map(|c| c.0);
            let mut view = SettlerView::new(m.id.0, at.x, at.y, names::settler(m.kind), people, m.player);
            view.action = names::action(m.action);
            view.direction = names::direction(m.dir);
            view.good = names::carried(m.carries.or(load));
            view.progress = progress(m, now);
            view.right_step = m.right_step;
            view.selected = selected;
            view.health = health(state, m);
            let time = state.now;
            for (influence, spell) in Influence::ALL.into_iter().zip(Spell::ALL) {
                if m.influences.has(influence, time) {
                    view.spells.push(spell);
                }
            }
            scene.settlers.push(view);
        }
    }

    /// Everybody and every building the player knows of, for the small map; without the land.
    pub fn whole_map(&self, state: &State, crowd: &Crowd) -> SceneData {
        let mut scene = SceneData { players: self.scene.players.clone(), ..SceneData::default() };
        let land = &self.scene.land;
        scene.settlers.reserve(crowd.len());
        for &(pos, id) in &crowd.all {
            let (x, y) = pos.xy();
            if land.fog(x, y) < VISIBLE {
                continue;
            }
            let Some(m) = state.movables.get(wusel_s3::arena::MovableId(id)) else { continue };
            if self.among && state.is_guest(m.player) {
                continue;
            }
            let at = names::point(pos);
            let kind = names::settler(m.kind);
            scene.settlers.push(SettlerView::new(id, at.x, at.y, kind, shown::People::Roman, m.player));
        }
        for b in state.buildings.iter().filter(|b| self.sees(b.pos)) {
            scene.buildings.push(still(state, b));
        }
        for s in crowd.strangers.iter().filter(|s| land.fog(s.x as i32, s.y as i32) == VISIBLE) {
            if s.building {
                let kind = shown::Building::Tower;
                scene.buildings.push(BuildingView::new(0, s.x, s.y, kind, shown::People::Roman, s.player));
            } else {
                let kind = if s.soldier { shown::Settler::SwordsmanL1 } else { shown::Settler::Bearer };
                scene.settlers.push(SettlerView::new(0, s.x, s.y, kind, shown::People::Roman, s.player));
            }
        }
        let hidden = self.known.values().filter(|b| land.fog(b.x as i32, b.y as i32) == EXPLORED);
        scene.buildings.extend(hidden.cloned());
        scene
    }
}

/// What is seen of an effect: nothing of what belongs to the pictures of a building, and an arrow is none.
fn effect(effect: Effect) -> Option<EffectInfo> {
    Some(match effect {
        Effect::Dust => EffectInfo::Collapse,
        Effect::Puff => EffectInfo::Smoke { fire: false },
        Effect::Ghost => EffectInfo::Ghost,
        Effect::Smoke | Effect::SmokeWithFire | Effect::Arrow(_) => return None,
        Effect::Spell(spell) => match (names::own_miracle(spell), spell.animation()) {
            (Some(miracle), _) => EffectInfo::Miracle(miracle),
            (None, sequence) => EffectInfo::Spell(sequence?),
        },
    })
}

/// Whose soul that is, if somebody saw them.
fn fallen(fallen: &[Fallen], ghost: &Passing) -> Option<EffectInfo> {
    let whose = fallen.iter().filter(|_| ghost.what == Effect::Ghost).find(|f| (f.at, f.since) == (ghost.at, ghost.since));
    whose.map(|f| f.what)
}

/// Whether a view lies within what was looked up for another one.
fn covers(outer: &Visible, inner: &Visible) -> bool {
    let (rows, wanted) = (outer.rows(), inner.rows());
    // The sides of all views are parallel, so one row tells about all.
    let (columns, own) = (outer.columns(*wanted.start()), inner.columns(*wanted.start()));
    let within = |a: &std::ops::RangeInclusive<i32>, b: &std::ops::RangeInclusive<i32>| a.start() <= b.start() && a.end() >= b.end();
    within(&rows, &wanted) && within(&columns, &own)
}

/// A building as far as it does not move.
fn still(state: &State, b: &Building) -> BuildingView {
    let at = names::point(b.pos);
    let mut view = BuildingView::new(b.id.0, at.x, at.y, names::building(b.kind), names::whose(b.kind, b.people), b.player);
    view.progress = b.progress(state.numbers()) as f32 / 1000.0;
    view.working = b.busy;
    view.flag = b.is_occupied();
    view.soundness = b.soundness(state.numbers()) as f32 / 1000.0;
    view
}

pub fn health(state: &State, m: &Movable) -> f32 {
    (m.health.max(0) as f32 / state.full_health(m.player, m.kind).max(HEALTH_UNIT) as f32).min(1.0)
}

fn progress(m: &Movable, now: Now) -> f32 {
    if m.action == Action::None { 0.0 } else { now.share(m.action_since, m.action_time) }
}

fn ship(state: &State, m: &Movable, people: shown::People, selected: bool, now: Now) -> ShipView {
    let at = names::point(m.pos);
    let transport = m.transport();
    let passengers = transport.map_or(&[][..], |t| &t.passengers).iter();
    let kind = |id| state.movables.get(id).map(|p: &Movable| (names::settler(p.kind), people));
    ShipView {
        id: m.id.0,
        x: at.x,
        y: at.y,
        kind: names::settler(m.kind),
        people,
        player: m.player,
        direction: names::direction(m.dir),
        sailing: (m.action == Action::Walking).then(|| progress(m, now)),
        passengers: passengers.filter_map(|&id| kind(id)).take(7).collect(),
        cargo: transport.map_or(Vec::new(), |t| t.cargo.iter().map(|&(g, n)| (names::good(g), n)).collect()),
        selected,
        health: health(state, m),
    }
}

/// Which of the kinds of trees was planted somewhere. The rules do not know that:
/// woods of one kind with a few others look like those of the original's maps.
fn tree(p: Pos) -> u8 {
    let mix = |a: i32, b: i32| {
        let n = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca77);
        n ^ n >> 15
    };
    let (x, y) = p.xy();
    let wood = mix((x + y / 3) / 14, y / 14) >> 3;
    let own = mix(x, y) >> 5;
    let kind = if own.is_multiple_of(5) { own / 5 } else { wood * 2 + own / 5 % 2 };
    // The last kinds are palms, which stand in the desert.
    (kind % (TREE_KINDS as u32 - 4)) as u8
}

pub(crate) fn nature(p: Pos, n: &Nature, now: u32) -> Option<NatureInfo> {
    let progress = n.progress(now) as f32 / 1000.0;
    let crop = |crop| {
        let phase = match n.stage {
            Stage::Empty | Stage::Growing => CropPhase::Growing(progress),
            Stage::Ripe => CropPhase::Ripe,
            Stage::Dead => CropPhase::Harvested,
        };
        NatureInfo::Crop { crop, phase }
    };
    // Those of the map have one.
    let kind = || n.left.checked_sub(1).unwrap_or_else(|| tree(p));
    Some(match n.kind {
        NatureKind::Tree => {
            let phase = match n.stage {
                Stage::Empty | Stage::Growing => TreePhase::Growing(progress),
                Stage::Ripe => TreePhase::Grown,
                Stage::Dead => TreePhase::Dead(progress),
            };
            NatureInfo::Tree { kind: kind(), phase }
        }
        NatureKind::BurningTree => NatureInfo::Tree { kind: kind(), phase: TreePhase::Burning },
        NatureKind::Stone => NatureInfo::Stone { left: n.left },
        NatureKind::StoneRest => NatureInfo::Stone { left: 0 },
        NatureKind::Corn => crop(Crop::Corn),
        NatureKind::Wine => crop(Crop::Wine),
        // On the fields of a guest they are what it grows.
        NatureKind::Rice | NatureKind::Agave | NatureKind::Sunflower => crop(Crop::Rice),
        NatureKind::Hive => {
            let fill = match n.stage {
                Stage::Empty | Stage::Dead => 0,
                Stage::Growing => 1,
                Stage::Ripe => 2,
            };
            NatureInfo::Hive { fill }
        }
        NatureKind::Decoration(number) => NatureInfo::Decoration(number),
        // The view finds the places on the sea by itself.
        NatureKind::Waves => return None,
    })
}

/// How much of a good lies in reach of a building, for its page.
pub fn stack_of(reader: Reader, p: Pos, good: Good) -> u32 {
    reader.stack_size(p, good) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trial;
    use wusel_s3::command::Command;
    use wusel_s3::kinds::People;
    use wusel_s3::state::Options;

    /// The flash of Thor's hammer comes down when the blow lands, and once only.
    #[test]
    fn a_blow_is_seen_where_it_lands() {
        let shot = |machine| Shot { machine, player: 1, from: Pos::new(9, 9), to: Pos::new(30, 9), since: 1000, lands: 3000 };
        let shots = [shot(MovableKind::ThorsHammer), shot(MovableKind::Catapult), shot(MovableKind::Gong)];
        let mut blows = Vec::new();
        for now in (1000..5000).step_by(25) {
            // (it is out of the state as soon as it has landed)
            Blow::look(&mut blows, shots.iter().filter(|s| now < s.lands), now);
            let seen: Vec<f32> = blows.iter().filter_map(|b| b.progress(Now(now as f64))).collect();
            let is_there = (3000 - COMES..3000 - COMES + BLOW).contains(&now);
            assert_eq!(seen.len(), usize::from(is_there), "{now}");
            if now == 3000 {
                assert_eq!((seen[0] * 8.0) as usize, BLOW_LANDS);
            }
        }
        assert!(blows.is_empty());
    }

    /// Even if a fast match goes many game frames on from one picture to the
    /// next, each row in a view has its turn, and the view hears about it.
    #[test]
    fn no_row_is_left_behind_in_a_fast_match() {
        let mut state = trial::meadow((160, 120), &[People::Roman], Options::default());
        (0..60).for_each(|_| state.step());
        let mut terrain = Terrain::new(&state);
        let mut eyes = Eyes::new(&state, &terrain, Vec::new(), Some(0));
        let home = state.players[0].start;
        let soldiers = state.movables.iter().filter(|m| m.kind.is_soldier()).map(|m| m.id).collect();
        state.apply(0, &Command::Move { movables: soldiers, to: home.plus((0, 45)) }).unwrap();
        let view = Visible::new([0.0, 0.0, 160.0 * 16.0, 120.0 * 9.0], 0.0);
        let (begin, mut version, mut heard) = (eyes.scene.land.fog.clone(), eyes.scene.land.version, 0);
        let mut old = vec![0; 120];
        for look in 1..=60 {
            // A second of the match.
            (0..40).for_each(|_| state.step());
            terrain.look(&state, [view].into_iter());
            eyes.look(&state, &terrain, &[view], (0, 1));
            let (land, reader) = (&eyes.scene.land, state.read().unwrap());
            for (y, old) in old.iter_mut().enumerate() {
                let fog = |x: i32| fog_value(reader.view(0, Pos::new(x, y as i32)));
                let is_right = (0..160).all(|x| land.fog(x, y as i32) == fog(x));
                *old = if is_right { 0 } else { *old + 1 };
                assert!(*old < PAUSE, "row {y} is {old} looks old");
            }
            if land.version != version {
                (version, heard) = (land.version, look);
            }
        }
        assert!(eyes.scene.land.fog != begin, "nobody went anywhere");
        assert!(heard > 8, "the view heard nothing after look {heard}");
    }

    /// On the land of another game that game says what a player sees.
    #[test]
    fn another_game_says_what_is_seen() {
        let mut state = trial::meadow((160, 120), &[People::Roman, People::Egyptian], Options::default());
        (0..60).for_each(|_| state.step());
        let terrain = Terrain::new(&state);
        let mut eyes = Eyes::new(&state, &terrain, Vec::new(), Some(0));
        let (own, other) = (state.players[0].start, state.players[1].start);
        assert!(eyes.sees(own) && !eyes.sees(other) && eyes.sight().is_none());

        let mut seen = vec![0; 160 * 120];
        let at = |p: Pos| (p.xy().1 * 160 + p.xy().0) as usize;
        seen[at(other)] = VISIBLE;
        eyes.set_among(&state, &terrain, Some(seen.clone()));
        assert!(eyes.sees(other) && !eyes.sees(own));
        assert_eq!(eyes.sight(), Some(seen));

        eyes.set_among(&state, &terrain, None);
        assert!(eyes.sees(own) && !eyes.sees(other));
    }
}
